use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::dialog::{DialogArg, DialogArgumentType};
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::resource_or_id::ERROR_NO_SUCH_ELEMENT;
use crate::command::context::command_context::CommandContext;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::entity::EntityBase;
use crate::entity::player::Player;
use crate::plugin::api::events::dialog::dialog_clear::DialogClearEvent;
use crate::plugin::api::events::dialog::dialog_show::DialogShowEvent;
use pumpkin_data::translation;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::IdOr;
use pumpkin_protocol::java::client::dialog::{Dialog, DialogNBT};
use pumpkin_protocol::java::client::play::{CPlayClearDialog, CPlayShowDialog};
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use std::sync::Arc;

const DESCRIPTION: &str = "Manages player dialog screens.";
const PERMISSION: &str = "minecraft:command.dialog";

const DIALOG_REGISTRY: &str = "minecraft:dialog";

const ARG_TARGETS: &str = "targets";
const ARG_DIALOG: &str = "dialog";

struct DialogClearExecutor;

impl CommandExecutor for DialogClearExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let targets = EntityArgumentType::get_players(context, ARG_TARGETS)?;

        let count = targets.len();
        let packet = CPlayClearDialog::new();
        for player in &targets {
            // Plugins see the clear like one from the API; a cancel keeps that player's dialog.
            if player
                .world()
                .cancelled_by_plugin(|| DialogClearEvent::new(player.clone()))
            {
                continue;
            }
            player.try_send_client_packet(&packet);
        }

        send_result(
            context,
            &targets,
            translation::java::COMMANDS_DIALOG_CLEAR_SINGLE,
            translation::java::COMMANDS_DIALOG_CLEAR_MULTIPLE,
        );

        Ok(count as i32)
    }
}

/// Vanilla `CommandResponseTracker.sendFeedback`: one player by name, several by count.
fn send_result(
    context: &CommandContext,
    targets: &[Arc<Player>],
    single: &'static str,
    multiple: &'static str,
) {
    let (key, target) = if let [player] = targets {
        (single, player.get_display_name())
    } else {
        (multiple, TextComponent::text(targets.len().to_string()))
    };
    context
        .source
        .send_feedback(TextComponent::translate_cross(key, key, [target]), true);
}

/// The definition of a registry dialog, for the plugin event. Empty when the server only knows
/// its id.
fn registry_dialog_nbt(context: &CommandContext, id: &str) -> NbtCompound {
    context
        .source
        .server()
        .datapack_manager
        .get_dynamic_registry_entry_data(DIALOG_REGISTRY, id)
        .and_then(|data| {
            let mut cursor = std::io::Cursor::new(&data[..]);
            let mut reader = pumpkin_nbt::deserializer::NbtReadHelperJava::new(&mut cursor);
            pumpkin_nbt::Nbt::read_unnamed(&mut reader)
                .ok()
                .map(|nbt| nbt.root_tag)
        })
        .unwrap_or_default()
}

struct DialogShowExecutor;

impl CommandExecutor for DialogShowExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let targets = EntityArgumentType::get_players(context, ARG_TARGETS)?;
        let dialog_arg = DialogArgumentType::get(context, ARG_DIALOG)?;

        let (dialog, summary) = match dialog_arg {
            DialogArg::Nbt(compound) => (
                IdOr::Value(DialogNBT::from_nbt(compound)),
                Dialog::summary_from_nbt(compound),
            ),
            // Vanilla `DialogArgument`: the client knows registry dialogs by their id.
            DialogArg::Id(id) => {
                let id = id.to_string();
                let raw_id = context
                    .source
                    .server()
                    .datapack_manager
                    .get_dynamic_registry_raw_id(DIALOG_REGISTRY, &id)
                    .and_then(|raw_id| u16::try_from(raw_id).ok())
                    .ok_or_else(|| {
                        ERROR_NO_SUCH_ELEMENT.create_without_context(
                            TextComponent::text(id.clone()),
                            TextComponent::text(DIALOG_REGISTRY),
                        )
                    })?;
                let summary = Dialog::summary_from_nbt(&registry_dialog_nbt(context, &id));
                (IdOr::Id(raw_id), summary)
            }
        };
        let packet = CPlayShowDialog::new(dialog);

        for player in &targets {
            // The event carries a summary; the client gets the dialog as written.
            if player
                .world()
                .cancelled_by_plugin(|| DialogShowEvent::new(player.clone(), summary.clone()))
            {
                continue;
            }
            player.try_send_client_packet(&packet);
        }

        send_result(
            context,
            &targets,
            translation::java::COMMANDS_DIALOG_SHOW_SINGLE,
            translation::java::COMMANDS_DIALOG_SHOW_MULTIPLE,
        );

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
        command("dialog", DESCRIPTION)
            .requires(PERMISSION)
            .then(literal("clear").then(
                argument(ARG_TARGETS, EntityArgumentType::Players).executes(DialogClearExecutor),
            ))
            .then(
                literal("show").then(
                    argument(ARG_TARGETS, EntityArgumentType::Players).then(
                        argument(ARG_DIALOG, DialogArgumentType).executes(DialogShowExecutor),
                    ),
                ),
            ),
    );
}
