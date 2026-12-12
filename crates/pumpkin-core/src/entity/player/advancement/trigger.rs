use crate::entity::player::Player;
use crate::entity::player::advancement::PlayerAdvancement;
use crate::entity::player::advancement::predicate::{self, CriterionConditions};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

/// A live entity carried by a trigger, matched by its predicates when the trigger fires.
#[derive(Clone)]
pub struct EntityRef(pub std::sync::Arc<dyn crate::entity::EntityBase>);

impl std::fmt::Debug for EntityRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let entity = self.0.get_entity();
        f.debug_tuple("EntityRef")
            .field(&entity.entity_type.resource_name)
            .field(&entity.entity_id)
            .finish()
    }
}

#[derive(Debug, Clone)]
pub enum AdvancementTrigger {
    InventoryChanged,
    EnterDimension {
        dimension: String,
    },
    SleptInBed,
    ConsumeItem {
        item: TriggerStack,
    },
    PlacedBlock {
        block_id: String,
    },
    EnterBlock {
        block_id: String,
    },
    /// Vanilla `FISHING_ROD_HOOKED`: once per reel-in, with every caught stack.
    FishingRodHooked {
        rod: predicate::StackSummary,
        /// The hooked entity's type, or `minecraft:fishing_bobber` when nothing is hooked.
        entity_type: String,
        hooked_item: Option<predicate::StackSummary>,
        caught: Vec<predicate::StackSummary>,
    },
    /// Vanilla `ENTITY_HURT_PLAYER`.
    EntityHurtPlayer {
        is_blocked: bool,
        is_projectile: bool,
        is_mace_smash: bool,
        dealt: f64,
        taken: f64,
        direct_entity_type: Option<String>,
    },
    /// Vanilla `BRED_ANIMALS`: each entity is matched as its own loot context.
    BredAnimal {
        parent: EntityRef,
        partner: EntityRef,
        child: Option<EntityRef>,
    },
    LaunchedEyeOfEnder,
    GlowedSign,
    DealtOverkillDamage,
    PlayerHurtEntity {
        is_blocked: bool,
        is_projectile: bool,
        is_mace_smash: bool,
        dealt: f64,
        damage: f64,
        direct_entity_type: Option<String>,
    },
    Bullseye,
    CuredZombieVillager,
    TradedWithVillager,
    AllayDropItemOnBlock {
        block_id: String,
        item_id: String,
    },
    Location,
    /// Vanilla `ANY_BLOCK_USE`: any use of a block that consumed the action
    /// (`ServerGamePacketListenerImpl.handleUseItemOn`), with the block as it is afterwards
    /// and the hand's stack as the tool.
    AnyBlockUse {
        block_id: String,
        item_id: String,
        state: Option<(String, String)>,
        smokey: Option<bool>,
        biome: Option<String>,
    },
    /// Vanilla `DEFAULT_BLOCK_USE`: a block used with an empty-handed interaction.
    DefaultBlockUse {
        block_id: String,
        state: Option<(String, String)>,
        smokey: Option<bool>,
        biome: Option<String>,
    },
    ItemUsedOnBlock {
        block_id: String,
        item_id: String,
        state: Option<(String, String)>,
        smokey: Option<bool>,
        biome: Option<String>,
    },
    FilledBucket {
        item: TriggerStack,
    },
    /// Vanilla `UsingItemTrigger`: every tick a player uses an item.
    UsingItem {
        item: TriggerStack,
    },
    ConstructBeacon {
        level: i32,
    },
    SlideDownBlock {
        block_id: String,
    },
    RecipeCrafted {
        recipe_id: String,
    },
    RecipeUnlocked {
        recipe_id: String,
    },
    PlayerGeneratesContainerLoot {
        loot_table_id: String,
    },
    EnchantedItem {
        levels: i32,
    },
    BrewedPotion,
    /// Vanilla `ItemDurabilityTrigger`: the stack before the change and its new damage.
    ItemDurabilityChanged {
        item: TriggerStack,
        new_damage: i32,
    },
    /// Vanilla `LevitationTrigger`: where the levitation started and for how many ticks.
    Levitation {
        start: Vector3<f64>,
        duration: i32,
    },
    /// Vanilla `DistanceTrigger` from where the fall started.
    FallFromHeight {
        start: Vector3<f64>,
    },
    /// Vanilla `FallAfterExplosionTrigger` from the explosion's impact position.
    FallAfterExplosion {
        start: Vector3<f64>,
        cause: String,
    },
    /// Vanilla `DistanceTrigger` from where the player entered the nether.
    NetherTravel {
        start: Vector3<f64>,
    },
    /// Vanilla `DistanceTrigger` from where the player started riding in lava.
    RideEntityInLava {
        start: Vector3<f64>,
        dimension: String,
        vehicle_type: Option<String>,
    },
    ShotCrossbow {
        item: TriggerStack,
    },
    AvoidVibration,
    BeeNestDestroyed {
        block_id: String,
        tool: TriggerStack,
        num_bees_inside: i32,
    },
    ChanneledLightning {
        victim_type: String,
    },
    LightningStrike {
        bystander_type: Option<String>,
        blocks_set_on_fire: i32,
        distance: f64,
    },
    HeroOfTheVillage,
    /// Vanilla `CriteriaTriggers.RAID_OMEN`: a raid absorbed the player's omen.
    RaidOmen,
    PlayerInteractedWithEntity {
        entity_type: String,
        item_id: String,
        is_baby: bool,
        player_wearing_safe_armor: bool,
    },
    ThrownItemPickedUpByEntity {
        entity_type: String,
        item_id: String,
        is_baby: bool,
        player_wearing_safe_armor: bool,
    },
    PlayerShearedEquipment {
        entity_type: String,
        item_id: String,
    },
    StartedRiding {
        vehicle_type: Option<String>,
        passenger_type: Option<String>,
    },
    CrafterRecipeCrafted {
        recipe_id: String,
    },
    SpearMobs {
        count: i32,
    },
    UsedTotem {
        item: TriggerStack,
    },
    Tick,
}

