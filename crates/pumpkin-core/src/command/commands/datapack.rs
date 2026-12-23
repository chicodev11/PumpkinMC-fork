use std::fs;

use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::color::NamedColor;
use pumpkin_util::text::hover::HoverEvent;
use tracing::error;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::component::ComponentArgumentType;
use crate::command::argument_types::core::string::StringArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::command::suggestion::provider::{SuggestionProvider, SuggestionProviderResult};
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use crate::data::datapack::{DATA_PACK_FORMAT, DatapackManager};
use crate::server::Server;

const DESCRIPTION: &str = "Controls loaded data packs.";
const PERMISSION: &str = "minecraft:command.datapack";
/// `/datapack create` writes to the server's disk, so vanilla keeps it for owners.
const PERMISSION_CREATE: &str = "minecraft:command.datapack.create";

static ERROR_UNKNOWN_DATAPACK: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DATAPACK_UNKNOWN,
    translation::java::COMMANDS_DATAPACK_UNKNOWN,
);

static ERROR_ENABLE_FAILED: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DATAPACK_ENABLE_FAILED,
    translation::java::COMMANDS_DATAPACK_ENABLE_FAILED,
);

static ERROR_ENABLE_NO_FLAGS: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_DATAPACK_ENABLE_FAILED_NO_FLAGS,
    translation::java::COMMANDS_DATAPACK_ENABLE_FAILED_NO_FLAGS,
);

static ERROR_DISABLE_FAILED: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DATAPACK_DISABLE_FAILED,
    translation::java::COMMANDS_DATAPACK_DISABLE_FAILED,
);

static ERROR_DISABLE_FEATURE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DATAPACK_DISABLE_FAILED_FEATURE,
    translation::java::COMMANDS_DATAPACK_DISABLE_FAILED_FEATURE,
);

static ERROR_CREATE_ALREADY_EXISTS: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DATAPACK_CREATE_ALREADY_EXISTS,
    translation::java::COMMANDS_DATAPACK_CREATE_ALREADY_EXISTS,
);

static ERROR_CREATE_INVALID_NAME: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DATAPACK_CREATE_INVALID_NAME,
    translation::java::COMMANDS_DATAPACK_CREATE_INVALID_NAME,
);

static ERROR_CREATE_INVALID_FULL_NAME: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DATAPACK_CREATE_INVALID_FULL_NAME,
    translation::java::COMMANDS_DATAPACK_CREATE_INVALID_FULL_NAME,
);

static ERROR_CREATE_IO_FAILURE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_DATAPACK_CREATE_IO_FAILURE,
    translation::java::COMMANDS_DATAPACK_CREATE_IO_FAILURE,
);

fn get_enabled_packs(server: &Server) -> Vec<String> {
    DatapackManager::get_enabled_packs(server)
}

fn get_available_packs(server: &Server) -> Vec<String> {
    DatapackManager::get_available_packs(server)
}

fn find_pack_name(server: &Server, input: &str) -> Option<String> {
    DatapackManager::find_pack_name(server, input)
}

/// Vanilla `DataPackCommand.getPack` after the enabled check: a feature pack can't be disabled,
/// and no pack whose flags this world doesn't have is accepted.
fn check_flags(server: &Server, pack: &str, enabling: bool) -> Result<(), CommandSyntaxError> {
    if !enabling && DatapackManager::is_feature_pack(pack) {
        return Err(
            ERROR_DISABLE_FEATURE.create_without_context(TextComponent::text(pack.to_owned()))
        );
    }
    let missing = match DatapackManager::missing_features(server, pack) {
        Some(missing) => missing,
        // An enabled pack that became unreadable requests nothing, so it stays removable.
        None if !enabling => Vec::new(),
        // Vanilla doesn't know a pack it can't read.
        None => {
            return Err(
                ERROR_UNKNOWN_DATAPACK.create_without_context(TextComponent::text(pack.to_owned()))
            );
        }
    };
    if missing.is_empty() {
        return Ok(());
    }
    Err(ERROR_ENABLE_NO_FLAGS.create_without_context_args_slice(&[
        TextComponent::text(pack.to_owned()),
        TextComponent::text(missing.join(", ")),
    ]))
}

