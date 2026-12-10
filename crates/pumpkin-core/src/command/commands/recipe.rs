use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::registry_id::RegistryIdArgumentType;
use crate::command::argument_types::resource_or_tag::ERROR_UNKNOWN_RESOURCE;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::command::suggestion::provider::{SuggestionProvider, SuggestionProviderResult};
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use crate::entity::EntityBase;
use crate::entity::player::Player;
use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use std::sync::Arc;

const DESCRIPTION: &str = "Gives or takes player recipes.";
const PERMISSION: &str = "minecraft:command.recipe";

static ERROR_GIVE_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_RECIPE_GIVE_FAILED,
    "No new recipes were learned",
);
static ERROR_TAKE_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_RECIPE_TAKE_FAILED,
    "No recipes could be forgotten",
);

/// Suggests the learnable recipes (vanilla `LEARNABLE_RECIPE`: not special).
struct RecipeSuggestionProvider;

impl SuggestionProvider for RecipeSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        if let Some(server) = &context.source.server {
            let index = server.recipe_manager.book_index();
            for id in index.learnable() {
                builder = builder.suggest(id.to_string());
            }
        }
        builder.build()
    }
}

/// The recipes a command acts on: every learnable recipe for `*`, else the named one, which
/// must exist and not be special.
fn target_recipes(context: &CommandContext, all: bool) -> Result<Vec<String>, CommandSyntaxError> {
    let recipe = if all {
        None
    } else {
        Some(context.get_argument::<Identifier>("recipe")?.to_string())
    };
    let not_found = || {
        ERROR_UNKNOWN_RESOURCE.create_without_context(
            TextComponent::text(recipe.clone().unwrap_or_default()),
            TextComponent::text("minecraft:recipe"),
        )
    };
    let server = context.source.server.as_ref().ok_or_else(not_found)?;
    let index = server.recipe_manager.book_index();
    match &recipe {
        None => Ok(index.learnable().map(ToString::to_string).collect()),
        Some(name) => {
            let id = index.resolve_id(name).ok_or_else(not_found)?;
            if index.get(id).is_some_and(|info| info.special) {
                return Err(not_found());
            }
            Ok(vec![id.to_string()])
        }
    }
}

/// Vanilla `CommandResponseTracker` with `NON_ZERO` elements: fails when no player changed,
/// names the player when exactly one did, and returns the summed counts.
fn send_feedback(
    context: &CommandContext,
    results: &[(Arc<Player>, i32)],
    single_key: &'static str,
    multiple_key: &'static str,
    error: &'static CommandErrorType<0>,
) -> CommandExecutorResult {
    let total: i32 = results.iter().map(|(_, count)| *count).sum();
    let changed: Vec<&Arc<Player>> = results
        .iter()
        .filter(|(_, count)| *count != 0)
        .map(|(player, _)| player)
        .collect();
    if changed.is_empty() {
        return Err(error.create_without_context());
    }
    let msg = if let [player] = changed.as_slice() {
        TextComponent::translate_cross(
            single_key,
            single_key,
            [
                TextComponent::text(total.to_string()),
                player.get_display_name(),
            ],
        )
    } else {
        TextComponent::translate_cross(
            multiple_key,
            multiple_key,
            [
                TextComponent::text(total.to_string()),
                TextComponent::text(changed.len().to_string()),
            ],
        )
    };
    context.source.send_feedback(msg, true);
    Ok(total)
}

struct RecipeGiveExecutor {
    all: bool,
}

impl CommandExecutor for RecipeGiveExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let targets = EntityArgumentType::get_players(context, "targets")?;
        let recipes = target_recipes(context, self.all)?;
        let ids: Vec<&str> = recipes.iter().map(String::as_str).collect();
        let results: Vec<(Arc<Player>, i32)> = targets
            .iter()
            .map(|player| (player.clone(), player.award_recipes_by_id(&ids)))
            .collect();
        send_feedback(
            context,
            &results,
            translation::java::COMMANDS_RECIPE_GIVE_SUCCESS_SINGLE,
            translation::java::COMMANDS_RECIPE_GIVE_SUCCESS_MULTIPLE,
            &ERROR_GIVE_FAILED,
        )
    }
}

struct RecipeTakeExecutor {
    all: bool,
}

impl CommandExecutor for RecipeTakeExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let targets = EntityArgumentType::get_players(context, "targets")?;
        let recipes = target_recipes(context, self.all)?;
        let ids: Vec<&str> = recipes.iter().map(String::as_str).collect();
        let results: Vec<(Arc<Player>, i32)> = targets
            .iter()
            .map(|player| (player.clone(), player.reset_recipes_by_id(&ids)))
            .collect();
        send_feedback(
            context,
            &results,
            translation::java::COMMANDS_RECIPE_TAKE_SUCCESS_SINGLE,
            translation::java::COMMANDS_RECIPE_TAKE_SUCCESS_MULTIPLE,
            &ERROR_TAKE_FAILED,
        )
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let builder = command("recipe", DESCRIPTION)
        .requires(PERMISSION)
        .then(
            literal("give").then(
                argument("targets", EntityArgumentType::Players)
                    .then(
                        argument(
                            "recipe",
                            RegistryIdArgumentType::resource_key(Identifier::vanilla_static(
                                "recipe",
                            )),
                        )
                        .suggests(RecipeSuggestionProvider)
                        .executes(RecipeGiveExecutor { all: false }),
                    )
                    .then(literal("*").executes(RecipeGiveExecutor { all: true })),
            ),
        )
        .then(
            literal("take").then(
                argument("targets", EntityArgumentType::Players)
                    .then(
                        argument(
                            "recipe",
                            RegistryIdArgumentType::resource_key(Identifier::vanilla_static(
                                "recipe",
                            )),
                        )
                        .suggests(RecipeSuggestionProvider)
                        .executes(RecipeTakeExecutor { all: false }),
                    )
                    .then(literal("*").executes(RecipeTakeExecutor { all: true })),
            ),
        );

    dispatcher.register(builder);
}
