use std::sync::atomic::Ordering;

use pumpkin_data::{
    data_component::DataComponent,
    data_component_impl::{DataComponentImpl, EquipmentSlot, read_data},
    item_stack::ItemStack,
};
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::loot_table::LootNumberProvider;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::random::RandomImpl;
use serde_json::Value;

use super::generation::entity_component;
use super::slots::{SlotAccess, entity_slot};
use crate::entity::player::advancement::predicate::MobEffectsPredicate;
use pumpkin_data::entity::EntityPose;

use super::{
    EntityBase, LootContextParameters, LootEntityTarget, RandomGenerator, Taggable, World,
};
use pumpkin_command::component_predicate::{StackPredicate, json_to_nbt, nbt_predicate};

pub(super) fn matches_entity(
    target: LootEntityTarget,
    predicate: &Value,
    params: &LootContextParameters<'_>,
) -> bool {
    let entity = match target {
        LootEntityTarget::This => params.this_entity,
        LootEntityTarget::Attacker => params.killer_entity,
        LootEntityTarget::DirectAttacker => params.direct_killer_entity,
    };
    entity.is_some_and(|entity| entity_matches(entity, predicate, params))
}

#[allow(clippy::too_many_lines)]
fn entity_matches(
    entity: &dyn EntityBase,
    predicate: &Value,
    params: &LootContextParameters<'_>,
) -> bool {
    let Some(properties) = predicate.as_object() else {
        return false;
    };
    properties.iter().all(
        |(key, expected)| match key.strip_prefix("minecraft:").unwrap_or(key) {
            "entity_type" | "type" => {
                let matches = |name: &str| {
                    let kind = entity.get_entity().entity_type;
                    name.strip_prefix('#').map_or_else(
                        || kind.resource_name == name.strip_prefix("minecraft:").unwrap_or(name),
                        |tag| kind.is_tagged_with(tag) == Some(true),
                    )
                };
                holder_set_matches(expected, matches)
            }
            "distance" => {
                let Some(origin) = params.position else {
                    return false;
                };
                let pos = entity.get_entity().pos.load();
                let dx = pos.x - origin.x;
                let dy = pos.y - origin.y;
                let dz = pos.z - origin.z;
                let horiz = dx.hypot(dz);
                let abs = (dx * dx + dy * dy + dz * dz).sqrt();
                expected.as_object().is_some_and(|bounds| {
                    bounds
                        .iter()
                        .all(|(k, v)| match k.strip_prefix("minecraft:").unwrap_or(k) {
                            // Vanilla `DistancePredicate`: absolute differences per axis.
                            "x" => float_matches(dx.abs(), v),
                            "y" => float_matches(dy.abs(), v),
                            "z" => float_matches(dz.abs(), v),
                            "horizontal" => float_matches(horiz, v),
                            "absolute" => float_matches(abs, v),
                            _ => true,
                        })
                })
            }
            // Vanilla `MovementPredicate`: the known movement in blocks per second.
            "movement" => {
                let vel = entity.get_entity().known_movement() * 20.0;
                expected.as_object().is_some_and(|bounds| {
                    bounds
                        .iter()
                        .all(|(k, v)| match k.strip_prefix("minecraft:").unwrap_or(k) {
                            "x" => float_matches(vel.x, v),
                            "y" => float_matches(vel.y, v),
                            "z" => float_matches(vel.z, v),
                            "speed" => float_matches(vel.length(), v),
                            "horizontal_speed" => float_matches(vel.x.hypot(vel.z), v),
                            "vertical_speed" => float_matches(vel.y.abs(), v),
                            "fall_distance" => {
                                let fall = entity.get_living_entity().map_or_else(
                                    || entity.get_entity().fall_distance.load(),
                                    |living| f64::from(living.fall_distance.load()),
                                );
                                float_matches(fall, v)
                            }
                            _ => true,
                        })
                })
            }
            "flags" => expected.as_object().is_some_and(|flags| {
                flags.iter().all(|(flag, expected_val)| {
                    let Some(expected_val) = expected_val.as_bool() else {
                        return false;
                    };
                    let actual = match flag.strip_prefix("minecraft:").unwrap_or(flag) {
                        "is_on_fire" => params
                            .is_on_fire
                            .unwrap_or_else(|| entity.get_entity().is_on_fire()),
                        // `Entity.isCrouching`: the pose, not the sneak key.
                        "is_sneaking" => entity.get_entity().pose.load() == EntityPose::Crouching,
                        "is_sprinting" => entity.get_entity().sprinting.load(Ordering::Relaxed),
                        "is_swimming" => entity.get_entity().swimming.load(Ordering::Relaxed),
                        "is_baby" => {
                            entity.get_entity().age.load(Ordering::Relaxed) < 0
                                || entity.get_mob().is_some_and(|m| {
                                    m.as_ageable()
                                        .is_some_and(crate::entity::ageable::AgeableMob::is_baby)
                                })
                        }
                        "is_on_ground" => entity.get_entity().on_ground.load(Ordering::Relaxed),
                        "is_in_water" => entity.get_entity().touching_water.load(Ordering::Relaxed),
                        // Never fails for an entity that is not living.
                        "is_fall_flying" => {
                            if entity.get_living_entity().is_none() {
                                return true;
                            }
                            entity.get_entity().is_fall_flying()
                        }
                        "is_flying" => {
                            entity.get_entity().is_fall_flying()
                                || entity
                                    .get_player()
                                    .is_some_and(crate::entity::player::Player::is_flying)
                        }
                        _ => true,
                    };
                    actual == expected_val
                })
            }),
            // Vanilla `EntityEffectsPredicate`: every listed effect is active and fits.
            "effects" => entity.get_living_entity().is_some_and(|living| {
                let active: Vec<_> = living
                    .active_effects
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .values()
                    .cloned()
                    .collect();
                MobEffectsPredicate::from_value(expected).matches(&active)
            }),
            // Vanilla `PeriodicEntityTickPredicate`: every so many ticks of the entity's age.
            "periodic_tick" => expected.as_i64().is_some_and(|period| {
                let ticks = i64::from(entity.get_entity().tick_count.load(Ordering::Relaxed));
                period > 0 && ticks % period == 0
            }),
            // Vanilla `EntityTagPredicate`: the `/tag` tags.
            "entity_tags" => expected.as_object().is_some_and(|lists| {
                let tags = entity
                    .get_entity()
                    .scoreboard_tags
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let has = |tag: &Value| tag.as_str().is_some_and(|tag| tags.contains(tag));
                let list = |key: &str| lists.get(key).and_then(Value::as_array);
                list("any_of").is_none_or(|names| names.iter().any(has))
                    && list("all_of").is_none_or(|names| names.iter().all(has))
                    && !list("none_of").is_some_and(|names| names.iter().any(has))
            }),
            "equipment" => expected.as_object().is_some_and(|slots| {
                slots.iter().all(|(slot_name, item_pred)| {
                    let stack = get_entity_equipment_stack(
                        entity,
                        slot_name.strip_prefix("minecraft:").unwrap_or(slot_name),
                    );
                    item_matches(&stack, item_pred)
                })
            }),
            "slots" => expected.as_object().is_some_and(|slots| {
                // Vanilla `SlotsPredicate`: any slot of the range may hold the item.
                slots.iter().all(|(range, item_pred)| {
                    pumpkin_data::slot_ranges::get_slot_range(range).is_some_and(|slots| {
                        slots.iter().any(|&slot| {
                            entity_slot(entity, slot)
                                .is_some_and(|slot| item_matches(&slot.get(), item_pred))
                        })
                    })
                })
            }),
            "location" => {
                let pos = entity.get_entity().pos.load();
                let world_arc = entity.get_entity().world.load();
                let world = params.world.unwrap_or(&world_arc);
                matches_location(
                    [0, 0, 0],
                    expected,
                    &LootContextParameters {
                        position: Some(pos),
                        world: Some(world),
                        ..params.clone()
                    },
                )
            }
            // Vanilla `SteppingOnPredicate`: only on the ground, at the centre of `getOnPos`.
            "stepping_on" => {
                let base = entity.get_entity();
                if !base.on_ground.load(Ordering::Relaxed) {
                    return false;
                }
                let stepping_pos = base.get_on_pos().to_centered_f64();
                let world_arc = base.world.load();
                let world = params.world.unwrap_or(&world_arc);
                matches_location(
                    [0, 0, 0],
                    expected,
                    &LootContextParameters {
                        position: Some(stepping_pos),
                        world: Some(world),
                        ..params.clone()
                    },
                )
            }
            // Vanilla `MovementAffectedByPredicate`: the centre of
            // `getBlockPosBelowThatAffectsMyMovement`.
            "movement_affected_by" => {
                let base = entity.get_entity();
                let pos = base
                    .get_block_pos_below_that_affects_my_movement()
                    .to_centered_f64();
                let world_arc = base.world.load();
                let world = params.world.unwrap_or(&world_arc);
                matches_location(
                    [0, 0, 0],
                    expected,
                    &LootContextParameters {
                        position: Some(pos),
                        world: Some(world),
                        ..params.clone()
                    },
                )
            }
            "vehicle" => entity
                .get_entity()
                .get_vehicle()
                .is_some_and(|v| entity_matches(v.as_ref(), expected, params)),
            "passenger" => {
                let guard = entity
                    .get_entity()
                    .passengers
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard
                    .iter()
                    .any(|p| entity_matches(p.as_ref(), expected, params))
            }
            "targeted_entity" => {
                let target = entity
                    .get_mob()
                    .and_then(|m| m.get_mob_entity().get_target());
                target.is_some_and(|t| entity_matches(t.as_ref(), expected, params))
            }
            "team" => expected
                .as_str()
                .is_some_and(|name| entity.get_team_name().is_some_and(|actual| actual == name)),
            "nbt" => {
                let Ok(expected) = nbt_predicate(expected) else {
                    return false;
                };
                NbtTag::Compound(crate::entity::entity_tag_to_compare(entity))
                    .holds_all_of(&expected)
            }
            "components" => expected.as_object().is_some_and(|components| {
                components.iter().all(|(key, expected)| {
                    let Some(component) = DataComponent::try_from_name(key) else {
                        return false;
                    };
                    let Some(actual) = entity_component(entity, component) else {
                        return false;
                    };
                    let Some(tag) = json_to_nbt(expected) else {
                        return false;
                    };
                    read_data(component, &tag).is_some_and(|expected| {
                        components_equal(actual.as_ref(), expected.as_ref())
                    })
                })
            }),
            // Vanilla `EntityPredicate.components`' partial predicates: `villager/variant` holds a
            // holder set of variants; any other component only asks that the entity has it.
            "predicates" => expected.as_object().is_some_and(|predicates| {
                predicates.iter().all(|(key, requirements)| {
                    let Some(component) = DataComponent::try_from_name(key) else {
                        return false;
                    };
                    let Some(actual) = entity_component(entity, component) else {
                        return false;
                    };
                    match key.strip_prefix("minecraft:").unwrap_or(key) {
                        "villager/variant" => holder_set_matches(requirements, |name| {
                            let name = if name.contains(':') {
                                name.to_string()
                            } else {
                                format!("minecraft:{name}")
                            };
                            actual.equal(&pumpkin_data::data_component_impl::VillagerVariantImpl {
                                value: name.into(),
                            })
                        }),
                        "custom_data" => nbt_predicate(requirements)
                            .is_ok_and(|expected| actual.write_data().holds_all_of(&expected)),
                        _ => true,
                    }
                })
            }),
            "type_specific" | "sub_predicate" => expected.as_object().is_some_and(|obj| {
                let kind = obj
                    .get("type")
                    .and_then(Value::as_str)
                    .map_or("", |s| s.strip_prefix("minecraft:").unwrap_or(s));
                match_type_specific(kind, obj, entity, params)
            }),
            sub if sub.starts_with("type_specific/") || sub.starts_with("sub_predicate/") => {
                let kind = sub
                    .strip_prefix("type_specific/")
                    .or_else(|| sub.strip_prefix("sub_predicate/"))
                    .unwrap_or("");
                expected
                    .as_object()
                    .is_some_and(|obj| match_type_specific(kind, obj, entity, params))
            }
            _ => false,
        },
    )
}

