use super::chat_message::is_chat_message_illegal;
#[allow(clippy::wildcard_imports)]
use super::*;
use crate::command::CommandSource;
use crate::command::argument_types::argument_type::JavaClientArgumentType;
use crate::command::context::command_source::SignedArguments;
use crate::command::node::attached::AttachedNode;
use crate::command::node::dispatcher::ParsingResult;
use crate::net::chat::SignedMessageBody;
use crate::net::chat::signing::DecodeError;
use pumpkin_util::text::color::NamedColor;
use pumpkin_util::version::JavaMinecraftVersion;

/// What a client sent to sign a command's message arguments.
pub struct CommandSignatures {
    pub timestamp: i64,
    pub salt: i64,
    /// Argument names with their signatures
    pub arguments: Vec<(String, Box<[u8]>)>,
    pub last_seen: Vec<Box<[u8]>>,
}

/// Vanilla `SignableCommand.of`: the names and texts of the command's message arguments.
/// Commands after a redirect to the root (`/execute ... run`) don't count.
fn signable_arguments(parsed: &ParsingResult<'_, CommandSource>) -> Vec<(String, String)> {
    let root = parsed.context.root;
    let mut arguments = Vec::new();
    let mut context = Some(&parsed.context);
    while let Some(current) = context {
        for node in &current.nodes {
            if let AttachedNode::Argument(argument) = &current.dispatcher.tree[node.node]
                && matches!(
                    argument.meta.argument_type.client_side_parser(),
                    JavaClientArgumentType::Message
                )
                && let Some(value) = current.arguments.get(argument.meta.name.as_ref())
            {
                arguments.push((
                    argument.meta.name.to_string(),
                    value.range.slice_from_reader(&parsed.reader).to_owned(),
                ));
            }
        }
        context = current.child.as_deref().filter(|child| child.root != root);
    }
    arguments
}

impl JavaClient {
    pub async fn handle_chat_command(
        &self,
        player: &Arc<Player>,
        server: &Arc<Server>,
        command: &SChatCommand<'_>,
    ) {
        self.run_chat_command(player, server, command.command, None)
            .await;
    }

    /// Vanilla `collectSignedArguments`, and the check of `performUnsignedChatCommand` when
    /// the client signed nothing.
    fn unpack_command_signatures(
        &self,
        player: &Arc<Player>,
        server: &Arc<Server>,
        command: &str,
        signatures: Option<CommandSignatures>,
    ) -> Result<Option<Arc<SignedArguments>>, DecodeError> {
        let dispatcher = server.command_dispatcher.load();
        let parsed = dispatcher.parse_input(command, &player.get_command_source(server));
        let expected = signable_arguments(&parsed);
        let Some(signatures) = signatures else {
            // Older clients send every command in one packet, or as chat.
            return if expected.is_empty() || self.version.load() < JavaMinecraftVersion::V_1_20_5 {
                Ok(None)
            } else {
                Err(DecodeError::InvalidCommandSignature)
            };
        };

        let mut session = player
            .chat_session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if signatures.arguments.is_empty() {
            return if expected.is_empty() {
                Ok(None)
            } else {
                Err(DecodeError::MissingProfileKey)
            };
        }
        let mut signed = SignedArguments::default();
        for (name, signature) in &signatures.arguments {
            let Some((_, value)) = expected.iter().find(|(expected, _)| expected == name) else {
                session.chain.set_broken();
                return Err(DecodeError::InvalidCommandSignature);
            };
            let body = SignedMessageBody::new(
                value.clone(),
                signatures.timestamp,
                signatures.salt,
                signatures.last_seen.clone(),
            );
            let message = session
                .chain
                .unpack(player.gameprofile.id, Some(signature), body)?;
            signed.insert(name.clone(), message);
        }
        if expected.iter().any(|(name, _)| !signed.contains_key(name)) {
            return Err(DecodeError::InvalidCommandSignature);
        }
        Ok(Some(Arc::new(signed)))
    }

    /// Runs a command; `signatures` are those of the signed command packet.
    pub async fn run_chat_command(
        &self,
        player: &Arc<Player>,
        server: &Arc<Server>,
        command: &str,
        signatures: Option<CommandSignatures>,
    ) {
        if is_chat_message_illegal(command) {
            self.kick_for_illegal_characters().await;
            return;
        }
        player.update_last_action_time();

        let signed_arguments = if server.basic_config.allow_chat_reports {
            let unsigned = signatures.is_none();
            match self.unpack_command_signatures(player, server, command, signatures) {
                Ok(arguments) => arguments,
                Err(error) if unsigned => {
                    error!(
                        "Received unsigned command packet from {}, but the command requires signable arguments: {command}",
                        player.gameprofile.name
                    );
                    player.send_system_message(
                        &TextComponent::translate_cross(
                            error.translation_key(),
                            error.translation_key(),
                            [],
                        )
                        .color_named(NamedColor::Red),
                    );
                    return;
                }
                Err(error) => {
                    Self::handle_message_decode_failure(player, error);
                    return;
                }
            }
        } else {
            None
        };

        if player.check_chat_spam(server, crate::entity::player::SpamType::Command) {
            return;
        }
        // Keep a leading slash: a client typing `//wand` (WorldEdit style) sends `/wand`, and the
        // dispatcher decides itself whether that slash belongs to the command name or is a prefix.
        let Some(command_str) =
            crate::plugin::api::events::player::player_command_preprocess::PlayerCommandPreprocessEvent::fire(
                server,
                player,
                command,
            )
            .await
        else {
            return;
        };
        send_cancellable! {{
            server;
            PlayerCommandPreprocessEvent {
                player: player.clone(),
                command: command_str.clone(),
                cancelled: false
            };

            'after: {
                let new_command = event.command;
                let mut source = player.get_command_source(server);
                // The player did not sign what a plugin wrote.
                if new_command == command {
                    source.signed_arguments = signed_arguments;
                }
                let dispatcher = server.command_dispatcher.load();
                dispatcher.handle_command(&source, &new_command);

                if server.advanced_config.commands.log_console {
                    info!(
                        "Player ({}): executed command /{}",
                        player.gameprofile.name,
                        new_command
                    );
                }
            }
        }}
    }
}
