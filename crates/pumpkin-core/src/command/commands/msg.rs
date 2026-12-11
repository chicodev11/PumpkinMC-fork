use pumpkin_data::translation;
use pumpkin_data::world::{MSG_COMMAND_INCOMING, MSG_COMMAND_OUTGOING};
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::color::NamedColor;

use crate::command::argument_builder::{ArgumentBuilder, argument, command};
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::message::MessageArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::node::Redirection;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::entity::EntityBase;
use crate::net::chat::OutgoingChatMessage;

const NAMES: [&str; 3] = ["msg", "tell", "w"];
const DESCRIPTION: &str = "Sends a private message to one or more players.";
const PERMISSION: &str = "minecraft:command.msg";

struct MsgExecutor;

impl CommandExecutor for MsgExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let targets = EntityArgumentType::get_players(context, "targets")?;
        let message = MessageArgumentType::resolve_chat_message(context, "message")?;
        let tracked = OutgoingChatMessage::create(message);

        let source = &context.source;
        let sender = source.player_or_none();
        for target in &targets {
            let target_name = target.get_display_name();
            match &sender {
                _ if source.silent => {}
                Some(player) => player.send_chat_message(
                    &tracked,
                    false,
                    (MSG_COMMAND_OUTGOING + 1).into(),
                    &source.display_name,
                    Some(&target_name),
                ),
                None => source.send_message(
                    TextComponent::translate_cross(
                        translation::java::COMMANDS_MESSAGE_DISPLAY_OUTGOING,
                        translation::bedrock::COMMANDS_MESSAGE_DISPLAY_OUTGOING,
                        [target_name, tracked.content()],
                    )
                    .color_named(NamedColor::Gray)
                    .italic(),
                ),
            }
            target.send_chat_message(
                &tracked,
                false,
                (MSG_COMMAND_INCOMING + 1).into(),
                &source.display_name,
                None,
            );
        }

        Ok(targets.len() as i32)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Zero),
    ));

    let [main, aliases @ ..] = NAMES;
    let msg = dispatcher.register(
        command(main, DESCRIPTION).requires(PERMISSION).then(
            argument("targets", EntityArgumentType::Players)
                .then(argument("message", MessageArgumentType).executes(MsgExecutor)),
        ),
    );
    // `tell` and `w` redirect to `msg`, as in vanilla's `MsgCommand`.
    for alias in aliases {
        dispatcher.register(
            command(alias, DESCRIPTION)
                .requires(PERMISSION)
                .redirect(Redirection::Local(msg.into())),
        );
    }
}