/// Vanilla `PackLocationInfo.createChatLink`.
fn format_pack(server: &Server, name: &str, enabled: bool) -> TextComponent {
    // A pack that became unreadable only has its id.
    let (title, description) = DatapackManager::get_pack_info(server, name).map_or_else(
        || (name.to_string(), String::new()),
        |info| (info.name, info.description),
    );
    pack_link(name, title, description, enabled)
}

fn pack_link(name: &str, title: String, description: String, enabled: bool) -> TextComponent {
    TextComponent::text(name.to_string())
        .wrap_in_square_brackets()
        .color_named(if enabled {
            NamedColor::Green
        } else {
            NamedColor::Red
        })
        .insertion(escape_if_required(name))
        .hover_event(HoverEvent::show_text(
            TextComponent::text(title)
                .add_child(TextComponent::text("\n"))
                .add_child(TextComponent::text(description)),
        ))
}

/// Brigadier `StringArgumentType.escapeIfRequired`.
fn escape_if_required(input: &str) -> String {
    if input
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+'))
    {
        return input.to_string();
    }
    format!("\"{}\"", input.replace('\\', "\\\\").replace('"', "\\\""))
}

struct AvailablePackSuggestionProvider;

impl SuggestionProvider for AvailablePackSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        let server = context.server();
        for pack in get_available_packs(server) {
            builder = builder.suggest(escape_if_required(&pack));
            if let Some(short) = pack.strip_prefix("file/") {
                if short.contains(' ') {
                    builder = builder.suggest(format!("\"{short}\""));
                } else {
                    builder = builder.suggest(short.to_string());
                }
            }
        }
        builder.build()
    }
}

struct EnabledPackSuggestionProvider;

impl SuggestionProvider for EnabledPackSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        let server = context.server();
        for pack in get_enabled_packs(server) {
            builder = builder.suggest(escape_if_required(&pack));
            if let Some(short) = pack.strip_prefix("file/") {
                if short.contains(' ') {
                    builder = builder.suggest(format!("\"{short}\""));
                } else {
                    builder = builder.suggest(short.to_string());
                }
            }
        }
        builder.build()
    }
}

#[derive(Clone, Copy)]
enum ListFilter {
    All,
    Available,
    Enabled,
}

struct DatapackListExecutor(ListFilter);

impl CommandExecutor for DatapackListExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let server = context.server();
        let enabled = get_enabled_packs(server);
        let available = get_available_packs(server);

        match self.0 {
            ListFilter::All => {
                send_enabled_list(context, &enabled);
                send_available_list(context, &available);
                Ok((enabled.len() + available.len()) as i32)
            }
            ListFilter::Enabled => {
                send_enabled_list(context, &enabled);
                Ok(enabled.len() as i32)
            }
            ListFilter::Available => {
                send_available_list(context, &available);
                Ok(available.len() as i32)
            }
        }
    }
}

fn send_enabled_list(context: &CommandContext<'_>, enabled: &[String]) {
    if enabled.is_empty() {
        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_DATAPACK_LIST_ENABLED_NONE,
                translation::java::COMMANDS_DATAPACK_LIST_ENABLED_NONE,
                [],
            ),
            false,
        );
    } else {
        let packs_component = TextComponent::join_with_comma(
            enabled
                .iter()
                .map(|p| format_pack(context.server(), p, true))
                .collect(),
        );
        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_DATAPACK_LIST_ENABLED_SUCCESS,
                translation::java::COMMANDS_DATAPACK_LIST_ENABLED_SUCCESS,
                [
                    TextComponent::text(enabled.len().to_string()),
                    packs_component,
                ],
            ),
            false,
        );
    }
}

fn send_available_list(context: &CommandContext<'_>, available: &[String]) {
    if available.is_empty() {
        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_DATAPACK_LIST_AVAILABLE_NONE,
                translation::java::COMMANDS_DATAPACK_LIST_AVAILABLE_NONE,
                [],
            ),
            false,
        );
    } else {
        let packs_component = TextComponent::join_with_comma(
            available
                .iter()
                .map(|p| format_pack(context.server(), p, false))
                .collect(),
        );
        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_DATAPACK_LIST_AVAILABLE_SUCCESS,
                translation::java::COMMANDS_DATAPACK_LIST_AVAILABLE_SUCCESS,
                [
                    TextComponent::text(available.len().to_string()),
                    packs_component,
                ],
            ),
            false,
        );
    }
}

