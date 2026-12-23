use pumpkin_data::Block;
use pumpkin_data::BlockStateId;
use pumpkin_data::block_properties::TntLikeProperties;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::item::Item;
use pumpkin_data::sound::SoundCategory;
use pumpkin_data::translation;
use pumpkin_macros::pumpkin_block;
use pumpkin_util::GameMode;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::text::TextComponent;
use pumpkin_world::world::BlockFlags;
use std::sync::Arc;

use super::redstone::block_receives_redstone_power;
use crate::block::registry::BlockActionResult;
use crate::block::{
    BlockBehaviour, BrokenArgs, ExplodeArgs, OnNeighborUpdateArgs, OnProjectileHitArgs, PlacedArgs,
    UseWithItemArgs,
};
use crate::entity::projectile::may_interact;
use crate::entity::tnt::TNTEntity;
use crate::entity::{Entity, EntityBase};
use crate::item::items::ignite::{fire_charge::FireChargeItem, flint_and_steel::FlintAndSteelItem};
use crate::world::World;

#[pumpkin_block("minecraft:tnt")]
pub struct TNTBlock;

impl TNTBlock {
    /// Vanilla `TntBlock.prime` plus the block removal its callers do; `igniter` becomes the
    /// TNT's owner when it is living.
    pub fn prime(
        world: &Arc<World>,
        location: &BlockPos,
        igniter: Option<&dyn EntityBase>,
    ) -> bool {
        if !world.level_info.load().game_rules.tnt_explodes {
            return false;
        }

        // Claim the block atomically: if another task replaced the TNT in the meantime, its
        // block stays untouched and only one caller ever ignites this TNT.
        let Some(tnt_state) = world.set_block_state_if(
            location,
            BlockStateId::AIR,
            BlockFlags::NOTIFY_ALL,
            |state| state.to_block() == &Block::TNT,
        ) else {
            return false;
        };

        if Self::spawn_primed(world, location, igniter) {
            return true;
        }

        // A plugin cancelled priming: put the TNT back unless something else took its place.
        // Skipping `placed` keeps powered TNT from re-priming itself in a loop.
        world.set_block_state_if(
            location,
            tnt_state,
            BlockFlags::NOTIFY_ALL | BlockFlags::SKIP_BLOCK_ADDED_CALLBACK,
            |state| state == BlockStateId::AIR,
        );
        false
    }

    /// Primes a TNT block the caller already took out of the world.
    pub fn spawn_primed(
        world: &Arc<World>,
        location: &BlockPos,
        igniter: Option<&dyn EntityBase>,
    ) -> bool {
        let Some(tnt) = Self::prepare(world, location, None) else {
            return false;
        };
        tnt.set_owner(igniter);
        Self::ignite(world, location, tnt, igniter);
        true
    }

    /// Gamerule and plugin events; `None` when priming is denied.
    fn prepare(
        world: &Arc<World>,
        location: &BlockPos,
        source: Option<&Entity>,
    ) -> Option<Arc<TNTEntity>> {
        if !world.level_info.load().game_rules.tnt_explodes {
            return None;
        }
        let mut event = crate::plugin::api::events::block::tnt_prime::TNTPrimeEvent::new(
            *location,
            "REDSTONE".to_string(),
        );
        if let Some(server) = world.server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
        if event.cancelled {
            return None;
        }

        let tnt = TNTEntity::primed(world, location, TNTEntity::DEFAULT_FUSE, source);
        let mut prime_event =
            crate::plugin::api::events::entity::explosion_prime::ExplosionPrimeEvent::new(
                tnt.get_entity().entity_id,
                TNTEntity::DEFAULT_POWER,
                false,
            );
        if let Some(server) = world.server.upgrade() {
            server
                .plugin_manager
                .fire_blocking(&server, &mut prime_event);
        }
        if prime_event.cancelled {
            return None;
        }

        Some(tnt)
    }

    fn ignite(
        world: &Arc<World>,
        location: &BlockPos,
        tnt: Arc<TNTEntity>,
        igniter: Option<&dyn EntityBase>,
    ) {
        let pos = tnt.get_entity().pos.load();
        world.spawn_entity(tnt);
        world.play_sound(
            pumpkin_data::sound::Sound::EntityTntPrimed,
            SoundCategory::Blocks,
            &pos,
        );
        world.emit_block_game_event(igniter, GameEvent::PrimeFuse, location);
    }
}

