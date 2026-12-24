use crate::block::registry::SwingSource;
use std::sync::{
    Arc,
    atomic::{AtomicU8, AtomicU32, Ordering},
};

use pumpkin_data::Block;
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::CustomNameImpl;
use pumpkin_data::dye_color::DyeColor;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::Sound;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::java::client::play::Metadata;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::version::JavaMinecraftVersion;

use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase, living::LivingEntity};
use crate::server::Server;
use crate::world::World;

pub struct CushionEntity {
    pub entity: Entity,
    color: AtomicU8,
    ticks_since_last_check: AtomicU32,
}

impl CushionEntity {
    pub const fn new(entity: Entity, color: u8) -> Self {
        Self {
            entity,
            color: AtomicU8::new(color),
            ticks_since_last_check: AtomicU32::new(0),
        }
    }

    pub fn color(&self) -> u8 {
        self.color.load(Ordering::Relaxed)
    }

    pub fn set_color(&self, color: u8) {
        self.color.store(color, Ordering::Relaxed);
        self.sync_color();
    }

    fn sync_color(&self) {
        self.entity.set_synced_data(
            pumpkin_data::tracked_data::cushion::COLOR,
            VarInt(i32::from(self.color())),
        );
    }

    #[must_use]
    pub const fn item_for_color(color: u8) -> &'static Item {
        match color {
            0 => &Item::WHITE_CUSHION,
            1 => &Item::ORANGE_CUSHION,
            2 => &Item::MAGENTA_CUSHION,
            3 => &Item::LIGHT_BLUE_CUSHION,
            4 => &Item::YELLOW_CUSHION,
            5 => &Item::LIME_CUSHION,
            6 => &Item::PINK_CUSHION,
            7 => &Item::GRAY_CUSHION,
            8 => &Item::LIGHT_GRAY_CUSHION,
            9 => &Item::CYAN_CUSHION,
            10 => &Item::PURPLE_CUSHION,
            11 => &Item::BLUE_CUSHION,
            12 => &Item::BROWN_CUSHION,
            13 => &Item::GREEN_CUSHION,
            14 => &Item::RED_CUSHION,
            _ => &Item::BLACK_CUSHION,
        }
    }

    #[must_use]
    pub fn color_from_item(item: &Item) -> u8 {
        for (id, comp) in item.components {
            if *id == pumpkin_data::data_component::DataComponent::CushionColor {
                return pumpkin_data::data_component_impl::get::<
                    pumpkin_data::data_component_impl::CushionColorImpl,
                >(*comp)
                .color
                .id();
            }
        }
        0
    }

    #[must_use]
    pub fn color_from_stack(stack: &ItemStack) -> u8 {
        stack
            .get_data_component::<pumpkin_data::data_component_impl::CushionColorImpl>()
            .map_or_else(|| Self::color_from_item(stack.get_item()), |c| c.color.id())
    }

    const fn wool_for_color(color: u8) -> &'static Block {
        match color {
            0 => &Block::WHITE_WOOL,
            1 => &Block::ORANGE_WOOL,
            2 => &Block::MAGENTA_WOOL,
            3 => &Block::LIGHT_BLUE_WOOL,
            4 => &Block::YELLOW_WOOL,
            5 => &Block::LIME_WOOL,
            6 => &Block::PINK_WOOL,
            7 => &Block::GRAY_WOOL,
            8 => &Block::LIGHT_GRAY_WOOL,
            9 => &Block::CYAN_WOOL,
            10 => &Block::PURPLE_WOOL,
            11 => &Block::BLUE_WOOL,
            12 => &Block::BROWN_WOOL,
            13 => &Block::GREEN_WOOL,
            14 => &Block::RED_WOOL,
            _ => &Block::BLACK_WOOL,
        }
    }

    /// Vanilla `Cushion.canBePlacedAt`.
    #[must_use]
    pub fn can_be_placed_at(world: &World, bounding_box: &BoundingBox) -> bool {
        Self::would_survive_at(world, bounding_box) && !Self::is_anchor_buried(world, bounding_box)
    }

    /// Vanilla `Cushion.wouldSurviveAt`.
    #[must_use]
    pub fn would_survive_at(world: &World, bounding_box: &BoundingBox) -> bool {
        Self::has_anchor_below(world, bounding_box)
            && !Self::is_covered_by_suffocating_blocks(world, bounding_box)
    }

    /// Vanilla `Cushion.hasAnchorBelow`: a block whose outline bounds reach into the 1/64 thin
    /// layer under the cushion, searched down to 1/8 below it.
    fn has_anchor_below(world: &World, bounding_box: &BoundingBox) -> bool {
        let probe = BoundingBox::new(
            Vector3::new(
                bounding_box.min.x,
                bounding_box.min.y - 0.015_625,
                bounding_box.min.z,
            ),
            Vector3::new(
                next_down(bounding_box.max.x),
                bounding_box.min.y,
                next_down(bounding_box.max.z),
            ),
        );
        blocks_in(&probe.expand_towards(0.0, -0.125, 0.0)).any(|pos| {
            let state = world.get_block_state(&pos);
            // Without the waterlogged extra Pumpkin adds to outlines: `getShape` has none
            let mut shapes = state
                .get_block_outline_shapes_at(&pos)
                .take(state.outline_shapes.len());
            let Some(first) = shapes.next() else {
                return false;
            };
            // `VoxelShape.bounds()`: one box around every part of the shape
            let bounds = shapes.fold(first, |acc, shape| {
                BoundingBox::new(
                    Vector3::new(
                        acc.min.x.min(shape.min.x),
                        acc.min.y.min(shape.min.y),
                        acc.min.z.min(shape.min.z),
                    ),
                    Vector3::new(
                        acc.max.x.max(shape.max.x),
                        acc.max.y.max(shape.max.y),
                        acc.max.z.max(shape.max.z),
                    ),
                )
            });
            bounds.at_pos(pos).intersects(&probe)
        })
    }

    /// Vanilla `Cushion.isAnchorBuried`: block collisions cover the whole 1/64 bottom layer.
    fn is_anchor_buried(world: &World, bounding_box: &BoundingBox) -> bool {
        let layer = next_deflated(&BoundingBox::new(
            bounding_box.min,
            Vector3::new(
                bounding_box.max.x,
                bounding_box.min.y + 0.015_625,
                bounding_box.max.z,
            ),
        ));
        let min = BlockPos::floored_v(layer.min);
        let max = BlockPos::floored_v(layer.max);
        let mut boxes = Vec::new();
        for pos in BlockPos::iterate(
            BlockPos::new(min.0.x - 1, min.0.y - 1, min.0.z - 1),
            BlockPos::new(max.0.x + 1, max.0.y + 1, max.0.z + 1),
        ) {
            let state = world.get_block_state(&pos);
            for shape in state.get_block_collision_shapes_at(&pos) {
                let shape = shape.at_pos(pos);
                if shape.intersects(&layer) {
                    boxes.push(shape);
                }
            }
        }
        box_covered(&layer, &boxes)
    }

    /// Vanilla `Cushion.isCoveredBySuffocatingBlocks`.
    fn is_covered_by_suffocating_blocks(world: &World, bounding_box: &BoundingBox) -> bool {
        blocks_in(&next_deflated(bounding_box))
            .all(|pos| world.is_suffocating(&pos, world.get_block_state(&pos)))
    }

    fn survives(&self) -> bool {
        Self::would_survive_at(&self.entity.world.load(), &self.entity.bounding_box.load())
    }

    /// Vanilla `Cushion.destroyIfInFire`: fire in the cushion burns it.
    pub fn destroy_if_in_fire(&self, caller: &dyn EntityBase) {
        let entity = &self.entity;
        if entity.is_removed() {
            return;
        }
        let world = entity.world.load();
        if blocks_in(&next_deflated(&entity.bounding_box.load()))
            .any(|pos| world.get_block(&pos).has_tag(&tag::Block::MINECRAFT_FIRE))
        {
            self.hurt_server(caller, DamageType::IN_FIRE, None);
        }
    }

    /// Vanilla `Cushion.tickAtCheckInterval`: lava in its block hurts it (`lavaHurt`), then fire.
    fn tick_at_check_interval(&self, caller: &dyn EntityBase) {
        let entity = &self.entity;
        let world = entity.world.load();
        let pos = entity.block_pos.load();
        let (fluid, state) = world.get_fluid_and_fluid_state(&pos);
        if !state.is_empty && fluid.matches_type(&Fluid::LAVA) {
            let height = f64::from(world.get_fluid_height(&pos, fluid, &state));
            let fluid_box = BoundingBox::new(pos.to_f64(), pos.to_f64().add_raw(1.0, height, 1.0));
            if fluid_box.intersects(&entity.bounding_box.load())
                && self.hurt_server(caller, DamageType::LAVA, None)
            {
                self.play_entity_sound(
                    Sound::EntityGenericBurn,
                    0.4,
                    2.0 + rand::random::<f32>() * 0.4,
                );
            }
        }
        self.destroy_if_in_fire(caller);
    }

    /// Vanilla `Cushion.hurtServer` and `BlockAttachedEntity.hurtServer`.
    fn hurt_server(
        &self,
        caller: &dyn EntityBase,
        damage_type: DamageType,
        attacker: Option<&dyn EntityBase>,
    ) -> bool {
        let entity = &self.entity;
        let world = entity.world.load();
        // `isBreakingDeniedFor` / `isBreakingDeniedAtPosFor`
        if let Some(player) = attacker.and_then(EntityBase::get_player) {
            let pos = entity.block_pos.load();
            if !player.may_build() || !world.may_interact(player, &pos) {
                return false;
            }
        }
        if entity.is_invulnerable_to(&damage_type, attacker) {
            return false;
        }
        if !world.level_info.load().game_rules.mob_griefing
            && attacker.is_some_and(|attacker| attacker.get_mob().is_some())
        {
            return false;
        }
        if !entity.is_removed() {
            entity.kill_by(caller, attacker);
            entity.mark_hurt();
            self.drop_item(attacker);
        }
        true
    }

    /// Vanilla `Cushion.dropItem`.
    fn drop_item(&self, attacker: Option<&dyn EntityBase>) {
        let entity = &self.entity;
        let world = entity.world.load();
        self.play_entity_sound(Sound::EntityCushionBreak, 1.0, 1.0);
        self.show_breaking_particles();
        if !world.level_info.load().game_rules.entity_drops {
            return;
        }
        if attacker
            .and_then(EntityBase::get_player)
            .is_some_and(Player::is_creative)
        {
            return;
        }
        // `getCushionItemStackWithData`: the colour and the custom name
        let mut stack = ItemStack::new(1, Self::item_for_color(self.color()));
        if let Some(name) = entity.custom_name.load().as_ref().as_ref() {
            stack.set_data_component(CustomNameImpl { name: name.clone() });
        }
        // An item knocked off by lightning is invulnerable for a second, so the same bolt does
        // not burn it.
        let struck_by_lightning = attacker.is_some_and(|attacker| {
            attacker.get_entity().entity_type == &pumpkin_data::entity::EntityType::LIGHTNING_BOLT
        });
        entity.spawn_at_location_invulnerable(
            stack,
            pumpkin_util::math::vector3::Vector3::default(),
            if struck_by_lightning { 20 } else { 0 },
        );
    }

    /// Vanilla `Cushion.showBreakingParticles`.
    fn show_breaking_particles(&self) {
        let entity = &self.entity;
        let pos = entity.pos.load();
        let width = entity.width();
        let height = entity.height();
        entity.world.load().spawn_block_particle(
            Vector3::new(
                pos.x,
                pos.y + f64::from(height) * 0.666_666_666_666_666_6,
                pos.z,
            ),
            Vector3::new(width / 4.0, height / 4.0, width / 4.0),
            0.05,
            10,
            Self::wool_for_color(self.color()).default_state.id.as_u16(),
        );
    }
}