/// An item stack a trigger tests, printed by its item.
#[derive(Clone)]
pub struct TriggerStack(pub pumpkin_data::item_stack::ItemStack);

impl std::fmt::Debug for TriggerStack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.0.item_count, self.0.item.registry_key)
    }
}

/// Vanilla `DistanceTrigger`'s `start_position`: a location predicate on where the movement
/// started, in the player's current level.
fn start_matches(
    world: &crate::world::World,
    predicate: Option<&serde_json::Value>,
    start: Vector3<f64>,
) -> bool {
    predicate.is_none_or(|predicate| {
        crate::world::loot::location_predicate_matches(world, start, predicate)
    })
}

impl Player {
    /// Evaluates any active criteria listeners for the given trigger type against the provided predicate.
    pub fn trigger_criterion_event(
        &self,
        trigger_type: &str,
        predicate_matcher: impl Fn(&CriterionConditions) -> bool,
    ) {
        // The listeners are tested outside the advancement lock: a condition may read the
        // player's advancements (`PlayerPredicate.advancements`).
        let listeners = {
            let Ok(adv) = self.advancements.try_lock() else {
                return;
            };
            match adv.active_listeners.get(trigger_type) {
                Some(listeners) if !listeners.is_empty() => listeners.clone(),
                _ => return,
            }
        };

        // Vanilla `SimpleCriterionTrigger.trigger`: a listener's `player` condition is tested
        // with the player as `this` at their position, then the trigger's own test.
        let mut matched = Vec::new();
        for listener in listeners.iter() {
            if listener
                .player
                .as_ref()
                .is_some_and(|condition| !self.matches_player_condition(condition))
            {
                continue;
            }
            if predicate_matcher(&listener.conditions) {
                matched.push((listener.advancement, listener.criterion));
            }
        }
        drop(listeners);
        if matched.is_empty() {
            return;
        }

        let to_finish = {
            let Ok(mut adv) = self.advancements.try_lock() else {
                return;
            };

            let Some(player) = adv.player.upgrade() else {
                return;
            };

            // Paper `PlayerAdvancementCriterionGrantEvent`: fired outside the advancement lock
            // (a handler may read advancements), then the lock is taken again to award
            let has_handlers = player.world().server.upgrade().is_some_and(|server| {
                server.plugin_manager.has_handlers::<
                    crate::plugin::api::events::player::player_advancement_criterion_grant::PlayerAdvancementCriterionGrantEvent,
                >()
            });
            let matched = if has_handlers {
                drop(adv);
                let matched: Vec<_> = matched
                    .into_iter()
                    .filter(|(advancement, criterion)| {
                        !player
                            .plugin_event(|player| {
                                crate::plugin::api::events::player::player_advancement_criterion_grant::PlayerAdvancementCriterionGrantEvent {
                                    player,
                                    advancement: advancement.id.to_string(),
                                    criterion: (*criterion).to_string(),
                                    cancelled: false,
                                }
                            })
                            .is_some_and(|event| event.cancelled)
                    })
                    .collect();
                let Ok(relocked) = self.advancements.try_lock() else {
                    return;
                };
                adv = relocked;
                matched
            } else {
                matched
            };

            let mut awards = Vec::with_capacity(matched.len());
            for (advancement, criterion) in matched {
                let award = adv.award(advancement, criterion);
                if award.completed {
                    awards.push((player.clone(), advancement, award));
                }
            }
            awards
        };

        for (player, advancement, award) in to_finish {
            PlayerAdvancement::finish_award(&player, advancement, award);
        }
    }

