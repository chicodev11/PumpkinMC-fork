use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command};
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::item::ItemStackArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::entity::EntityBase;
use crate::item::display_name::display_name;

const DESCRIPTION: &str = "Give items to player(s).";
const PERMISSION: &str = "minecraft:command.give";

const ERROR_TOO_MANY_ITEMS: CommandErrorType<2> = CommandErrorType::new(
    pumpkin_data::translation::java::COMMANDS_GIVE_FAILED_TOOMANYITEMS,
    pumpkin_data::translation::java::COMMANDS_GIVE_FAILED_TOOMANYITEMS,
);

/// Vanilla `GiveCommand`: at most 100 stacks' worth per command.
const MAX_ALLOWED_ITEMSTACKS: i32 = 100;

struct GiveExecutor {
    has_count: bool,
}

impl CommandExecutor for GiveExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let targets = EntityArgumentType::get_players(context, "targets")?;
        let parsed_stack = ItemStackArgumentType::get(context, "item")?;
        let mut prototype = parsed_stack;
        prototype.item_count = 1;

        let item_count = if self.has_count {
            IntegerArgumentType::get(context, "count")?
        } else {
            1
        };

        let max_stack = i32::from(prototype.get_max_stack_size());
        let max_count = max_stack * MAX_ALLOWED_ITEMSTACKS;
        if item_count > max_count {
            return Err(ERROR_TOO_MANY_ITEMS.create_without_context(
                TextComponent::text(max_count.to_string()),
                display_name(&prototype),
            ));
        }

        for target in &targets {
            let mut remaining = item_count;

            while remaining > 0 {
                let take = remaining.min(max_stack);
                remaining -= take;
                let mut stack = prototype.clone();
                stack.item_count = take as u8;
                let added = target.inventory().insert_stack_anywhere(&mut stack);
                if added && stack.is_empty() {
                    // Vanilla: a fake item that nobody can pick up shows what was given.
                    target
                        .spawn_dropped_item(prototype.clone())
                        .make_fake_item();
                    target.world().play_sound_fine(
                        Sound::EntityItemPickup,
                        SoundCategory::Players,
                        &target.position(),
                        0.2,
                        ((rand::random::<f32>() - rand::random::<f32>()) * 0.7 + 1.0) * 2.0,
                    );
                } else {
                    // Vanilla: the overflow drops instantly pickable, for this player only.
                    let item = target.spawn_dropped_item(stack);
                    item.set_pickup_delay(0);
                    item.set_target(Some(target.get_entity().entity_uuid));
                }
            }
        }

        let (key, target) = if let [target] = targets.as_slice() {
            (
                pumpkin_data::translation::java::COMMANDS_GIVE_SUCCESS_SINGLE,
                target.as_ref().get_display_name(),
            )
        } else {
            (
                pumpkin_data::translation::java::COMMANDS_GIVE_SUCCESS_MULTIPLE,
                TextComponent::text(targets.len().to_string()),
            )
        };
        let msg = TextComponent::translate_cross(
            key,
            pumpkin_data::translation::bedrock::COMMANDS_GIVE_SUCCESS,
            [
                TextComponent::text(item_count.to_string()),
                display_name(&prototype),
                target,
            ],
        );
        context.source.send_feedback(msg, true);

        Ok(targets.len() as i32)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    dispatcher.register(
        command("give", DESCRIPTION).requires(PERMISSION).then(
            argument("targets", EntityArgumentType::Players).then(
                argument("item", ItemStackArgumentType)
                    .executes(GiveExecutor { has_count: false })
                    .then(
                        argument("count", IntegerArgumentType::with_min(1))
                            .executes(GiveExecutor { has_count: true }),
                    ),
            ),
        ),
    );
}