/// Vanilla `ItemStack.canBreakBlockInAdventureMode`.
fn can_break_in_adventure(
    item: &pumpkin_data::item_stack::ItemStack,
    world: &World,
    position: &BlockPos,
) -> bool {
    item.get_data_component::<pumpkin_data::data_component_impl::CanBreakImpl>()
        .is_some_and(|can_break| {
            can_break.matches_block(world.get_block_state_id(position), &|| {
                world.get_block_entity_nbt(position)
            })
        })
}

impl BlockBehaviour for TNTBlock {
    fn use_with_item(&self, args: UseWithItemArgs<'_>) -> BlockActionResult {
        let item_id = args.item_stack.item.id;
        if item_id != Item::FLINT_AND_STEEL.id && item_id != Item::FIRE_CHARGE.id {
            return BlockActionResult::PassToDefaultBlockAction;
        }

        let tnt_explodes = args.world.level_info.load().game_rules.tnt_explodes;
        if tnt_explodes
            && args.player.gamemode.load() == GameMode::Adventure
            && !can_break_in_adventure(args.item_stack, args.world, args.position)
        {
            return BlockActionResult::Success;
        }
        if Self::prime(
            args.world,
            args.position,
            Some(args.player.as_ref() as &dyn EntityBase),
        ) {
            args.player.increment_stat(
                pumpkin_data::statistic::StatisticCategory::Used,
                i32::from(item_id),
                1,
            );
            if item_id == Item::FLINT_AND_STEEL.id {
                FlintAndSteelItem::play_sound(args.world, args.position, SoundCategory::Players);
            } else {
                FireChargeItem::play_sound(args.world, args.position);
            }
            if args.player.gamemode.load() != GameMode::Creative {
                if item_id == Item::FLINT_AND_STEEL.id {
                    let _ = args.item_stack.damage_item(1);
                } else {
                    args.item_stack.decrement(1);
                }
            }
            BlockActionResult::Success
        } else if !args.world.level_info.load().game_rules.tnt_explodes {
            args.player.send_system_message_raw(
                &TextComponent::translate(translation::java::BLOCK_MINECRAFT_TNT_DISABLED, []),
                true,
            );
            BlockActionResult::Pass
        } else {
            BlockActionResult::Success
        }
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        if args.block != Block::from_state_id(args.old_state_id)
            && block_receives_redstone_power(args.world, args.position)
        {
            Self::prime(args.world, args.position, None);
        }
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        if block_receives_redstone_power(args.world, args.position) {
            Self::prime(args.world, args.position, None);
        }
    }

    fn broken(&self, args: BrokenArgs<'_>) {
        if args.player.gamemode.load() != GameMode::Creative {
            let props = TntLikeProperties::from_state_id(args.state.id);
            if props.r#unstable {
                // `break_block` already swapped the TNT away, so `prime` would find no TNT here.
                Self::spawn_primed(args.world, args.position, None);
            }
        }
    }

    fn on_projectile_hit(&self, args: OnProjectileHitArgs<'_>) {
        // Vanilla `TntBlock.onProjectileHit`: a burning projectile that may interact here
        if args.projectile.get_entity().is_on_fire()
            && may_interact(args.projectile, args.world, args.position)
        {
            let owner = args.projectile.get_owner_entity();
            // An adventure mode player needs a weapon that can break TNT.
            if owner
                .as_ref()
                .and_then(|owner| owner.get_player())
                .is_some_and(|player| player.gamemode.load() == GameMode::Adventure)
                && !args
                    .projectile
                    .get_projectile_owner()
                    .is_some_and(|owner| owner.item_can_break(args.world, args.position))
            {
                return;
            }
            Self::prime(args.world, args.position, owner.as_deref());
        }
    }

    fn explode(&self, args: ExplodeArgs<'_>) {
        // Vanilla `TntBlock.wasExploded`: gated on `GameRules.TNT_EXPLODES`, no sound.
        if !args.world.level_info.load().game_rules.tnt_explodes {
            return;
        }
        let fuse = TNTEntity::random_short_fuse(TNTEntity::DEFAULT_FUSE);
        let tnt = TNTEntity::primed(args.world, args.position, fuse, None);
        tnt.set_owner(args.attacker);
        args.world.spawn_entity(tnt);
    }

    fn should_drop_items_on_explosion(&self) -> bool {
        false
    }
}