/// Vanilla `PlayerPredicate.matches`.
fn player_matches(
    player: &crate::entity::player::Player,
    obj: &serde_json::Map<String, Value>,
) -> bool {
    use crate::entity::player::advancement::predicate::looking_at;
    obj.iter().all(|(key, expected)| match key.as_str() {
        "level" => integer_matches(player.experience_level.load(Ordering::Relaxed), expected),
        // Vanilla `GameTypePredicate`: a game mode or a list of them.
        "gamemode" => {
            let name = player.gamemode.load().name();
            let is = |value: &Value| {
                value
                    .as_str()
                    .is_some_and(|gm| name == gm.strip_prefix("minecraft:").unwrap_or(gm))
            };
            expected
                .as_array()
                .map_or_else(|| is(expected), |modes| modes.iter().any(is))
        }
        // Vanilla `InputPredicate`, against the last input the client sent.
        "input" => expected.as_object().is_some_and(|keys| {
            use pumpkin_protocol::java::server::play::SPlayerInput;
            let input = player.last_input.load(Ordering::Relaxed);
            keys.iter().all(|(key, value)| {
                let bit = match key.as_str() {
                    "forward" => SPlayerInput::FORWARD,
                    "backward" => SPlayerInput::BACKWARD,
                    "left" => SPlayerInput::LEFT,
                    "right" => SPlayerInput::RIGHT,
                    "jump" => SPlayerInput::JUMP,
                    "sneak" => SPlayerInput::SNEAK,
                    "sprint" => SPlayerInput::SPRINT,
                    _ => return true,
                };
                value.as_bool().is_none_or(|v| (input & bit != 0) == v)
            })
        }),
        "stats" => expected.as_array().is_some_and(|stats| {
            stats.iter().all(|stat| {
                let (Some(kind), Some(name)) = (
                    stat.get("type").and_then(Value::as_str),
                    stat.get("stat").and_then(Value::as_str),
                ) else {
                    return false;
                };
                stat_value(player, kind, name).is_some_and(|value| {
                    stat.get("value")
                        .is_none_or(|bounds| integer_matches(value, bounds))
                })
            })
        }),
        "recipes" => expected.as_object().is_some_and(|recipes| {
            recipes.iter().all(|(id, known)| {
                known
                    .as_bool()
                    .is_none_or(|known| player.has_discovered_recipe(id) == known)
            })
        }),
        "advancements" => expected.as_object().is_some_and(|advancements| {
            advancements
                .iter()
                .all(|(id, expected)| advancement_matches(player, id, expected))
        }),
        // Vanilla: the entity hit by a 100 block ray from the eyes, which the player can see.
        "looking_at" => looking_at(player).is_some_and(|target| {
            entity_matches(
                target.as_ref(),
                expected,
                &LootContextParameters {
                    world: Some(&player.world()),
                    position: Some(player.position()),
                    ..Default::default()
                },
            )
        }),
        _ => true,
    })
}

