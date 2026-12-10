use std::sync::Arc;

use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::core::float::FloatArgumentType;
use crate::command::argument_types::identifier::IdentifierArgumentType;
use crate::command::argument_types::registry_id::RegistryIdArgumentType;
use crate::command::argument_types::resource_or_tag::ERROR_UNKNOWN_RESOURCE;
use crate::command::argument_types::time::TimeArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::command::suggestion::provider::{SuggestionProvider, SuggestionProviderResult};
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use crate::world::World;
use crate::world::time::LevelTime;

const DESCRIPTION: &str = "Query or modify the world time and clocks.";
const PERMISSION: &str = "minecraft:command.time";

const ARG_CLOCK: &str = "clock";
const ARG_TIME: &str = "time";
const ARG_TIME_MARKER: &str = "timemarker";
const ARG_TIMELINE: &str = "timeline";
const ARG_RATE: &str = "rate";

const ERROR_NO_DEFAULT_CLOCK: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_TIME_NO_DEFAULT_CLOCK,
    translation::java::COMMANDS_TIME_NO_DEFAULT_CLOCK,
);
const ERROR_NO_TIME_MARKER_FOUND: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_TIME_NO_TIME_MARKER_FOUND,
    translation::java::COMMANDS_TIME_NO_TIME_MARKER_FOUND,
);
const ERROR_WRONG_TIMELINE_FOR_CLOCK: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_TIME_WRONG_TIMELINE_FOR_CLOCK,
    translation::java::COMMANDS_TIME_WRONG_TIMELINE_FOR_CLOCK,
);
const ERROR_ALREADY_AT_TIME_MARKER: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_TIME_SET_ALREADY_AT_TIME_MARKER,
    translation::java::COMMANDS_TIME_SET_ALREADY_AT_TIME_MARKER,
);
const ERROR_ALREADY_AT_TIME: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_TIME_SET_ALREADY_AT_TIME,
    translation::java::COMMANDS_TIME_SET_ALREADY_AT_TIME,
);
const ERROR_ALREADY_PAUSED: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_TIME_PAUSE_ALREADY_PAUSED,
    translation::java::COMMANDS_TIME_PAUSE_ALREADY_PAUSED,
);
const ERROR_ALREADY_RUNNING: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_TIME_PAUSE_ALREADY_RUNNING,
    translation::java::COMMANDS_TIME_PAUSE_ALREADY_RUNNING,
);
const ERROR_ALREADY_SAME_RATE: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_TIME_RATE_ALREADY_SAME,
    translation::java::COMMANDS_TIME_RATE_ALREADY_SAME,
);

const OVERWORLD_CLOCK: &str = "minecraft:overworld";
const THE_END_CLOCK: &str = "minecraft:the_end";

/// A vanilla `timeline` entry; its tracks are not needed here.
struct Timeline {
    id: &'static str,
    clock: &'static str,
    period_ticks: Option<i64>,
}

const TIMELINES: [Timeline; 4] = [
    Timeline {
        id: "minecraft:day",
        clock: OVERWORLD_CLOCK,
        period_ticks: Some(24000),
    },
    Timeline {
        id: "minecraft:early_game",
        clock: OVERWORLD_CLOCK,
        period_ticks: None,
    },
    Timeline {
        id: "minecraft:moon",
        clock: OVERWORLD_CLOCK,
        period_ticks: Some(192_000),
    },
    Timeline {
        id: "minecraft:villager_schedule",
        clock: OVERWORLD_CLOCK,
        period_ticks: Some(24000),
    },
];

/// The time markers of the `day` timeline as `(id, ticks, show_in_commands)`.
const DAY_MARKERS: [(&str, i64, bool); 6] = [
    ("minecraft:day", 1000, true),
    ("minecraft:noon", 6000, true),
    ("minecraft:night", 13000, true),
    ("minecraft:midnight", 18000, true),
    ("minecraft:roll_village_siege", 18000, false),
    ("minecraft:wake_up_from_sleep", 0, false),
];
const DAY_PERIOD: i64 = 24000;

/// Vanilla `ClockTimeMarker.resolveTimeToMoveTo`: the next time the marker comes up.
const fn next_marker_time(total_ticks: i64, marker_ticks: i64) -> i64 {
    let duration = marker_ticks - total_ticks % DAY_PERIOD;
    total_ticks
        + if duration > 0 {
            duration
        } else {
            DAY_PERIOD + duration
        }
}

