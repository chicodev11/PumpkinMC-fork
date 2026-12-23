use crate::block::entities::BlockEntity;
use crate::command::argument_types::resource_or_id::{
    ERROR_NO_SUCH_ELEMENT, ResourceOrIdArgumentType,
};
use crate::entity::Entity;
use crate::entity::item::ItemEntity;
use crate::item::display_name::display_name;
use crate::world::loot::{LootTableHandle, generate_loot_from_handle};
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::translation;
use pumpkin_inventory::Inventory;
use pumpkin_util::Hand;
use pumpkin_util::PermissionLvl;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use std::sync::Arc;

use crate::command::argument_builder::{
    ArgumentBuilder, LiteralArgumentBuilder, argument, command, literal,
};
use crate::command::argument_types::coordinates::block_pos::BlockPosArgumentType;
use crate::command::argument_types::coordinates::vec3::Vec3ArgumentType;
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::item::ItemStackArgumentType;
use crate::command::argument_types::slot::SlotArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::entity::EntityBase;
use crate::world::loot::LootContextParameters;
use crate::world::loot::slots::{SlotAccess, entity_slot};
use pumpkin_protocol::java::client::play::LootContextSet;

const DESCRIPTION: &str =
    "Drops the given loot table into the specified inventory or into the world.";
const PERMISSION: &str = "minecraft:command.loot";

static ERROR_NO_HELD_ITEMS: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DROP_NO_HELD_ITEMS,
    translation::java::COMMANDS_DROP_NO_HELD_ITEMS,
);

static ERROR_NO_ENTITY_LOOT_TABLE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DROP_NO_LOOT_TABLE_ENTITY,
    translation::java::COMMANDS_DROP_NO_LOOT_TABLE_ENTITY,
);

static ERROR_NO_BLOCK_LOOT_TABLE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DROP_NO_LOOT_TABLE_BLOCK,
    translation::java::COMMANDS_DROP_NO_LOOT_TABLE_BLOCK,
);

static ERROR_NOT_CONTAINER: CommandErrorType<3> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_TARGET_NOT_A_CONTAINER,
    translation::java::COMMANDS_ITEM_TARGET_NOT_A_CONTAINER,
);

static ERROR_NO_SUCH_SLOT: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_TARGET_NO_SUCH_SLOT,
    translation::java::COMMANDS_ITEM_TARGET_NO_SUCH_SLOT,
);

#[derive(Clone, Copy)]
enum Target {
    Give,
    Spawn,
    Insert,
    ReplaceEntity { has_count: bool },
    ReplaceBlock { has_count: bool },
}

#[derive(Clone, Copy)]
enum ToolSource {
    None,
    Item,
    MainHand,
    OffHand,
}

#[derive(Clone, Copy)]
enum Source {
    Loot,
    Kill,
    Mine { tool: ToolSource },
    Fish { tool: ToolSource },
}

struct LootExecutor {
    target: Target,
    source: Source,
}

fn distribute_to_container(inventory: &dyn Inventory, mut stack: ItemStack) -> bool {
    let mut changed = false;
    for i in 0..inventory.size() {
        if stack.is_empty() {
            break;
        }
        if !inventory.is_valid_slot_for(i, &stack) {
            continue;
        }
        let mut slot_stack = inventory.get_stack(i);
        if slot_stack.is_empty() {
            inventory.set_stack(i, stack);
            changed = true;
            break;
        }
        if slot_stack.item_count <= slot_stack.get_max_stack_size()
            && slot_stack.are_items_and_components_equal(&stack)
        {
            let space = stack
                .get_max_stack_size()
                .saturating_sub(slot_stack.item_count);
            let to_add = stack.item_count.min(space);
            slot_stack.item_count += to_add;
            stack.item_count -= to_add;
            inventory.set_stack(i, slot_stack);
            changed = true;
        }
    }
    changed
}

/// Vanilla `getSourceHandItem`.
fn get_hand_item(
    context: &CommandContext,
    slot: &EquipmentSlot,
) -> Result<ItemStack, CommandSyntaxError> {
    let entity = context.source.entity_or_err()?;
    if let Some(player) = entity.get_player() {
        return Ok(player.inventory().get_stack_in_hand(match slot {
            EquipmentSlot::OffHand(_) => Hand::Left,
            _ => Hand::Right,
        }));
    }
    let Some(living) = entity.get_living_entity() else {
        return Err(ERROR_NO_HELD_ITEMS.create_without_context(entity.get_display_name()));
    };
    Ok(living
        .entity_equipment
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(slot))
}