/// A statistic of the player by its type and name, as `PlayerPredicate.StatMatcher` reads it.
fn stat_value(player: &crate::entity::player::Player, kind: &str, name: &str) -> Option<i32> {
    use pumpkin_data::statistic::StatisticCategory;
    let category = StatisticCategory::from_registry_key(kind)?;
    let key = name.strip_prefix("minecraft:").unwrap_or(name);
    let id = crate::world::score_criteria::stat_id(category, key)?;
    Some(player.get_stat(category, id))
}

/// Vanilla `PlayerPredicate.AdvancementPredicate`: done or not, or criteria done or not.
fn advancement_matches(player: &crate::entity::player::Player, id: &str, expected: &Value) -> bool {
    let id = if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    };
    let Some(advancement) = pumpkin_data::ADVANCEMENT_TREE
        .nodes_vector
        .iter()
        .map(|node| node.value)
        .find(|advancement| advancement.id.to_string() == id)
    else {
        return false;
    };
    let Ok(advancements) = player.advancements.try_lock() else {
        return false;
    };
    let progress = advancements.progress.map.get(advancement);
    match expected {
        Value::Bool(done) => {
            progress.is_some_and(crate::entity::player::advancement::AdvancementProgress::is_done)
                == *done
        }
        Value::Object(criteria) => criteria.iter().all(|(criterion, done)| {
            done.as_bool()
                .is_none_or(|done| progress.is_some_and(|p| p.is_criterion_done(criterion)) == done)
        }),
        _ => false,
    }
}

