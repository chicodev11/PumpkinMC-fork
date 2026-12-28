use std::sync::Arc;

use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command};
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::item_predicate::{ItemPredicate, ItemPredicateArgumentType};
use crate::command::context::command_context::CommandContext;
use crate::command::context::command_source::CommandSource;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::entity::EntityBase;
use crate::entity::player::Player;

const DESCRIPTION: &str = "Clear your inventory or that of target(s).";
const PERMISSION: &str = "minecraft:command.clear";

const ERROR_SINGLE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::CLEAR_FAILED_SINGLE,
    translation::java::CLEAR_FAILED_SINGLE,
);

const ERROR_MULTIPLE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::CLEAR_FAILED_MULTIPLE,
    translation::java::CLEAR_FAILED_MULTIPLE,
);

const ERROR_NOT_PLAYER: CommandErrorType<0> = CommandErrorType::new(
    translation::java::PERMISSIONS_REQUIRES_PLAYER,
    translation::java::PERMISSIONS_REQUIRES_PLAYER,
);

const MAX_NO_UPPER_LIMIT: i32 = -1;
const MAX_NO_CLEAR_BUT_SIMULATE: i32 = 0;

/// Vanilla `Inventory.clearOrCountMatchingItems`: the inventory, the 2x2 crafting grid, then the
/// stack on the cursor.
fn clear_player(target: &Player, item: &ItemPredicate, max: i32) -> i32 {
    let inventory = target.inventory();
    let mut count: i32 = 0;
    let mut max: i32 = max;
    let mut is_done: bool = false;

    {
        let mut main_inv = inventory
            .main_inventory
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for slot in main_inv.iter_mut() {
            test_and_clear(&mut count, &mut max, item, slot, &mut is_done);
            if is_done {
                return count;
            }
        }
    }

    {
        let mut entity_equipment_lock = inventory
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // In the order of the vanilla slots 36 to 40.
        for slot in [
            EquipmentSlot::FEET,
            EquipmentSlot::LEGS,
            EquipmentSlot::CHEST,
            EquipmentSlot::HEAD,
            EquipmentSlot::OFF_HAND,
        ] {
            if let Some(stack) = entity_equipment_lock.equipment.get_mut(&slot) {
                test_and_clear(&mut count, &mut max, item, stack, &mut is_done);
                if is_done {
                    return count;
                }
            }
        }
    }

    let craft_slots: Vec<_> = {
        let handler = target
            .player_screen_handler
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (1..=4).map(|slot| handler.get_slot(slot)).collect()
    };
    for slot in craft_slots {
        let mut stack = slot.get_cloned_stack();
        let before = stack.item_count;
        test_and_clear(&mut count, &mut max, item, &mut stack, &mut is_done);
        if stack.item_count != before {
            slot.set_stack(stack);
        }
        if is_done {
            return count;
        }
    }

    let menu = target
        .current_screen_handler
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let cursor_stack = menu
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_behaviour()
        .cursor_stack
        .clone();
    let mut carried = cursor_stack
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    test_and_clear(&mut count, &mut max, item, &mut carried, &mut is_done);
    drop(carried);

    count
}

fn test_and_clear(
    count: &mut i32,
    max: &mut i32,
    item: &ItemPredicate,
    slot_lock: &mut ItemStack,
    is_done: &mut bool,
) {
    if item.test(slot_lock) {
        let item_count = slot_lock.item_count as i32;
        if *max == MAX_NO_CLEAR_BUT_SIMULATE {
            *count += item_count;
        } else if *max == MAX_NO_UPPER_LIMIT {
            *count += item_count;
            *slot_lock = ItemStack::EMPTY.clone();
        } else {
            let taken = i32::min(*max, item_count);
            *count += taken;
            if taken == item_count {
                *slot_lock = ItemStack::EMPTY.clone();
            } else {
                slot_lock.decrement(taken as u8);
            }
            *max -= taken;
            *is_done = *max == 0;
        }
    }
}

fn clear_inventory(
    source: &CommandSource,
    players: &[Arc<Player>],
    predicate: &ItemPredicate,
    max_count: i32,
) -> Result<i32, CommandSyntaxError> {
    let mut total_count = 0;
    let mut changed_players = Vec::new();

    for player in players {
        let count = clear_player(player, predicate, max_count);
        total_count += count;
        if count != 0 {
            changed_players.push(player);
        }
    }

    if total_count == 0 {
        return Err(if let [player] = players {
            ERROR_SINGLE.create_without_context(player.get_display_name())
        } else {
            ERROR_MULTIPLE.create_without_context(TextComponent::text(players.len().to_string()))
        });
    }

    // Vanilla `CommandResponseTracker`: only players with matching items are named or counted.
    let (key, target) = if let [player] = changed_players[..] {
        let key = if max_count == 0 {
            translation::java::COMMANDS_CLEAR_TEST_SINGLE
        } else {
            translation::java::COMMANDS_CLEAR_SUCCESS_SINGLE
        };
        (key, player.get_display_name())
    } else {
        let key = if max_count == 0 {
            translation::java::COMMANDS_CLEAR_TEST_MULTIPLE
        } else {
            translation::java::COMMANDS_CLEAR_SUCCESS_MULTIPLE
        };
        (key, TextComponent::text(changed_players.len().to_string()))
    };
    source.send_feedback(
        TextComponent::translate_cross(
            key,
            key,
            [TextComponent::text(total_count.to_string()), target],
        ),
        true,
    );

    Ok(total_count)
}

#[derive(Clone, Copy)]
enum ClearStep {
    CallerOnly,
    TargetsOnly,
    WithItem,
    WithMaxCount,
}

struct ClearExecutor {
    step: ClearStep,
}

impl CommandExecutor for ClearExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        match self.step {
            ClearStep::CallerOnly => {
                let player = context
                    .source
                    .output
                    .as_player()
                    .ok_or_else(|| ERROR_NOT_PLAYER.create_without_context())?;
                clear_inventory(
                    &context.source,
                    std::slice::from_ref(&player),
                    &ItemPredicate::any(),
                    -1,
                )
            }
            ClearStep::TargetsOnly => {
                let targets = EntityArgumentType::get_players(context, "targets")?;
                clear_inventory(&context.source, &targets, &ItemPredicate::any(), -1)
            }
            ClearStep::WithItem => {
                let targets = EntityArgumentType::get_players(context, "targets")?;
                let item = ItemPredicateArgumentType::get(context, "item")?;
                clear_inventory(&context.source, &targets, &item, -1)
            }
            ClearStep::WithMaxCount => {
                let targets = EntityArgumentType::get_players(context, "targets")?;
                let item = ItemPredicateArgumentType::get(context, "item")?;
                let max_count = IntegerArgumentType::get(context, "maxCount")?;
                clear_inventory(&context.source, &targets, &item, max_count)
            }
        }
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    dispatcher.register(
        command("clear", DESCRIPTION)
            .requires(PERMISSION)
            .executes(ClearExecutor {
                step: ClearStep::CallerOnly,
            })
            .then(
                argument("targets", EntityArgumentType::Players)
                    .executes(ClearExecutor {
                        step: ClearStep::TargetsOnly,
                    })
                    .then(
                        argument("item", ItemPredicateArgumentType)
                            .executes(ClearExecutor {
                                step: ClearStep::WithItem,
                            })
                            .then(
                                argument("maxCount", IntegerArgumentType::with_min(0)).executes(
                                    ClearExecutor {
                                        step: ClearStep::WithMaxCount,
                                    },
                                ),
                            ),
                    ),
            ),
    );
}