    /// Vanilla `ContextAwarePredicate.matches` with `EntityPredicate.createContext(player,
    /// player)`: a list of loot conditions that must all pass, or an entity predicate.
    fn matches_player_condition(&self, condition: &serde_json::Value) -> bool {
        let world = self.world();
        let params = crate::world::loot::LootContextParameters {
            world: Some(&world),
            this_entity: Some(self as &dyn crate::entity::EntityBase),
            position: Some(self.position()),
            world_time: world.get_time_of_day() as u64,
            is_raining: Some(world.is_raining()),
            is_thundering: Some(world.is_thundering()),
            ..Default::default()
        };
        match condition {
            serde_json::Value::Array(conditions) => conditions
                .iter()
                .all(|condition| crate::world::loot::evaluate_predicate_value(condition, &params)),
            condition => crate::world::loot::evaluate_predicate_value(condition, &params),
        }
    }

    /// Vanilla `KilledTrigger` for `player_killed_entity`: this player was the kill credit of
    /// `victim` (`ServerPlayer.awardKillScore`).
    pub fn trigger_player_killed_entity(
        &self,
        victim: &dyn crate::entity::EntityBase,
        blow: predicate::KillingBlow<'_>,
    ) {
        let origin = self.position();
        let world = self.world();
        self.trigger_criterion_event("minecraft:player_killed_entity", |cond| match cond {
            CriterionConditions::PlayerKilledEntity(pred) => {
                pred.matches(victim, origin, &world, blow)
            }
            CriterionConditions::Custom { .. } => true,
            _ => false,
        });
    }

    /// Vanilla `KilledTrigger` for `entity_killed_player`: `killer` was this player's kill
    /// credit (`Entity.awardKillScore`).
    pub fn trigger_entity_killed_player(
        &self,
        killer: &dyn crate::entity::EntityBase,
        blow: predicate::KillingBlow<'_>,
    ) {
        let origin = self.position();
        let world = self.world();
        self.trigger_criterion_event("minecraft:entity_killed_player", |cond| match cond {
            CriterionConditions::EntityKilledPlayer(pred) => {
                pred.matches(killer, origin, &world, blow)
            }
            CriterionConditions::Custom { .. } => true,
            _ => false,
        });
    }

    /// Vanilla `KilledTrigger` for `kill_mob_near_sculk_catalyst`: a catalyst bloomed from
    /// `victim`, which this player killed.
    pub fn trigger_kill_mob_near_sculk_catalyst(
        &self,
        victim: &dyn crate::entity::EntityBase,
        blow: predicate::KillingBlow<'_>,
    ) {
        let origin = self.position();
        let world = self.world();
        self.trigger_criterion_event(
            "minecraft:kill_mob_near_sculk_catalyst",
            |cond| match cond {
                CriterionConditions::KillMobNearSculkCatalyst(pred) => {
                    pred.matches(victim, origin, &world, blow)
                }
                CriterionConditions::Custom { .. } => true,
                _ => false,
            },
        );
    }

    /// Vanilla `KilledByArrowTrigger`: the entities this player's arrow killed, and the weapon
    /// it was shot from.
    pub fn trigger_killed_by_arrow(
        &self,
        victims: &[std::sync::Arc<dyn crate::entity::EntityBase>],
        weapon: Option<&pumpkin_data::item_stack::ItemStack>,
    ) {
        let origin = self.position();
        self.trigger_criterion_event("minecraft:killed_by_arrow", |cond| match cond {
            CriterionConditions::KilledByArrow(pred) => pred.matches(victims, origin, weapon),
            CriterionConditions::Custom { .. } => true,
            _ => false,
        });
    }

    /// Vanilla `TameAnimalTrigger`.
    pub fn trigger_tame_animal(&self, animal: &dyn crate::entity::EntityBase) {
        let origin = self.position();
        self.trigger_criterion_event("minecraft:tame_animal", |cond| match cond {
            CriterionConditions::TameAnimal(pred) => pred.matches_entity(animal, origin),
            CriterionConditions::Custom { .. } => true,
            _ => false,
        });
    }