fn match_type_specific(
    kind: &str,
    obj: &serde_json::Map<String, Value>,
    entity: &dyn EntityBase,
    params: &LootContextParameters<'_>,
) -> bool {
    match kind {
        "cube_mob" | "slime" => get_cube_mob_size(entity).is_some_and(|size| {
            obj.get("size")
                .is_none_or(|expected| integer_matches(size, expected))
        }),
        "sheep" => get_sheep_sheared(entity).is_some_and(|sheared| {
            obj.get("sheared")
                .and_then(Value::as_bool)
                .is_none_or(|expected| sheared == expected)
        }),
        "raider" => {
            // Both default to false, so an empty predicate asks for a plain raider.
            let expected = |key: &str| obj.get(key).and_then(Value::as_bool).unwrap_or(false);
            get_raider_is_captain(entity) == Some(expected("is_captain"))
                && get_raider_has_raid(entity) == Some(expected("has_raid"))
        }
        "fishing_hook" => obj
            .get("in_open_water")
            .and_then(Value::as_bool)
            .is_none_or(|exp| {
                get_fishing_hook_in_open_water(entity).is_some_and(|open| open == exp)
            }),
        "player" => entity
            .get_player()
            .is_some_and(|player| player_matches(player, obj)),
        // Vanilla `LightningBoltPredicate`: the fires it started and any entity it struck.
        "lightning" => {
            let Some(bolt) = entity
                .cast_any()
                .downcast_ref::<crate::entity::lightning::LightningBoltEntity>()
            else {
                return false;
            };
            obj.get("blocks_set_on_fire")
                .is_none_or(|b| integer_matches(bolt.get_blocks_set_on_fire(), b))
                && obj.get("entity_struck").is_none_or(|expected| {
                    let world = entity.get_entity().world.load();
                    bolt.hit_entity_ids().into_iter().any(|id| {
                        world
                            .get_entity_by_id(id)
                            .is_some_and(|struck| entity_matches(struck.as_ref(), expected, params))
                    })
                })
        }
        _ => true,
    }
}

fn get_entity_equipment_stack(entity: &dyn EntityBase, slot: &str) -> ItemStack {
    let slot_key = slot.strip_prefix("minecraft:").unwrap_or(slot);
    let target_slot = match slot_key {
        "head" | "helmet" | "armor.head" => EquipmentSlot::HEAD,
        "chest" | "chestplate" | "armor.chest" => EquipmentSlot::CHEST,
        "legs" | "leggings" | "armor.legs" => EquipmentSlot::LEGS,
        "feet" | "boots" | "armor.feet" => EquipmentSlot::FEET,
        "mainhand" | "weapon" | "weapon.mainhand" => EquipmentSlot::MAIN_HAND,
        "offhand" | "weapon.offhand" => EquipmentSlot::OFF_HAND,
        "body" => EquipmentSlot::BODY,
        "saddle" => EquipmentSlot::SADDLE,
        _ => return ItemStack::EMPTY.clone(),
    };

    if let Some(living) = entity.get_living_entity() {
        if target_slot == EquipmentSlot::MAIN_HAND {
            return living.held_item(entity);
        }
        let guard = living
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        return guard.get(&target_slot);
    }

    ItemStack::EMPTY.clone()
}

fn get_cube_mob_size(entity: &dyn EntityBase) -> Option<i32> {
    entity
        .cast_any()
        .downcast_ref::<crate::entity::mob::slime::SlimeEntity>()
        .map(crate::entity::mob::slime::SlimeEntity::get_size)
}

fn get_sheep_sheared(entity: &dyn EntityBase) -> Option<bool> {
    entity
        .cast_any()
        .downcast_ref::<crate::entity::passive::sheep::SheepEntity>()
        .map(crate::entity::passive::sheep::SheepEntity::is_sheared)
}

fn get_raider_is_captain(entity: &dyn EntityBase) -> Option<bool> {
    entity
        .get_mob()
        .and_then(crate::entity::mob::Mob::as_raider)
        .map(crate::entity::mob::raider::Raider::is_captain)
}

fn get_raider_has_raid(entity: &dyn EntityBase) -> Option<bool> {
    entity
        .get_mob()
        .and_then(crate::entity::mob::Mob::as_raider)
        .map(crate::entity::mob::raider::Raider::has_raid)
}

