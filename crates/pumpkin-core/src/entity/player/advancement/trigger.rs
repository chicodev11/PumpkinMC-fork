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
    /// Vanilla `ENTER_BLOCK`: the state the player is inside.
    EnterBlock {
        state: &'static pumpkin_data::BlockState,
    },
    /// Vanilla `FISHING_ROD_HOOKED`: once per reel-in, with every caught stack.
    FishingRodHooked {
        rod: predicate::StackSummary,
        /// The hooked entity, or the hook itself when nothing is hooked.
        entity: EntityRef,
        hooked_item: Option<predicate::StackSummary>,
        caught: Vec<predicate::StackSummary>,
    },
    /// Vanilla `ENTITY_HURT_PLAYER`.
    EntityHurtPlayer {
        damage: HurtInfo,
    },
    /// Vanilla `BRED_ANIMALS`: each entity is matched as its own loot context.
    BredAnimal {
        parent: EntityRef,
        partner: EntityRef,
        child: Option<EntityRef>,
    },
    /// Vanilla `USED_ENDER_EYE`: the structure the eye flies to.
    LaunchedEyeOfEnder {
        target: BlockPos,
    },
    /// Vanilla `PLAYER_HURT_ENTITY`.
    PlayerHurtEntity {
        entity: EntityRef,
        damage: HurtInfo,
    },
    /// Vanilla `TARGET_HIT`: the projectile and the target's output.
    TargetHit {
        projectile: EntityRef,
        signal_strength: i32,
    },
    CuredZombieVillager {
        zombie: EntityRef,
        villager: EntityRef,
    },
    /// Vanilla `TRADE`: the villager and the offer's result.
    TradedWithVillager {
        villager: EntityRef,
        item: TriggerStack,
    },
    /// `ItemUsedOnLocationTrigger` at the block under an allay's drop.
    AllayDropItemOnBlock {
        pos: BlockPos,
        item: TriggerStack,
    },
    Location,
    /// Vanilla `ANY_BLOCK_USE`: any use of a block that consumed the action
    /// (`ServerGamePacketListenerImpl.handleUseItemOn`), with the block as it is afterwards
    /// and the hand's stack as the tool.
    AnyBlockUse {
        pos: BlockPos,
        item: TriggerStack,
    },
    /// Vanilla `DEFAULT_BLOCK_USE`: a block used with an empty-handed interaction.
    DefaultBlockUse {
        pos: BlockPos,
    },
    /// Vanilla `ITEM_USED_ON_BLOCK`.
    ItemUsedOnBlock {
        pos: BlockPos,
        item: TriggerStack,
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
        state: &'static pumpkin_data::BlockState,
    },
    /// Vanilla `RECIPE_CRAFTED`: the recipe and the stacks it was crafted from.
    RecipeCrafted {
        recipe_id: String,
        ingredients: Vec<TriggerStack>,
    },
    RecipeUnlocked {
        recipe_id: String,
    },
    PlayerGeneratesContainerLoot {
        loot_table_id: String,
    },
    /// Vanilla `ENCHANTED_ITEM`: the enchanted stack and the levels spent.
    EnchantedItem {
        item: TriggerStack,
        levels: i32,
    },
    /// Vanilla `BREWED_POTION`: the taken potion's base potion.
    BrewedPotion {
        potion: Option<String>,
    },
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
        cause: Option<EntityRef>,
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
        state: &'static pumpkin_data::BlockState,
        tool: TriggerStack,
        num_bees_inside: i32,
    },
    /// Vanilla `CHANNELED_LIGHTNING`: every entity the bolt struck.
    ChanneledLightning {
        victims: Vec<EntityRef>,
    },
    /// Vanilla `LIGHTNING_STRIKE`: the bolt and the entities around it.
    LightningStrike {
        lightning: EntityRef,
        bystanders: Vec<EntityRef>,
    },
    HeroOfTheVillage,
    /// Vanilla `CriteriaTriggers.RAID_OMEN`: a raid absorbed the player's omen.
    RaidOmen,
    PlayerInteractedWithEntity {
        entity: EntityRef,
        item: TriggerStack,
    },
    ThrownItemPickedUpByEntity {
        entity: EntityRef,
        item: TriggerStack,
    },
    PlayerShearedEquipment {
        entity: EntityRef,
        item: TriggerStack,
    },
    StartedRiding {
        vehicle_type: Option<String>,
        passenger_type: Option<String>,
    },
    CrafterRecipeCrafted {
        recipe_id: String,
        ingredients: Vec<TriggerStack>,
    },
    SpearMobs {
        count: i32,
    },
    UsedTotem {
        item: TriggerStack,
    },
    Tick,
}