#[derive(Clone, Copy)]
enum EnablePosition {
    First,
    Last,
}

struct DatapackEnableExecutor(EnablePosition);

impl CommandExecutor for DatapackEnableExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name_str = StringArgumentType::get(context, "name")?;
        let server = context.server();

        let Some(resolved_name) = find_pack_name(server, name_str) else {
            return Err(ERROR_UNKNOWN_DATAPACK
                .create_without_context(TextComponent::text(name_str.to_string())));
        };

        let enabled = get_enabled_packs(server);
        if enabled.contains(&resolved_name) {
            return Err(
                ERROR_ENABLE_FAILED.create_without_context(TextComponent::text(resolved_name))
            );
        }
        check_flags(server, &resolved_name, true)?;

        let target = resolved_name.clone();
        let pos = self.0;
        server.level_info.rcu(|level_info| {
            let mut new_info = (**level_info).clone();
            new_info.data_packs.disabled.retain(|p| p != &target);
            new_info.data_packs.enabled.retain(|p| p != &target);
            match pos {
                EnablePosition::First => {
                    new_info.data_packs.enabled.insert(0, target.clone());
                }
                EnablePosition::Last => {
                    new_info.data_packs.enabled.push(target.clone());
                }
            }
            new_info
        });

        if let Err(err) = server.save_world_info() {
            error!("Failed to save world info: {err}");
        }

        server.reload_datapacks(server);

        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_DATAPACK_MODIFY_ENABLE,
                translation::java::COMMANDS_DATAPACK_MODIFY_ENABLE,
                [format_pack(server, &resolved_name, true)],
            ),
            true,
        );

        Ok(server.level_info.load().data_packs.enabled.len() as i32)
    }
}

#[derive(Clone, Copy)]
enum BeforeOrAfter {
    Before,
    After,
}

struct DatapackEnableExistingExecutor(BeforeOrAfter);

impl CommandExecutor for DatapackEnableExistingExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name_str = StringArgumentType::get(context, "name")?;
        let existing_str = StringArgumentType::get(context, "existing")?;
        let server = context.server();

        let Some(target_pack) = find_pack_name(server, name_str) else {
            return Err(ERROR_UNKNOWN_DATAPACK
                .create_without_context(TextComponent::text(name_str.to_string())));
        };

        let enabled = get_enabled_packs(server);
        if enabled.contains(&target_pack) {
            return Err(
                ERROR_ENABLE_FAILED.create_without_context(TextComponent::text(target_pack))
            );
        }
        check_flags(server, &target_pack, true)?;

        // Vanilla resolves `existing` like a pack to disable, feature check included.
        let Some(existing_pack) = find_pack_name(server, existing_str) else {
            return Err(ERROR_UNKNOWN_DATAPACK
                .create_without_context(TextComponent::text(existing_str.to_string())));
        };
        if !enabled.contains(&existing_pack) {
            return Err(
                ERROR_DISABLE_FAILED.create_without_context(TextComponent::text(existing_pack))
            );
        }
        check_flags(server, &existing_pack, false)?;

        let target = target_pack.clone();
        let existing = existing_pack;
        let before_or_after = self.0;
        server.level_info.rcu(|level_info| {
            let mut new_info = (**level_info).clone();
            new_info.data_packs.disabled.retain(|p| p != &target);
            new_info.data_packs.enabled.retain(|p| p != &target);

            if let Some(idx) = new_info
                .data_packs
                .enabled
                .iter()
                .position(|p| p == &existing)
            {
                let insert_pos = match before_or_after {
                    BeforeOrAfter::Before => idx,
                    BeforeOrAfter::After => idx + 1,
                };
                new_info
                    .data_packs
                    .enabled
                    .insert(insert_pos, target.clone());
            } else {
                new_info.data_packs.enabled.push(target.clone());
            }
            new_info
        });

        if let Err(err) = server.save_world_info() {
            error!("Failed to save world info: {err}");
        }

        server.reload_datapacks(server);

        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_DATAPACK_MODIFY_ENABLE,
                translation::java::COMMANDS_DATAPACK_MODIFY_ENABLE,
                [format_pack(server, &target_pack, true)],
            ),
            true,
        );

        Ok(server.level_info.load().data_packs.enabled.len() as i32)
    }
}