fn get_fishing_hook_in_open_water(entity: &dyn EntityBase) -> Option<bool> {
    if entity.get_entity().entity_type.id != pumpkin_data::entity::EntityType::FISHING_BOBBER.id {
        return None;
    }
    // Vanilla `FishingHookPredicate`: `FishingHook.isOpenWaterFishing`.
    entity
        .cast_any()
        .downcast_ref::<crate::entity::projectile::fishing_bobber::FishingBobberEntity>()
        .map(crate::entity::projectile::fishing_bobber::FishingBobberEntity::is_open_water_fishing)
}

fn holder_set_matches(expected: &Value, matches: impl Fn(&str) -> bool) -> bool {
    expected.as_str().map_or_else(
        || {
            expected
                .as_array()
                .is_some_and(|names| names.iter().any(|name| name.as_str().is_some_and(&matches)))
        },
        &matches,
    )
}

fn integer_matches(actual: i32, expected: &Value) -> bool {
    expected.as_i64().map_or_else(
        || {
            expected.as_object().is_some_and(|bounds| {
                bounds.iter().all(|(key, value)| {
                    let key = key.strip_prefix("minecraft:").unwrap_or(key);
                    value.as_i64().is_some_and(|value| match key {
                        "min" => i64::from(actual) >= value,
                        "max" => i64::from(actual) <= value,
                        _ => false,
                    })
                })
            })
        },
        |value| i64::from(actual) == value,
    )
}

fn float_matches(actual: f64, expected: &Value) -> bool {
    expected.as_f64().map_or_else(
        || {
            expected.as_object().is_some_and(|bounds| {
                bounds.iter().all(|(key, value)| {
                    let key = key.strip_prefix("minecraft:").unwrap_or(key);
                    value.as_f64().is_some_and(|value| match key {
                        "min" => actual >= value,
                        "max" => actual <= value,
                        _ => false,
                    })
                })
            })
        },
        |value| (actual - value).abs() < f64::EPSILON,
    )
}

/// Vanilla `FluidPredicate.matches` for a loaded position.
fn matches_fluid(predicate: &Value, world: &World, position: &BlockPos) -> bool {
    let Some(predicate) = predicate.as_object() else {
        return false;
    };
    let (fluid, state) = world.get_fluid_type(position);
    let property = |key: &str| match key {
        "falling" if !state.is_empty => Some(state.falling.to_string()),
        "level" if !state.is_empty && !state.is_source => Some(state.level.to_string()),
        _ => None,
    };
    predicate.iter().all(
        |(key, expected)| match key.strip_prefix("minecraft:").unwrap_or(key) {
            "fluids" => holder_set_matches(expected, |name| {
                name.strip_prefix('#').map_or_else(
                    || fluid.name == name.strip_prefix("minecraft:").unwrap_or(name),
                    |tag| fluid.is_tagged_with(tag) == Some(true),
                )
            }),
            "state" => expected.as_object().is_some_and(|expected| {
                expected.iter().all(|(key, expected)| {
                    property(key).is_some_and(|actual| match expected {
                        Value::String(expected) => actual == *expected,
                        Value::Object(bounds) => actual.parse::<i32>().is_ok_and(|actual| {
                            let bound = |name| bounds.get(name).and_then(Value::as_str);
                            bound("min")
                                .is_none_or(|min| min.parse::<i32>().is_ok_and(|min| actual >= min))
                                && bound("max").is_none_or(|max| {
                                    max.parse::<i32>().is_ok_and(|max| actual <= max)
                                })
                        }),
                        _ => false,
                    })
                })
            }),
            _ => true,
        },
    )
}

