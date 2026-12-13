use crate::pumpkin::plugin::{
    entity::Entity, event::Event, item_stack::ItemStack, player::Player, server::Server,
    text::TextComponent, world::World,
};
use pumpkin_wasm_host_common::state::PluginHostState;
use wasmtime::component::Resource;

fn cleanup_player(state: &mut PluginHostState, player: &Resource<Player>) {
    state.discard_to_be_removed(player);
}

fn cleanup_world(state: &mut PluginHostState, world: &Resource<World>) {
    state.discard_to_be_removed(world);
}

fn cleanup_text_component(state: &mut PluginHostState, text_component: &Resource<TextComponent>) {
    state.discard_to_be_removed(text_component);
}

fn cleanup_item_stack(state: &mut PluginHostState, item: &Resource<ItemStack>) {
    state.discard_to_be_removed(item);
}

pub fn cleanup_entity(state: &mut PluginHostState, entity: &Resource<Entity>) {
    state.discard_to_be_removed(entity);
}

pub fn cleanup_server(state: &mut PluginHostState, server: &Resource<Server>) {
    state.discard_to_be_removed(server);
}

#[allow(clippy::too_many_lines, clippy::match_same_arms)]
pub fn cleanup_event(event: &Event, state: &mut PluginHostState) {
    match event {
        Event::PlayerCookieResponseEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::ClientItemViewEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerJoinEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_text_component(state, &data.join_message);
        }
        Event::PlayerLeaveEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_text_component(state, &data.leave_message);
        }
        Event::PlayerTransferEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerLoginEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_text_component(state, &data.kick_message);
        }
        Event::PlayerChatEvent(data) => {
            cleanup_player(state, &data.player);
            for res in &data.recipients {
                cleanup_player(state, res);
            }
        }
        Event::PlayerCommandSendEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerPermissionCheckEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerMoveEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerTeleportEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerChangeWorldEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_world(state, &data.previous_world);
            cleanup_world(state, &data.new_world);
        }
        Event::PlayerRespawnEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_world(state, &data.previous_world);
            cleanup_world(state, &data.respawned_world);
        }
        Event::PlayerExpChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerItemHeldEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerChangedMainHandEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerGamemodeChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerCustomPayloadEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerFishEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerEggThrowEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerInteractUnknownEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerInteractEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerInteractEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerToggleSneakEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerToggleFlightEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerToggleSprintEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::InventoryClickEvent(data) => {
            cleanup_player(state, &data.player);
            if let Some(res) = &data.clicked_item {
                cleanup_item_stack(state, res);
            }
            if let Some(res) = &data.cursor {
                cleanup_item_stack(state, res);
            }
        }
        Event::InventoryCloseEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::BlockRedstoneEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BlockBreakEvent(data) => {
            if let Some(res) = &data.player {
                cleanup_player(state, res);
            }
        }
        Event::BlockBurnEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BlockCanBuildEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::BlockGrowEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BlockPlaceEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::BedrockFormResponseEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::DialogClickActionEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::DialogClearEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::DialogShowEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_text_component(state, &data.dialog.title);
            for body in &data.dialog.body {
                match body {
                    crate::pumpkin::plugin::java_dialogs::DialogBody::PlainMessage(c) => {
                        cleanup_text_component(state, c);
                    }
                    crate::pumpkin::plugin::java_dialogs::DialogBody::Item(item) => {
                        cleanup_item_stack(state, item);
                    }
                    crate::pumpkin::plugin::java_dialogs::DialogBody::Message(m) => {
                        cleanup_text_component(state, &m.contents);
                    }
                    crate::pumpkin::plugin::java_dialogs::DialogBody::ItemDisplay(i) => {
                        cleanup_item_stack(state, &i.item);
                        if let Some(description) = &i.description {
                            cleanup_text_component(state, &description.contents);
                        }
                    }
                }
            }
            for input in &data.dialog.inputs {
                use crate::pumpkin::plugin::java_dialogs::DialogInput;
                match input {
                    DialogInput::Bool(b) => cleanup_text_component(state, &b.label),
                    DialogInput::Text(t) => {
                        cleanup_text_component(state, &t.label);
                        cleanup_text_component(state, &t.placeholder);
                    }
                    DialogInput::NumberRange(n) => cleanup_text_component(state, &n.label),
                    DialogInput::SingleOption(s) => {
                        cleanup_text_component(state, &s.label);
                        for opt in &s.options {
                            cleanup_text_component(state, opt);
                        }
                    }
                }
            }
            for button in data.dialog.buttons.iter().chain(&data.dialog.exit_action) {
                cleanup_text_component(state, &button.text);
                if let Some(tooltip) = &button.tooltip {
                    cleanup_text_component(state, tooltip);
                }
            }
            if let Some(external_title) = &data.dialog.external_title {
                cleanup_text_component(state, external_title);
            }
            for link in &data.dialog.links {
                if let crate::pumpkin::plugin::java_dialogs::LinkLabel::Custom(c) = &link.label {
                    cleanup_text_component(state, c);
                }
            }
            if let Some(ext_title) = &data.dialog.external_title {
                cleanup_text_component(state, ext_title);
            }
        }
        Event::ServerCommandEvent(_) => {}
        Event::ServerListPingEvent(data) => {
            cleanup_text_component(state, &data.motd);
        }
        Event::ServerLoadEvent(_) => {}
        Event::SpawnChangeEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::ServerBroadcastEvent(data) => {
            cleanup_text_component(state, &data.message);
            cleanup_text_component(state, &data.sender);
        }
        Event::ServerTickStartEvent(_) => {}
        Event::ServerTickEndEvent(_) => {}
        Event::PacketReceivedEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PacketSentEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::JavaConnectionPacketReceivedEvent(_)
        | Event::JavaConnectionPacketSentEvent(_)
        | Event::BedrockConnectionPacketReceivedEvent(_)
        | Event::BedrockConnectionPacketSentEvent(_) => {}
        Event::ChunkLoadEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::ChunkSaveEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::ChunkSendEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::EntityDamageEvent(data) => {
            if let Some(entity) = &data.entity {
                cleanup_entity(state, entity);
            }
        }
        Event::EntityDeathEvent(data) => {
            cleanup_entity(state, &data.entity);
            for item in &data.drops {
                cleanup_item_stack(state, item);
            }
        }
        Event::PlayerDeathEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_text_component(state, &data.death_message);
        }
        Event::EntitySpawnEvent(data) => {
            cleanup_world(state, &data.target_world);
            cleanup_entity(state, &data.entity);
        }
        Event::EntityCombustEvent(_) => {}
        Event::EntityRegainHealthEvent(_) => {}
        Event::EntityAirChangeEvent(_) => {}
        Event::EntityBreedEvent(_) => {}
        Event::EntityDismountEvent(_) => {}
        Event::EntityDyeEvent(data) => {
            if let Some(res) = &data.player {
                cleanup_player(state, res);
            }
        }
        Event::EntityEnterLoveModeEvent(_) => {}
        Event::EntityExplodeEvent(_) => {}
        Event::EntityMountEvent(_) => {}
        Event::EntityPickupItemEvent(_) => {}
        Event::EntityPortalEvent(_) => {}
        Event::EntityResurrectEvent(_) => {}
        Event::EntityShootBowEvent(_) => {}
        Event::EntityTameEvent(data) => {
            cleanup_player(state, &data.owner);
        }
        Event::EntityTargetEvent(_) => {}
        Event::EntityTeleportEvent(_) => {}
        Event::EntityToggleGlideEvent(_) => {}
        Event::EntityTransformEvent(_) => {}
        Event::PlayerItemConsumeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerItemDamageEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerDropItemEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerBedEnterEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerBedLeaveEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerBucketEmptyEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerBucketFillEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::BlockDamageEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::BlockIgniteEvent(_) => {}
        Event::BlockFromToEvent(_) => {}
        Event::BlockFormEvent(_) => {}
        Event::BlockFadeEvent(_) => {}
        Event::BlockDispenseEvent(_) => {}
        Event::BlockExplodeEvent(_) => {}
        Event::BlockPhysicsEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BlockPistonExtendEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BlockPistonRetractEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::NotePlayEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::SignChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::SpongeAbsorbEvent(_) => {}
        Event::TntPrimeEvent(_) => {}
        Event::WeatherChangeEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::ThunderChangeEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::WorldLoadEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::WorldUnloadEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::AsyncStructureGenerateEvent(_) => {}
        Event::AsyncStructureSpawnEvent(_) => {}
        Event::ChunkPopulateEvent(_) => {}
        Event::ChunkUnloadEvent(_) => {}
        Event::EntitiesLoadEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::EntitiesUnloadEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::GenericGameEvent(_) => {}
        Event::LootGenerateEvent(_) => {}
        Event::PortalCreateEvent(_) => {}
        Event::StructureGrowEvent(_) => {}
        Event::TimeSkipEvent(_) => {}
        Event::WorldInitEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::WorldSaveEvent(_) => {}
        Event::InventoryOpenEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::InventoryDragEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.old_cursor);
        }
        Event::CraftItemEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::FurnaceSmeltEvent(_) => {}
        Event::BrewEvent(_) => {}
        Event::BrewingStandFuelEvent(_) => {}
        Event::FurnaceBurnEvent(_) => {}
        Event::FurnaceExtractEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::FurnaceStartSmeltEvent(_) => {}
        Event::HopperInventorySearchEvent(_) => {}
        Event::InventoryCreativeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::InventoryInteractEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::InventoryMoveItemEvent(_) => {}
        Event::InventoryPickupItemEvent(_) => {}
        Event::PrepareAnvilEvent(data) => {
            cleanup_player(state, &data.player);
            for stack in [&data.first, &data.second, &data.result]
                .into_iter()
                .flatten()
            {
                cleanup_item_stack(state, stack);
            }
        }
        Event::PrepareGrindstoneEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PrepareInventoryResultEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PrepareItemCraftEvent(data) => {
            cleanup_player(state, &data.player);
            for stack in data
                .matrix
                .iter()
                .chain(std::iter::once(&data.result))
                .flatten()
            {
                cleanup_item_stack(state, stack);
            }
        }
        Event::PrepareSmithingEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::SmithItemEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::TradeSelectEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerTradeEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.trade.cost_a);
            if let Some(cost_b) = &data.trade.cost_b {
                cleanup_item_stack(state, cost_b);
            }
            cleanup_item_stack(state, &data.trade.output);
        }
        Event::VehicleBlockCollisionEvent(_) => {}
        Event::VehicleCollisionEvent(_) => {}
        Event::VehicleCreateEvent(_) => {}
        Event::VehicleDamageEvent(_) => {}
        Event::VehicleDestroyEvent(_) => {}
        Event::VehicleEnterEvent(_) => {}
        Event::VehicleEntityCollisionEvent(_) => {}
        Event::VehicleExitEvent(_) => {}
        Event::VehicleMoveEvent(_) => {}
        Event::VehicleUpdateEvent(_) => {}
        Event::PrepareItemEnchantEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::EnchantItemEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::MapInitializeEvent(_) => {}
        Event::HangingBreakEvent(_) => {}
        Event::HangingBreakByEntityEvent(_) => {}
        Event::HangingPlaceEvent(data) => {
            if let Some(res) = &data.player {
                cleanup_player(state, res);
            }
        }
        Event::BellResonateEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BellRingEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BlockBrushEvent(data) => {
            cleanup_world(state, &data.target_world);
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::BlockCookEvent(data) => {
            cleanup_world(state, &data.target_world);
            cleanup_item_stack(state, &data.source);
            cleanup_item_stack(state, &data.result);
        }
        Event::BlockDamageAbortEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_world(state, &data.target_world);
            cleanup_item_stack(state, &data.item_in_hand);
        }
        Event::BlockDispenseArmorEvent(data) => {
            cleanup_world(state, &data.target_world);
            cleanup_item_stack(state, &data.item);
        }
        Event::BlockDispenseLootEvent(data) => {
            cleanup_world(state, &data.target_world);
            for res in &data.items {
                cleanup_item_stack(state, res);
            }
        }
        Event::BlockDropItemEvent(data) => {
            cleanup_world(state, &data.target_world);
            if let Some(res) = &data.player {
                cleanup_player(state, res);
            }
            for res in &data.items {
                cleanup_item_stack(state, res);
            }
        }
        Event::BlockExpEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BlockFertilizeEvent(data) => {
            cleanup_world(state, &data.target_world);
            if let Some(res) = &data.player {
                cleanup_player(state, res);
            }
        }
        Event::BlockMultiPlaceEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_world(state, &data.target_world);
        }
        Event::BlockReceiveGameEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BlockShearEntityEvent(data) => {
            cleanup_world(state, &data.target_world);
            cleanup_item_stack(state, &data.item);
        }
        Event::BlockSpreadEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::BrewingStartEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::CampfireStartEvent(data) => {
            cleanup_world(state, &data.target_world);
            cleanup_item_stack(state, &data.item);
        }
        Event::CauldronLevelChangeEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::CrafterCraftEvent(data) => {
            cleanup_world(state, &data.target_world);
            cleanup_item_stack(state, &data.result);
        }
        Event::EntityBlockFormEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::FluidLevelChangeEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::InventoryBlockStartEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::LeavesDecayEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::MoistureChangeEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::SculkBloomEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::VaultDisplayItemEvent(data) => {
            cleanup_world(state, &data.target_world);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerPickBlockEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_world(state, &data.target_world);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerPickEntityEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::CreatureSpawnEvent(data) => {
            cleanup_world(state, &data.target_world);
            cleanup_entity(state, &data.entity);
            if let Some(res) = &data.player {
                cleanup_player(state, res);
            }
        }
        Event::EnderDragonChangePhaseEvent(_) => {}
        Event::EntityBreakDoorEvent(_) => {}
        Event::EntityChangeBlockEvent(_) => {}
        Event::EntityDamageByBlockEvent(_) => {}
        Event::EntityDamageByEntityEvent(data) => {
            if let Some(weapon) = &data.weapon {
                cleanup_item_stack(state, weapon);
            }
            if let Some(entity) = &data.entity {
                cleanup_entity(state, entity);
            }
        }
        Event::EntityDropItemEvent(_) => {}
        Event::EntityEnterBlockEvent(_) => {}
        Event::EntityExhaustionEvent(_) => {}
        Event::EntityInteractEvent(_) => {}
        Event::EntityKnockbackEvent(_) => {}
        Event::EntityPlaceEvent(_) => {}
        Event::EntityPoseChangeEvent(_) => {}
        Event::EntityPotionEffectEvent(_) => {}
        Event::EntitySpellCastEvent(_) => {}
        Event::EntityTargetLivingEntityEvent(_) => {}
        Event::EntityToggleSitEvent(_) => {}
        Event::EntityToggleSwimEvent(_) => {}
        Event::ExplosionPrimeEvent(_) => {}
        Event::FireworkExplodeEvent(_) => {}
        Event::FoodLevelChangeEvent(_) => {}
        Event::ItemDespawnEvent(_) => {}
        Event::ItemMergeEvent(_) => {}
        Event::ItemSpawnEvent(_) => {}
        Event::PiglinBarterEvent(data) => {
            cleanup_item_stack(state, &data.input_item);
            for res in &data.outcome {
                cleanup_item_stack(state, res);
            }
        }
        Event::ProjectileHitEvent(data) => {
            cleanup_world(state, &data.target_world);
        }
        Event::ProjectileLaunchEvent(data) => {
            for stack in [&data.item, &data.weapon].into_iter().flatten() {
                cleanup_item_stack(state, stack);
            }
        }
        Event::SheepDyeWoolEvent(_) => {}
        Event::SheepRegrowWoolEvent(_) => {}
        Event::SlimeSplitEvent(_) => {}
        Event::StriderTemperatureChangeEvent(_) => {}
        Event::VillagerAcquireTradeEvent(_) => {}
        Event::VillagerCareerChangeEvent(_) => {}
        Event::VillagerReplenishTradeEvent(_) => {}
        Event::WardenAngerChangeEvent(_) => {}
        Event::AreaEffectCloudApplyEvent(_) => {}
        Event::ArrowBodyCountChangeEvent(_) => {}
        Event::BatToggleSleepEvent(_) => {}
        Event::CreeperPowerEvent(_) => {}
        Event::EntityCombustByBlockEvent(_) => {}
        Event::EntityCombustByEntityEvent(_) => {}
        Event::EntityKnockbackByEntityEvent(_) => {}
        Event::EntityPortalEnterEvent(_) => {}
        Event::EntityPortalExitEvent(_) => {}
        Event::EntityRemoveEvent(_) => {}
        Event::EntityTargetBlockEvent(_) => {}
        Event::EntityUnleashEvent(_) => {}
        Event::ExpBottleEvent(_) => {}
        Event::HorseJumpEvent(_) => {}
        Event::LingeringPotionSplashEvent(_) => {}
        Event::PigZapEvent(_) => {}
        Event::PigZombieAngerEvent(_) => {}
        Event::PotionSplashEvent(_) => {}
        Event::SpawnerSpawnEvent(_) => {}
        Event::TrialSpawnerSpawnEvent(_) => {}
        Event::VillagerReputationChangeEvent(_) => {}
        Event::AsyncPlayerChatEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_text_component(state, &data.format);
        }
        Event::AsyncPlayerPreLoginEvent(data) => {
            cleanup_text_component(state, &data.kick_message);
        }
        Event::PlayerAdvancementDoneEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerAnimationEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerArmorStandManipulateEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerBucketEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerChangedWorldEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_world(state, &data.from_world);
            cleanup_world(state, &data.to_world);
        }
        Event::PlayerChannelEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerCommandPreprocessEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerEditBookEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerElytraBoostEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerExpCooldownChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerJumpEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerPickupExperienceEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_entity(state, &data.orb);
        }
        Event::PlayerPostRespawnEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_world(state, &data.respawned_world);
        }
        Event::PlayerTrackEntityEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_entity(state, &data.entity);
        }
        Event::PlayerUntrackEntityEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_entity(state, &data.entity);
        }
        Event::PlayerItemGroupCooldownEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerItemCooldownEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerLaunchProjectileEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
            cleanup_entity(state, &data.projectile);
        }
        Event::PlayerStartSpectatingEntityEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_entity(state, &data.current_spectator_target);
            cleanup_entity(state, &data.new_spectator_target);
        }
        Event::PlayerStopSpectatingEntityEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_entity(state, &data.spectator_target);
        }
        Event::PlayerAttackEntityCooldownResetEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_entity(state, &data.attacked);
        }
        Event::PlayerArmorChangeEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.old_item);
            cleanup_item_stack(state, &data.new_item);
        }
        Event::PlayerDeepSleepEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerShieldDisableEvent(data) => {
            cleanup_player(state, &data.player);
            if let Some(e) = &data.damager {
                cleanup_entity(state, e);
            }
        }
        Event::PlayerArmSwingEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::ClientTickEndEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerClientOptionsChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerSwapWithEquipmentSlotEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerMapFilledEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.original_item);
            cleanup_item_stack(state, &data.created_map);
        }
        Event::PlayerFlowerPotManipulateEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerConnectionCloseEvent(_) => {}
        Event::PlayerItemFrameChangeEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_entity(state, &data.item_frame);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerReadyArrowEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.bow);
            cleanup_item_stack(state, &data.arrow);
        }
        Event::AnvilDamagedEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::CreeperIgniteEvent(data) => {
            cleanup_entity(state, &data.creeper);
        }
        Event::PufferFishStateChangeEvent(data) => {
            cleanup_entity(state, &data.pufferfish);
        }
        Event::EndermanAttackPlayerEvent(data) => {
            cleanup_entity(state, &data.enderman);
            cleanup_player(state, &data.player);
        }
        Event::ThrownEggHatchEvent(data) => {
            cleanup_entity(state, &data.egg);
        }
        Event::ElderGuardianAppearanceEvent(data) => {
            cleanup_entity(state, &data.guardian);
            cleanup_player(state, &data.affected_player);
        }
        Event::EntityJumpEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::ExperienceOrbMergeEvent(data) => {
            cleanup_entity(state, &data.merge_target);
            cleanup_entity(state, &data.merge_source);
        }
        Event::EntityPathfindEvent(data) => {
            cleanup_entity(state, &data.entity);
            if let Some(e) = &data.target_entity {
                cleanup_entity(state, e);
            }
        }
        Event::EntityInsideBlockEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::SkeletonHorseTrapEvent(data) => {
            cleanup_entity(state, &data.horse);
            for e in &data.eligible_players {
                cleanup_entity(state, e);
            }
        }
        Event::EntityLoadCrossbowEvent(data) => {
            cleanup_player(state, &data.entity);
            cleanup_item_stack(state, &data.crossbow);
        }
        Event::BeaconEffectEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::BeaconActivatedEvent(_) => {}
        Event::BeaconDeactivatedEvent(_) => {}
        Event::TargetHitEvent(data) => {
            cleanup_entity(state, &data.projectile);
        }
        Event::BlockPreDispenseEvent(data) => {
            cleanup_item_stack(state, &data.item);
        }
        Event::BlockFailedDispenseEvent(_) => {}
        Event::VaultChangeStateEvent(_) => {}
        Event::BlockBreakProgressUpdateEvent(data) => {
            if let Some(e) = &data.entity {
                cleanup_entity(state, e);
            }
        }
        Event::DragonEggFormEvent(_) => {}
        Event::BellRevealRaiderEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::WorldDifficultyChangeEvent(data) => {
            cleanup_world(state, &data.event_world);
        }
        Event::WorldGameRuleChangeEvent(data) => {
            cleanup_world(state, &data.event_world);
        }
        Event::ServerResourcesReloadedEvent(_) => {}
        Event::PlayerBedFailEnterEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerShearBlockEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
            for i in &data.drops {
                cleanup_item_stack(state, i);
            }
        }
        Event::EntityConstructEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::EntityCompostItemEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_item_stack(state, &data.item);
        }
        Event::CompostItemEvent(data) => {
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerTeleportEndGatewayEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::EntityTeleportEndGatewayEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::PlayerLecternPageChangeEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.book);
        }
        Event::PlayerInsertLecternBookEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.book);
        }
        Event::PlayerSignCommandPreprocessEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PreSpawnerSpawnEvent(_) => {}
        Event::BlockBreakBlockEvent(data) => {
            for i in &data.drops {
                cleanup_item_stack(state, i);
            }
        }
        Event::AsyncPlayerSendCommandsEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::StructuresLocateEvent(data) => {
            cleanup_world(state, &data.event_world);
        }
        Event::WhitelistToggleEvent(_) => {}
        Event::WhitelistStateUpdateEvent(_) => {}
        Event::WorldBorderBoundsChangeEvent(data) => {
            cleanup_world(state, &data.event_world);
        }
        Event::WorldBorderCenterChangeEvent(data) => {
            cleanup_world(state, &data.event_world);
        }
        Event::UnknownCommandEvent(data) => {
            if let Some(p) = &data.player {
                cleanup_player(state, p);
            }
        }
        Event::PlayerToggleEntityAgeLockEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_entity(state, &data.entity);
            cleanup_item_stack(state, &data.item);
        }
        Event::ItemTransportingEntityValidateTargetEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::EntityFertilizeEggEvent(data) => {
            if let Some(p) = &data.breeder {
                cleanup_player(state, p);
            }
            cleanup_entity(state, &data.entity);
            cleanup_entity(state, &data.father);
        }
        Event::EnderDragonFlameEvent(data) => {
            cleanup_entity(state, &data.dragon);
            cleanup_entity(state, &data.area_effect_cloud);
        }
        Event::EnderDragonShootFireballEvent(data) => {
            cleanup_entity(state, &data.dragon);
            cleanup_entity(state, &data.fireball);
        }
        Event::EntityPushedByEntityAttackEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_entity(state, &data.pushed_by);
        }
        Event::PlayerAttemptPickupItemEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::EntityAttemptSpinAttackEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_entity(state, &data.target);
        }
        Event::EntityEquipmentChangedEvent(data) => {
            cleanup_entity(state, &data.entity);
            for i in &data.new_items {
                cleanup_item_stack(state, i);
            }
        }
        Event::EntityCollideWithEntityEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_entity(state, &data.collided);
        }
        Event::TameableDeathMessageEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::EntityEffectTickEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::EntityDamageItemEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_item_stack(state, &data.item);
        }
        Event::SlimeSwimEvent(data) => {
            cleanup_entity(state, &data.slime);
        }
        Event::SlimeChangeDirectionEvent(data) => {
            cleanup_entity(state, &data.slime);
        }
        Event::SlimeWanderEvent(data) => {
            cleanup_entity(state, &data.slime);
        }
        Event::EndermanEscapeEvent(data) => {
            cleanup_entity(state, &data.enderman);
        }
        Event::ShulkerDuplicateEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_entity(state, &data.parent);
        }
        Event::SlimeTargetLivingEntityEvent(data) => {
            cleanup_entity(state, &data.slime);
            cleanup_entity(state, &data.target);
        }
        Event::EntityIgniteEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::SulfurCubeSwallowItemEvent(data) => {
            cleanup_entity(state, &data.sulfur_cube);
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.old_item);
            cleanup_item_stack(state, &data.new_item);
        }
        Event::WitchThrowPotionEvent(data) => {
            cleanup_entity(state, &data.witch);
            cleanup_entity(state, &data.target);
            if let Some(i) = &data.potion {
                cleanup_item_stack(state, i);
            }
        }
        Event::WitchConsumePotionEvent(data) => {
            cleanup_entity(state, &data.witch);
            if let Some(i) = &data.potion {
                cleanup_item_stack(state, i);
            }
        }
        Event::WitchReadyPotionEvent(data) => {
            cleanup_entity(state, &data.witch);
            if let Some(i) = &data.potion {
                cleanup_item_stack(state, i);
            }
        }
        Event::EntityPortalReadyEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_world(state, &data.target_world);
        }
        Event::TurtleLayEggEvent(data) => {
            cleanup_entity(state, &data.turtle);
        }
        Event::TurtleStartDiggingEvent(data) => {
            cleanup_entity(state, &data.turtle);
        }
        Event::TurtleGoHomeEvent(data) => {
            cleanup_entity(state, &data.turtle);
        }
        Event::EntityZapEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_entity(state, &data.bolt);
        }
        Event::EntityAttemptSmashAttackEvent(data) => {
            cleanup_player(state, &data.entity);
            cleanup_entity(state, &data.target);
            cleanup_item_stack(state, &data.weapon);
        }
        Event::PlayerSetSpawnEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerClientLoadedWorldEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerChunkLoadEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerChunkUnloadEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::BlockLockCheckEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerInventorySlotChangeEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.old_item);
            cleanup_item_stack(state, &data.new_item);
        }
        Event::ItemCraftedEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.crafted_item);
        }
        Event::PlayerLoomPatternSelectEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerStonecutterRecipeSelectEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerAdvancementCriterionGrantEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::EnderDragonFireballHitEvent(data) => {
            cleanup_entity(state, &data.fireball);
            for e in &data.targets {
                cleanup_entity(state, e);
            }
            cleanup_entity(state, &data.area_effect_cloud);
        }
        Event::FishHookStateChangeEvent(data) => {
            cleanup_entity(state, &data.hook);
        }
        Event::WaterBottleSplashEvent(data) => {
            cleanup_entity(state, &data.potion);
            for e in &data.to_damage {
                cleanup_entity(state, e);
            }
        }
        Event::AsyncChatDecorateEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerHandshakeEvent(_) => {}
        Event::PlayerConnectionInitialConfigureEvent(_) => {}
        Event::PlayerConnectionValidateLoginEvent(_) => {}
        Event::AsyncPlayerConnectionConfigureEvent(_) => {}
        Event::AsyncTabCompleteEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::TabCompleteEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::AsyncPlayerSendSuggestionsEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerUseUnknownEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerChangeBeaconEffectEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::UncheckedSignChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerServerFullCheckEvent(_) => {}
        Event::ProfileWhitelistVerifyEvent(_) => {}
        Event::RemoteServerCommandEvent(_) => {}
        Event::PluginEnableEvent(_) => {}
        Event::PluginDisableEvent(_) => {}
        Event::PlayerNaturallySpawnCreaturesEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::BlockDestroyEvent(_) => {}
        Event::PreCreatureSpawnEvent(_) => {}
        Event::PhantomPreSpawnEvent(data) => {
            cleanup_player(state, &data.entity);
        }
        Event::EntityAddToWorldEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_world(state, &data.entity_world);
        }
        Event::EntityRemoveFromWorldEvent(data) => {
            cleanup_entity(state, &data.entity);
            cleanup_world(state, &data.entity_world);
        }
        Event::EntityMoveEvent(data) => {
            cleanup_entity(state, &data.entity);
        }
        Event::PrePlayerAttackEntityEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_entity(state, &data.attacked);
        }
        Event::PlayerStopUsingItemEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerHarvestBlockEvent(data) => {
            cleanup_player(state, &data.player);
            for res in &data.harvested_items {
                cleanup_item_stack(state, res);
            }
        }
        Event::PlayerHideEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerItemBreakEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.item);
        }
        Event::PlayerItemMendEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerKickEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerLeashEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerLevelChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerLocaleChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerNameEntityEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_text_component(state, &data.name);
        }
        Event::PlayerOpenSignEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerPortalEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerPreLoginEvent(data) => {
            cleanup_text_component(state, &data.kick_message);
        }
        Event::PlayerRiptideEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerShearEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerShowEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerSpawnChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerStatisticIncrementEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerSwapHandsEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerTakeLecternBookEvent(data) => {
            cleanup_player(state, &data.player);
            cleanup_item_stack(state, &data.book);
        }
        Event::PlayerUnleashEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerVelocityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerInputEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerInteractAtEntityEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerLinksSendEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerPickupArrowEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerRecipeBookClickEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerRecipeBookSettingsChangeEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerRecipeDiscoverEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerRegisterChannelEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerResourcePackStatusEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerSpawnLocationEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::PlayerUnregisterChannelEvent(data) => {
            cleanup_player(state, &data.player);
        }
        Event::RaidFinishEvent(_) => {}
        Event::RaidSpawnWaveEvent(_) => {}
        Event::RaidStopEvent(_) => {}
        Event::RaidTriggerEvent(_) => {}
        Event::LightningStrikeEvent(_) => {}
    }
}
