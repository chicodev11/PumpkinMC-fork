use pumpkin_data::effect::StatusEffect;
use pumpkin_data::potion::Effect;
use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::argument_type::ArgumentType;
use crate::command::argument_types::core::bool::BoolArgumentType;
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::resource::MOB_EFFECT_ARGUMENT;
use crate::command::argument_types::resource_or_tag::{
    ERROR_UNKNOWN_TAG, MOB_EFFECT_REGISTRY, ResourceOrTag, ResourceOrTagArgument,
};
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::command::suggestion::provider::{SuggestionProvider, SuggestionProviderResult};
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use crate::entity::EntityBase;

const DESCRIPTION: &str = "Adds or removes the status effects of players and other entities.";
const PERMISSION: &str = "minecraft:command.effect";

const ERROR_GIVE_FAILED: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_EFFECT_GIVE_FAILED_SINGLE,
    translation::java::COMMANDS_EFFECT_GIVE_FAILED_SINGLE,
);

const ERROR_GIVE_FAILED_MULTIPLE: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_EFFECT_GIVE_FAILED_MULTIPLE,
    translation::java::COMMANDS_EFFECT_GIVE_FAILED_MULTIPLE,
);

const ERROR_CLEAR_EVERYTHING_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_EFFECT_CLEAR_EVERYTHING_FAILED,
    translation::java::COMMANDS_EFFECT_CLEAR_EVERYTHING_FAILED,
);

const ERROR_CLEAR_SPECIFIC_FAILED: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_FAILED_SINGLE,
    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_FAILED_SINGLE,
);

const ERROR_CLEAR_SPECIFIC_FAILED_MULTIPLE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_FAILED_MULTIPLE,
    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_FAILED_MULTIPLE,
);

const ERROR_NO_EFFECTS: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_EFFECT_NO_EFFECTS,
    translation::java::COMMANDS_EFFECT_NO_EFFECTS,
);

/// The effects named by the `effect` argument: one effect or those of a datapack tag.
fn get_effects(context: &CommandContext) -> Result<Vec<&'static StatusEffect>, CommandSyntaxError> {
    let find = |name: &str| {
        StatusEffect::from_name(name.strip_prefix("minecraft:").unwrap_or(name))
            .or_else(|| StatusEffect::from_minecraft_name(name))
    };
    let effects: Vec<_> = match context.get_argument::<ResourceOrTag>("effect")? {
        ResourceOrTag::Resource(id) => find(&id.to_string()).into_iter().collect(),
        ResourceOrTag::Tag(id) => context
            .server()
            .datapack_manager
            .get_tag_values("mob_effect", &id.to_string())
            .ok_or_else(|| {
                ERROR_UNKNOWN_TAG.create_without_context(
                    TextComponent::text(id.to_string()),
                    TextComponent::text("minecraft:mob_effect"),
                )
            })?
            .iter()
            .filter_map(|name| find(name))
            .collect(),
    };
    if effects.is_empty() {
        return Err(ERROR_NO_EFFECTS.create_without_context());
    }
    Ok(effects)
}

/// Vanilla `ResourceOrTagArgument.listSuggestions`: the tags and then the effects. The tags
/// only exist in datapacks, so the client has to ask for them.
struct EffectSuggestions;

impl SuggestionProvider for EffectSuggestions {
    fn suggest(
        &self,
        context: &CommandContext,
        builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        let tags = context
            .server()
            .datapack_manager
            .get_tags_for_category("mob_effect");
        MOB_EFFECT_ARGUMENT.list_suggestions(
            context,
            builder.filter_and_suggest_iter(tags.into_keys().map(|tag| format!("#{tag}"))),
        )
    }
}

#[derive(Clone, Copy)]
enum Duration {
    Default,
    Specified,
    Infinite,
}

struct GiveExecutor {
    duration: Duration,
    has_amplifier: bool,
    has_hide_particles: bool,
}