struct DatapackDisableExecutor;

impl CommandExecutor for DatapackDisableExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name_str = StringArgumentType::get(context, "name")?;
        let server = context.server();

        let Some(target_pack) = DatapackManager::find_pack_to_disable(server, name_str) else {
            return Err(ERROR_UNKNOWN_DATAPACK
                .create_without_context(TextComponent::text(name_str.to_string())));
        };

        let enabled = get_enabled_packs(server);
        if !enabled.contains(&target_pack) {
            return Err(ERROR_DISABLE_FAILED
                .create_without_context(TextComponent::text(name_str.to_string())));
        }

        // TODO vanilla lets `vanilla` be disabled; Pumpkin always loads its embedded packs.
        if DatapackManager::is_embedded_pack(&target_pack) {
            return Err(
                ERROR_DISABLE_FAILED.create_without_context(TextComponent::text(target_pack))
            );
        }
        check_flags(server, &target_pack, false)?;

        let target = target_pack.clone();
        server.level_info.rcu(|level_info| {
            let mut new_info = (**level_info).clone();
            new_info.data_packs.enabled.retain(|p| p != &target);
            if !new_info.data_packs.disabled.contains(&target) {
                new_info.data_packs.disabled.push(target.clone());
            }
            new_info
        });

        if let Err(err) = server.save_world_info() {
            error!("Failed to save world info: {err}");
        }

        server.reload_datapacks(server);

        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_DATAPACK_MODIFY_DISABLE,
                translation::java::COMMANDS_DATAPACK_MODIFY_DISABLE,
                [format_pack(server, &target_pack, true)],
            ),
            true,
        );

        Ok(server.level_info.load().data_packs.enabled.len() as i32)
    }
}

/// Vanilla `FileUtil.isValidPathSegment`.
fn is_valid_path_segment(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_'))
}

/// Vanilla `FileUtil.isPathPartPortable`: `false` for the names Windows reserves.
fn is_path_part_portable(name: &str) -> bool {
    if name.ends_with('.') {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
    let reserved = matches!(
        stem.as_str(),
        "com" | "clock$" | "con" | "prn" | "aux" | "nul"
    ) || stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"))
        .is_some_and(|port| matches!(port.as_bytes(), [b'1'..=b'9']));
    !reserved
}

/// The `pack.mcmeta` of a new pack, for the data pack format of this server.
fn new_pack_mcmeta(description: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "pack": {
            "description": description,
            "min_format": DATA_PACK_FORMAT,
            "max_format": DATA_PACK_FORMAT
        }
    })
}

struct DatapackCreateExecutor;