/// Vanilla `BlockPredicate.matchesComponents`: the `components` / `predicates` of the predicate
/// against what the block entity's `collectComponents` gives.
fn matches_block_entity_components(
    predicate: &serde_json::Map<String, Value>,
    params: &LootContextParameters<'_>,
) -> bool {
    let (Some(world), Some(pos)) = (params.world, params.position) else {
        return false;
    };
    let pos = BlockPos::containing(pos.x, pos.y, pos.z);
    let Some(block_entity) = world.get_block_entity(&pos) else {
        return false;
    };
    let mut collected = ItemStack::new(1, &pumpkin_data::item::Item::STONE);
    world.collect_kept_components(&pos, &mut collected);
    block_entity.collect_item_components(&mut collected);
    let matchers = predicate
        .iter()
        .filter(|(key, _)| {
            matches!(
                key.strip_prefix("minecraft:").unwrap_or(key),
                "components" | "predicates"
            )
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    item_matches(&collected, &Value::Object(matchers))
}

pub(super) fn matches_block(predicate: &Value, params: &LootContextParameters<'_>) -> bool {
    let Some(state) = params.block_state else {
        return false;
    };
    let block = state.id.to_block();
    let Some(predicate) = predicate.as_object() else {
        return false;
    };
    let is_matcher = |key: &str| matches!(key, "components" | "predicates");
    if predicate
        .keys()
        .any(|key| is_matcher(key.strip_prefix("minecraft:").unwrap_or(key)))
        && !matches_block_entity_components(predicate, params)
    {
        return false;
    }
    predicate.iter().all(
        |(key, expected)| match key.strip_prefix("minecraft:").unwrap_or(key) {
            "type" | "condition" => true,
            // Checked above, both together.
            key if is_matcher(key) => true,
            "blocks" | "block" => holder_set_matches(expected, |name| {
                name.strip_prefix('#').map_or_else(
                    || block.name == name.strip_prefix("minecraft:").unwrap_or(name),
                    |tag| block.is_tagged_with(tag) == Some(true),
                )
            }),
            "state" | "properties" => expected.as_object().is_some_and(|expected| {
                expected.is_empty()
                    || (!block.property_slots.is_empty() && {
                        expected.iter().all(|(key, expected)| {
                            let key = key.strip_prefix("minecraft:").unwrap_or(key);
                            block
                                .property_values(state.id)
                                .find(|property| property.key_str() == key)
                                .is_some_and(|actual| {
                                    if let Some(expected) = expected.as_str() {
                                        return actual.value_str() == expected;
                                    }
                                    let Some(bounds) = expected.as_object() else {
                                        return false;
                                    };
                                    actual.value_str().parse::<i32>().is_ok_and(|actual| {
                                        bounds.iter().all(|(bound, expected)| {
                                            let bound =
                                                bound.strip_prefix("minecraft:").unwrap_or(bound);
                                            expected
                                                .as_str()
                                                .and_then(|value| value.parse::<i32>().ok())
                                                .or_else(|| {
                                                    expected
                                                        .as_i64()
                                                        .and_then(|v| i32::try_from(v).ok())
                                                })
                                                .is_some_and(|expected| match bound {
                                                    "min" => actual >= expected,
                                                    "max" => actual <= expected,
                                                    _ => false,
                                                })
                                        })
                                    })
                                })
                        })
                    })
            }),
            "nbt" => {
                if let (Some(world), Some(pos)) = (params.world, params.position) {
                    let block_pos = BlockPos::containing(pos.x, pos.y, pos.z);
                    if let Some(actual_nbt) = world.get_block_entity_nbt(&block_pos)
                        && let Ok(expected) = nbt_predicate(expected)
                    {
                        return NbtTag::Compound(actual_nbt).holds_all_of(&expected);
                    }
                }
                false
            }
            _ => false,
        },
    )
}

pub(super) fn matches_tool(predicate: &Value, params: &LootContextParameters<'_>) -> bool {
    let Some(tool) = params.tool.as_ref() else {
        return false;
    };
    item_matches(tool, predicate)
}

/// Whether `stack` matches a vanilla `ItemPredicate`; an invalid one matches nothing.
pub(super) fn item_matches(stack: &ItemStack, predicate: &Value) -> bool {
    StackPredicate::decode(predicate).is_ok_and(|predicate| predicate.test(stack))
}

#[allow(clippy::too_many_lines)]
pub(super) fn matches_location(
    offset: [i32; 3],
    predicate: &Value,
    params: &LootContextParameters<'_>,
) -> bool {
    let (Some(origin), Some(predicate)) = (params.position, predicate.as_object()) else {
        return false;
    };
    if predicate.is_empty() {
        return true;
    }
    let Some(world) = params.world else {
        return false;
    };
    let target_pos = origin.add_raw(
        f64::from(offset[0]),
        f64::from(offset[1]),
        f64::from(offset[2]),
    );
    let position = BlockPos::containing(target_pos.x, target_pos.y, target_pos.z);
    let loaded = world
        .level
        .loaded_chunks
        .contains_key(&position.chunk_position());
    predicate.iter().all(
        |(key, expected)| match key.strip_prefix("minecraft:").unwrap_or(key) {
            "block" => {
                loaded
                    && matches_block(
                        expected,
                        &LootContextParameters {
                            block_state: Some(world.get_block_state(&position)),
                            position: Some(target_pos),
                            ..params.clone()
                        },
                    )
            }
            "biomes" | "biome" => {
                if !loaded {
                    return false;
                }
                let biome = world.get_biome(&position);
                holder_set_matches(expected, |name| {
                    name.strip_prefix('#').map_or_else(
                        || {
                            biome
                                .registry_key()
                                .strip_prefix("minecraft:")
                                .unwrap_or(biome.registry_key())
                                == name.strip_prefix("minecraft:").unwrap_or(name)
                        },
                        |tag| biome.is_tagged_with(tag) == Some(true),
                    )
                })
            }
            "fluid" => {
                if !loaded {
                    return false;
                }
                matches_fluid(expected, world, &position)
            }
            // Vanilla `LightPredicate`: the brightness left after the sky darkened.
            "light" => {
                loaded
                    && expected.as_object().is_some_and(|light| {
                        light
                            .iter()
                            .filter(|(key, _)| {
                                key.strip_prefix("minecraft:").unwrap_or(key) == "light"
                            })
                            .all(|(_, bounds)| {
                                let light = world.get_max_local_raw_brightness(&position);
                                integer_matches(i32::from(light), bounds)
                            })
                    })
            }
            "position" => expected.as_object().is_some_and(|pos_pred| {
                pos_pred
                    .iter()
                    .all(|(k, v)| match k.strip_prefix("minecraft:").unwrap_or(k) {
                        "x" => float_matches(target_pos.x, v),
                        "y" => float_matches(target_pos.y, v),
                        "z" => float_matches(target_pos.z, v),
                        _ => true,
                    })
            }),
            "can_see_sky" => {
                if !loaded {
                    return false;
                }
                expected
                    .as_bool()
                    .is_some_and(|exp| world.can_see_sky(&position) == exp)
            }
            "smokey" => {
                if !loaded {
                    return false;
                }
                let is_smokey =
                    crate::block::blocks::campfire::CampfireBlock::is_smokey_pos(world, &position);
                expected.as_bool().is_some_and(|exp| is_smokey == exp)
            }
            // Vanilla `getStructureWithPieceAt(pos, structures).isValid()`: a piece of one of
            // the structures covers the position.
            "structures" | "structure" => {
                if !loaded {
                    return false;
                }
                let mut names: Vec<&str> = Vec::new();
                match expected {
                    Value::String(name) => names.push(name),
                    Value::Array(list) => names.extend(list.iter().filter_map(Value::as_str)),
                    _ => return false,
                }
                let wanted: Vec<_> = names
                    .into_iter()
                    .flat_map(|name| {
                        name.strip_prefix('#').map_or_else(
                            || vec![name],
                            |tag| {
                                pumpkin_data::tag::get_tag_values(
                                    pumpkin_data::tag::RegistryKey::WorldgenStructure,
                                    tag,
                                )
                                .map(<[&str]>::to_vec)
                                .unwrap_or_default()
                            },
                        )
                    })
                    .filter_map(pumpkin_data::structures::StructureKeys::from_name)
                    .collect();
                !wanted.is_empty()
                    && world
                        .level
                        .world_gen
                        .load()
                        .has_structure_piece_at(position, &wanted)
            }
            "dimension" => expected.as_str().is_some_and(|name| {
                let dim_name = &world.dimension.minecraft_name;
                name.strip_prefix("minecraft:").unwrap_or(name)
                    == dim_name.strip_prefix("minecraft:").unwrap_or(dim_name)
            }),
            // Like a vanilla record codec, which skips what it does not know.
            _ => true,
        },
    )
}

pub(super) fn matches_damage_source(predicate: &Value, params: &LootContextParameters<'_>) -> bool {
    let Some(predicate) = predicate.as_object() else {
        return false;
    };
    predicate.iter().all(
        |(key, expected)| match key.strip_prefix("minecraft:").unwrap_or(key) {
            "source_entity" => matches_entity(LootEntityTarget::Attacker, expected, params),
            "direct_entity" => matches_entity(LootEntityTarget::DirectAttacker, expected, params),
            "tags" => expected.as_array().is_some_and(|tags| {
                tags.iter().all(|tag| {
                    let Some(name) = tag.get("id").and_then(Value::as_str) else {
                        return false;
                    };
                    let exp = tag.get("expected").and_then(Value::as_bool).unwrap_or(true);
                    let clean_tag = name.trim_start_matches('#');
                    params
                        .damage_type
                        .is_some_and(|dt| dt.is_tagged_with(clean_tag) == Some(exp))
                })
            }),
            "is_projectile" => expected.as_bool().is_some_and(|exp| {
                params
                    .damage_type
                    .is_some_and(|dt| dt.is_tagged_with("minecraft:is_projectile") == Some(exp))
            }),
            "is_explosion" => expected.as_bool().is_some_and(|exp| {
                params
                    .damage_type
                    .is_some_and(|dt| dt.is_tagged_with("minecraft:is_explosion") == Some(exp))
            }),
            "is_fire" => expected.as_bool().is_some_and(|exp| {
                params
                    .damage_type
                    .is_some_and(|dt| dt.is_tagged_with("minecraft:is_fire") == Some(exp))
            }),
            "is_lightning" => expected.as_bool().is_some_and(|exp| {
                params
                    .damage_type
                    .is_some_and(|dt| dt.is_tagged_with("minecraft:is_lightning") == Some(exp))
            }),
            "is_fall" => expected.as_bool().is_some_and(|exp| {
                params
                    .damage_type
                    .is_some_and(|dt| dt.is_tagged_with("minecraft:is_fall") == Some(exp))
            }),
            "is_direct" => expected.as_bool().is_some_and(|exp| {
                let is_direct = match (params.direct_killer_entity, params.killer_entity) {
                    (Some(direct), Some(killer)) => {
                        direct.get_entity().entity_id == killer.get_entity().entity_id
                    }
                    // Vanilla `DamageSource.isDirect`: the causing and direct entities are
                    // the same, both absent included.
                    (None, None) => true,
                    _ => false,
                };
                is_direct == exp
            }),
            _ => true,
        },
    )
}

/// Vanilla `TimeCheck.test`: the time of the named clock, whatever the dimension.
pub(super) fn matches_time(
    clock: &str,
    value: &Value,
    period: Option<u64>,
    params: &LootContextParameters<'_>,
) -> bool {
    let time = params
        .world
        .and_then(|world| crate::world::time::clock_ticks(world, clock))
        .map(|ticks| ticks as u64)
        .or(params.world_time)
        .unwrap_or_default();
    let effective_time = match period {
        Some(p) if p > 0 => time % p,
        _ => time,
    };
    integer_matches(effective_time as i32, value)
}

pub(super) fn matches_value(
    value: LootNumberProvider,
    range: &Value,
    _params: &LootContextParameters<'_>,
    rng: &mut RandomGenerator,
) -> bool {
    let num = match value {
        LootNumberProvider::Constant(c) => c as f32,
        LootNumberProvider::Uniform { min, max } => {
            let (min, max) = (min as f32, max as f32);
            if min >= max {
                min
            } else {
                min + rng.next_f32() * (max - min)
            }
        }
        LootNumberProvider::Binomial { n, probability } => {
            (0..n).filter(|_| rng.next_f32() < probability).count() as f32
        }
    };
    float_matches(f64::from(num), range)
}

/// Vanilla `LootContextArg` entity names (`LootContext.EntityTarget`).
pub(super) fn context_entity<'a>(
    params: &LootContextParameters<'a>,
    name: &str,
) -> Option<&'a dyn EntityBase> {
    match name.trim_start_matches("minecraft:") {
        "this" => params.this_entity,
        "attacker" | "killer" => params.killer_entity,
        "direct_attacker" | "direct_killer" => params.direct_killer_entity,
        "attacking_player" | "killer_player" => params
            .killer_entity
            .filter(|entity| entity.get_player().is_some()),
        _ => None,
    }
}