impl CommandExecutor for GiveExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        // Vanilla `EffectCommands.giveEffect`: any entities; the living ones are affected.
        let targets = EntityArgumentType::get_entities(context, "targets")?;
        let effects = get_effects(context)?;

        // `computeDurationInTicks`: instant effects take the number as ticks (1 by default).
        let seconds = match self.duration {
            Duration::Default => None,
            Duration::Specified => Some(IntegerArgumentType::get(context, "seconds")?),
            Duration::Infinite => Some(-1),
        };
        let duration_ticks = |effect: &StatusEffect| match seconds {
            None if effect.instantaneous => 1,
            None => 30 * 20,
            Some(seconds) if effect.instantaneous || seconds == -1 => seconds,
            Some(seconds) => seconds * 20,
        };

        let amplifier = if self.has_amplifier {
            IntegerArgumentType::get(context, "amplifier")? as u8
        } else {
            0
        };

        let hide_particles = if self.has_hide_particles {
            BoolArgumentType::get(context, "hideParticles")?
        } else {
            false
        };

        // A target counts when `addEffect` reports that a running instance changed; the
        // message names the only such target, or counts them (`CommandResponseTracker`
        // NON_ZERO).
        let source_entity = context.source.entity.clone();
        let mut total = 0;
        let mut successes = 0;
        let mut only_success = None;
        for target in &targets {
            let Some(living) = target.get_living_entity() else {
                continue;
            };
            let mut applied = 0;
            for effect in &effects {
                if living.add_effect_with_source(
                    Effect {
                        effect_type: effect,
                        duration: duration_ticks(effect),
                        amplifier,
                        ambient: false,
                        show_particles: !hide_particles,
                        show_icon: true,
                        blend: false,
                    },
                    source_entity.as_deref(),
                ) {
                    applied += 1;
                }
            }
            if applied > 0 {
                total += applied;
                successes += 1;
                only_success = Some(target.clone());
            }
        }

        if total == 0 {
            let effect_count = TextComponent::text(effects.len().to_string());
            return Err(if let [target] = targets.as_slice() {
                ERROR_GIVE_FAILED.create_without_context(effect_count, target.get_display_name())
            } else {
                ERROR_GIVE_FAILED_MULTIPLE.create_without_context(
                    effect_count,
                    TextComponent::text(targets.len().to_string()),
                )
            });
        }
        let total_text = TextComponent::text(total.to_string());

        if successes == 1
            && let Some(target) = only_success
        {
            context.source.send_feedback(
                TextComponent::translate_cross(
                    translation::java::COMMANDS_EFFECT_GIVE_SUCCESS_SINGLE,
                    translation::java::COMMANDS_EFFECT_GIVE_SUCCESS_SINGLE,
                    [total_text, target.get_display_name()],
                ),
                true,
            );
        } else {
            context.source.send_feedback(
                TextComponent::translate_cross(
                    translation::java::COMMANDS_EFFECT_GIVE_SUCCESS_MULTIPLE,
                    translation::java::COMMANDS_EFFECT_GIVE_SUCCESS_MULTIPLE,
                    [total_text, TextComponent::text(successes.to_string())],
                ),
                true,
            );
        }

        Ok(total)
    }
}

enum ClearMode {
    SelfAll,
    TargetsAll,
    TargetsSpecific,
}

struct ClearExecutor(ClearMode);

/// Vanilla `LivingEntity.removeAllEffects` / `removeEffect` for any living target, through the
/// player's own methods for players (they also tell that player's client).
fn clear_effects(target: &dyn EntityBase, effect: Option<&'static StatusEffect>) -> bool {
    if let Some(player) = target.get_player() {
        return effect.map_or_else(
            || player.remove_all_effects(),
            |effect| player.remove_effect(effect),
        );
    }
    let Some(living) = target.get_living_entity() else {
        return false;
    };
    effect.map_or_else(
        || {
            let effects: Vec<_> = living
                .active_effects
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .keys()
                .copied()
                .collect();
            let mut removed = false;
            for effect in effects {
                removed |= living.remove_effect(effect);
            }
            removed
        },
        |effect| living.remove_effect(effect),
    )
}

