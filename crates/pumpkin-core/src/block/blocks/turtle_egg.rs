use std::sync::Arc;

use pumpkin_data::block_properties::TurtleEggLikeProperties;
use pumpkin_data::entity::EntityType;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::tag::Taggable;
use pumpkin_data::world::WorldEvent;
use pumpkin_data::{Block, BlockStateId, tag};
use pumpkin_macros::pumpkin_block;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::{BlockAccessor, BlockFlags};
use rand::RngExt;
use uuid::Uuid;

use crate::block::{
    BlockBehaviour, BlockIsReplacing, BrokenArgs, CanUpdateAtArgs, OnEntityStepArgs,
    OnLandedUponArgs, OnPlaceArgs, RandomTickArgs,
};
use crate::entity::EntityBase;
use crate::entity::passive::turtle::TurtleEntity;
use crate::entity::r#type::from_type;
use crate::world::World;

type TurtleEggProperties = TurtleEggLikeProperties;

#[pumpkin_block("minecraft:turtle_egg")]
pub struct TurtleEggBlock;

impl TurtleEggBlock {
    pub const MIN_EGGS: u8 = 1;
    pub const MAX_EGGS: u8 = 4;

    #[must_use]
    pub fn is_sand(world: &dyn BlockAccessor, pos: &BlockPos) -> bool {
        world.get_block(pos).has_tag(&tag::Block::MINECRAFT_SAND)
    }

    #[must_use]
    pub fn on_sand(world: &dyn BlockAccessor, pos: &BlockPos) -> bool {
        Self::is_sand(world, &pos.down())
    }

    #[must_use]
    pub fn can_destroy_egg(world: &World, pos: &BlockPos, entity: &dyn EntityBase) -> bool {
        let entity_type = entity.get_entity().entity_type;
        if entity_type.id == EntityType::TURTLE.id || entity_type.id == EntityType::BAT.id {
            return false;
        }
        if entity.get_living_entity().is_none() {
            return false;
        }
        if let Some(player) = entity.get_player() {
            return !world.is_in_spawn_protection(player, pos);
        }
        world.level_info.load().game_rules.mob_griefing
    }

    fn play_egg_sound(world: &World, pos: &BlockPos, sound: Sound) {
        world.play_sound_fine(
            sound,
            SoundCategory::Blocks,
            &pos.to_centered_f64(),
            0.7,
            rand::random::<f32>().mul_add(0.2, 0.9),
        );
    }

    pub fn decrease_eggs(
        world: &Arc<World>,
        pos: &BlockPos,
        state_id: BlockStateId,
        block: &Block,
    ) {
        Self::play_egg_sound(world, pos, Sound::EntityTurtleEggBreak);

        let props = TurtleEggProperties::from_state_id(state_id);
        if props.eggs <= 1 {
            // Vanilla destroys the last egg without drops.
            world.break_block(pos, None, BlockFlags::NOTIFY_ALL | BlockFlags::SKIP_DROPS);
        } else {
            let mut new_props = props;
            new_props.eggs -= 1;
            world.set_block_state(
                pos,
                new_props.to_state_id(block),
                BlockFlags::NOTIFY_LISTENERS,
            );
            // Vanilla `decreaseEggs`
            world.emit_game_event(
                pumpkin_data::game_event::GameEvent::BlockDestroy.name(),
                pos.to_centered_f64(),
            );
            world.sync_world_event(
                WorldEvent::ParticlesAndSoundDestroyBlock,
                *pos,
                i32::from(state_id.as_u16()),
            );
        }
    }

    pub fn destroy_egg(
        world: &Arc<World>,
        pos: &BlockPos,
        state_id: BlockStateId,
        block: &Block,
        entity: &dyn EntityBase,
        randomness: u32,
    ) {
        if Self::can_destroy_egg(world, pos, entity)
            && (randomness <= 1 || rand::random::<u32>().is_multiple_of(randomness))
        {
            Self::decrease_eggs(world, pos, state_id, block);
        }
    }
}

impl BlockBehaviour for TurtleEggBlock {
    /// Vanilla `TurtleEggBlock.onPlace` acts on every state change.
    fn on_place_on_state_change(&self) -> bool {
        true
    }

    /// Vanilla `TurtleEggBlock.onPlace`: eggs on sand show the placement particles (event 2012,
    /// 15 particles).
    fn placed(&self, args: crate::block::PlacedArgs<'_>) {
        if Self::on_sand(args.world.as_ref(), args.position) {
            args.world.sync_world_event(
                pumpkin_data::world::WorldEvent::ParticlesTurtleEggPlacement,
                *args.position,
                15,
            );
        }
    }

    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        if !args.player.get_entity().is_sneaking()
            && let BlockIsReplacing::Itself(state_id) = args.replacing
        {
            let mut properties = TurtleEggProperties::from_state_id(state_id);
            if properties.eggs < Self::MAX_EGGS {
                properties.eggs += 1;
            }
            return properties.to_state_id(args.block);
        }