/// The tool named by the command.
fn get_tool(context: &CommandContext, tool: ToolSource) -> Result<ItemStack, CommandSyntaxError> {
    Ok(match tool {
        ToolSource::None => ItemStack::EMPTY.clone(),
        ToolSource::Item => {
            let mut stack = ItemStackArgumentType::get(context, "tool")?;
            stack.item_count = 1;
            stack
        }
        ToolSource::MainHand => get_hand_item(context, &EquipmentSlot::MAIN_HAND)?,
        ToolSource::OffHand => get_hand_item(context, &EquipmentSlot::OFF_HAND)?,
    })
}

/// The table given as `loot_table`, by id or written inline.
fn get_loot_table(context: &CommandContext) -> Result<LootTableHandle, CommandSyntaxError> {
    let table = ResourceOrIdArgumentType::get(context, "loot_table")?;
    table
        .name
        .as_ref()
        .map_or_else(
            || {
                crate::data::datapack::loot_table_loader::parse_loot_table(&table.value.to_string())
                    .map(|table| LootTableHandle::Dynamic(Arc::new(table)))
            },
            |id| context.server().datapack_manager.get_loot_table(id),
        )
        .ok_or_else(|| {
            ERROR_NO_SUCH_ELEMENT.create_without_context(
                TextComponent::text(table.name.clone().unwrap_or_default()),
                TextComponent::text("minecraft:loot_table"),
            )
        })
}

fn get_container(context: &CommandContext) -> Result<Arc<dyn Inventory>, CommandSyntaxError> {
    let pos = BlockPosArgumentType::get_loaded_block_pos(context, "targetPos")?;
    context
        .world()
        .get_block_entity(&pos)
        .and_then(BlockEntity::get_inventory)
        .ok_or_else(|| {
            ERROR_NOT_CONTAINER.create_without_context(
                TextComponent::text(pos.0.x.to_string()),
                TextComponent::text(pos.0.y.to_string()),
                TextComponent::text(pos.0.z.to_string()),
            )
        })
}

/// Vanilla `LootCommand.setSlots`: slots without a drop are emptied.
fn replace_entity_slots(
    entity: &dyn EntityBase,
    start_slot: usize,
    count: usize,
    drops: &[ItemStack],
    used_items: &mut Vec<ItemStack>,
) {
    for i in 0..count {
        let stack = drops.get(i).unwrap_or(ItemStack::EMPTY).clone();
        if entity_slot(entity, start_slot + i).is_some_and(|slot| slot.set(stack.clone())) {
            used_items.push(stack);
        }
    }
}

fn send_callback(context: &CommandContext, drops: &[ItemStack], table_id: Option<&str>) {
    let (key, mut args) = if let [drop] = drops {
        (
            if table_id.is_some() {
                translation::java::COMMANDS_DROP_SUCCESS_SINGLE_WITH_TABLE
            } else {
                translation::java::COMMANDS_DROP_SUCCESS_SINGLE
            },
            vec![
                TextComponent::text(drop.item_count.to_string()),
                display_name(drop),
            ],
        )
    } else {
        (
            if table_id.is_some() {
                translation::java::COMMANDS_DROP_SUCCESS_MULTIPLE_WITH_TABLE
            } else {
                translation::java::COMMANDS_DROP_SUCCESS_MULTIPLE
            },
            vec![TextComponent::text(drops.len().to_string())],
        )
    };
    args.extend(table_id.map(|table| TextComponent::text(table.to_string())));
    context.source.send_feedback(
        TextComponent::translate_cross(key, translation::bedrock::COMMANDS_LOOT_SUCCESS, args),
        false,
    );
}

fn block_center(pos: BlockPos) -> Vector3<f64> {
    pos.0.to_f64().add_raw(0.5, 0.5, 0.5)
}