/// `Math.nextDown`.
fn next_down(value: f64) -> f64 {
    if value.is_nan() || value == f64::NEG_INFINITY {
        value
    } else if value == 0.0 {
        -f64::from_bits(1)
    } else if value > 0.0 {
        f64::from_bits(value.to_bits() - 1)
    } else {
        f64::from_bits(value.to_bits() + 1)
    }
}

/// `Math.nextUp`.
fn next_up(value: f64) -> f64 {
    -next_down(-value)
}

/// `AABB.nextDeflated`.
fn next_deflated(bounding_box: &BoundingBox) -> BoundingBox {
    BoundingBox::new(
        Vector3::new(
            next_up(bounding_box.min.x),
            next_up(bounding_box.min.y),
            next_up(bounding_box.min.z),
        ),
        Vector3::new(
            next_down(bounding_box.max.x),
            next_down(bounding_box.max.y),
            next_down(bounding_box.max.z),
        ),
    )
}

/// `LevelReader.findBlocksIn` / `BlockPos.betweenClosed`: every block from the one containing
/// the minimum corner to the one containing the maximum corner.
fn blocks_in(bounding_box: &BoundingBox) -> impl Iterator<Item = BlockPos> {
    BlockPos::iterate(
        BlockPos::floored_v(bounding_box.min),
        BlockPos::floored_v(bounding_box.max),
    )
}

