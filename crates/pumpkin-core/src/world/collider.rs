//! Plugin colliders: solid boxes for furniture.
//!
//! They block movement like a solid block without being one. The server adds each box to entity collision; clients get invisible shulkers,
//! scaled with the `scale` attribute and riding invisible item displays so they sit off the
//! block grid (`Shulker.setPos` snaps a shulker that rides nothing). A click on one fires
//! `PlayerInteractEntityEvent` with the collider id.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use pumpkin_data::attributes::Attributes;
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use pumpkin_data::packet::CURRENT_MC_VERSION;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::java::client::play::{CSetEntityMetadata, CUpdateAttributes, Property};
use pumpkin_util::math::boundingbox::{BoundingBox, EntityDimensions};
use pumpkin_util::math::vector3::Vector3;

use crate::entity::living::LivingEntity;
use crate::entity::{Entity, EntityBase};
use crate::net::java::JavaClient;
use crate::server::Server;

use super::World;

/// Most client shulkers one collider may use.
const MAX_PARTS: usize = 256;

/// The invisible shulker a client collides with.
pub struct ColliderShulker {
    pub entity: Entity,
    /// The collider this shulker belongs to.
    pub collider: u32,
    scale: f64,
}

/// The invisible item display a [`ColliderShulker`] rides.
pub struct ColliderCarrier {
    pub entity: Entity,
}

fn prepare(entity: &Entity) {
    entity.no_physics.store(true, Ordering::Relaxed);
    entity.saves_to_disk.store(false, Ordering::Relaxed);
    entity.set_has_no_gravity(true);
}

macro_rules! inert_entity {
    () => {
        fn tick(&self, _caller: &dyn EntityBase, _server: &Server) {}

        fn init_data_tracker(&self) {}

        fn get_entity(&self) -> &Entity {
            &self.entity
        }

        fn get_living_entity(&self) -> Option<&LivingEntity> {
            None
        }

        fn cast_any(&self) -> &dyn std::any::Any {
            self
        }

        fn is_pushable(&self) -> bool {
            false
        }

        fn is_pushed_by_fluids(&self) -> bool {
            false
        }

        fn is_immune_to_explosion(&self) -> bool {
            true
        }

        fn damage_with_context(
            &self,
            _caller: &dyn EntityBase,
            _amount: f32,
            _damage_type: DamageType,
            _position: Option<Vector3<f64>>,
            _source: Option<&dyn EntityBase>,
            _cause: Option<&dyn EntityBase>,
        ) -> bool {
            false
        }
    };
}

impl EntityBase for ColliderShulker {
    inert_entity!();

    fn can_hit(&self) -> bool {
        false
    }

    fn send_java_spawn_packet(&self, client: &JavaClient) {
        let entity = &self.entity;
        if let Ok(data) = client.serialize_packet(&entity.create_spawn_packet()) {
            client.try_enqueue_packet(data);
        }
        if let Some(meta) = self.java_spawn_metadata(CURRENT_MC_VERSION)
            && let Ok(data) =
                client.serialize_packet(&CSetEntityMetadata::new(entity.entity_id.into(), meta))
        {
            client.try_enqueue_packet(data);
        }
        let scale = CUpdateAttributes::new(
            entity.entity_id.into(),
            vec![Property::new(
                VarInt(i32::from(Attributes::SCALE.id)),
                self.scale,
                Vec::new(),
            )],
        );
        if let Ok(data) = client.serialize_packet(&scale) {
            client.try_enqueue_packet(data);
        }
    }
}

impl EntityBase for ColliderCarrier {
    inert_entity!();

    fn can_hit(&self) -> bool {
        false
    }
}

struct Part {
    position: Vector3<f64>,
    scale: f64,
    carrier: Arc<ColliderCarrier>,
    shulker: Arc<ColliderShulker>,
}

struct Collider {
    bounding_box: BoundingBox,
    parts: Vec<Part>,
}

/// The colliders of one world.
#[derive(Default)]
pub struct Colliders {
    next_id: AtomicU32,
    colliders: Mutex<HashMap<u32, Collider>>,
}