/// Vanilla `DimensionType.defaultClock`.
fn default_clock(world: &World) -> Option<&'static str> {
    match world.dimension.minecraft_name {
        "minecraft:overworld" | "minecraft:overworld_caves" => Some(OVERWORLD_CLOCK),
        "minecraft:the_end" => Some(THE_END_CLOCK),
        _ => None,
    }
}

fn text(value: impl ToString) -> TextComponent {
    TextComponent::text(value.to_string())
}

/// The clock a command acts on and the world that keeps it. Every world has its own time here,
/// so a clock is the time of the source's world if that runs on it, else of the first one.
fn get_clock(
    context: &CommandContext,
    has_clock: bool,
) -> Result<(&'static str, Arc<World>), CommandSyntaxError> {
    let world = context.source.world();
    let default = default_clock(world);
    if !has_clock {
        return default.map(|clock| (clock, world.clone())).ok_or_else(|| {
            ERROR_NO_DEFAULT_CLOCK.create_without_context(text(world.dimension.minecraft_name))
        });
    }

    let id = IdentifierArgumentType::get(context, ARG_CLOCK)?.to_string();
    if let Some(clock) = default
        && clock == id
    {
        return Ok((clock, world.clone()));
    }
    context
        .server()
        .worlds
        .load()
        .iter()
        .find_map(|world| {
            default_clock(world)
                .filter(|clock| *clock == id)
                .map(|clock| (clock, world.clone()))
        })
        .ok_or_else(|| {
            ERROR_UNKNOWN_RESOURCE.create_without_context(text(&id), text("minecraft:world_clock"))
        })
}

fn get_timeline(
    context: &CommandContext,
    clock: &str,
) -> Result<&'static Timeline, CommandSyntaxError> {
    let id = IdentifierArgumentType::get(context, ARG_TIMELINE)?.to_string();
    let timeline = TIMELINES
        .iter()
        .find(|timeline| timeline.id == id)
        .ok_or_else(|| {
            ERROR_UNKNOWN_RESOURCE.create_without_context(text(&id), text("minecraft:timeline"))
        })?;
    if timeline.clock != clock {
        return Err(ERROR_WRONG_TIMELINE_FOR_CLOCK.create_without_context(text(&id), text(clock)));
    }
    Ok(timeline)
}

struct TimeMarkerSuggestions {
    has_clock: bool,
}

impl SuggestionProvider for TimeMarkerSuggestions {
    fn suggest(
        &self,
        context: &CommandContext,
        builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        let overworld =
            get_clock(context, self.has_clock).is_ok_and(|(clock, _)| clock == OVERWORLD_CLOCK);
        builder
            .filter_and_suggest_iter(
                DAY_MARKERS
                    .iter()
                    .filter(|(_, _, show)| overworld && *show)
                    .map(|(id, _, _)| (*id).to_string()),
            )
            .build()
    }
}

struct TimelineSuggestions {
    has_clock: bool,
}

impl SuggestionProvider for TimelineSuggestions {
    fn suggest(
        &self,
        context: &CommandContext,
        builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        let clock = get_clock(context, self.has_clock)
            .ok()
            .map(|(clock, _)| clock);
        builder
            .filter_and_suggest_iter(
                TIMELINES
                    .iter()
                    .filter(|timeline| Some(timeline.clock) == clock)
                    .map(|timeline| timeline.id.to_string()),
            )
            .build()
    }
}

#[derive(Clone, Copy)]
enum Action {
    Set,
    SetToMarker,
    Add,
    Pause,
    Resume,
    Rate,
}

#[derive(Clone, Copy)]
enum QueryMode {
    Time,
    Timeline,
    TimelineRepetition,
}

const fn wrap_time(ticks: i64) -> i32 {
    (ticks % 2_147_483_647) as i32
}

struct QueryGameTimeExecutor;

impl CommandExecutor for QueryGameTimeExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let game_time = context.source.world().get_world_age();
        context.source.send_feedback(
            pumpkin_macros::translate_cross!(
                translation::java::COMMANDS_TIME_QUERY_GAMETIME,
                translation::bedrock::COMMANDS_TIME_QUERY_GAMETIME,
                text(game_time)
            ),
            false,
        );
        Ok(wrap_time(game_time))
    }
}

struct QueryExecutor {
    mode: QueryMode,
    has_clock: bool,
}

