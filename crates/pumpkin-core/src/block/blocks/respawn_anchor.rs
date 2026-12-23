use pumpkin_data::block_properties::RespawnAnchorLikeProperties;
use pumpkin_data::item::Item;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::{Block, BlockState, translation};
use pumpkin_macros::pumpkin_block;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::BlockFlags;

use crate::block::registry::BlockActionResult;
use crate::block::{
    BlockBehaviour, GetComparatorOutputArgs, NormalUseArgs, PathComputationType, UseWithItemArgs,
};

/// Vanilla `RespawnAnchorBlock.MAX_CHARGES`.
const MAX_CHARGES: u8 = 4;

#[pumpkin_block("minecraft:respawn_anchor")]
pub struct RespawnAnchorBlock;

impl BlockBehaviour for RespawnAnchorBlock {
    fn use_with_item(&self, args: UseWithItemArgs<'_>) -> BlockActionResult {
        let state_id = args.world.get_block_state_id(args.position);
        let mut props = RespawnAnchorLikeProperties::from_state_id(state_id);

        if args.item_stack.item.id != Item::GLOWSTONE.id || props.charges >= MAX_CHARGES {
            if *args.equipment_slot == pumpkin_data::data_component_impl::EquipmentSlot::MAIN_HAND
                && args.player.inventory().off_hand_item().item.id == Item::GLOWSTONE.id
                && props.charges < MAX_CHARGES
            {
                return BlockActionResult::Pass;
            }
            return BlockActionResult::PassToDefaultBlockAction;
        }

        props.charges += 1;
        args.world.set_block_state(
            args.position,
            props.to_state_id(args.block),
            BlockFlags::NOTIFY_ALL,
        );
        args.world.emit_block_game_event(
            Some(args.player.as_ref()),
            pumpkin_data::game_event::GameEvent::BlockChange,
            args.position,
        );

        args.item_stack
            .decrement_unless_creative(args.player.gamemode.load(), 1);

        args.world.play_sound(
            Sound::BlockRespawnAnchorCharge,
            SoundCategory::Blocks,
            &args.position.to_centered_f64(),
        );

        BlockActionResult::Success
    }

    fn normal_use(&self, args: NormalUseArgs<'_>) -> BlockActionResult {
        let state_id = args.world.get_block_state_id(args.position);
        let props = RespawnAnchorLikeProperties::from_state_id(state_id);

        if props.charges == 0 {
            return BlockActionResult::Pass;
        }

        if !args.world.dimension.respawn_anchor_works {
            // Vanilla `RespawnAnchorBlock.explode`: `removeBlock` (no break effect), and with
            // water beside or above it the anchor's spot resists like water.
            let in_water = HORIZONTAL.iter().any(|dir| {
                is_water_that_would_flow(args.world, &args.position.offset(dir.to_offset()))
            }) || is_water(args.world, &args.position.up());
            args.world.set_block_state(
                args.position,
                Block::AIR.default_state.id,
                BlockFlags::NOTIFY_ALL,
            );
            let center_pos = args.position.to_centered_f64();
            // Vanilla `badRespawnPointExplosion`, with fire.
            args.world.explode_with(
                center_pos,
                5.0,
                crate::world::ExplosionInteraction::Block,
                crate::world::explosion::ExplosionOptions {
                    damage_source: Some(crate::world::explosion::ExplosionDamageSource {
                        damage_type: pumpkin_data::damage::DamageType::BAD_RESPAWN_POINT,
                        attacker: None,
                    }),
                    fire: true,
                    damage_calculator: Some(std::sync::Arc::new(AnchorExplosionCalculator {
                        anchor: *args.position,
                        in_water,
                    })),
                    ..Default::default()
                },
            );
            return BlockActionResult::SuccessServer;
        }

        let player = args.player;
        let world = args.world;
        let pos = *args.position;
        if player.set_respawn_point(world.dimension.clone(), pos, 0.0, 0.0, false) {
            world.play_sound(
                Sound::BlockRespawnAnchorSetSpawn,
                SoundCategory::Blocks,
                &pos.to_centered_f64(),
            );

            player.send_system_message(&pumpkin_macros::translate_cross!(
                translation::java::BLOCK_MINECRAFT_SET_SPAWN,
                translation::bedrock::TILE_BED_RESPAWNSET
            ));
            return BlockActionResult::SuccessServer;
        }

        BlockActionResult::Consume
    }

