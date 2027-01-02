use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockId, BlockState};

use pumpkin_data::BlockStateId;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::random::{RandomGenerator, get_seed, xoroshiro128::Xoroshiro};

use crate::entity::experience_orb::ExperienceOrbEntity;
use crate::entity::inside_effects::InsideBlockEffects;
use crate::entity::player::Player;
use crate::world::World;
use crate::world::loot::LootContextParameters;
use std::sync::Arc;

pub mod blocks;
pub mod clone_item;
pub mod custom;
pub mod entities;
pub mod fluid;
pub mod frozen_states;
pub mod registry;
pub mod use_prediction;
pub mod viewer;

use crate::block::registry::BlockActionResult;
use crate::entity::EntityBase;
use crate::server::Server;
use pumpkin_data::BlockDirection;
use pumpkin_data::block_rotation::{Mirror, Rotation};
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_inventory::screen_handler::ScreenHandlerFactory;
use pumpkin_protocol::java::server::play::SUseItemOn;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::{BlockAccessor, BlockFlags};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathComputationType {
    Land,
    Water,
    Air,
}

pub trait BlockMetadata {
    fn ids() -> Box<[BlockId]>;
}

pub trait FluidMetadata {
    fn ids() -> Box<[u16]>;
}

pub trait BlockBehaviour: Send + Sync {
    fn is_valid_bonemeal_target(&self, _args: BonemealArgs<'_>) -> bool {
        false
    }

    fn is_bonemeal_success(&self, _args: BonemealArgs<'_>) -> bool {
        true
    }

