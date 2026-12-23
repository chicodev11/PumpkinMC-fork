use crate::block::PlacedArgs;
use pumpkin_data::block_properties::HorizontalAxis;
use pumpkin_world::world::BlockFlags;
use std::sync::Arc;

use pumpkin_data::dimension::Dimension;
use pumpkin_data::tag::Taggable;
use pumpkin_data::{Block, BlockDirection, tag};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::random::RandomGenerator;
use pumpkin_util::random::xoroshiro128::Xoroshiro;
use rand::RngExt;
use soul_fire::SoulFireBlock;

use crate::block::blocks::fire::fire::FireBlock;
use crate::block::{BlockBehaviour, CanPlaceAtArgs, OnEntityCollisionArgs};
use crate::entity::EntityBase;
use crate::world::World;
use crate::world::portal::nether::NetherPortal;
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use std::sync::atomic::Ordering;

#[expect(clippy::module_inception)]
pub mod fire;
pub mod soul_fire;

pub struct FireBlockBase;

impl FireBlockBase {
    pub fn get_fire_type(world: &World, pos: &BlockPos) -> Block {
        let block = world.get_block(&pos.down());
        if SoulFireBlock::is_soul_base(block) {
            return Block::SOUL_FIRE;
        }
        Block::FIRE
    }

    /// Vanilla `BaseFireBlock.getState`: soul fire on soul bases, otherwise fire facing its
    /// flammable neighbours.
    pub fn get_state(world: &World, pos: &BlockPos) -> pumpkin_data::BlockStateId {
        if SoulFireBlock::is_soul_base(world.get_block(&pos.down())) {
            return Block::SOUL_FIRE.default_state.id;
        }
        fire::FireBlock.get_state_for_position(world, &Block::FIRE, pos)
    }

    /// Vanilla `ServerLevel.canSpreadFireAround`: the `fire_spread_radius_around_player` rule
    /// (-1 = anywhere), measured from the block's corner to non-spectator players.
    #[must_use]
    pub fn can_spread_fire_around(world: &World, pos: &BlockPos) -> bool {
        let radius = world
            .level_info
            .load()
            .game_rules
            .fire_spread_radius_around_player;
        if radius == -1 {
            return true;
        }
        let target = pos.to_f64();
        let radius = f64::from(radius as i32);
        world.players.load().iter().any(|player| {
            !player.is_spectator()
                && player
                    .get_entity()
                    .pos
                    .load()
                    .squared_distance_to_vec(&target)
                    .sqrt()
                    < radius
        })
    }

    #[must_use]
    pub fn can_place_on(block: &Block) -> bool {
        // Make sure the block below is not a fire block or fluid block
        block != &Block::SOUL_FIRE
            && block != &Block::FIRE
            && block != &Block::WATER
            && block != &Block::LAVA
    }

    pub fn is_soul_fire(world: &Arc<World>, block_pos: &BlockPos) -> bool {
        let block = world.get_block(&block_pos.down());
        block.has_tag(&tag::Block::MINECRAFT_SOUL_FIRE_BASE_BLOCKS)
    }

    pub fn can_place_at(world: &Arc<World>, block_pos: &BlockPos) -> bool {
        let block_state = world.get_block_state(block_pos);
        if !block_state.is_air() || !world.is_in_build_limit(*block_pos) {
            return false;
        }
        if Self::is_soul_fire(world, block_pos) {
            SoulFireBlock.can_place_at(CanPlaceAtArgs {
                server: None,
                world: Some(world),
                block_accessor: world.as_ref(),
                block: &Block::SOUL_FIRE,
                state: Block::SOUL_FIRE.default_state,
                position: block_pos,
                direction: None,
                player: None,
                use_item_on: None,
            })
        } else {
            FireBlock.can_place_at(CanPlaceAtArgs {
                server: None,
                world: Some(world),
                block_accessor: world.as_ref(),
                block: &Block::FIRE,
                state: Block::FIRE.default_state,
                position: block_pos,
                direction: None,
                player: None,
                use_item_on: None,
            }) || Self::should_light_portal_at(world, block_pos, BlockDirection::Up)
        }
    }

    /// Vanilla `BaseFireBlock.onPlace`: fire inside a frame opens the portal, and fire that can't
    /// stay goes out at once.
    pub fn on_place(args: &PlacedArgs<'_>) {
        let dimension = &args.world.dimension;
        if (dimension == &Dimension::OVERWORLD || dimension == &Dimension::THE_NETHER)
            && let Some(portal) =
                NetherPortal::get_new_portal(args.world, args.position, HorizontalAxis::X)
        {
            portal.create(args.world);
            return;
        }
        let survives = if args.block == &Block::SOUL_FIRE {
            SoulFireBlock::can_survive_at(args.world.as_ref(), args.position)
        } else {
            FireBlock::can_survive_at(args.world.as_ref(), args.position)
        };
        if !survives {
            args.world.set_block_state(
                args.position,
                Block::AIR.default_state.id,
                BlockFlags::NOTIFY_ALL,
            );
        }
    }

    pub fn should_light_portal_at(
        world: &Arc<World>,
        block_pos: &BlockPos,
        direction: BlockDirection,
    ) -> bool {
        let dimension = &world.dimension;
        if dimension != &Dimension::OVERWORLD && dimension != &Dimension::THE_NETHER {
            return false;
        }
        let mut found = false;

        for dir in BlockDirection::all() {
            if world.get_block(&block_pos.offset(dir.to_offset())) == &Block::OBSIDIAN {
                found = true;
                break;
            }
        }

        if !found {
            return false;
        }

        let dir = if direction.is_horizontal() {
            direction
                .rotate_counter_clockwise()
                .to_horizontal_axis()
                .unwrap_or(pumpkin_data::block_properties::HorizontalAxis::X)
        } else {
            BlockDirection::random_horizontal(&mut RandomGenerator::Xoroshiro(
                Xoroshiro::from_seed(rand::rng().random()),
            ))
            .to_axis()
        };
        NetherPortal::get_new_portal(world, block_pos, dir).is_some()
    }

    /// Shared fire collision behavior used by `fire` and `soul_fire`.
    pub fn apply_fire_collision(args: &OnEntityCollisionArgs<'_>, extra_damage_for_living: bool) {
        let base_entity = args.entity.get_entity();
        // `InsideBlockEffectType.CLEAR_FREEZE`
        base_entity.set_frozen_ticks(0);
        if !base_entity.is_fire_immune() {
            let ticks = base_entity.fire_ticks.load(Ordering::Relaxed);

            // Timer logic
            if ticks < 0 {
                base_entity.fire_ticks.store(ticks + 1, Ordering::Relaxed);
            } else if base_entity.entity_type == &EntityType::PLAYER {
                let rnd_ticks = rand::rng().random_range(1..3);
                base_entity
                    .fire_ticks
                    .store(ticks + rnd_ticks, Ordering::Relaxed);
            }

            // Apply fire ticks
            if base_entity.fire_ticks.load(Ordering::Relaxed) >= 0
                && let Some(seconds) =
                    crate::entity::combust_by_block(base_entity, 8.0, *args.position)
            {
                args.entity.set_on_fire_for_cause(
                    seconds,
                    crate::plugin::api::events::entity::entity_combust::CombustCause::Fire,
                );
            }

            // Regular fire vs soul fire damage
            if extra_damage_for_living {
                base_entity.damage(args.entity, 2.0, DamageType::IN_FIRE);
            } else {
                base_entity.damage(args.entity, 1.0, DamageType::IN_FIRE);
            }
        }
    }
}