impl CommandExecutor for ClearExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        // Vanilla `EffectCommands`: any entities (the source entity for plain `clear`); the
        // living ones are cleared.
        let targets = match self.0 {
            ClearMode::SelfAll => vec![context.source.entity_or_err()?],
            ClearMode::TargetsAll | ClearMode::TargetsSpecific => {
                EntityArgumentType::get_entities(context, "targets")?
            }
        };
        let effects = match self.0 {
            ClearMode::TargetsSpecific => Some(get_effects(context)?),
            ClearMode::SelfAll | ClearMode::TargetsAll => None,
        };

        // `CommandResponseTracker` NON_ZERO: the message names the only target that lost
        // something, or counts them.
        let mut total = 0;
        let mut succeeded_clears = 0;
        let mut only_success = None;
        for target in &targets {
            let removed = effects.as_ref().map_or_else(
                || i32::from(clear_effects(target.as_ref(), None)),
                |effects| {
                    effects
                        .iter()
                        .map(|effect| i32::from(clear_effects(target.as_ref(), Some(effect))))
                        .sum()
                },
            );
            if removed > 0 {
                total += removed;
                succeeded_clears += 1;
                only_success = Some(target.clone());
            }
        }

        if effects.is_none() {
            if succeeded_clears == 0 {
                return Err(ERROR_CLEAR_EVERYTHING_FAILED.create_without_context());
            }
            if succeeded_clears == 1
                && let Some(target) = only_success
            {
                context.source.send_feedback(
                    TextComponent::translate_cross(
                        translation::java::COMMANDS_EFFECT_CLEAR_EVERYTHING_SUCCESS_SINGLE,
                        translation::java::COMMANDS_EFFECT_CLEAR_EVERYTHING_SUCCESS_SINGLE,
                        [target.get_display_name()],
                    ),
                    true,
                );
            } else {
                context.source.send_feedback(
                    TextComponent::translate_cross(
                        translation::java::COMMANDS_EFFECT_CLEAR_EVERYTHING_SUCCESS_MULTIPLE,
                        translation::java::COMMANDS_EFFECT_CLEAR_EVERYTHING_SUCCESS_MULTIPLE,
                        [TextComponent::text(succeeded_clears.to_string())],
                    ),
                    true,
                );
            }
            return Ok(succeeded_clears);
        }

        if total == 0 {
            return Err(if let [target] = targets.as_slice() {
                ERROR_CLEAR_SPECIFIC_FAILED.create_without_context(target.get_display_name())
            } else {
                ERROR_CLEAR_SPECIFIC_FAILED_MULTIPLE
                    .create_without_context(TextComponent::text(targets.len().to_string()))
            });
        }
        let total_text = TextComponent::text(total.to_string());
        if succeeded_clears == 1
            && let Some(target) = only_success
        {
            context.source.send_feedback(
                TextComponent::translate_cross(
                    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_SUCCESS_SINGLE,
                    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_SUCCESS_SINGLE,
                    [total_text, target.get_display_name()],
                ),
                true,
            );
        } else {
            context.source.send_feedback(
                TextComponent::translate_cross(
                    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_SUCCESS_MULTIPLE,
                    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_SUCCESS_MULTIPLE,
                    [
                        total_text,
                        TextComponent::text(succeeded_clears.to_string()),
                    ],
                ),
                true,
            );
        }
        Ok(total)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let seconds_node = argument("seconds", IntegerArgumentType::new(1, 1_000_000))
        .executes(GiveExecutor {
            duration: Duration::Specified,
            has_amplifier: false,
            has_hide_particles: false,
        })
        .then(
            argument("amplifier", IntegerArgumentType::new(0, 255))
                .executes(GiveExecutor {
                    duration: Duration::Specified,
                    has_amplifier: true,
                    has_hide_particles: false,
                })
                .then(
                    argument("hideParticles", BoolArgumentType).executes(GiveExecutor {
                        duration: Duration::Specified,
                        has_amplifier: true,
                        has_hide_particles: true,
                    }),
                ),
        );

    let infinite_node = literal("infinite")
        .executes(GiveExecutor {
            duration: Duration::Infinite,
            has_amplifier: false,
            has_hide_particles: false,
        })
        .then(
            argument("amplifier", IntegerArgumentType::new(0, 255))
                .executes(GiveExecutor {
                    duration: Duration::Infinite,
                    has_amplifier: true,
                    has_hide_particles: false,
                })
                .then(
                    argument("hideParticles", BoolArgumentType).executes(GiveExecutor {
                        duration: Duration::Infinite,
                        has_amplifier: true,
                        has_hide_particles: true,
                    }),
                ),
        );

    let give_node = literal("give").then(
        argument("targets", EntityArgumentType::Entities).then(
            argument("effect", ResourceOrTagArgument(MOB_EFFECT_REGISTRY.clone()))
                .suggests(EffectSuggestions)
                .executes(GiveExecutor {
                    duration: Duration::Default,
                    has_amplifier: false,
                    has_hide_particles: false,
                })
                .then(seconds_node)
                .then(infinite_node),
        ),
    );

    let clear_node = literal("clear")
        .executes(ClearExecutor(ClearMode::SelfAll))
        .then(
            argument("targets", EntityArgumentType::Entities)
                .executes(ClearExecutor(ClearMode::TargetsAll))
                .then(
                    argument("effect", ResourceOrTagArgument(MOB_EFFECT_REGISTRY.clone()))
                        .suggests(EffectSuggestions)
                        .executes(ClearExecutor(ClearMode::TargetsSpecific)),
                ),
        );

    dispatcher.register(
        command("effect", DESCRIPTION)
            .requires(PERMISSION)
            .then(clear_node)
            .then(give_node),
    );
}