    fn perform_bonemeal(&self, _args: BonemealArgs<'_>) {}

    fn normal_use(&self, _args: NormalUseArgs<'_>) -> BlockActionResult {
        BlockActionResult::Pass
    }

    fn get_screen_handler_factory(
        &self,
        _args: GetScreenHandlerFactoryArgs<'_>,
    ) -> Option<Box<dyn ScreenHandlerFactory>> {
        None
    }

    fn use_with_item(&self, _args: UseWithItemArgs<'_>) -> BlockActionResult {
        BlockActionResult::PassToDefaultBlockAction
    }

    fn on_entity_collision(&self, _args: OnEntityCollisionArgs<'_>) {}

    fn on_projectile_hit(&self, _args: OnProjectileHitArgs<'_>) {}

    /// Called when an entity is standing on / walking over the top face of this block.
    fn on_entity_step(&self, _args: OnEntityStepArgs<'_>) {}

    fn should_drop_items_on_explosion(&self) -> bool {
        true
    }

    fn explode(&self, _args: ExplodeArgs<'_>) {}

    /// Handles the block event, which is an event specific to a block with an integer ID and data.
    ///
    /// returns whether the event was handled successfully
    fn on_synced_block_event(&self, _args: OnSyncedBlockEventArgs<'_>) -> bool {
        false
    }

    /// getPlacementState in source code
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        args.block.default_state.id
    }

    fn random_tick(&self, _args: RandomTickArgs<'_>) {}

    fn can_place_at(&self, _args: CanPlaceAtArgs<'_>) -> bool {
        true
    }

    fn can_update_at(&self, _args: CanUpdateAtArgs<'_>) -> bool {
        false
    }

    /// Vanilla `onPlace`. Called when the block itself changes, and on every other state
    /// change too when [`Self::on_place_on_state_change`] says so.
    fn placed(&self, _args: PlacedArgs<'_>) {}

    /// Whether vanilla's `onPlace` of this block acts on every state change
    /// (`LevelChunk.setBlockState` calls it for each one), not only when the block changes.
    /// Most vanilla blocks start with `if (oldState.is(this)) return;` and leave this false.
    fn on_place_on_state_change(&self) -> bool {
        false
    }

    fn player_placed(&self, _args: PlayerPlacedArgs<'_>) {}

    /// The other blocks a placement of `state` at `position` sets right after (a bed's head, a
    /// door's or tall plant's upper half), for Bukkit's `BlockMultiPlaceEvent`.
    fn multi_place_extra(
        &self,
        _world: &World,
        _block: &Block,
        _state: BlockStateId,
        _position: &BlockPos,
    ) -> Vec<(BlockPos, BlockStateId)> {
        Vec::new()
    }

    fn on_landed_upon(&self, args: OnLandedUponArgs<'_>) {
        let reduced_fall_distance = args.fall_distance * (1.0 - args.block.fall_distance_reduction);
        crate::entity::cause_fall_damage(
            args.entity,
            reduced_fall_distance,
            1.0,
            pumpkin_data::damage::DamageType::FALL,
        );
    }

    /// Vanilla `Block.bounceOn`: called when an entity bounces off this block (the entity's
    /// velocity was already set by `restituteMovementAfterCollisions`).
    fn bounce_on(&self, _args: BounceOnArgs<'_>) {}

    /// Called when a player starts digging this block, except in creative.
    fn attack(&self, _args: AttackArgs<'_>) {}

    /// Vanilla `Block.playerWillDestroy`: a player is about to break this block, which is still in
    /// the world.
    fn player_will_destroy(&self, _args: BrokenArgs<'_>) {}

    fn broken(&self, _args: BrokenArgs<'_>) {}

    fn on_neighbor_update(&self, _args: OnNeighborUpdateArgs<'_>) {}

    /// Called if a block state is replaced or it replaces another state
    fn prepare(&self, _args: PrepareArgs<'_>) {}

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        args.state_id
    }

    fn on_scheduled_tick(&self, _args: OnScheduledTickArgs<'_>) {}

    fn on_state_replaced(&self, _args: OnStateReplacedArgs<'_>) {}

    // --- Redstone/Comparator Methods ---

    /// Sides where redstone connects to
    fn emits_redstone_power(&self, _args: EmitsRedstonePowerArgs<'_>) -> bool {
        false
    }

    /// Weak redstone power, aka. block that should be powered needs to be directly next to the source block
    fn get_weak_redstone_power(&self, _args: GetRedstonePowerArgs<'_>) -> u8 {
        0
    }

    /// Strong redstone power. this can power a block that then gives power
    fn get_strong_redstone_power(&self, _args: GetRedstonePowerArgs<'_>) -> u8 {
        0
    }

    fn get_comparator_output(&self, _args: GetComparatorOutputArgs<'_>) -> Option<u8> {
        None
    }

    fn get_inside_collision_shape(&self, _args: GetInsideCollisionShapeArgs<'_>) -> BoundingBox {
        BoundingBox::full_block()
    }

    fn mirror(&self, block: &Block, state_id: BlockStateId, mirror: Mirror) -> &'static BlockState {
        block.mirror(state_id, mirror)
    }

    fn rotate(
        &self,
        block: &Block,
        state_id: BlockStateId,
        rotation: Rotation,
    ) -> &'static BlockState {
        block.rotate(state_id, rotation)
    }

    fn is_pathfindable(&self, state: &BlockState, computation_type: PathComputationType) -> bool {
        match computation_type {
            PathComputationType::Water => pumpkin_data::fluid::Fluid::of_block_state(state.id)
                .has_tag(&tag::Fluid::MINECRAFT_WATER),
            PathComputationType::Land | PathComputationType::Air => !state.is_full_cube(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct BonemealArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub position: &'a BlockPos,
    pub state_id: BlockStateId,
}

pub struct NormalUseArgs<'a> {
    pub server: &'a Server,
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub position: &'a BlockPos,
    pub player: &'a Arc<Player>,
    pub hit: &'a BlockHitResult<'a>,
}

#[derive(Clone, Copy)]
pub struct GetScreenHandlerFactoryArgs<'a> {
    pub server: &'a Server,
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub position: &'a BlockPos,
    pub player: &'a Arc<Player>,
}

pub struct UseWithItemArgs<'a> {
    pub server: &'a Server,
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub position: &'a BlockPos,
    pub player: &'a Arc<Player>,
    pub hit: &'a BlockHitResult<'a>,
    pub item_stack: &'a mut ItemStack,
    pub equipment_slot: &'a EquipmentSlot,
}

pub struct BlockHitResult<'a> {
    pub face: &'a BlockDirection,
    pub cursor_pos: &'a Vector3<f32>,
}

impl BlockHitResult<'_> {
    /// Vanilla `SelectableSlotContainer.getHitSlot`.
    #[must_use]
    pub fn get_hit_slot(
        &self,
        block_facing: pumpkin_data::block_properties::HorizontalFacing,
        rows: usize,
        columns: usize,
    ) -> Option<usize> {
        use pumpkin_data::block_properties::HorizontalFacing;

        let hit_direction = self.face.to_horizontal_facing()?;
        if block_facing != hit_direction {
            return None;
        }
        let (rel_x, rel_y) = match hit_direction {
            HorizontalFacing::North => (1.0 - self.cursor_pos.x, self.cursor_pos.y),
            HorizontalFacing::South => (self.cursor_pos.x, self.cursor_pos.y),
            HorizontalFacing::West => (self.cursor_pos.z, self.cursor_pos.y),
            HorizontalFacing::East => (1.0 - self.cursor_pos.z, self.cursor_pos.y),
        };
        let row = Self::selectable_slot_section(1.0 - rel_y, rows);
        let column = Self::selectable_slot_section(rel_x, columns);
        Some(column + row * columns)
    }

    fn selectable_slot_section(relative_coordinate: f32, max_sections: usize) -> usize {
        let targeted_pixel = relative_coordinate * 16.0;
        let section_size = 16.0 / (max_sections as f32);
        ((targeted_pixel / section_size).floor() as isize).clamp(0, max_sections as isize - 1)
            as usize
    }
}

pub struct OnEntityCollisionArgs<'a> {
    pub server: &'a Server,
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    pub entity: &'a dyn EntityBase,
    pub effects: &'a InsideBlockEffects,
}

pub struct OnProjectileHitArgs<'a> {
    pub server: &'a Server,
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    pub projectile: &'a dyn EntityBase,
    pub hit_pos: &'a Vector3<f64>,
    /// The face the projectile hit.
    pub face: &'a BlockDirection,
}

pub struct OnEntityStepArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    pub entity: &'a dyn EntityBase,
    pub below_supporting_block: bool,
}

pub struct ExplodeArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub position: &'a BlockPos,
    /// Vanilla `Explosion.getIndirectSourceEntity`, e.g. who lit the TNT that blew this up.
    pub attacker: Option<&'a dyn crate::entity::EntityBase>,
}

pub struct OnSyncedBlockEventArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub position: &'a BlockPos,
    pub r#type: u8,
    pub data: u8,
}

pub struct OnPlaceArgs<'a> {
    pub server: &'a Server,
    pub world: &'a World,
    pub block: &'a Block,
    pub position: &'a BlockPos,
    pub direction: BlockDirection,
    pub player: &'a Player,
    pub replacing: BlockIsReplacing,
    pub use_item_on: &'a SUseItemOn,
}

impl OnPlaceArgs<'_> {
    /// Vanilla `BlockPlaceContext.replacingClickedOnBlock`: the block is placed into the
    /// clicked block itself (it was replaceable) instead of next to it.
    #[must_use]
    pub fn replacing_clicked(&self) -> bool {
        *self.position == self.use_item_on.position
    }

    /// Vanilla `BlockPlaceContext.getNearestLookingDirections`: the player's facing order, with
    /// the clicked face's opposite (`self.direction`) moved to the front unless the clicked block
    /// is being replaced.
    #[must_use]
    pub fn nearest_looking_directions(&self) -> [pumpkin_data::block_properties::Facing; 6] {
        let mut directions = self.player.get_entity().get_entity_facing_order();
        if self.replacing_clicked() {
            return directions;
        }
        let face = self.direction.to_facing();
        if let Some(i) = directions.iter().position(|&d| d == face)
            && i > 0
        {
            directions.copy_within(0..i, 1);
            directions[0] = face;
        }
        directions
    }
}

pub struct RandomTickArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub position: &'a BlockPos,
}

pub struct CanPlaceAtArgs<'a> {
    pub server: Option<&'a Server>,
    pub world: Option<&'a World>,
    pub block_accessor: &'a dyn BlockAccessor,
    pub block: &'a Block,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    pub direction: Option<BlockDirection>,
    pub player: Option<&'a Player>,
    pub use_item_on: Option<&'a SUseItemOn>,
}

pub struct CanUpdateAtArgs<'a> {
    pub world: &'a World,
    pub block: &'a Block,
    pub state_id: BlockStateId,
    pub position: &'a BlockPos,
    pub direction: BlockDirection,
    pub player: &'a Player,
    pub use_item_on: &'a SUseItemOn,
}