    /// Vanilla `SummonedEntityTrigger`.
    pub fn trigger_summoned_entity(&self, entity: &dyn crate::entity::EntityBase) {
        let origin = self.position();
        self.trigger_criterion_event("minecraft:summoned_entity", |cond| match cond {
            CriterionConditions::SummonedEntity(pred) => pred.matches_entity(entity, origin),
            CriterionConditions::Custom { .. } => true,
            _ => false,
        });
    }

    /// Vanilla `PickedUpItemTrigger` for `thrown_item_picked_up_by_player`: the picked up stack
    /// and who threw it.
    pub fn trigger_thrown_item_picked_up(
        &self,
        stack: &pumpkin_data::item_stack::ItemStack,
        thrower: &dyn crate::entity::EntityBase,
    ) {
        let origin = self.position();
        self.trigger_criterion_event(
            "minecraft:thrown_item_picked_up_by_player",
            |cond| match cond {
                CriterionConditions::ThrownItemPickedUpByPlayer { item, entity } => {
                    item.as_ref()
                        .is_none_or(|item| crate::world::loot::item_predicate_matches(stack, item))
                        && entity
                            .as_ref()
                            .is_none_or(|entity| entity.matches_entity(thrower, origin))
                }
                CriterionConditions::Custom { .. } => true,
                _ => false,
            },
        );
    }

    /// Evaluates `minecraft:effects_changed` against the player's current effects and source.
    pub fn trigger_effects_changed(&self, source: Option<&dyn crate::entity::EntityBase>) {
        let effects = self.get_active_effects();
        let origin = self.position();

        self.trigger_criterion_event("minecraft:effects_changed", |cond| match cond {
            CriterionConditions::EffectsChanged {
                effects: expected,
                source: expected_source,
            } => {
                expected.matches(&effects)
                    && expected_source.as_ref().is_none_or(|expected_source| {
                        source.is_some_and(|source| expected_source.matches_entity(source, origin))
                    })
            }
            CriterionConditions::Custom { .. } => true,
            _ => false,
        });
    }

