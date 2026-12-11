use crate::command::argument_builder::{ArgumentBuilder, command};
use crate::command::context::command_context::CommandContext;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::data::datapack::DATA_PACK_FORMAT;
use pumpkin_data::packet::CURRENT_MC_VERSION;
use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use pumpkin_world::{CURRENT_MC_DATA_VERSION, CURRENT_MC_VERSION as VERSION_ID};

const DESCRIPTION: &str = "Displays the server's game version.";
const PERMISSION: &str = "minecraft:command.version";

/// The rest of the 26.4 `version.json` that `WorldVersion` reports.
const SERIES: &str = "main";
const RESOURCE_PACK_FORMAT: &str = "104.0";
const DATA_PACK_FORMAT_MINOR: u32 = 0;
/// `Date.toString` of the build time (2026-12-08T09:53:28Z) on a JVM running in UTC.
const BUILD_TIME: &str = "Tue Dec 08 09:53:28 UTC 2026";
const STABLE: bool = true;

fn line(key: &'static str, args: Vec<TextComponent>) -> TextComponent {
    TextComponent::translate_cross(key, key, args)
}

struct VersionCommandExecutor;

impl CommandExecutor for VersionCommandExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let source = &context.source;
        let protocol = CURRENT_MC_VERSION.protocol_version();
        // Vanilla `VersionCommand.dumpVersion`, after the header.
        let lines = [
            line(translation::java::COMMANDS_VERSION_HEADER, vec![]),
            line(
                translation::java::COMMANDS_VERSION_ID,
                vec![TextComponent::text(VERSION_ID)],
            ),
            line(
                translation::java::COMMANDS_VERSION_NAME,
                vec![TextComponent::text(VERSION_ID)],
            ),
            line(
                translation::java::COMMANDS_VERSION_DATA,
                vec![TextComponent::text(CURRENT_MC_DATA_VERSION.to_string())],
            ),
            line(
                translation::java::COMMANDS_VERSION_SERIES,
                vec![TextComponent::text(SERIES)],
            ),
            line(
                translation::java::COMMANDS_VERSION_PROTOCOL,
                vec![
                    TextComponent::text(protocol.to_string()),
                    TextComponent::text(format!("0x{protocol:x}")),
                ],
            ),
            line(
                translation::java::COMMANDS_VERSION_BUILD_TIME,
                vec![TextComponent::text(BUILD_TIME)],
            ),
            line(
                translation::java::COMMANDS_VERSION_PACK_RESOURCE,
                vec![TextComponent::text(RESOURCE_PACK_FORMAT)],
            ),
            line(
                translation::java::COMMANDS_VERSION_PACK_DATA,
                vec![TextComponent::text(format!(
                    "{DATA_PACK_FORMAT}.{DATA_PACK_FORMAT_MINOR}"
                ))],
            ),
            line(
                if STABLE {
                    translation::java::COMMANDS_VERSION_STABLE_YES
                } else {
                    translation::java::COMMANDS_VERSION_STABLE_NO
                },
                vec![],
            ),
        ];
        for message in lines {
            source.send_message(message);
        }
        Ok(1)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        // Vanilla: level 2 on a dedicated server (level 0 only on integrated ones).
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    dispatcher.register(
        command("version", DESCRIPTION)
            .requires(PERMISSION)
            .executes(VersionCommandExecutor),
    );
}
