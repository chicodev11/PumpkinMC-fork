use pumpkin_data::effect::StatusEffect;
use pumpkin_data::potion::Effect;
use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::core::bool::BoolArgumentType;
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::resource::{MOB_EFFECT_ARGUMENT, ResourceArgument};
use crate::command::context::command_context::CommandContext;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::entity::EntityBase;

const DESCRIPTION: &str = "Adds or removes the status effects of players and other entities.";
const PERMISSION: &str = "minecraft:command.effect";

const ERROR_GIVE_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_EFFECT_GIVE_FAILED,
    translation::java::COMMANDS_EFFECT_GIVE_FAILED,
);

const ERROR_CLEAR_EVERYTHING_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_EFFECT_CLEAR_EVERYTHING_FAILED,
    translation::java::COMMANDS_EFFECT_CLEAR_EVERYTHING_FAILED,
);

const ERROR_CLEAR_SPECIFIC_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_FAILED,
    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_FAILED,
);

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
        let effect = ResourceArgument::get_mob_effect(context, "effect")?;

        // `computeDurationInTicks`: instant effects take the number as ticks (1 by default).
        let duration_ticks = match self.duration {
            Duration::Default if effect.instantaneous => 1,
            Duration::Default => 30 * 20,
            Duration::Specified if effect.instantaneous => {
                IntegerArgumentType::get(context, "seconds")?
            }
            Duration::Specified => IntegerArgumentType::get(context, "seconds")? * 20,
            Duration::Infinite => -1,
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

        // A target counts when `addEffect` reports that its running instance changed; the
        // message names the only such target, or counts them (`CommandResponseTracker`
        // NON_ZERO).
        let source_entity = context.source.entity.clone();
        let mut successes = 0;
        let mut only_success = None;
        for target in &targets {
            let Some(living) = target.get_living_entity() else {
                continue;
            };
            let applied = living.add_effect_with_source(
                Effect {
                    effect_type: effect,
                    duration: duration_ticks,
                    amplifier,
                    ambient: false,
                    show_particles: !hide_particles,
                    show_icon: true,
                    blend: false,
                },
                source_entity.as_deref(),
            );
            if applied {
                successes += 1;
                only_success = Some(target.clone());
            }
        }

        let translation_name = TextComponent::translate_cross(
            effect.translation_key.to_string(),
            effect.translation_key.to_string(),
            [],
        );

        if successes == 0 {
            return Err(ERROR_GIVE_FAILED.create_without_context());
        }

        if successes == 1
            && let Some(target) = only_success
        {
            context.source.send_feedback(
                TextComponent::translate_cross(
                    translation::java::COMMANDS_EFFECT_GIVE_SUCCESS_SINGLE,
                    translation::java::COMMANDS_EFFECT_GIVE_SUCCESS_SINGLE,
                    [translation_name, target.get_display_name()],
                ),
                true,
            );
        } else {
            context.source.send_feedback(
                TextComponent::translate_cross(
                    translation::java::COMMANDS_EFFECT_GIVE_SUCCESS_MULTIPLE,
                    translation::java::COMMANDS_EFFECT_GIVE_SUCCESS_MULTIPLE,
                    [translation_name, TextComponent::text(successes.to_string())],
                ),
                true,
            );
        }

        Ok(successes)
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
        let effect = match self.0 {
            ClearMode::TargetsSpecific => {
                Some(ResourceArgument::get_mob_effect(context, "effect")?)
            }
            ClearMode::SelfAll | ClearMode::TargetsAll => None,
        };

        // `CommandResponseTracker` NON_ZERO: the message names the only target that lost
        // something, or counts them.
        let mut succeeded_clears = 0;
        let mut only_success = None;
        for target in &targets {
            if clear_effects(target.as_ref(), effect) {
                succeeded_clears += 1;
                only_success = Some(target.clone());
            }
        }

        let Some(effect) = effect else {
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
        };

        if succeeded_clears == 0 {
            return Err(ERROR_CLEAR_SPECIFIC_FAILED.create_without_context());
        }
        let effect_name =
            TextComponent::translate_cross(effect.translation_key, effect.translation_key, []);
        if succeeded_clears == 1
            && let Some(target) = only_success
        {
            context.source.send_feedback(
                TextComponent::translate_cross(
                    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_SUCCESS_SINGLE,
                    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_SUCCESS_SINGLE,
                    [effect_name, target.get_display_name()],
                ),
                true,
            );
        } else {
            context.source.send_feedback(
                TextComponent::translate_cross(
                    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_SUCCESS_MULTIPLE,
                    translation::java::COMMANDS_EFFECT_CLEAR_SPECIFIC_SUCCESS_MULTIPLE,
                    [
                        effect_name,
                        TextComponent::text(succeeded_clears.to_string()),
                    ],
                ),
                true,
            );
        }
        Ok(succeeded_clears)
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
            argument("effect", MOB_EFFECT_ARGUMENT.clone())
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
                    argument("effect", MOB_EFFECT_ARGUMENT.clone())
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