/// Whether `boxes` cover all of `target` (`Shapes.join(target, box, ONLY_FIRST).isEmpty()`).
fn box_covered(target: &BoundingBox, boxes: &[BoundingBox]) -> bool {
    let axis = |get: fn(&Vector3<f64>) -> f64| {
        let (lo, hi) = (get(&target.min), get(&target.max));
        let mut cuts = vec![lo, hi];
        for shape in boxes {
            for v in [get(&shape.min), get(&shape.max)] {
                if v > lo && v < hi {
                    cuts.push(v);
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        cuts
    };
    let xs = axis(|v| v.x);
    let ys = axis(|v| v.y);
    let zs = axis(|v| v.z);
    for x in xs.windows(2) {
        let cx = f64::midpoint(x[0], x[1]);
        for y in ys.windows(2) {
            let cy = f64::midpoint(y[0], y[1]);
            for z in zs.windows(2) {
                let cz = f64::midpoint(z[0], z[1]);
                if !boxes.iter().any(|shape| {
                    shape.min.x <= cx
                        && cx <= shape.max.x
                        && shape.min.y <= cy
                        && cy <= shape.max.y
                        && shape.min.z <= cz
                        && cz <= shape.max.z
                }) {
                    return false;
                }
            }
        }
    }
    true
}

impl EntityBase for CushionEntity {
    fn get_component(
        &self,
        component: pumpkin_data::data_component::DataComponent,
    ) -> Option<Box<dyn pumpkin_data::data_component_impl::DataComponentImpl>> {
        use pumpkin_data::{data_component::DataComponent, data_component_impl::CushionColorImpl};
        (component == DataComponent::CushionColor).then(|| {
            Box::new(CushionColorImpl {
                color: DyeColor::by_id_or_white(i32::from(self.color())),
            }) as Box<_>
        })
    }

    fn get_entity(&self) -> &Entity {
        &self.entity
    }

    /// Vanilla `Cushion.removePassenger`: getting up is heard unless the cushion is going away.
    fn on_passenger_removed(&self, _passenger: &dyn EntityBase) {
        if !self.entity.is_removed() {
            self.play_entity_sound(Sound::EntityCushionGetUp, 1.0, 1.0);
        }
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn init_data_tracker(&self) {
        self.sync_color();
    }

    /// The colour has to ride along with the spawn packet; a client seeing the
    /// cushion for the first time never got the tracked data update.
    fn java_spawn_metadata(&self, version: JavaMinecraftVersion) -> Option<Box<[u8]>> {
        let mut metadata = Vec::new();
        Metadata::new(
            pumpkin_data::tracked_data::cushion::COLOR,
            VarInt(i32::from(self.color())),
        )
        .write(&mut metadata, &version)
        .ok()?;
        metadata.push(255);
        Some(metadata.into_boxed_slice())
    }

    /// Vanilla `BlockAttachedEntity.tick`: below-world check, and every 100 ticks lava, fire
    /// and the anchor below are checked.
    fn tick(&self, caller: &dyn EntityBase, _server: &Server) {
        let entity = &self.entity;
        entity.update_last_pos();
        entity.check_out_of_world(caller);
        let ticks = self.ticks_since_last_check.fetch_add(1, Ordering::Relaxed);
        if ticks >= super::SURVIVAL_CHECK_INTERVAL {
            self.ticks_since_last_check.store(0, Ordering::Relaxed);
            self.tick_at_check_interval(caller);
            if !entity.is_removed() && !self.survives() {
                entity.remove();
                self.drop_item(None);
            }
        }
    }

    /// Vanilla `Cushion.thunderHit`.
    fn on_lightning_strike(
        &self,
        caller: &dyn EntityBase,
        lightning: &crate::entity::lightning::LightningBoltEntity,
    ) {
        if !self.entity.is_removed() {
            self.kill(caller);
            self.drop_item(Some(lightning));
        }
    }

    fn can_hit(&self) -> bool {
        self.entity.is_alive()
    }

    fn is_collidable(&self, _entity: Option<Box<dyn EntityBase>>) -> bool {
        true
    }

    fn break_when_moved(&self) -> bool {
        if !self.entity.is_removed() {
            self.entity.kill_by(self, None);
            self.drop_item(None);
        }
        true
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        super::write_attached_pos(&self.entity, nbt);
        nbt.put_string(
            "color",
            DyeColor::by_id_or_white(i32::from(self.color()))
                .name()
                .to_string(),
        );
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        // Older Pumpkin saves have the number as "Color"
        let color = nbt.get_string("color").map_or_else(
            || nbt.get_byte("Color").map_or(0, |color| color as u8),
            |color| DyeColor::by_name(color).map_or(0, |color| color.id()),
        );
        self.set_color(color);
    }

    fn interact(&self, player: &Arc<Player>, _item_stack: &mut ItemStack) -> bool {
        if player.get_entity().is_sneaking() {
            return false;
        }
        if player.get_entity().has_vehicle() {
            return false;
        }
        if !self
            .entity
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty()
        {
            return false;
        }

        let world = self.entity.world.load();
        let Some(vehicle) = world.get_entity_by_id(self.entity.entity_id) else {
            return false;
        };
        let Some(passenger) = world.get_player_by_id(player.entity_id()) else {
            return false;
        };

        self.entity
            .add_passenger(vehicle, passenger as Arc<dyn EntityBase>);
        // Vanilla `Cushion.interact`: the sit sound only once `startRiding` succeeded.
        if player.get_entity().has_vehicle() {
            self.play_entity_sound(Sound::EntityCushionSit, 1.0, 1.0);
            player.interaction_swing.store(SwingSource::ServerOnly);
        } else {
            player.interaction_swing.store(SwingSource::None);
        }
        true
    }

    fn damage_with_context(
        &self,
        caller: &dyn EntityBase,
        _amount: f32,
        damage_type: DamageType,
        _position: Option<Vector3<f64>>,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        self.hurt_server(caller, damage_type, cause.or(source))
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}