/// Spawns one shulker on its carrier at `position` (the shulker's bottom centre).
fn spawn_part(
    world: &Arc<World>,
    id: u32,
    position: Vector3<f64>,
    scale: f64,
) -> (Arc<ColliderCarrier>, Arc<ColliderShulker>) {
    let carrier_entity = Entity::new(world.clone(), position, &EntityType::ITEM_DISPLAY);
    prepare(&carrier_entity);
    let carrier = Arc::new(ColliderCarrier {
        entity: carrier_entity,
    });
    let shulker_entity = Entity::new(world.clone(), position, &EntityType::SHULKER);
    prepare(&shulker_entity);
    shulker_entity.set_invisible(true);
    #[allow(clippy::cast_possible_truncation)]
    let size = scale as f32;
    shulker_entity.set_default_dimensions(EntityDimensions::new(size, size, size * 0.5));
    let shulker = Arc::new(ColliderShulker {
        entity: shulker_entity,
        collider: id,
        scale,
    });
    // No `EntitySpawnEvent`: a plugin cancelling it would leave a hole in the collider.
    for entity in [carrier.clone() as Arc<dyn EntityBase>, shulker.clone()] {
        entity.init_data_tracker();
        world.add_entity_silent(entity);
    }
    carrier
        .entity
        .add_passenger_silently(carrier.clone(), shulker.clone());
    (carrier, shulker)
}

impl Colliders {
    /// Adds a collider for `bounding_box` and returns its id. The box is covered by cubes the
    /// size of its smallest side (0.0625 to 16 blocks), at most 256 of them.
    pub fn add(&self, world: &Arc<World>, bounding_box: BoundingBox) -> Result<u32, String> {
        let size = bounding_box.max.sub(&bounding_box.min);
        if size.x <= 0.0 || size.y <= 0.0 || size.z <= 0.0 {
            return Err("the box is empty".to_string());
        }
        let scale = size
            .x
            .min(size.y)
            .min(size.z)
            .clamp(Attributes::SCALE.min_value, Attributes::SCALE.max_value);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = |side: f64| ((side / scale) - 1.0E-6).ceil().max(1.0) as usize;
        let (nx, ny, nz) = (count(size.x), count(size.y), count(size.z));
        if nx * ny * nz > MAX_PARTS {
            return Err(format!(
                "the box needs {} shulkers, more than {MAX_PARTS}",
                nx * ny * nz
            ));
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        // The last cube on each axis is pulled back inside the box.
        #[allow(clippy::cast_precision_loss)]
        let start = |min: f64, max: f64, i: usize| (min + scale * i as f64).min(max - scale);
        let mut parts = Vec::with_capacity(nx * ny * nz);
        for ix in 0..nx {
            for iy in 0..ny {
                for iz in 0..nz {
                    let position = Vector3::new(
                        start(bounding_box.min.x, bounding_box.max.x, ix) + scale / 2.0,
                        start(bounding_box.min.y, bounding_box.max.y, iy),
                        start(bounding_box.min.z, bounding_box.max.z, iz) + scale / 2.0,
                    );
                    let (carrier, shulker) = spawn_part(world, id, position, scale);
                    parts.push(Part {
                        position,
                        scale,
                        carrier,
                        shulker,
                    });
                }
            }
        }
        self.colliders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                id,
                Collider {
                    bounding_box,
                    parts,
                },
            );
        Ok(id)
    }

    /// Removes a collider and its shulkers. False for an unknown id.
    pub fn remove(&self, id: u32) -> bool {
        let Some(collider) = self
            .colliders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&id)
        else {
            return false;
        };
        for part in collider.parts {
            part.shulker.entity.remove();
            part.carrier.entity.remove();
        }
        true
    }

    /// The boxes intersecting `area`, for entity collision.
    pub fn boxes_in(&self, area: &BoundingBox, out: &mut Vec<BoundingBox>) {
        let colliders = self
            .colliders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        out.extend(
            colliders
                .values()
                .map(|collider| collider.bounding_box)
                .filter(|bounding_box| bounding_box.intersects(area)),
        );
    }

    /// Spawns again the shulkers that went away with their chunk, once it is loaded again.
    pub fn respawn_unloaded(&self, world: &Arc<World>) {
        let mut colliders = self
            .colliders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (id, collider) in colliders.iter_mut() {
            for part in &mut collider.parts {
                if !part.shulker.entity.is_removed() && !part.carrier.entity.is_removed() {
                    continue;
                }
                let chunk = pumpkin_util::math::position::BlockPos::floored_v(part.position)
                    .chunk_position();
                if !world.level.is_chunk_loaded(&chunk) {
                    continue;
                }
                part.shulker.entity.remove();
                part.carrier.entity.remove();
                let (carrier, shulker) = spawn_part(world, *id, part.position, part.scale);
                part.carrier = carrier;
                part.shulker = shulker;
            }
        }
    }
}