    /// Evaluates data-driven advancement triggers for the player.
    #[expect(
        clippy::too_many_lines,
        reason = "dispatching all advancement triggers"
    )]
    pub fn trigger_advancement(&self, trigger: AdvancementTrigger) {
        match trigger {
            AdvancementTrigger::InventoryChanged => {
                // Vanilla `InventoryChangeTrigger.trigger`: every slot of the inventory, the
                // 36 storage slots then armor and offhand; a slot is full at its stack's own
                // maximum.
                use pumpkin_data::data_component_impl::EquipmentSlot;
                let mut inventory_items: Vec<pumpkin_data::item_stack::ItemStack> = Vec::new();
                let mut slots_full = 0;
                let mut slots_empty = 0;
                let mut slots_occupied = 0;
                let mut count =
                    |stack: &pumpkin_data::item_stack::ItemStack,
                     items: &mut Vec<pumpkin_data::item_stack::ItemStack>| {
                        if stack.is_empty() {
                            slots_empty += 1;
                        } else {
                            slots_occupied += 1;
                            if stack.item_count >= stack.get_max_stack_size() {
                                slots_full += 1;
                            }
                            items.push(stack.clone());
                        }
                    };
                if let Ok(main_inv) = self.inventory.main_inventory.try_read() {
                    for stack in main_inv.iter() {
                        count(stack, &mut inventory_items);
                    }
                }
                if let Ok(equipment) = self.inventory.entity_equipment.try_lock() {
                    for slot in [
                        EquipmentSlot::FEET,
                        EquipmentSlot::LEGS,
                        EquipmentSlot::CHEST,
                        EquipmentSlot::HEAD,
                        EquipmentSlot::OFF_HAND,
                    ] {
                        match equipment.equipment.get(&slot) {
                            Some(stack) => count(stack, &mut inventory_items),
                            None => count(
                                &pumpkin_data::item_stack::ItemStack::EMPTY,
                                &mut inventory_items,
                            ),
                        }
                    }
                }

                self.trigger_criterion_event("minecraft:inventory_changed", |cond| match cond {
                    CriterionConditions::InventoryChanged(pred) => {
                        pred.matches(&inventory_items, slots_full, slots_empty, slots_occupied)
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::Location => {
                let pos = self.position();
                let block_pos = BlockPos::new(
                    pos.x.floor() as i32,
                    pos.y.floor() as i32,
                    pos.z.floor() as i32,
                );
                let world = self.world();
                let biome = world.get_biome(&block_pos).registry_id;
                let dimension = world.dimension.minecraft_name;
                let step_pos = BlockPos::new(block_pos.0.x, block_pos.0.y - 1, block_pos.0.z);
                let step_block = Some(
                    pumpkin_data::Block::from_state_id(world.get_block_state(&step_pos).id).name,
                );
                let current_block =
                    pumpkin_data::Block::from_state_id(world.get_block_state(&block_pos).id).name;
                let stepping_block = if current_block == "powder_snow" {
                    Some("powder_snow")
                } else {
                    step_block
                };
                let feet_item = self
                    .living_entity
                    .entity_equipment
                    .try_lock()
                    .ok()
                    .and_then(|guard| {
                        guard
                            .equipment
                            .get(&pumpkin_data::data_component_impl::EquipmentSlot::FEET)
                            .filter(|stack| !stack.is_empty())
                            .map(|stack| stack.item.registry_key.to_string())
                    });

                self.trigger_criterion_event("minecraft:location", |cond| match cond {
                    CriterionConditions::Location(pred) => pred.matches(
                        (pos.x, pos.y, pos.z),
                        Some(biome),
                        Some(dimension),
                        step_block,
                        None,
                        None,
                        stepping_block,
                        feet_item.as_deref(),
                    ),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::EnterDimension { dimension } => {
                self.trigger_criterion_event("minecraft:changed_dimension", |cond| match cond {
                    CriterionConditions::ChangedDimension(pred) => pred.matches(None, &dimension),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::SleptInBed => {
                self.trigger_criterion_event("minecraft:slept_in_bed", |_cond| true);
            }

            AdvancementTrigger::ConsumeItem { item } => {
                self.trigger_criterion_event("minecraft:consume_item", |cond| match cond {
                    CriterionConditions::ConsumeItem(pred) => pred.matches_stack(&item.0),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::PlacedBlock { block_id } => {
                self.trigger_criterion_event("minecraft:placed_block", |cond| match cond {
                    CriterionConditions::PlacedBlock(pred) => pred.matches(&block_id, None),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::EnterBlock { block_id } => {
                self.trigger_criterion_event("minecraft:enter_block", |cond| match cond {
                    CriterionConditions::EnterBlock(pred) => {
                        pred.matches(pumpkin_data::tag::RegistryKey::Block, &block_id)
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::FishingRodHooked {
                rod,
                entity_type,
                hooked_item,
                caught,
            } => {
                self.trigger_criterion_event("minecraft:fishing_rod_hooked", |cond| match cond {
                    CriterionConditions::FishingRodHooked(pred) => {
                        pred.matches(&rod, &entity_type, hooked_item.as_ref(), &caught)
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::EntityHurtPlayer {
                is_blocked,
                is_projectile,
                is_mace_smash,
                dealt,
                taken,
                direct_entity_type,
            } => {
                self.trigger_criterion_event("minecraft:entity_hurt_player", |cond| match cond {
                    CriterionConditions::EntityHurtPlayer(pred) => pred.matches_damage(
                        is_blocked,
                        is_projectile,
                        is_mace_smash,
                        dealt,
                        taken,
                        direct_entity_type.as_deref(),
                    ),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::BredAnimal {
                parent,
                partner,
                child,
            } => {
                let origin = self.living_entity.entity.pos.load();
                self.trigger_criterion_event("minecraft:bred_animals", |cond| match cond {
                    CriterionConditions::BredAnimals(pred) => pred.matches(
                        parent.0.as_ref(),
                        partner.0.as_ref(),
                        child.as_ref().map(|child| child.0.as_ref()),
                        origin,
                    ),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::LaunchedEyeOfEnder => {
                self.trigger_criterion_event("minecraft:used_ender_eye", |_cond| true);
            }

            AdvancementTrigger::GlowedSign => {
                self.trigger_criterion_event("minecraft:item_used_on_block", |_cond| true);
            }

            AdvancementTrigger::DealtOverkillDamage => {
                self.trigger_criterion_event("minecraft:player_hurt_entity", |cond| match cond {
                    CriterionConditions::PlayerHurtEntity(pred) => pred.matches_with_context(
                        false,
                        false,
                        true,
                        Some(100.0),
                        Some("minecraft:player"),
                    ),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::PlayerHurtEntity {
                is_blocked,
                is_projectile,
                is_mace_smash,
                dealt,
                damage,
                direct_entity_type,
            } => {
                self.trigger_criterion_event("minecraft:player_hurt_entity", |cond| match cond {
                    CriterionConditions::PlayerHurtEntity(pred) => pred.matches_damage(
                        is_blocked,
                        is_projectile,
                        is_mace_smash,
                        dealt,
                        damage,
                        direct_entity_type.as_deref(),
                    ),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::Bullseye => {
                self.trigger_criterion_event("minecraft:target_hit", |cond| match cond {
                    CriterionConditions::TargetHit(pred) => pred.matches(15, Some(30.0)),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::CuredZombieVillager => {
                self.trigger_criterion_event("minecraft:cured_zombie_villager", |_cond| true);
            }

            AdvancementTrigger::TradedWithVillager => {
                self.trigger_criterion_event("minecraft:villager_trade", |_cond| true);
            }

            AdvancementTrigger::AllayDropItemOnBlock { block_id, item_id } => {
                self.trigger_criterion_event(
                    "minecraft:allay_drop_item_on_block",
                    |cond| match cond {
                        CriterionConditions::AllayDropItemOnBlock(pred) => {
                            pred.matches(&block_id, &item_id, None, None, None)
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    },
                );
            }

            AdvancementTrigger::AnyBlockUse {
                block_id,
                item_id,
                state,
                smokey,
                biome,
            } => {
                self.trigger_criterion_event("minecraft:any_block_use", |cond| match cond {
                    CriterionConditions::AnyBlockUse(pred) => pred.matches(
                        &block_id,
                        &item_id,
                        state.as_ref().map(|(k, v)| (k.as_str(), v.as_str())),
                        smokey,
                        biome.as_deref(),
                    ),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::DefaultBlockUse {
                block_id,
                state,
                smokey,
                biome,
            } => {
                self.trigger_criterion_event("minecraft:default_block_use", |cond| match cond {
                    // The location predicate has no tool in this context, so item tests fail.
                    CriterionConditions::DefaultBlockUse(pred) => pred.matches(
                        &block_id,
                        "",
                        state.as_ref().map(|(k, v)| (k.as_str(), v.as_str())),
                        smokey,
                        biome.as_deref(),
                    ),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::ItemUsedOnBlock {
                block_id,
                item_id,
                state,
                smokey,
                biome,
            } => {
                self.trigger_criterion_event("minecraft:item_used_on_block", |cond| match cond {
                    CriterionConditions::ItemUsedOnBlock(pred) => pred.matches(
                        &block_id,
                        &item_id,
                        state.as_ref().map(|(k, v)| (k.as_str(), v.as_str())),
                        smokey,
                        biome.as_deref(),
                    ),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::FilledBucket { item } => {
                self.trigger_criterion_event("minecraft:filled_bucket", |cond| match cond {
                    CriterionConditions::FilledBucket(pred) => pred.matches_stack(&item.0),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::UsingItem { item } => {
                self.trigger_criterion_event("minecraft:using_item", |cond| match cond {
                    CriterionConditions::UsingItem { item: pred, .. } => {
                        pred.matches_stack(&item.0)
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::ConstructBeacon { level } => {
                self.trigger_criterion_event("minecraft:construct_beacon", |cond| match cond {
                    CriterionConditions::ConstructBeacon(pred) => pred.matches(level),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::SlideDownBlock { block_id } => {
                self.trigger_criterion_event("minecraft:slide_down_block", |cond| match cond {
                    CriterionConditions::SlideDownBlock(pred) => {
                        pred.matches(pumpkin_data::tag::RegistryKey::Block, &block_id)
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::RecipeCrafted { recipe_id } => {
                self.trigger_criterion_event("minecraft:recipe_crafted", |cond| match cond {
                    CriterionConditions::RecipeCrafted(pred) => pred.matches(&recipe_id),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::RecipeUnlocked { recipe_id } => {
                self.trigger_criterion_event("minecraft:recipe_unlocked", |cond| match cond {
                    CriterionConditions::RecipeUnlocked(pred) => pred.matches(&recipe_id),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::PlayerGeneratesContainerLoot { loot_table_id } => {
                self.trigger_criterion_event("minecraft:player_generates_container_loot", |cond| {
                    match cond {
                        CriterionConditions::PlayerGeneratesContainerLoot(lt) => {
                            predicate::matches_id(lt, &loot_table_id)
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    }
                });
            }

            AdvancementTrigger::EnchantedItem { .. } => {
                self.trigger_criterion_event("minecraft:enchanted_item", |_cond| true);
            }

            AdvancementTrigger::BrewedPotion => {
                self.trigger_criterion_event("minecraft:brewed_potion", |_cond| true);
            }

            AdvancementTrigger::ItemDurabilityChanged { item, new_damage } => {
                let max_damage = item.0.get_max_damage().unwrap_or(0);
                let damage = item.0.get_damage();
                self.trigger_criterion_event(
                    "minecraft:item_durability_changed",
                    |cond| match cond {
                        CriterionConditions::ItemDurabilityChanged {
                            item: pred,
                            durability,
                            delta,
                            ..
                        } => {
                            pred.matches_stack(&item.0)
                                && durability
                                    .as_ref()
                                    .is_none_or(|d| d.matches(i64::from(max_damage - new_damage)))
                                && delta
                                    .as_ref()
                                    .is_none_or(|d| d.matches(i64::from(damage - new_damage)))
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    },
                );
            }

            AdvancementTrigger::Levitation { start, duration } => {
                let pos = self.position();
                self.trigger_criterion_event("minecraft:levitation", |cond| match cond {
                    CriterionConditions::Levitation {
                        distance,
                        duration: expected_duration,
                    } => {
                        distance.as_ref().is_none_or(|d| d.matches(start, pos))
                            && expected_duration
                                .as_ref()
                                .is_none_or(|d| d.matches(i64::from(duration)))
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::FallFromHeight { start } => {
                let pos = self.position();
                let world = self.world();
                self.trigger_criterion_event("minecraft:fall_from_height", |cond| match cond {
                    CriterionConditions::FallFromHeight {
                        start_position,
                        distance,
                        end_y_max,
                    } => {
                        end_y_max.is_none_or(|max| pos.y <= max)
                            && start_matches(&world, start_position.as_deref(), start)
                            && distance.as_ref().is_none_or(|d| d.matches(start, pos))
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::FallAfterExplosion { start, cause } => {
                let pos = self.position();
                let world = self.world();
                self.trigger_criterion_event("minecraft:fall_after_explosion", |cond| match cond {
                    CriterionConditions::FallAfterExplosion {
                        start_position,
                        distance,
                        cause_entity,
                    } => {
                        start_matches(&world, start_position.as_deref(), start)
                            && distance.as_ref().is_none_or(|d| d.matches(start, pos))
                            && cause_entity
                                .as_ref()
                                .is_none_or(|c| predicate::matches_id(c, &cause))
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::NetherTravel { start } => {
                let pos = self.position();
                let world = self.world();
                self.trigger_criterion_event("minecraft:nether_travel", |cond| match cond {
                    CriterionConditions::NetherTravel {
                        start_position,
                        distance,
                    } => {
                        start_matches(&world, start_position.as_deref(), start)
                            && distance.as_ref().is_none_or(|d| d.matches(start, pos))
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::RideEntityInLava {
                start,
                dimension,
                vehicle_type,
            } => {
                let pos = self.position();
                let world = self.world();
                self.trigger_criterion_event("minecraft:ride_entity_in_lava", |cond| match cond {
                    CriterionConditions::RideEntityInLava {
                        start_position,
                        distance,
                        dimension: exp_dim,
                        vehicle_type: exp_vt,
                    } => {
                        if !start_matches(&world, start_position.as_deref(), start)
                            || distance.as_ref().is_some_and(|d| !d.matches(start, pos))
                        {
                            return false;
                        }
                        if let Some(dim) = exp_dim
                            && !predicate::matches_id(dim, &dimension)
                        {
                            return false;
                        }
                        if let Some(vt) = exp_vt {
                            let Some(actual) = vehicle_type.as_deref() else {
                                return false;
                            };
                            if !vt.matches(pumpkin_data::tag::RegistryKey::EntityType, actual) {
                                return false;
                            }
                        }
                        true
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::ShotCrossbow { item } => {
                self.trigger_criterion_event("minecraft:shot_crossbow", |cond| match cond {
                    CriterionConditions::ShotCrossbow(pred) => pred.matches_stack(&item.0),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::AvoidVibration => {
                self.trigger_criterion_event("minecraft:avoid_vibration", |_cond| true);
            }

            AdvancementTrigger::BeeNestDestroyed {
                block_id,
                tool,
                num_bees_inside,
            } => {
                self.trigger_criterion_event("minecraft:bee_nest_destroyed", |cond| match cond {
                    CriterionConditions::BeeNestDestroyed {
                        block,
                        item,
                        num_bees_inside: req_bees,
                    } => {
                        block
                            .as_ref()
                            .is_none_or(|b| predicate::matches_id(b, &block_id))
                            && item.as_ref().is_none_or(|item| {
                                crate::world::loot::item_predicate_matches(&tool.0, item)
                            })
                            && req_bees
                                .as_ref()
                                .is_none_or(|r| r.matches(i64::from(num_bees_inside)))
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::ChanneledLightning { victim_type } => {
                self.trigger_criterion_event("minecraft:channeled_lightning", |cond| match cond {
                    CriterionConditions::ChanneledLightning { victim_type: req } => req
                        .as_ref()
                        .is_none_or(|r| predicate::matches_id(r, &victim_type)),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::LightningStrike {
                bystander_type,
                blocks_set_on_fire,
                distance,
            } => {
                self.trigger_criterion_event("minecraft:lightning_strike", |cond| match cond {
                    CriterionConditions::LightningStrike {
                        bystander_type: req_b,
                        blocks_set_on_fire: req_fire,
                        distance_max,
                    } => {
                        if let Some(r) = req_b {
                            let Some(b) = bystander_type.as_deref() else {
                                return false;
                            };
                            if !predicate::matches_id(r, b) {
                                return false;
                            }
                        }
                        if let Some(f) = req_fire
                            && blocks_set_on_fire != *f
                        {
                            return false;
                        }
                        if let Some(max_d) = distance_max
                            && distance > *max_d
                        {
                            return false;
                        }
                        true
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::HeroOfTheVillage => {
                self.trigger_criterion_event("minecraft:hero_of_the_village", |_cond| true);
            }
            AdvancementTrigger::RaidOmen => {
                self.trigger_criterion_event("minecraft:raid_omen", |_cond| true);
            }

            AdvancementTrigger::PlayerInteractedWithEntity {
                entity_type,
                item_id,
                is_baby,
                player_wearing_safe_armor,
            } => {
                self.trigger_criterion_event("minecraft:player_interacted_with_entity", |cond| {
                    match cond {
                        CriterionConditions::PlayerInteractedWithEntity {
                            entity,
                            item,
                            player,
                        } => {
                            if let Some(e) = entity
                                && !e.matches(&entity_type, None, Some(is_baby))
                            {
                                return false;
                            }
                            if let Some(i) = item
                                && !i.matches(&item_id, 1, &[])
                            {
                                return false;
                            }
                            if let Some(p) = player
                                && p.disallows_safe_armor()
                                && player_wearing_safe_armor
                            {
                                return false;
                            }
                            true
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    }
                });
            }

            AdvancementTrigger::ThrownItemPickedUpByEntity {
                entity_type,
                item_id,
                is_baby,
                player_wearing_safe_armor,
            } => {
                self.trigger_criterion_event("minecraft:thrown_item_picked_up_by_entity", |cond| {
                    match cond {
                        CriterionConditions::ThrownItemPickedUpByEntity {
                            entity,
                            item,
                            player,
                        } => {
                            if let Some(e) = entity
                                && !e.matches(&entity_type, None, Some(is_baby))
                            {
                                return false;
                            }
                            if let Some(i) = item
                                && !i.matches(&item_id, 1, &[])
                            {
                                return false;
                            }
                            if let Some(p) = player
                                && p.disallows_safe_armor()
                                && player_wearing_safe_armor
                            {
                                return false;
                            }
                            true
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    }
                });
            }

            AdvancementTrigger::PlayerShearedEquipment {
                entity_type,
                item_id,
            } => {
                self.trigger_criterion_event(
                    "minecraft:player_sheared_equipment",
                    |cond| match cond {
                        CriterionConditions::PlayerShearedEquipment { entity, item } => {
                            entity
                                .as_ref()
                                .is_none_or(|e| e.matches(&entity_type, None, None))
                                && item.as_ref().is_none_or(|i| i.matches(&item_id, 1, &[]))
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    },
                );
            }

            AdvancementTrigger::StartedRiding {
                vehicle_type,
                passenger_type,
            } => {
                self.trigger_criterion_event("minecraft:started_riding", |cond| match cond {
                    CriterionConditions::StartedRiding(Some(pred)) => {
                        pred.matches_riding(vehicle_type.as_deref(), passenger_type.as_deref())
                    }
                    CriterionConditions::StartedRiding(None)
                    | CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::CrafterRecipeCrafted { recipe_id } => {
                self.trigger_criterion_event(
                    "minecraft:crafter_recipe_crafted",
                    |cond| match cond {
                        CriterionConditions::CrafterRecipeCrafted(r) => {
                            predicate::matches_id(r, &recipe_id)
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    },
                );
            }

            AdvancementTrigger::SpearMobs { count } => {
                self.trigger_criterion_event("minecraft:spear_mobs", |cond| match cond {
                    CriterionConditions::SpearMobs { count: req } => req.is_none_or(|r| count >= r),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::UsedTotem { item } => {
                self.trigger_criterion_event("minecraft:used_totem", |cond| match cond {
                    CriterionConditions::UsedTotem(pred) => pred.matches_stack(&item.0),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::Tick => {
                self.trigger_criterion_event("minecraft:tick", |_cond| true);
            }
        }
    }
}