/// Vanilla `IntValueCheck.test`: `ContextIntProvider.getInt` (`Mth.nextInt` for uniform)
/// tested against `range`.
pub(super) fn matches_int_value(
    value: LootNumberProvider,
    range: &Value,
    rng: &mut RandomGenerator,
) -> bool {
    let num = match value {
        LootNumberProvider::Constant(c) => c as i32,
        LootNumberProvider::Uniform { min, max } => {
            let (min, max) = (min as i32, max as i32);
            if min >= max {
                min
            } else {
                min + rng.next_bounded_i32(max - min + 1)
            }
        }
        LootNumberProvider::Binomial { n, probability } => {
            (0..n).filter(|_| rng.next_f32() < probability).count() as i32
        }
    };
    float_matches(f64::from(num), range)
}

/// Vanilla `EntityHasScoreCondition.test`: false without the entity, a missing objective or a
/// missing score.
pub(super) fn matches_scores(
    entity: &str,
    scores: &Value,
    params: &LootContextParameters<'_>,
) -> bool {
    let (Some(entity), Some(world)) = (context_entity(params, entity), params.world) else {
        return false;
    };
    let Some(scores) = scores.as_object() else {
        return false;
    };
    let name = entity.get_scoreboard_name();
    let scoreboard = world
        .scoreboard
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    scores.iter().all(|(objective, range)| {
        scoreboard.get_objective(objective).is_some()
            && scoreboard
                .get_score_value(&name, objective)
                .is_some_and(|score| float_matches(f64::from(score), range))
    })
}

