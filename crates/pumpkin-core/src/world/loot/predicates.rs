use std::sync::atomic::Ordering;

use pumpkin_data::fluid::{Fluid, FluidState};
use pumpkin_data::{
    data_component::DataComponent, data_component_impl::EquipmentSlot, entity::EntityPose,
    item::Item, item_stack::ItemStack,
};
use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_util::loot_table::{LootNumberProvider, parser::provider};
use pumpkin_util::math::position::BlockPos;
use serde_json::{Value, json};

use crate::block::blocks::campfire::CampfireBlock;
use crate::entity::player::advancement::predicate::MobEffectsPredicate;
use crate::world::{World, time::default_clock};

use super::generation::functions::entity_component;
use super::slots::{SlotAccess, entity_slot};
use super::{
    EntityBase, LootContextParameters, LootEntityTarget, RandomGenerator, Taggable,
    numbers::{provider_float, provider_int},
};
use pumpkin_command::component_predicate::{StackPredicate, nbt_predicate};

pub(super) fn matches_entity(
    target: LootEntityTarget,
    predicate: &Value,
    params: &LootContextParameters<'_>,
) -> bool {
    let entity = match target {
        LootEntityTarget::This => params.this_entity,
        LootEntityTarget::Attacker => params.killer_entity,
        LootEntityTarget::DirectAttacker => params.direct_killer_entity,
        LootEntityTarget::AttackingPlayer => context_entity(params, "attacking_player"),
        LootEntityTarget::TargetEntity => params.target_entity,
        LootEntityTarget::InteractingEntity => params.interacting_entity,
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
            "movement" => {
                let vel = entity.get_entity().velocity.load();
                let horiz = vel.x.hypot(vel.z);
                let vert = vel.y.abs();
                let fall = f64::from(
                    entity
                        .get_living_entity()
                        .map_or(0.0, |l| l.fall_distance.load()),
                );
                expected.as_object().is_some_and(|bounds| {
                    bounds
                        .iter()
                        .all(|(k, v)| match k.strip_prefix("minecraft:").unwrap_or(k) {
                            "x" => float_matches(vel.x, v),
                            "y" => float_matches(vel.y, v),
                            "z" => float_matches(vel.z, v),
                            "horizontal" => float_matches(horiz, v),
                            "vertical" => float_matches(vert, v),
                            "fall_distance" => float_matches(fall, v),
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
                        // Vanilla `isCrouching`: the pose, not the sneak key.
                        "is_sneaking" => entity.get_entity().pose.load() == EntityPose::Crouching,
                        "is_sprinting" => entity.get_entity().sprinting.load(Ordering::Relaxed),
                        "is_swimming" => entity.get_entity().swimming.load(Ordering::Relaxed),
                        "is_in_water" => entity.get_entity().is_in_water(),
                        // The last two only restrict living entities.
                        "is_fall_flying" => {
                            if entity.get_living_entity().is_none() {
                                return true;
                            }
                            entity.get_entity().is_fall_flying()
                        }
                        "is_baby" => {
                            let Some(living) = entity.get_living_entity() else {
                                return true;
                            };
                            entity.get_mob().map_or_else(
                                || living.is_baby(),
                                crate::entity::mob::Mob::is_baby_mob,
                            )
                        }
                        "is_on_ground" => entity.get_entity().on_ground.load(Ordering::Relaxed),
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
            // Vanilla `EntityEffectsPredicate`: only a living entity has effects.
            "effects" => entity.get_living_entity().is_some_and(|living| {
                let effects: Vec<_> = living
                    .active_effects
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .values()
                    .cloned()
                    .collect();
                MobEffectsPredicate::from_value(expected).matches(&effects)
            }),
            // Vanilla `PeriodicEntityTickPredicate`
            "periodic_tick" => expected
                .as_i64()
                .and_then(|period| i32::try_from(period).ok())
                .is_some_and(|period| {
                    period > 0
                        && entity.get_entity().tick_count.load(Ordering::Relaxed) % period == 0
                }),
            // Vanilla `EntityTagPredicate`
            "entity_tags" => expected.as_object().is_some_and(|lists| {
                let tags = entity
                    .get_entity()
                    .scoreboard_tags
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let list = |key: &str| lists.get(key).and_then(Value::as_array);
                let has = |tag: &Value| tag.as_str().is_some_and(|tag| tags.contains(tag));
                list("any_of").is_none_or(|any| any.iter().any(has))
                    && list("none_of").is_none_or(|none| !none.iter().any(has))
                    && list("all_of").is_none_or(|all| all.iter().all(has))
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
            "team" => expected.as_str().is_some_and(|name| {
                entity
                    .get_team_name()
                    .is_some_and(|actual| actual == name.strip_prefix("minecraft:").unwrap_or(name))
            }),
            "nbt" => {
                let Ok(expected) = nbt_predicate(expected) else {
                    return false;
                };
                let mut actual = NbtCompound::new();
                entity.write_nbt(&mut actual);
                NbtTag::Compound(actual).holds_all_of(&expected)
            }
            // Vanilla `DataComponentMatchers` on `Entity.get(DataComponentType)`.
            "components" | "predicates" => {
                let mut carrier = bare_stack();
                for name in expected.as_object().into_iter().flat_map(|map| map.keys()) {
                    if let Some(id) = DataComponent::try_from_name(name)
                        && let Some(component) = entity_component(entity, id)
                    {
                        carrier.patch.retain(|(patched, _)| *patched != id);
                        carrier.patch.push((id, Some(component)));
                    }
                }
                item_matches(
                    &carrier,
                    &json!({ key.strip_prefix("minecraft:").unwrap_or(key): expected }),
                )
            }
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
    use pumpkin_data::statistic::{CustomStatistic, StatisticCategory};
    let category = StatisticCategory::from_registry_key(kind)?;
    let key = name.strip_prefix("minecraft:").unwrap_or(name);
    let id = match category {
        StatisticCategory::Mined => {
            i32::from(pumpkin_data::Block::from_registry_key(key)?.id.as_u16())
        }
        StatisticCategory::Crafted
        | StatisticCategory::Used
        | StatisticCategory::Broken
        | StatisticCategory::PickedUp
        | StatisticCategory::Dropped => {
            i32::from(pumpkin_data::item::Item::from_registry_key(key)?.id)
        }
        StatisticCategory::Killed | StatisticCategory::KilledBy => {
            i32::from(pumpkin_data::entity::EntityType::from_name(key)?.id)
        }
        StatisticCategory::Custom => (0..256).find(|id| {
            CustomStatistic::from_i32(*id)
                .is_some_and(|stat| heck_snake(&format!("{stat:?}")) == key)
        })?,
    };
    Some(player.get_stat(category, id))
}

fn heck_snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Vanilla `PlayerPredicate.AdvancementPredicate`: done or not, or criteria done or not.
fn advancement_matches(player: &crate::entity::player::Player, id: &str, expected: &Value) -> bool {
    let id = if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    };
    let Some(advancement) = pumpkin_data::advancement_data::find_advancement(&id) else {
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
        "cube_mob" | "slime" => obj.get("size").is_none_or(|size_exp| {
            get_cube_mob_size(entity).is_some_and(|s| integer_matches(s, size_exp))
        }),
        "sheep" => obj
            .get("sheared")
            .and_then(Value::as_bool)
            .is_none_or(|sheared_exp| get_sheep_sheared(entity).is_some_and(|s| s == sheared_exp)),
        "raider" => {
            let captain_ok = obj
                .get("is_captain")
                .and_then(Value::as_bool)
                .is_none_or(|exp| get_raider_is_captain(entity).is_some_and(|cap| cap == exp));
            let raid_ok = obj
                .get("has_raid")
                .and_then(Value::as_bool)
                .is_none_or(|exp| get_raider_has_raid(entity).is_some_and(|raid| raid == exp));
            captain_ok && raid_ok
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

pub(super) fn matches_block(predicate: &Value, params: &LootContextParameters<'_>) -> bool {
    let Some(state) = params.block_state else {
        return false;
    };
    let block = state.id.to_block();
    let Some(predicate) = predicate.as_object() else {
        return false;
    };
    predicate.iter().all(
        |(key, expected)| match key.strip_prefix("minecraft:").unwrap_or(key) {
            "type" | "condition" => true,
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
                    // A broken block's entity is only in the parameters.
                    let actual_nbt = params.block_entity.as_ref().map_or_else(
                        || world.get_block_entity_nbt(&block_pos),
                        |block_entity| Some(world.full_block_entity_nbt(block_entity.as_ref())),
                    );
                    if let Some(actual_nbt) = actual_nbt
                        && let Ok(expected) = nbt_predicate(expected)
                    {
                        return NbtTag::Compound(actual_nbt).holds_all_of(&expected);
                    }
                }
                false
            }
            // Vanilla `DataComponentMatchers` on `BlockEntity.collectComponents`.
            "components" | "predicates" => {
                if expected.as_object().is_some_and(serde_json::Map::is_empty) {
                    return true;
                }
                let Some(block_entity) = &params.block_entity else {
                    return false;
                };
                let mut carrier = bare_stack();
                if let Some(world) = params.world {
                    world.collect_kept_components(&block_entity.get_position(), &mut carrier);
                }
                block_entity.collect_pick_item_components(&mut carrier);
                item_matches(
                    &carrier,
                    &json!({ key.strip_prefix("minecraft:").unwrap_or(key): expected }),
                )
            }
            // Vanilla's codecs skip fields they don't know.
            _ => true,
        },
    )
}

/// Vanilla `StatePropertiesPredicate.matches(FluidState)`: flowing fluids have `falling` and
/// `level`, sources only `falling`.
fn fluid_state_matches(expected: &Value, fluid: &Fluid, state: &FluidState) -> bool {
    let flowing = fluid.name.starts_with("flowing_");
    expected.as_object().is_some_and(|expected| {
        expected.iter().all(|(name, expected)| match name.as_str() {
            "falling" if !state.is_empty => expected.as_str() == Some(&state.falling.to_string()),
            "level" if flowing => {
                let level = i32::from(state.level);
                let parse = |value: &Value| value.as_str().and_then(|value| value.parse().ok());
                if expected.is_string() {
                    return parse(expected) == Some(level);
                }
                let bound = |name: &str| expected.get(name).map(parse);
                bound("min").is_none_or(|min| min.is_some_and(|min: i32| level >= min))
                    && bound("max").is_none_or(|max| max.is_some_and(|max: i32| level <= max))
            }
            _ => false,
        })
    })
}

/// A stack without any component, to test the components of something that is no item.
fn bare_stack() -> ItemStack {
    let mut stack = ItemStack::new(1, &Item::STONE);
    stack.patch = Item::STONE
        .components
        .iter()
        .map(|(id, _)| (*id, None))
        .collect();
    stack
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
                            block_entity: world.get_block_entity(&position),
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
                let (fluid, state) = world.get_fluid_and_fluid_state(&position);
                expected.as_object().is_some_and(|predicate| {
                    predicate.iter().all(|(key, value)| match key.as_str() {
                        "fluids" => holder_set_matches(value, |name| {
                            name.strip_prefix('#').map_or_else(
                                || fluid.name == name.trim_start_matches("minecraft:"),
                                |tag| fluid.is_tagged_with(tag) == Some(true),
                            )
                        }),
                        "state" => fluid_state_matches(value, fluid, &state),
                        _ => true,
                    })
                })
            }
            "light" => {
                if !loaded {
                    return false;
                }
                let light = i32::from(world.get_max_local_raw_brightness(&position));
                expected
                    .get("light")
                    .is_none_or(|range| integer_matches(light, range))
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
                expected.as_bool().is_some_and(|expected| {
                    CampfireBlock::is_smokey_pos(world, &position) == expected
                })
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
                !wanted.is_empty() && world.has_piece_of_structures_at(position, &wanted)
            }
            "dimension" => expected.as_str().is_some_and(|name| {
                let dim_name = &world.dimension.minecraft_name;
                name.strip_prefix("minecraft:").unwrap_or(name)
                    == dim_name.strip_prefix("minecraft:").unwrap_or(dim_name)
            }),
            // Vanilla's codecs skip fields they don't know.
            _ => true,
        },
    )
}

pub(super) fn matches_damage_source(predicate: &Value, params: &LootContextParameters<'_>) -> bool {
    let Some(predicate) = predicate
        .as_object()
        .filter(|_| params.damage_type.is_some())
    else {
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

/// Vanilla `IntRangePredicate.test`: one provider for the exact value, or `min` and `max`.
fn int_range_matches(
    range: &Value,
    input: i32,
    params: &LootContextParameters<'_>,
    rng: &mut RandomGenerator,
) -> bool {
    let mut bound = |value: &Value| provider(value).map(|value| provider_int(value, params, rng));
    match range
        .as_object()
        .filter(|range| !range.contains_key("type"))
    {
        None => bound(range) == Some(input),
        Some(range) => {
            range
                .get("min")
                .is_none_or(|min| bound(min).is_some_and(|min| input >= min))
                && range
                    .get("max")
                    .is_none_or(|max| bound(max).is_some_and(|max| input <= max))
        }
    }
}

/// Vanilla `FloatRangePredicate.test`.
#[expect(clippy::float_cmp, reason = "vanilla compares exactly")]
fn float_range_matches(
    range: &Value,
    input: f32,
    params: &LootContextParameters<'_>,
    rng: &mut RandomGenerator,
) -> bool {
    let mut bound = |value: &Value| provider(value).map(|value| provider_float(value, params, rng));
    match range
        .as_object()
        .filter(|range| !range.contains_key("type"))
    {
        None => bound(range) == Some(input),
        Some(range) => {
            range
                .get("min")
                .is_none_or(|min| bound(min).is_some_and(|min| input >= min))
                && range
                    .get("max")
                    .is_none_or(|max| bound(max).is_some_and(|max| input <= max))
        }
    }
}

/// The ticks of a world clock (vanilla `ServerClockManager`), `None` for an unknown clock.
fn clock_ticks(world: &World, clock: &str) -> Option<i64> {
    let is_clock = |world: &World| {
        default_clock(world.dimension.minecraft_name).is_some_and(|id| {
            id.trim_start_matches("minecraft:") == clock.trim_start_matches("minecraft:")
        })
    };
    if is_clock(world) {
        return Some(world.get_time_of_day());
    }
    let server = world.server.upgrade()?;
    let worlds = server.worlds.load();
    worlds
        .iter()
        .find(|world| is_clock(world))
        .map(|world| world.get_time_of_day())
}

/// Vanilla `TimeCheck.test`.
pub(super) fn matches_time(
    clock: &str,
    value: &Value,
    period: Option<i64>,
    params: &LootContextParameters<'_>,
    rng: &mut RandomGenerator,
) -> bool {
    let time = match params.world {
        Some(world) => clock_ticks(world, clock),
        None => Some(params.world_time as i64),
    };
    time.is_some_and(|time| {
        let time = period
            .filter(|period| *period != 0)
            .map_or(time, |period| time.wrapping_rem(period));
        int_range_matches(value, time as i32, params, rng)
    })
}

pub(super) fn matches_value(
    value: LootNumberProvider,
    range: &Value,
    params: &LootContextParameters<'_>,
    rng: &mut RandomGenerator,
) -> bool {
    let num = provider_float(value, params, rng);
    float_range_matches(range, num, params, rng)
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
        "target_entity" => params.target_entity,
        "interacting_entity" => params.interacting_entity,
        _ => None,
    }
}

/// Vanilla `IntValueCheck.test`: `ContextIntProvider.getInt` (`Mth.nextInt` for uniform)
/// tested against `range`.
pub(super) fn matches_int_value(
    value: LootNumberProvider,
    range: &Value,
    params: &LootContextParameters<'_>,
    rng: &mut RandomGenerator,
) -> bool {
    let num = provider_int(value, params, rng);
    int_range_matches(range, num, params, rng)
}

/// Vanilla `EntityHasScoreCondition.test`: false without the entity, a missing objective or a
/// missing score.
pub(super) fn matches_scores(
    entity: &str,
    scores: &Value,
    params: &LootContextParameters<'_>,
    rng: &mut RandomGenerator,
) -> bool {
    let (Some(entity), Some(world)) = (context_entity(params, entity), params.world) else {
        return false;
    };
    let Some(scores) = scores.as_object() else {
        return false;
    };
    let name = entity.get_scoreboard_name();
    // A range may read scores itself, so the lock ends first.
    let score = |objective: &str| {
        let scoreboard = world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        scoreboard
            .get_objective(objective)
            .and_then(|_| scoreboard.get_score_value(&name, objective))
    };
    scores.iter().all(|(objective, range)| {
        score(objective).is_some_and(|score| int_range_matches(range, score, params, rng))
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

#[cfg(test)]
mod component_tests {
    use super::*;
    use pumpkin_data::data_component_impl::CustomNameImpl;
    use pumpkin_util::text::TextComponent;

    #[test]
    fn a_bare_stack_has_only_the_components_given_to_it() {
        let mut stack = bare_stack();
        let named = json!({"predicates": {"custom_name": {}}});
        assert!(!item_matches(&stack, &named));
        assert!(!item_matches(
            &stack,
            &json!({"components": {"max_stack_size": 64}})
        ));
        stack.set_data_component(CustomNameImpl {
            name: TextComponent::text("Box"),
        });
        assert!(item_matches(&stack, &named));
        assert!(item_matches(
            &stack,
            &json!({"components": {"custom_name": "Box"}})
        ));
    }
}