impl CommandExecutor for QueryExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let (clock, world) = get_clock(context, self.has_clock)?;
        let total_ticks = world.get_time_of_day();

        let (message, result) = match self.mode {
            QueryMode::Time => (
                pumpkin_macros::translate_cross!(
                    translation::java::COMMANDS_TIME_QUERY_ABSOLUTE,
                    translation::java::COMMANDS_TIME_QUERY_ABSOLUTE,
                    text(clock),
                    text(total_ticks)
                ),
                total_ticks,
            ),
            QueryMode::Timeline => {
                let timeline = get_timeline(context, clock)?;
                let ticks = timeline
                    .period_ticks
                    .map_or(total_ticks, |period| total_ticks % period);
                (
                    pumpkin_macros::translate_cross!(
                        translation::java::COMMANDS_TIME_QUERY_TIMELINE,
                        translation::java::COMMANDS_TIME_QUERY_TIMELINE,
                        text(timeline.id),
                        text(ticks)
                    ),
                    ticks,
                )
            }
            QueryMode::TimelineRepetition => {
                let timeline = get_timeline(context, clock)?;
                let repetitions = timeline.period_ticks.map_or(0, |period| total_ticks / period);
                (
                    pumpkin_macros::translate_cross!(
                        translation::java::COMMANDS_TIME_QUERY_TIMELINE_REPETITIONS,
                        translation::java::COMMANDS_TIME_QUERY_TIMELINE_REPETITIONS,
                        text(timeline.id),
                        text(repetitions)
                    ),
                    repetitions,
                )
            }
        };
        context.source.send_feedback(message, false);
        Ok(wrap_time(result))
    }
}

/// Vanilla `ServerClockManager.modifyClock`: changes the clock and tells the players.
fn modify_clock<T>(
    world: &World,
    action: impl FnOnce(&mut LevelTime) -> Result<T, CommandSyntaxError>,
) -> Result<T, CommandSyntaxError> {
    let (result, level_time) = {
        let mut guard = world
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (action(&mut guard)?, guard.clone())
    };
    level_time.send_time(world);
    Ok(result)
}

struct ActionExecutor {
    action: Action,
    has_clock: bool,
}

impl CommandExecutor for ActionExecutor {
    #[expect(clippy::too_many_lines)]
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let (clock, world) = get_clock(context, self.has_clock)?;

        let (message, result) = match self.action {
            Action::Set => {
                let ticks = TimeArgumentType::get(context, ARG_TIME)?;
                modify_clock(&world, |time| {
                    if time.time_of_day == i64::from(ticks) {
                        return Err(
                            ERROR_ALREADY_AT_TIME.create_without_context(text(clock), text(ticks))
                        );
                    }
                    time.set_time(ticks.into());
                    Ok(())
                })?;
                (
                    pumpkin_macros::translate_cross!(
                        translation::java::COMMANDS_TIME_SET_ABSOLUTE,
                        translation::java::COMMANDS_TIME_SET_ABSOLUTE,
                        text(clock),
                        text(ticks)
                    ),
                    ticks,
                )
            }
            Action::SetToMarker => {
                let id = IdentifierArgumentType::get(context, ARG_TIME_MARKER)?.to_string();
                let marker = DAY_MARKERS
                    .iter()
                    .find(|(marker, _, _)| clock == OVERWORLD_CLOCK && *marker == id)
                    .ok_or_else(|| {
                        ERROR_NO_TIME_MARKER_FOUND.create_without_context(text(&id), text(clock))
                    })?;
                let total_ticks = modify_clock(&world, |time| {
                    if time.time_of_day % DAY_PERIOD == marker.1 {
                        return Err(ERROR_ALREADY_AT_TIME_MARKER
                            .create_without_context(text(clock), text(&id)));
                    }
                    time.set_time(next_marker_time(time.time_of_day, marker.1));
                    Ok(time.time_of_day)
                })?;
                (
                    pumpkin_macros::translate_cross!(
                        translation::java::COMMANDS_TIME_SET_TIME_MARKER,
                        translation::java::COMMANDS_TIME_SET_TIME_MARKER,
                        text(clock),
                        text(&id)
                    ),
                    wrap_time(total_ticks),
                )
            }
            Action::Add => {
                let ticks = TimeArgumentType::get(context, ARG_TIME)?;
                let total_ticks = modify_clock(&world, |time| {
                    time.add_time(ticks.into());
                    Ok(time.time_of_day)
                })?;
                (
                    pumpkin_macros::translate_cross!(
                        translation::java::COMMANDS_TIME_SET_ABSOLUTE,
                        translation::java::COMMANDS_TIME_SET_ABSOLUTE,
                        text(clock),
                        text(total_ticks)
                    ),
                    wrap_time(total_ticks),
                )
            }
            Action::Pause => {
                modify_clock(&world, |time| {
                    if time.paused {
                        return Err(ERROR_ALREADY_PAUSED.create_without_context(text(clock)));
                    }
                    time.set_paused(true);
                    Ok(())
                })?;
                (
                    pumpkin_macros::translate_cross!(
                        translation::java::COMMANDS_TIME_PAUSE,
                        translation::java::COMMANDS_TIME_PAUSE,
                        text(clock)
                    ),
                    1,
                )
            }
            Action::Resume => {
                modify_clock(&world, |time| {
                    if !time.paused {
                        return Err(ERROR_ALREADY_RUNNING.create_without_context(text(clock)));
                    }
                    time.set_paused(false);
                    Ok(())
                })?;
                (
                    pumpkin_macros::translate_cross!(
                        translation::java::COMMANDS_TIME_RESUME,
                        translation::java::COMMANDS_TIME_RESUME,
                        text(clock)
                    ),
                    1,
                )
            }
            Action::Rate => {
                let rate = FloatArgumentType::get(context, ARG_RATE)?;
                // Java prints a float with at least one decimal, like `{:?}`.
                let rate_text = format!("{rate:?}");
                modify_clock(&world, |time| {
                    if time.rate == rate {
                        return Err(ERROR_ALREADY_SAME_RATE
                            .create_without_context(text(clock), text(&rate_text)));
                    }
                    time.set_rate(rate);
                    Ok(())
                })?;
                (
                    pumpkin_macros::translate_cross!(
                        translation::java::COMMANDS_TIME_RATE,
                        translation::java::COMMANDS_TIME_RATE,
                        text(clock),
                        text(&rate_text)
                    ),
                    1,
                )
            }
        };
        context.source.send_feedback(message, true);
        Ok(result)
    }
}