pub struct PlacedArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub state_id: BlockStateId,
    pub old_state_id: BlockStateId,
    pub position: &'a BlockPos,
    pub notify: bool,
}

impl PlacedArgs<'_> {
    /// Vanilla `!oldState.is(this)`: the block itself changed, not only its state.
    #[must_use]
    pub fn block_changed(&self) -> bool {
        Block::from_state_id(self.old_state_id) != self.block
    }
}

pub struct PlayerPlacedArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub state_id: BlockStateId,
    pub position: &'a BlockPos,
    pub direction: BlockDirection,
    pub player: &'a Player,
    /// The placed item, before it was used up.
    pub item_stack: Option<&'a ItemStack>,
}

pub struct OnLandedUponArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub fall_distance: f32,
    pub entity: &'a dyn EntityBase,
}

pub struct BounceOnArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    /// Vanilla `getBlockPosBelowThatAffectsMyMovement`.
    pub position: &'a BlockPos,
    pub entity: &'a dyn EntityBase,
    pub fall_distance: f64,
}

pub struct AttackArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    pub player: &'a Arc<Player>,
}

pub struct BrokenArgs<'a> {
    pub block: &'a Block,
    pub player: &'a Arc<Player>,
    pub position: &'a BlockPos,
    pub server: &'a Server,
    pub world: &'a Arc<World>,
    pub state: &'a BlockState,
}