    /// Charges scale over the full signal range, so each charge is worth 15 / 4.
    fn get_comparator_output(&self, args: GetComparatorOutputArgs<'_>) -> Option<u8> {
        let props = RespawnAnchorLikeProperties::from_state_id(args.state.id);
        Some(props.charges * 15 / MAX_CHARGES)
    }

    fn is_pathfindable(&self, _state: &BlockState, _computation_type: PathComputationType) -> bool {
        false
    }
}

/// Vanilla `RESPAWN_HORIZONTAL_OFFSETS`, tried level with the anchor, below and above it.
const RESPAWN_HORIZONTAL_OFFSETS: [(i32, i32); 8] = [
    (0, -1),
    (-1, 0),
    (0, 1),
    (1, 0),
    (-1, -1),
    (1, -1),
    (-1, 1),
    (1, 1),
];

impl RespawnAnchorBlock {
    /// Vanilla `RespawnAnchorBlock.findStandUpPosition`.
    #[must_use]
    pub fn find_stand_up_position(
        entity_type: &'static pumpkin_data::entity::EntityType,
        world: &crate::world::World,
        pos: &BlockPos,
    ) -> Option<pumpkin_util::math::vector3::Vector3<f64>> {
        let find = |check_dangerous| {
            [0, -1, 1]
                .into_iter()
                .flat_map(|y| RESPAWN_HORIZONTAL_OFFSETS.map(|(x, z)| (x, y, z)))
                .chain([(0, 1, 0)])
                .find_map(|(x, y, z)| {
                    crate::entity::dismount_helper::find_safe_dismount_location(
                        entity_type,
                        world,
                        &BlockPos::new(pos.0.x + x, pos.0.y + y, pos.0.z + z),
                        check_dangerous,
                    )
                })
        };
        find(true).or_else(|| find(false))
    }
}

const HORIZONTAL: [pumpkin_data::BlockDirection; 4] = [
    pumpkin_data::BlockDirection::North,
    pumpkin_data::BlockDirection::East,
    pumpkin_data::BlockDirection::South,
    pumpkin_data::BlockDirection::West,
];

fn is_water(world: &crate::world::World, pos: &BlockPos) -> bool {
    pumpkin_data::fluid::Fluid::of_block_state(world.get_block_state_id(pos))
        == &pumpkin_data::fluid::Fluid::WATER
}

/// Vanilla `RespawnAnchorBlock.isWaterThatWouldFlow`: a water source, or flowing water of at
/// least amount 2 that does not fall into more water.
fn is_water_that_would_flow(world: &crate::world::World, pos: &BlockPos) -> bool {
    let (fluid, state) = pumpkin_data::fluid::Fluid::fluid_state_of(world.get_block_state_id(pos));
    if fluid != &pumpkin_data::fluid::Fluid::WATER {
        return false;
    }
    if state.is_source {
        return true;
    }
    // `getHeight` is `amount / 9`.
    let amount = (state.height * 9.0).round() as i32;
    amount >= 2 && !is_water(world, &pos.down())
}

/// The anchor's explosion calculator: its own (now empty) spot has water's explosion
/// resistance when water touches it, so nothing around breaks.
struct AnchorExplosionCalculator {
    anchor: BlockPos,
    in_water: bool,
}

impl crate::world::explosion::ExplosionDamageCalculator for AnchorExplosionCalculator {
    fn get_block_explosion_resistance(
        &self,
        _explosion: &crate::world::explosion::Explosion<'_>,
        _world: &crate::world::World,
        pos: &BlockPos,
        block: &Block,
        fluid: &pumpkin_data::fluid::FluidState,
    ) -> Option<f32> {
        if self.in_water && *pos == self.anchor {
            return Some(Block::WATER.blast_resistance);
        }
        if block.default_state.is_air() && fluid.is_empty {
            None
        } else {
            Some(fluid.blast_resistance.max(block.blast_resistance))
        }
    }
}