/// Vanilla `TimeCommand.addClockNodes`.
macro_rules! add_clock_nodes {
    ($builder:expr, $query:expr, $has_clock:expr) => {{
        let action = |action| ActionExecutor {
            action,
            has_clock: $has_clock,
        };
        let query = |mode| QueryExecutor {
            mode,
            has_clock: $has_clock,
        };
        $builder
            .then(
                literal("set")
                    .then(
                        argument(ARG_TIME, TimeArgumentType::new(0)).executes(action(Action::Set)),
                    )
                    .then(
                        argument(ARG_TIME_MARKER, IdentifierArgumentType)
                            .suggests(TimeMarkerSuggestions {
                                has_clock: $has_clock,
                            })
                            .executes(action(Action::SetToMarker)),
                    ),
            )
            .then(
                literal("add").then(
                    argument(ARG_TIME, TimeArgumentType::new(i32::MIN))
                        .executes(action(Action::Add)),
                ),
            )
            .then(literal("pause").executes(action(Action::Pause)))
            .then(literal("resume").executes(action(Action::Resume)))
            .then(
                literal("rate").then(
                    argument(ARG_RATE, FloatArgumentType::new(1.0e-5, 1000.0))
                        .executes(action(Action::Rate)),
                ),
            )
            .then(
                $query
                    .then(literal("time").executes(query(QueryMode::Time)))
                    .then(
                        argument(
                            ARG_TIMELINE,
                            RegistryIdArgumentType::resource(Identifier::vanilla_static(
                                "timeline",
                            )),
                        )
                        .suggests(TimelineSuggestions {
                            has_clock: $has_clock,
                        })
                        .executes(query(QueryMode::Timeline))
                        .then(
                            literal("repetition").executes(query(QueryMode::TimelineRepetition)),
                        ),
                    ),
            )
    }};
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let of_node = literal("of").then(add_clock_nodes!(
        argument(
            ARG_CLOCK,
            RegistryIdArgumentType::resource(Identifier::vanilla_static("world_clock"))
        ),
        literal("query"),
        true
    ));

    dispatcher.register(
        add_clock_nodes!(
            command("time", DESCRIPTION).requires(PERMISSION),
            literal("query").then(literal("gametime").executes(QueryGameTimeExecutor)),
            false
        )
        .then(of_node),
    );
}

#[cfg(test)]
mod tests {
    use super::next_marker_time;

    #[test]
    fn markers_move_time_forward() {
        assert_eq!(next_marker_time(0, 1000), 1000);
        assert_eq!(next_marker_time(24500, 1000), 25000);
        assert_eq!(next_marker_time(30000, 1000), 49000);
        assert_eq!(next_marker_time(13000, 0), 24000);
    }
}