pub struct OnNeighborUpdateArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub position: &'a BlockPos,
    pub source_block: &'a Block,
    pub notify: bool,
}

pub struct PrepareArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub state_id: BlockStateId,
    pub position: &'a BlockPos,
    pub flags: BlockFlags,
}

pub struct GetStateForNeighborUpdateArgs<'a> {
    pub world: &'a World,
    pub block: &'a Block,
    pub state_id: BlockStateId,
    pub position: &'a BlockPos,
    pub direction: BlockDirection,
    pub neighbor_position: &'a BlockPos,
    pub neighbor_state_id: BlockStateId,
}

pub struct OnScheduledTickArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub position: &'a BlockPos,
}

pub struct OnStateReplacedArgs<'a> {
    pub world: &'a Arc<World>,
    pub block: &'a Block,
    pub old_state_id: BlockStateId,
    pub position: &'a BlockPos,
    pub moved: bool,
    /// The flags of the change that removed the block.
    pub flags: BlockFlags,
}

pub struct EmitsRedstonePowerArgs<'a> {
    pub block: &'a Block,
    pub state: &'a BlockState,
    pub direction: BlockDirection,
}

pub struct GetRedstonePowerArgs<'a> {
    pub world: &'a World,
    pub block: &'a Block,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    pub direction: BlockDirection,
}

pub struct GetComparatorOutputArgs<'a> {
    pub world: &'a World,
    pub block: &'a Block,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    /// Face of this block that the reading comparator sits against.
    pub direction: BlockDirection,
}

pub struct GetInsideCollisionShapeArgs<'a> {
    pub world: &'a World,
    pub block: &'a Block,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
}

#[derive(Clone)]
pub struct BlockEvent {
    pub pos: BlockPos,
    /// The block the event is for; another one there ignores it.
    pub block: pumpkin_data::BlockId,
    pub r#type: u8,
    pub data: u8,
}