        let properties = TurtleEggProperties::default(args.block);
        properties.to_state_id(args.block)
    }

    fn can_update_at(&self, args: CanUpdateAtArgs<'_>) -> bool {
        let b = BlockAccessor::get_block(args.world, args.position);
        !args.player.get_entity().is_sneaking()
            && TurtleEggProperties::from_state_id(args.state_id).eggs < Self::MAX_EGGS
            && args.block.id == b.id
    }

    fn on_entity_step(&self, args: OnEntityStepArgs<'_>) {
        if !args.entity.is_stepping_carefully() {
            Self::destroy_egg(
                args.world,
                args.position,
                args.state.id,
                args.block,
                args.entity,
                100,
            );
        }
    }

    fn on_landed_upon(&self, args: OnLandedUponArgs<'_>) {
        // Vanilla: `instanceof Zombie`, which its subclasses are too.
        let entity_type = args.entity.get_entity().entity_type;
        let is_zombie = [
            &EntityType::ZOMBIE,
            &EntityType::DROWNED,
            &EntityType::HUSK,
            &EntityType::ZOMBIE_VILLAGER,
            &EntityType::ZOMBIFIED_PIGLIN,
        ]
        .contains(&entity_type);
        if !is_zombie {
            let entity_pos = args.entity.get_entity().pos.load();
            let pos = BlockPos(Vector3::new(
                entity_pos.x.floor() as i32,
                entity_pos.y.floor() as i32,
                entity_pos.z.floor() as i32,
            ));
            let (block, state) = args.world.get_block_and_state(&pos);
            if block == &Block::TURTLE_EGG {
                Self::destroy_egg(args.world, &pos, state.id, block, args.entity, 3);
            }
        }
        crate::entity::cause_fall_damage(
            args.entity,
            args.fall_distance,
            1.0,
            pumpkin_data::damage::DamageType::FALL,
        );
    }

    fn random_tick(&self, args: RandomTickArgs<'_>) {
        if !Self::on_sand(args.world.as_ref(), args.position) {
            return;
        }
        // Vanilla `shouldUpdateHatchLevel`: the `turtle_egg_hatch_chance` environment attribute.
        let chance = args.world.environment_attributes().get_value_f32(
            pumpkin_data::environment_attribute::EnvironmentAttribute::GameplayTurtleEggHatchChance,
            args.position,
        );
        if !(chance > 0.0 && rand::rng().random::<f32>() < chance) {
            return;
        }

        let state_id = args.world.get_block_state_id(args.position);
        let mut props = TurtleEggProperties::from_state_id(state_id);

        if props.hatch < 2 {
            Self::play_egg_sound(args.world, args.position, Sound::EntityTurtleEggCrack);
            props.hatch += 1;
            args.world.set_block_state(
                args.position,
                props.to_state_id(args.block),
                BlockFlags::NOTIFY_LISTENERS,
            );
            // Vanilla `randomTick`
            args.world.emit_game_event(
                pumpkin_data::game_event::GameEvent::BlockChange.name(),
                args.position.to_centered_f64(),
            );
        } else {
            Self::play_egg_sound(args.world, args.position, Sound::EntityTurtleEggHatch);
            args.world
                .set_block_state(args.position, BlockStateId::AIR, BlockFlags::NOTIFY_ALL);
            args.world.emit_game_event(
                pumpkin_data::game_event::GameEvent::BlockDestroy.name(),
                args.position.to_centered_f64(),
            );

            for i in 0..props.eggs {
                args.world.sync_world_event(
                    WorldEvent::ParticlesAndSoundDestroyBlock,
                    *args.position,
                    i32::from(state_id.as_u16()),
                );
                let spawn_pos = Vector3::new(
                    args.position.0.x as f64 + 0.3 + f64::from(i) * 0.2,
                    args.position.0.y as f64,
                    args.position.0.z as f64 + 0.3,
                );
                let turtle = from_type(&EntityType::TURTLE, spawn_pos, args.world, Uuid::new_v4());
                turtle.get_entity().set_rotation(0.0, 0.0);
                if let Some(mob) = turtle.get_mob() {
                    mob.spawn_as_baby();
                }
                if let Some(turtle) = turtle.cast_any().downcast_ref::<TurtleEntity>() {
                    turtle.set_home_pos(*args.position);
                }
                args.world.spawn_entity(turtle);
            }
        }
    }

    /// Vanilla `playerDestroy`, which creative players skip: only one egg is lost, the others
    /// are put back.
    fn broken(&self, args: BrokenArgs<'_>) {
        if args.player.gamemode.load() != pumpkin_util::GameMode::Creative {
            Self::decrease_eggs(args.world, args.position, args.state.id, args.block);
        }
    }
}