impl Source {
    /// Rolls the loot; with the id of the table for the sources that name it.
    fn roll(
        self,
        context: &CommandContext,
    ) -> Result<(Vec<ItemStack>, Option<String>), CommandSyntaxError> {
        let source = &context.source;
        let world = context.world();
        let params = LootContextParameters {
            world: Some(world),
            this_entity: source.entity.as_deref(),
            position: Some(source.position),
            ..Default::default()
        };
        let roll = |table: &LootTableHandle, params: &LootContextParameters| {
            generate_loot_from_handle(table, 0, params)
        };
        match self {
            Self::Fish { tool } => {
                let table = get_loot_table(context)?;
                let pos = BlockPosArgumentType::get_loaded_block_pos(context, "pos")?;
                let params = LootContextParameters {
                    position: Some(block_center(pos)),
                    tool: Some(get_tool(context, tool)?),
                    ..params
                };
                Ok((roll(&table, &params), None))
            }
            Self::Loot => Ok((roll(&get_loot_table(context)?, &params), None)),
            Self::Kill => {
                let target = EntityArgumentType::get_entity(context, "target")?;
                let key = target
                    .get_mob()
                    .and_then(|mob| {
                        mob.get_mob_entity()
                            .death_loot_table
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .clone()
                    })
                    .unwrap_or_else(|| {
                        format!(
                            "minecraft:entities/{}",
                            target.get_entity().entity_type.resource_name
                        )
                    });
                let table = context
                    .server()
                    .datapack_manager
                    .get_loot_table(&key)
                    .ok_or_else(|| {
                        ERROR_NO_ENTITY_LOOT_TABLE.create_without_context(target.get_display_name())
                    })?;
                let killer = source.entity.as_deref();
                let params = LootContextParameters {
                    this_entity: Some(target.as_ref()),
                    killer_entity: killer,
                    direct_killer_entity: killer,
                    killed_by_player: Some(killer.is_some_and(|k| k.get_player().is_some())),
                    damage_type: Some(DamageType::MAGIC),
                    is_on_fire: Some(
                        target
                            .get_entity()
                            .fire_ticks
                            .load(std::sync::atomic::Ordering::Relaxed)
                            > 0,
                    ),
                    ..params
                };
                Ok((roll(&table, &params), Some(key)))
            }
            Self::Mine { tool } => {
                let pos = BlockPosArgumentType::get_loaded_block_pos(context, "pos")?;
                let tool = get_tool(context, tool)?;
                let block = world.get_block(&pos);
                let no_table = || {
                    ERROR_NO_BLOCK_LOOT_TABLE.create_without_context(TextComponent::translate(
                        format!("block.minecraft.{}", block.name),
                        [],
                    ))
                };
                let key = block.loot_table.ok_or_else(no_table)?;
                let table = context
                    .server()
                    .datapack_manager
                    .get_loot_table(key)
                    .ok_or_else(no_table)?;
                let params = LootContextParameters {
                    block_state: Some(world.get_block_state(&pos)),
                    block_entity: world.get_block_entity(&pos),
                    tool: Some(tool),
                    position: Some(block_center(pos)),
                    ..params
                };
                Ok((roll(&table, &params), Some(key.to_string())))
            }
        }
    }
}

impl CommandExecutor for LootExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let (drops, table_id) = self.source.roll(context)?;
        let mut used_items = Vec::new();
        let count = |has_count: bool| -> Result<usize, CommandSyntaxError> {
            Ok(if has_count {
                IntegerArgumentType::get(context, "count")? as usize
            } else {
                drops.len()
            })
        };

        match self.target {
            Target::Give => {
                let targets = EntityArgumentType::get_players(context, "players")?;
                for stack in &drops {
                    for player in &targets {
                        if player.inventory().insert_stack_anywhere(&mut stack.clone()) {
                            used_items.push(stack.clone());
                        }
                    }
                }
            }
            Target::Spawn => {
                let pos = Vec3ArgumentType::get_vector3(context, "targetPos")?;
                let world = context.world();
                for stack in &drops {
                    let entity = Entity::new(world.clone(), pos, &EntityType::ITEM);
                    world.spawn_entity(Arc::new(ItemEntity::new(entity, stack.clone())));
                }
                used_items.clone_from(&drops);
            }
            Target::Insert => {
                let inventory = get_container(context)?;
                for stack in &drops {
                    if distribute_to_container(inventory.as_ref(), stack.clone()) {
                        inventory.mark_dirty();
                        used_items.push(stack.clone());
                    }
                }
            }
            Target::ReplaceBlock { has_count } => {
                let slot = SlotArgumentType::get(context, "slot")?;
                let count = count(has_count)?;
                let inventory = get_container(context)?;
                if slot >= inventory.size() {
                    return Err(ERROR_NO_SUCH_SLOT
                        .create_without_context(TextComponent::text(slot.to_string())));
                }
                for i in 0..count.min(inventory.size() - slot) {
                    let stack = drops.get(i).unwrap_or(ItemStack::EMPTY);
                    if inventory.is_valid_slot_for(slot + i, stack) {
                        inventory.set_stack(slot + i, stack.clone());
                        used_items.push(stack.clone());
                    }
                }
            }
            Target::ReplaceEntity { has_count } => {
                let entities = EntityArgumentType::get_entities(context, "entities")?;
                let slot = SlotArgumentType::get(context, "slot")?;
                let count = count(has_count)?;
                for target in &entities {
                    replace_entity_slots(target.as_ref(), slot, count, &drops, &mut used_items);
                }
            }
        }
        send_callback(context, &used_items, table_id.as_deref());
        Ok(used_items.len() as i32)
    }
}