/// Vanilla `EnvironmentAttributeCheck.test`: `EnvironmentAttributeSystem.getValue` at the loot
/// origin (the dimension value without one) equals `value`. Attribute types the server does not
/// evaluate (colours, sounds, particles, bed rules) never match.
pub(super) fn matches_environment_attribute(
    attribute: &str,
    value: &Value,
    params: &LootContextParameters<'_>,
) -> bool {
    use pumpkin_data::environment_attribute::{
        Activity, EnvironmentAttribute, EnvironmentAttributeType, MoonPhase,
    };
    let (Some(world), Some(attribute)) = (params.world, EnvironmentAttribute::from_name(attribute))
    else {
        return false;
    };
    let attributes = world.environment_attributes();
    let pos = params.position.map(|position| position.to_block_pos());
    match attribute.attribute_type() {
        EnvironmentAttributeType::Boolean => {
            let actual = pos.map_or_else(
                || attributes.get_dimension_value_bool(attribute),
                |pos| attributes.get_value_bool(attribute, &pos),
            );
            value.as_bool() == Some(actual)
        }
        EnvironmentAttributeType::Float | EnvironmentAttributeType::AngleDegrees => {
            let actual = attributes.get_dimension_value_f32(attribute);
            value.as_f64().is_some_and(|value| value as f32 == actual)
        }
        EnvironmentAttributeType::TriState => {
            let expected = match value {
                Value::Bool(value) => Some(*value),
                Value::String(name) if name == "true" => Some(true),
                Value::String(name) if name == "false" => Some(false),
                Value::String(name) if name == "default" => None,
                _ => return false,
            };
            attributes.get_dimension_value_tri_state(attribute) == expected
        }
        EnvironmentAttributeType::MoonPhase => value
            .as_str()
            .and_then(MoonPhase::from_name)
            .is_some_and(|phase| phase == attributes.get_dimension_value_moon_phase()),
        EnvironmentAttributeType::Activity => {
            let baby = attribute == EnvironmentAttribute::GameplayBabyVillagerActivity;
            value
                .as_str()
                .and_then(Activity::from_name)
                .is_some_and(|activity| activity == attributes.get_dimension_value_activity(baby))
        }
        _ => false,
    }
}

/// Whether two components of one type are equal. Variants are kept by name, where a missing
/// namespace is `minecraft`.
fn components_equal(actual: &dyn DataComponentImpl, expected: &dyn DataComponentImpl) -> bool {
    if actual.equal(expected) {
        return true;
    }
    match (actual.write_data(), expected.write_data()) {
        (NbtTag::String(actual), NbtTag::String(expected)) => {
            actual.strip_prefix("minecraft:").unwrap_or(&actual)
                == expected.strip_prefix("minecraft:").unwrap_or(&expected)
        }
        _ => false,
    }
}