impl CommandExecutor for DatapackCreateExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name_str = StringArgumentType::get(context, "id")?;
        let description = serde_json::to_value(
            crate::command::resolve_component::get_resolved_argument(context, "description", None)?,
        )
        .unwrap_or_else(|_| serde_json::Value::String(name_str.to_owned()));

        if !is_valid_path_segment(name_str) {
            return Err(ERROR_CREATE_INVALID_NAME
                .create_without_context(TextComponent::text(name_str.to_string())));
        }
        if !is_path_part_portable(name_str) {
            return Err(ERROR_CREATE_INVALID_FULL_NAME
                .create_without_context(TextComponent::text(name_str.to_string())));
        }

        let server = context.server();
        let datapacks_dir = server.basic_config.get_world_path().join("datapacks");
        let pack_dir = datapacks_dir.join(name_str);

        if pack_dir.exists() {
            return Err(ERROR_CREATE_ALREADY_EXISTS
                .create_without_context(TextComponent::text(name_str.to_string())));
        }

        let data_dir = pack_dir.join("data");
        if let Err(err) = fs::create_dir_all(&data_dir) {
            error!("Failed to create datapack directory: {err}");
            return Err(ERROR_CREATE_IO_FAILURE
                .create_without_context(TextComponent::text(name_str.to_string())));
        }

        let mcmeta_content = new_pack_mcmeta(&description);
        let mcmeta_path = pack_dir.join("pack.mcmeta");
        let mcmeta_str = match serde_json::to_string_pretty(&mcmeta_content) {
            Ok(s) => s,
            Err(err) => {
                error!("Failed to serialize pack.mcmeta: {err}");
                return Err(ERROR_CREATE_IO_FAILURE
                    .create_without_context(TextComponent::text(name_str.to_string())));
            }
        };

        if let Err(err) = fs::write(&mcmeta_path, mcmeta_str) {
            error!("Failed to write pack.mcmeta: {err}");
            return Err(ERROR_CREATE_IO_FAILURE
                .create_without_context(TextComponent::text(name_str.to_string())));
        }

        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_DATAPACK_CREATE_SUCCESS,
                translation::java::COMMANDS_DATAPACK_CREATE_SUCCESS,
                [TextComponent::text(name_str.to_string())],
            ),
            true,
        );

        Ok(1)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));
    registry.register_permission_or_panic(Permission::new(
        PERMISSION_CREATE,
        "Creates new data packs.",
        PermissionDefault::Op(PermissionLvl::Four),
    ));

    let list_builder = literal("list")
        .then(literal("available").executes(DatapackListExecutor(ListFilter::Available)))
        .then(literal("enabled").executes(DatapackListExecutor(ListFilter::Enabled)))
        .executes(DatapackListExecutor(ListFilter::All));

    let enable_builder = literal("enable").then(
        argument("name", StringArgumentType::QuotablePhrase)
            .suggests(AvailablePackSuggestionProvider)
            .then(literal("first").executes(DatapackEnableExecutor(EnablePosition::First)))
            .then(literal("last").executes(DatapackEnableExecutor(EnablePosition::Last)))
            .then(
                literal("before").then(
                    argument("existing", StringArgumentType::QuotablePhrase)
                        .suggests(EnabledPackSuggestionProvider)
                        .executes(DatapackEnableExistingExecutor(BeforeOrAfter::Before)),
                ),
            )
            .then(
                literal("after").then(
                    argument("existing", StringArgumentType::QuotablePhrase)
                        .suggests(EnabledPackSuggestionProvider)
                        .executes(DatapackEnableExistingExecutor(BeforeOrAfter::After)),
                ),
            )
            .executes(DatapackEnableExecutor(EnablePosition::Last)),
    );

    let disable_builder = literal("disable").then(
        argument("name", StringArgumentType::QuotablePhrase)
            .suggests(EnabledPackSuggestionProvider)
            .executes(DatapackDisableExecutor),
    );

    let create_builder = literal("create").requires(PERMISSION_CREATE).then(
        // `datapack create <id> <description>`: both required, as vanilla.
        argument("id", StringArgumentType::QuotablePhrase)
            .then(argument("description", ComponentArgumentType).executes(DatapackCreateExecutor)),
    );

    dispatcher.register(
        command("datapack", DESCRIPTION)
            .requires(PERMISSION)
            .then(list_builder)
            .then(enable_builder)
            .then(disable_builder)
            .then(create_builder),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_names_follow_the_vanilla_path_rules() {
        for name in ["my_pack", "test-1.0", "pack123", "a..b"] {
            assert!(is_valid_path_segment(name), "{name}");
        }
        for name in [
            "",
            ".",
            "..",
            "../hack",
            "folder/pack",
            "a\\b",
            "a b",
            "Pack",
        ] {
            assert!(!is_valid_path_segment(name), "{name}");
        }
    }

    #[test]
    fn names_reserved_by_windows_are_not_portable() {
        for name in ["con", "nul.txt", "com1", "lpt9.zip", "pack."] {
            assert!(!is_path_part_portable(name), "{name}");
        }
        for name in ["console", "com0", "com10", "lpt", "my.con"] {
            assert!(is_path_part_portable(name), "{name}");
        }
    }

    #[test]
    fn format_pack_brackets() {
        let formatted = pack_link("vanilla", "vanilla".into(), String::new(), true);
        assert!(formatted.to_pretty_console().contains("[vanilla]"));
    }

    #[test]
    fn pack_mcmeta_json_structure() {
        let mcmeta = new_pack_mcmeta(&"Test description".into());
        let pack = &mcmeta["pack"];
        assert_eq!(pack["description"], "Test description");
        assert_eq!(pack["min_format"], DATA_PACK_FORMAT);
        assert_eq!(pack["max_format"], DATA_PACK_FORMAT);
        // Only packs that also support formats before 82 may carry it.
        assert!(pack.get("pack_format").is_none());
    }
}