/// Rolls the block's loot table and fires `BlockDropItemEvent`, without spawning anything.
pub fn collect_loot(
    world: &Arc<World>,
    block: &Block,
    pos: &BlockPos,
    params: &LootContextParameters,
) -> Vec<ItemStack> {
    // Vanilla `MovingPistonBlock.getDrops`: the drops of the block being moved.
    if block == &Block::MOVING_PISTON {
        let Some(entity) = world.get_block_entity(pos) else {
            return Vec::new();
        };
        let Some(piston) = entity
            .as_any()
            .downcast_ref::<entities::piston::PistonBlockEntity>()
        else {
            return Vec::new();
        };
        let moved = piston.pushed_block_state;
        let params = LootContextParameters {
            block_state: Some(moved),
            ..params.clone()
        };
        return collect_loot(world, Block::from_state_id(moved.id), pos, &params);
    }
    // Custom states can name their own loot table and let their plugin change the drops.
    let custom_state = params.block_state.filter(|state| state.id.is_custom());
    let loot_key = custom_state.map_or(block.loot_table, |state| {
        pumpkin_data::custom_block::state_info(state.id).and_then(|info| info.loot_table)
    });
    let Some(loot_table) = loot_key.and_then(|key| world.get_loot_table(key)) else {
        if let Some(state) = custom_state {
            let items = custom::custom_drops(
                world,
                block,
                state.id,
                pos,
                params.tool.as_ref(),
                Vec::new(),
            );
            return fire_drop_event(world, pos, items);
        }
        return Vec::new();
    };
    // Vanilla `getRandomItems(params)`: no seed, so the table's random sequence rolls.
    let seed = 0;
    let params = LootContextParameters {
        world: Some(world),
        block_entity: world.get_block_entity(pos),
        tool: Some(
            params
                .tool
                .clone()
                .unwrap_or_else(|| ItemStack::EMPTY.clone()),
        ),
        ..params.clone()
    };
    let mut items = crate::world::loot::generate_loot_from_handle(&loot_table, seed, &params);
    if let Some(state) = custom_state {
        items = custom::custom_drops(world, block, state.id, pos, params.tool.as_ref(), items);
    }
    if items.is_empty() {
        return items;
    }

    let mut event = crate::plugin::block::block_drop_item::BlockDropItemEvent {
        block_pos: *pos,
        world: world.clone(),
        player: None,
        items,
        cancelled: false,
    };
    if let Some(server) = world.server.upgrade() {
        server.plugin_manager.fire_blocking(&server, &mut event);
    }
    if event.cancelled {
        return Vec::new();
    }

    event.items
}

/// Fires `BlockDropItemEvent` for drops that did not come from a loot table.
fn fire_drop_event(world: &Arc<World>, pos: &BlockPos, items: Vec<ItemStack>) -> Vec<ItemStack> {
    if items.is_empty() {
        return items;
    }
    let mut event = crate::plugin::block::block_drop_item::BlockDropItemEvent {
        block_pos: *pos,
        world: world.clone(),
        player: None,
        items,
        cancelled: false,
    };
    if let Some(server) = world.server.upgrade() {
        server.plugin_manager.fire_blocking(&server, &mut event);
    }
    if event.cancelled {
        Vec::new()
    } else {
        event.items
    }
}

pub fn drop_loot(
    world: &Arc<World>,
    block: &Block,
    pos: &BlockPos,
    experience: bool,
    params: &LootContextParameters,
) {
    for stack in collect_loot(world, block, pos, params) {
        world.pop_resource(pos, stack);
    }

    spawn_after_break(world, block, pos, experience, params.tool.as_ref());
}