fn add_sources(target: Target) -> Vec<LiteralArgumentBuilder> {
    vec![
        literal("fish").then(
            argument(
                "loot_table",
                ResourceOrIdArgumentType::LootTable(LootContextSet::Fishing),
            )
            .then(
                argument("pos", BlockPosArgumentType)
                    .executes(LootExecutor {
                        target,
                        source: Source::Fish {
                            tool: ToolSource::None,
                        },
                    })
                    .then(
                        argument("tool", ItemStackArgumentType).executes(LootExecutor {
                            target,
                            source: Source::Fish {
                                tool: ToolSource::Item,
                            },
                        }),
                    )
                    .then(literal("mainhand").executes(LootExecutor {
                        target,
                        source: Source::Fish {
                            tool: ToolSource::MainHand,
                        },
                    }))
                    .then(literal("offhand").executes(LootExecutor {
                        target,
                        source: Source::Fish {
                            tool: ToolSource::OffHand,
                        },
                    })),
            ),
        ),
        literal("loot").then(
            argument(
                "loot_table",
                ResourceOrIdArgumentType::LootTable(LootContextSet::Chest),
            )
            .executes(LootExecutor {
                target,
                source: Source::Loot,
            }),
        ),
        literal("kill").then(argument("target", EntityArgumentType::Entity).executes(
            LootExecutor {
                target,
                source: Source::Kill,
            },
        )),
        literal("mine").then(
            argument("pos", BlockPosArgumentType)
                .executes(LootExecutor {
                    target,
                    source: Source::Mine {
                        tool: ToolSource::None,
                    },
                })
                .then(
                    argument("tool", ItemStackArgumentType).executes(LootExecutor {
                        target,
                        source: Source::Mine {
                            tool: ToolSource::Item,
                        },
                    }),
                )
                .then(literal("mainhand").executes(LootExecutor {
                    target,
                    source: Source::Mine {
                        tool: ToolSource::MainHand,
                    },
                }))
                .then(literal("offhand").executes(LootExecutor {
                    target,
                    source: Source::Mine {
                        tool: ToolSource::OffHand,
                    },
                })),
        ),
    ]
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let mut give_arg = argument("players", EntityArgumentType::Players);
    for src in add_sources(Target::Give) {
        give_arg = give_arg.then(src);
    }

    let mut spawn_arg = argument("targetPos", Vec3ArgumentType::Default);
    for src in add_sources(Target::Spawn) {
        spawn_arg = spawn_arg.then(src);
    }

    let mut insert_arg = argument("targetPos", BlockPosArgumentType);
    for src in add_sources(Target::Insert) {
        insert_arg = insert_arg.then(src);
    }

    let mut replace_block_slot = argument("slot", SlotArgumentType);
    for src in add_sources(Target::ReplaceBlock { has_count: false }) {
        replace_block_slot = replace_block_slot.then(src);
    }
    let mut replace_block_count = argument("count", IntegerArgumentType::with_min(0));
    for src in add_sources(Target::ReplaceBlock { has_count: true }) {
        replace_block_count = replace_block_count.then(src);
    }
    let replace_block_slot = replace_block_slot.then(replace_block_count);

    let mut replace_entity_slot = argument("slot", SlotArgumentType);
    for src in add_sources(Target::ReplaceEntity { has_count: false }) {
        replace_entity_slot = replace_entity_slot.then(src);
    }
    let mut replace_entity_count = argument("count", IntegerArgumentType::with_min(0));
    for src in add_sources(Target::ReplaceEntity { has_count: true }) {
        replace_entity_count = replace_entity_count.then(src);
    }
    let replace_entity_slot = replace_entity_slot.then(replace_entity_count);

    let builder = command("loot", DESCRIPTION)
        .requires(PERMISSION)
        .then(literal("give").then(give_arg))
        .then(literal("spawn").then(spawn_arg))
        .then(literal("insert").then(insert_arg))
        .then(
            literal("replace")
                .then(
                    literal("block")
                        .then(argument("targetPos", BlockPosArgumentType).then(replace_block_slot)),
                )
                .then(literal("entity").then(
                    argument("entities", EntityArgumentType::Entities).then(replace_entity_slot),
                )),
        );

    dispatcher.register(builder);
}