/// The damage of `ENTITY_HURT_PLAYER` and `PLAYER_HURT_ENTITY`, as vanilla `DamagePredicate`
/// reads it.
#[derive(Clone, Debug)]
pub struct HurtInfo {
    pub damage_type: pumpkin_data::damage::DamageType,
    /// `DamageSource.getDirectEntity`.
    pub direct: Option<EntityRef>,
    /// `DamageSource.getEntity`.
    pub attacker: Option<EntityRef>,
    /// The damage before blocking.
    pub dealt: f32,
    /// The damage taken.
    pub taken: f32,
    pub blocked: bool,
}

impl EntityRef {
    /// The live entity behind `entity`, looked up in its world.
    #[must_use]
    pub fn of(entity: &dyn crate::entity::EntityBase) -> Option<Self> {
        let base = entity.get_entity();
        let world = base.world.load();
        world
            .get_player_by_id(base.entity_id)
            .map(|player| player as std::sync::Arc<dyn crate::entity::EntityBase>)
            .or_else(|| world.get_entity_by_id(base.entity_id))
            .map(Self)
    }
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
                                pumpkin_data::item_stack::ItemStack::EMPTY,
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

            AdvancementTrigger::EnterBlock { state } => {
                self.trigger_criterion_event("minecraft:enter_block", |cond| match cond {
                    CriterionConditions::EnterBlock { blocks, state: req } => {
                        crate::world::loot::block_state_matches(
                            state,
                            blocks.as_ref(),
                            req.as_ref(),
                        )
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::FishingRodHooked {
                rod,
                entity,
                hooked_item,
                caught,
            } => {
                let origin = self.position();
                self.trigger_criterion_event("minecraft:fishing_rod_hooked", |cond| match cond {
                    CriterionConditions::FishingRodHooked(pred) => pred.matches(
                        &rod,
                        entity.0.as_ref(),
                        origin,
                        hooked_item.as_ref(),
                        &caught,
                    ),
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::EntityHurtPlayer { damage } => {
                self.trigger_criterion_event("minecraft:entity_hurt_player", |cond| match cond {
                    CriterionConditions::EntityHurtPlayer { damage: req } => req
                        .as_deref()
                        .is_none_or(|req| predicate::damage_matches(req, &damage, self)),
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

            AdvancementTrigger::LaunchedEyeOfEnder { target } => {
                // Vanilla `UsedEnderEyeTrigger.trigger`: the horizontal distance squared.
                let pos = self.position();
                let dx = pos.x - f64::from(target.0.x);
                let dz = pos.z - f64::from(target.0.z);
                let distance = dx.mul_add(dx, dz * dz).sqrt();
                self.trigger_criterion_event("minecraft:used_ender_eye", |cond| match cond {
                    CriterionConditions::UsedEnderEye { distance: req } => {
                        req.as_ref().is_none_or(|req| req.matches(distance))
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::PlayerHurtEntity { entity, damage } => {
                let origin = self.position();
                self.trigger_criterion_event("minecraft:player_hurt_entity", |cond| match cond {
                    CriterionConditions::PlayerHurtEntity {
                        damage: req,
                        entity: req_entity,
                    } => {
                        req.as_deref()
                            .is_none_or(|req| predicate::damage_matches(req, &damage, self))
                            && req_entity.as_deref().is_none_or(|req| {
                                predicate::matches_context_aware(req, entity.0.as_ref(), origin)
                            })
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::TargetHit {
                projectile,
                signal_strength,
            } => {
                let origin = self.position();
                self.trigger_criterion_event("minecraft:target_hit", |cond| match cond {
                    CriterionConditions::TargetHit {
                        signal_strength: req,
                        projectile: req_projectile,
                    } => {
                        req.as_ref()
                            .is_none_or(|req| req.matches(i64::from(signal_strength)))
                            && req_projectile.as_deref().is_none_or(|req| {
                                predicate::matches_context_aware(req, projectile.0.as_ref(), origin)
                            })
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::CuredZombieVillager { zombie, villager } => {
                let origin = self.position();
                self.trigger_criterion_event(
                    "minecraft:cured_zombie_villager",
                    |cond| match cond {
                        CriterionConditions::CuredZombieVillager {
                            zombie: req_zombie,
                            villager: req_villager,
                        } => {
                            req_zombie.as_deref().is_none_or(|req| {
                                predicate::matches_context_aware(req, zombie.0.as_ref(), origin)
                            }) && req_villager.as_deref().is_none_or(|req| {
                                predicate::matches_context_aware(req, villager.0.as_ref(), origin)
                            })
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    },
                );
            }

            AdvancementTrigger::TradedWithVillager { villager, item } => {
                let origin = self.position();
                self.trigger_criterion_event("minecraft:villager_trade", |cond| match cond {
                    CriterionConditions::VillagerTrade {
                        villager: req_villager,
                        item: req_item,
                    } => {
                        req_villager.as_deref().is_none_or(|req| {
                            predicate::matches_context_aware(req, villager.0.as_ref(), origin)
                        }) && req_item.as_deref().is_none_or(|req| {
                            crate::world::loot::item_predicate_matches(&item.0, req)
                        })
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::AllayDropItemOnBlock { pos, item } => {
                self.trigger_criterion_event(
                    "minecraft:allay_drop_item_on_block",
                    |cond| match cond {
                        CriterionConditions::AllayDropItemOnBlock(location) => {
                            location.as_deref().is_none_or(|location| {
                                predicate::matches_location_context(
                                    location,
                                    self,
                                    &pos,
                                    Some(&item.0),
                                )
                            })
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    },
                );
            }

            AdvancementTrigger::AnyBlockUse { pos, item } => {
                self.trigger_criterion_event("minecraft:any_block_use", |cond| match cond {
                    CriterionConditions::AnyBlockUse(location) => {
                        location.as_deref().is_none_or(|location| {
                            predicate::matches_location_context(location, self, &pos, Some(&item.0))
                        })
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::DefaultBlockUse { pos } => {
                self.trigger_criterion_event("minecraft:default_block_use", |cond| match cond {
                    CriterionConditions::DefaultBlockUse(location) => {
                        location.as_deref().is_none_or(|location| {
                            predicate::matches_location_context(location, self, &pos, None)
                        })
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::ItemUsedOnBlock { pos, item } => {
                self.trigger_criterion_event("minecraft:item_used_on_block", |cond| match cond {
                    CriterionConditions::ItemUsedOnBlock(location) => {
                        location.as_deref().is_none_or(|location| {
                            predicate::matches_location_context(location, self, &pos, Some(&item.0))
                        })
                    }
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

            AdvancementTrigger::SlideDownBlock { state } => {
                self.trigger_criterion_event("minecraft:slide_down_block", |cond| match cond {
                    CriterionConditions::SlideDownBlock { blocks, state: req } => {
                        crate::world::loot::block_state_matches(
                            state,
                            blocks.as_ref(),
                            req.as_ref(),
                        )
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::RecipeCrafted {
                recipe_id,
                ingredients,
            } => {
                self.trigger_criterion_event("minecraft:recipe_crafted", |cond| match cond {
                    CriterionConditions::RecipeCrafted {
                        recipes,
                        ingredients: req,
                    } => recipe_crafted_matches(recipes.as_ref(), req, &recipe_id, &ingredients),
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
                        CriterionConditions::PlayerGeneratesContainerLoot(tables) => {
                            predicate::id_set_matches(tables, &loot_table_id)
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    }
                });
            }

            AdvancementTrigger::EnchantedItem { item, levels } => {
                self.trigger_criterion_event("minecraft:enchanted_item", |cond| match cond {
                    CriterionConditions::EnchantedItem {
                        item: req_item,
                        levels: req_levels,
                    } => {
                        req_item.as_deref().is_none_or(|req| {
                            crate::world::loot::item_predicate_matches(&item.0, req)
                        }) && req_levels
                            .as_ref()
                            .is_none_or(|req| req.matches(i64::from(levels)))
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::BrewedPotion { potion } => {
                self.trigger_criterion_event("minecraft:brewed_potion", |cond| match cond {
                    // Vanilla `PotionsPredicate.matches`: the potion contents name a potion in
                    // the set.
                    CriterionConditions::BrewedPotion { potion: req } => {
                        req.as_ref().is_none_or(|req| {
                            potion.as_deref().is_some_and(|potion| {
                                predicate::holder_set_matches(
                                    req,
                                    pumpkin_data::tag::RegistryKey::Potion,
                                    potion,
                                )
                            })
                        })
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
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
                        cause: req_cause,
                    } => {
                        start_matches(&world, start_position.as_deref(), start)
                            && distance.as_ref().is_none_or(|d| d.matches(start, pos))
                            && req_cause.as_deref().is_none_or(|req| {
                                cause.as_ref().is_some_and(|cause| {
                                    predicate::matches_context_aware(req, cause.0.as_ref(), pos)
                                })
                            })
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
                state,
                tool,
                num_bees_inside,
            } => {
                self.trigger_criterion_event("minecraft:bee_nest_destroyed", |cond| match cond {
                    CriterionConditions::BeeNestDestroyed {
                        blocks,
                        state: req_state,
                        item,
                        num_bees_inside: req_bees,
                    } => {
                        crate::world::loot::block_state_matches(
                            state,
                            blocks.as_ref(),
                            req_state.as_ref(),
                        ) && item.as_ref().is_none_or(|item| {
                            crate::world::loot::item_predicate_matches(&tool.0, item)
                        }) && req_bees
                            .as_ref()
                            .is_none_or(|r| r.matches(i64::from(num_bees_inside)))
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::ChanneledLightning { victims } => {
                let origin = self.position();
                self.trigger_criterion_event("minecraft:channeled_lightning", |cond| match cond {
                    // Every condition needs a victim it matches.
                    CriterionConditions::ChanneledLightning { victims: req } => {
                        req.iter().all(|req| {
                            victims.iter().any(|victim| {
                                predicate::matches_context_aware(req, victim.0.as_ref(), origin)
                            })
                        })
                    }
                    CriterionConditions::Custom { .. } => true,
                    _ => false,
                });
            }

            AdvancementTrigger::LightningStrike {
                lightning,
                bystanders,
            } => {
                let origin = self.position();
                self.trigger_criterion_event("minecraft:lightning_strike", |cond| match cond {
                    CriterionConditions::LightningStrike {
                        lightning: req_lightning,
                        bystander,
                    } => {
                        req_lightning.as_deref().is_none_or(|req| {
                            predicate::matches_context_aware(req, lightning.0.as_ref(), origin)
                        }) && bystander.as_deref().is_none_or(|req| {
                            bystanders.iter().any(|entity| {
                                predicate::matches_context_aware(req, entity.0.as_ref(), origin)
                            })
                        })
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

            AdvancementTrigger::PlayerInteractedWithEntity { entity, item } => {
                let origin = self.position();
                self.trigger_criterion_event("minecraft:player_interacted_with_entity", |cond| {
                    match cond {
                        CriterionConditions::PlayerInteractedWithEntity {
                            item: req_item,
                            entity: req_entity,
                        } => {
                            req_item.as_deref().is_none_or(|req| {
                                crate::world::loot::item_predicate_matches(&item.0, req)
                            }) && req_entity.as_deref().is_none_or(|req| {
                                predicate::matches_context_aware(req, entity.0.as_ref(), origin)
                            })
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    }
                });
            }

            AdvancementTrigger::ThrownItemPickedUpByEntity { entity, item } => {
                let origin = self.position();
                self.trigger_criterion_event("minecraft:thrown_item_picked_up_by_entity", |cond| {
                    match cond {
                        CriterionConditions::ThrownItemPickedUpByEntity {
                            item: req_item,
                            entity: req_entity,
                        } => {
                            req_item.as_deref().is_none_or(|req| {
                                crate::world::loot::item_predicate_matches(&item.0, req)
                            }) && req_entity.as_deref().is_none_or(|req| {
                                predicate::matches_context_aware(req, entity.0.as_ref(), origin)
                            })
                        }
                        CriterionConditions::Custom { .. } => true,
                        _ => false,
                    }
                });
            }

            AdvancementTrigger::PlayerShearedEquipment { entity, item } => {
                let origin = self.position();
                self.trigger_criterion_event(
                    "minecraft:player_sheared_equipment",
                    |cond| match cond {
                        CriterionConditions::PlayerShearedEquipment {
                            item: req_item,
                            entity: req_entity,
                        } => {
                            req_item.as_deref().is_none_or(|req| {
                                crate::world::loot::item_predicate_matches(&item.0, req)
                            }) && req_entity.as_deref().is_none_or(|req| {
                                predicate::matches_context_aware(req, entity.0.as_ref(), origin)
                            })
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

            AdvancementTrigger::CrafterRecipeCrafted {
                recipe_id,
                ingredients,
            } => {
                self.trigger_criterion_event(
                    "minecraft:crafter_recipe_crafted",
                    |cond| match cond {
                        CriterionConditions::CrafterRecipeCrafted {
                            recipes,
                            ingredients: req,
                        } => {
                            recipe_crafted_matches(recipes.as_ref(), req, &recipe_id, &ingredients)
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

/// Vanilla `RecipeCraftedTrigger.TriggerInstance.matches`: the recipe is in the set and every
/// ingredient predicate takes a different used stack.
fn recipe_crafted_matches(
    recipes: Option<&serde_json::Value>,
    ingredients: &[serde_json::Value],
    recipe_id: &str,
    used: &[TriggerStack],
) -> bool {
    // An empty or missing set matches nothing in vanilla; the codec requires it.
    if !recipes.is_some_and(|recipes| predicate::id_set_matches(recipes, recipe_id)) {
        return false;
    }
    let mut remaining: Vec<&TriggerStack> = used.iter().collect();
    ingredients.iter().all(|predicate| {
        remaining
            .iter()
            .position(|stack| crate::world::loot::item_predicate_matches(&stack.0, predicate))
            .map(|index| remaining.remove(index))
            .is_some()
    })
}