/// Vanilla `BlockState.spawnAfterBreak` with the breaking tool (none for explosions and fluids).
///
/// Infested blocks spawn silverfish unless the tool has an enchantment in
/// `#prevents_infested_spawns`; the block's XP (`DropExperienceBlock`) goes through the tool's
/// `block_experience` effects (Silk Touch sets it to 0).
pub fn spawn_after_break(
    world: &Arc<World>,
    block: &Block,
    pos: &BlockPos,
    experience: bool,
    tool: Option<&ItemStack>,
) {
    // Vanilla `InfestedBlock.spawnAfterBreak`
    if blocks::infested::is_infested(block)
        && world.level_info.load().game_rules.block_drops
        && !tool.is_some_and(|tool| {
            crate::enchantment::EnchantmentHelper::has_enchantment_in_tag(
                tool,
                "minecraft:prevents_infested_spawns",
            )
        })
    {
        blocks::infested::spawn_infestation(world, pos);
    }

    // Vanilla `SpawnerBlock.spawnAfterBreak`. `gameplay.silk_touch_spawners`: a spawner taken
    // with Silk Touch gives no XP.
    if experience
        && block == &Block::SPAWNER
        && world.level_info.load().game_rules.block_drops
        && !(pumpkin_config::gameplay::GameplayConfig::current().silk_touch_spawners
            && tool.is_some_and(|tool| {
                tool.get_enchantment_level(&pumpkin_data::Enchantment::SILK_TOUCH) > 0
            }))
    {
        let amount = 15 + rand::random_range(0..15) + rand::random_range(0..15);
        ExperienceOrbEntity::spawn(world, pos.to_centered_f64(), amount);
    }

    // Vanilla `popExperience` checks `block_drops` too.
    if experience
        && world.level_info.load().game_rules.block_drops
        && let Some(experience) = &block.experience
    {
        let mut random = RandomGenerator::Xoroshiro(Xoroshiro::from_seed(get_seed()));
        let amount = experience.experience.get(&mut random);
        // Vanilla `Block.tryDropExperience`: `processBlockExperience` on the sample.
        let amount = tool.map_or(amount, |tool| {
            crate::enchantment::EnchantmentHelper::process_block_experience(world, tool, amount)
        });
        if amount > 0 {
            let mut event = crate::plugin::block::block_exp::BlockExpEvent {
                block_pos: *pos,
                world: world.clone(),
                exp: amount,
            };
            if let Some(server) = world.server.upgrade() {
                server.plugin_manager.fire_blocking(&server, &mut event);
            }
            if event.exp > 0 {
                // Vanilla `popExperience` at `Vec3.atCenterOf(pos)`.
                ExperienceOrbEntity::spawn(world, pos.to_centered_f64(), event.exp as u32);
            }
        }
    }
}

/// Plugin hardness for vanilla states a plugin uses as its own blocks (note block, mushroom
/// and tripwire states), keyed by state id. Not saved; plugins set it on load.
static STATE_HARDNESS_OVERRIDES: std::sync::LazyLock<
    std::sync::RwLock<rustc_hash::FxHashMap<u16, f32>>,
> = std::sync::LazyLock::new(Default::default);

/// Sets (`Some`) or clears (`None`) the break hardness of a vanilla state.
///
/// A state with a set hardness is dug server-side like a custom block: the client's own
/// prediction (it still knows the vanilla hardness, so a tripwire would break at once) is locked
/// and undone.
pub fn set_state_hardness_override(state_id: u16, hardness: Option<f32>) {
    let mut overrides = STATE_HARDNESS_OVERRIDES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match hardness {
        Some(hardness) => overrides.insert(state_id, hardness),
        None => overrides.remove(&state_id),
    };
}

/// The plugin hardness of a state, if one is set.
#[must_use]
pub fn state_hardness_override(state_id: u16) -> Option<f32> {
    STATE_HARDNESS_OVERRIDES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&state_id)
        .copied()
}

/// Whether digging this state is driven by the server (custom states and states with a plugin
/// hardness), since the client cannot predict it.
#[must_use]
pub fn is_server_driven_dig(state: &BlockState) -> bool {
    state.id.is_custom() || state_hardness_override(state.id.as_u16()).is_some()
}

pub fn calc_block_breaking(player: &Player, state: &BlockState, block: &'static Block) -> f32 {
    let hardness = state_hardness_override(state.id.as_u16()).unwrap_or(state.hardness);
    #[expect(clippy::float_cmp)]
    if hardness == -1.0 {
        // unbreakable
        return 0.0;
    }
    let i = if player.can_harvest(state, block) {
        30.0
    } else {
        100.0
    };

    player.get_mining_speed(block) / hardness / i
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockIsReplacing {
    Itself(BlockStateId),
    Water(u8),
    Other,
    None,
}

impl BlockIsReplacing {
    #[must_use]
    /// Returns true if the block was a water source block.
    pub const fn water_source(&self) -> bool {
        match self {
            // Level 0 means the water is a source block
            Self::Water(level) => *level == 0,
            _ => false,
        }
    }
}

/// Vanilla `Block.isExceptionForConnection`.
#[must_use]
pub fn is_exception_for_connection(block: &Block) -> bool {
    block.has_tag(&tag::Block::MINECRAFT_LEAVES)
        || block == &Block::BARRIER
        || block == &Block::CARVED_PUMPKIN
        || block == &Block::JACK_O_LANTERN
        || block == &Block::MELON
        || block == &Block::PUMPKIN
        || block.has_tag(&tag::Block::MINECRAFT_SHULKER_BOXES)
}

/// Vanilla `Block.canSupportRigidBlock`: the outer two pixels of the top face are solid
/// (`SupportType.RIGID`), as on a full block, a hopper, a cauldron or a composter.
#[must_use]
pub fn can_support_rigid_block(block_accessor: &dyn BlockAccessor, pos: &BlockPos) -> bool {
    block_accessor.is_face_sturdy(pos, BlockDirection::Up)
        || has_rigid_top(block_accessor.get_block_state(pos))
}

fn has_rigid_top(state: &BlockState) -> bool {
    // Leaves collide as a full block but have an empty support shape.
    if state.is_air() || Block::from_state_id(state.id).has_tag(&tag::Block::MINECRAFT_LEAVES) {
        return false;
    }
    let tops: Vec<_> = state
        .get_block_collision_shapes()
        .filter(|shape| shape.max.y >= 1.0 - 1.0e-7 && shape.min.y < 1.0)
        .collect();
    if tops.is_empty() {
        return false;
    }
    let center = |pixel: u8| (f64::from(pixel) + 0.5) / 16.0;
    let on_edge = |pixel: u8| !(2..14).contains(&pixel);
    (0..16).all(|x| {
        (0..16).all(|z| {
            !(on_edge(x) || on_edge(z))
                || tops.iter().any(|shape| {
                    (shape.min.x..=shape.max.x).contains(&center(x))
                        && (shape.min.z..=shape.max.z).contains(&center(z))
                })
        })
    })
}

/// Vanilla `Block.canSupportCenter`.
#[must_use]
pub fn can_support_center(
    block_accessor: &dyn BlockAccessor,
    pos: &BlockPos,
    direction: BlockDirection,
) -> bool {
    let block = block_accessor.get_block(pos);
    if direction == BlockDirection::Down
        && block.has_tag(&tag::Block::MINECRAFT_UNSTABLE_BOTTOM_CENTER)
    {
        return false;
    }
    block_accessor.is_face_sturdy_center(pos, direction)
}

/// Vanilla `AbstractContainerMenu.getRedstoneSignalFromBlockEntity`: read a block
/// entity's own inventory as a comparator would.
#[must_use]
pub fn container_comparator_output(args: &GetComparatorOutputArgs<'_>) -> Option<u8> {
    let entity = args.world.get_block_entity(args.position)?;
    // Vanilla reads the slots through `getItem`, which rolls a pending loot table first.
    if entity.has_loot_table() {
        blocks::chests::unpack_chest_loot(&entity, args.world, args.position, None);
    }
    Some(calculate_comparator_output(
        entity.get_inventory()?.as_ref(),
    ))
}

pub fn calculate_comparator_output(inventory: &dyn pumpkin_inventory::Inventory) -> u8 {
    let size = inventory.size();
    if size == 0 {
        return 0;
    }
    let mut fill_sum = 0.0;
    let mut non_empty_count = 0;
    for i in 0..size {
        let stack = inventory.get_stack(i);
        if !stack.is_empty() {
            let max_stack = stack.get_max_stack_size() as f32;
            let count = stack.item_count as f32;
            fill_sum += count / max_stack;
            non_empty_count += 1;
        }
    }
    if non_empty_count == 0 {
        return 0;
    }
    let percentage = fill_sum / (size as f32);
    // Vanilla `Mth.lerpDiscrete`: adding the one before the floor could round up.
    (percentage * 14.0).floor() as u8 + 1
}
