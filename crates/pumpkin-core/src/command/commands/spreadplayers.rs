use pumpkin_data::block_properties::is_air;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockState, BlockStateId, translation};
use pumpkin_util::PermissionLvl;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::coordinates::vec2::Vec2ArgumentType;
use crate::command::argument_types::core::bool::BoolArgumentType;
use crate::command::argument_types::core::float::FloatArgumentType;
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::world::World;

const DESCRIPTION: &str = "Teleports entities to random surface locations within an area.";

const PERMISSION: &str = "minecraft:command.spreadplayers";

const ARG_CENTER: &str = "center";
const ARG_SPREAD_DISTANCE: &str = "spreadDistance";
const ARG_MAX_RANGE: &str = "maxRange";
const ARG_MAX_HEIGHT: &str = "maxHeight";
const ARG_RESPECT_TEAMS: &str = "respectTeams";
const ARG_TARGETS: &str = "targets";

/// The maximum number of relaxation/retry iterations, matching Vanilla.
const MAX_ITERATIONS: usize = 10000;

const FAILED_ENTITIES_ERROR_TYPE: CommandErrorType<4> = CommandErrorType::new(
    translation::java::COMMANDS_SPREADPLAYERS_FAILED_ENTITIES,
    translation::bedrock::COMMANDS_SPREADPLAYERS_FAILURE_PLAYERS,
);

const FAILED_TEAMS_ERROR_TYPE: CommandErrorType<4> = CommandErrorType::new(
    translation::java::COMMANDS_SPREADPLAYERS_FAILED_TEAMS,
    translation::bedrock::COMMANDS_SPREADPLAYERS_FAILURE_TEAMS,
);

const INVALID_MAX_HEIGHT_ERROR_TYPE: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_SPREADPLAYERS_FAILED_INVALID_HEIGHT,
    translation::java::COMMANDS_SPREADPLAYERS_FAILED_INVALID_HEIGHT,
);

/// A candidate spread location, equivalent to Vanilla's
/// `SpreadPlayersCommand.Position`.
#[derive(Clone, Copy, Default)]
struct Pile {
    x: f64,
    z: f64,
}

impl Pile {
    fn distance(&self, other: &Self) -> f64 {
        let dx = self.x - other.x;
        let dz = self.z - other.z;
        dx.hypot(dz)
    }

    fn randomize(&mut self, area: &SpreadArea) {
        self.x = rand::random_range(area.min_x..=area.max_x);
        self.z = rand::random_range(area.min_z..=area.max_z);
    }

    /// Clamps this pile into the spread area. Returns whether it moved.
    fn clamp(&mut self, area: &SpreadArea) -> bool {
        let mut moved = false;
        if self.x < area.min_x {
            self.x = area.min_x;
            moved = true;
        } else if self.x > area.max_x {
            self.x = area.max_x;
            moved = true;
        }
        if self.z < area.min_z {
            self.z = area.min_z;
            moved = true;
        } else if self.z > area.max_z {
            self.z = area.max_z;
            moved = true;
        }
        moved
    }

    /// Reads this pile's column, loading or generating its chunk the way vanilla's
    /// block reads do. Returns the spawn y and the block state below it.
    async fn read_column(&self, world: &World, max_height: i32) -> (i32, Option<BlockStateId>) {
        let x = self.x.floor() as i32;
        let z = self.z.floor() as i32;
        world
            .level
            .get_or_fetch_chunk(Vector2::new(x >> 4, z >> 4), |chunk| {
                let block_at = |y| {
                    chunk
                        .section
                        .get_block_absolute_y((x & 15) as usize, y, (z & 15) as usize)
                };
                let spawn_y = spawn_y(
                    |y| block_at(y).is_none_or(is_air),
                    world.min_y,
                    world.min_y + world.dimension.height,
                    max_height,
                );
                (spawn_y, block_at(spawn_y - 1))
            })
            .await
    }

    /// Vanilla `Position.isSafe`.
    async fn is_safe(&self, world: &World, max_height: i32) -> bool {
        let (spawn_y, ground) = self.read_column(world, max_height).await;
        let ground = BlockState::from_id_with_block(ground.unwrap_or(Block::AIR.default_state.id));
        spawn_y - 1 < max_height
            && !ground.1.is_liquid()
            && ground
                .0
                .has_tag(&tag::Block::MINECRAFT_ENTITIES_CAN_TELEPORT_TO)
    }
}

/// Vanilla `Position.getSpawnY`: the first non-air block, scanning down from
/// `max_height + 1`, that has two air blocks above it. `world_top` is the first y
/// above the world, where every block reads as air.
fn spawn_y(is_air_at: impl Fn(i32) -> bool, min_y: i32, world_top: i32, max_height: i32) -> i32 {
    let not_found = max_height.saturating_add(1);
    // Everything above the world is air, so starting there gives the same result
    // without scanning up to a huge `maxHeight`.
    let mut y = not_found.min(world_top + 1);
    let mut air_2_above = is_air_at(y);
    y -= 1;
    let mut air_1_above = is_air_at(y);
    while y > min_y {
        y -= 1;
        let current_is_air = is_air_at(y);
        if !current_is_air && air_1_above && air_2_above {
            return y + 1;
        }
        air_2_above = air_1_above;
        air_1_above = current_is_air;
    }
    not_found
}

struct SpreadArea {
    min_x: f64,
    min_z: f64,
    max_x: f64,
    max_z: f64,
}

/// Vanilla `spreadPositions`: pushes piles apart until every pair is at least
/// `spread_distance` apart, all are inside `area` and all stand somewhere safe.
/// On failure returns the smallest distance between two piles.
async fn spread_positions(
    world: &World,
    piles: &mut [Pile],
    spread_distance: f64,
    max_height: i32,
    area: &SpreadArea,
) -> Result<(), f64> {
    let mut has_collisions = true;
    let mut min_distance = f64::INFINITY;
    let mut iteration = 0;
    while iteration < MAX_ITERATIONS && has_collisions {
        has_collisions = false;
        min_distance = f64::INFINITY;

        for i in 0..piles.len() {
            let mut push = Pile::default();
            let mut collisions = 0;

            for j in 0..piles.len() {
                if i == j {
                    continue;
                }
                let distance = piles[i].distance(&piles[j]);
                min_distance = min_distance.min(distance);
                if distance < spread_distance {
                    collisions += 1;
                    push.x += piles[j].x - piles[i].x;
                    push.z += piles[j].z - piles[i].z;
                }
            }

            if collisions > 0 {
                push.x /= f64::from(collisions);
                push.z /= f64::from(collisions);
                let length = push.x.hypot(push.z);
                if length > 0.0 {
                    piles[i].x -= push.x / length;
                    piles[i].z -= push.z / length;
                } else {
                    piles[i].randomize(area);
                }
                has_collisions = true;
            }

            if piles[i].clamp(area) {
                has_collisions = true;
            }
        }

        if !has_collisions {
            for pile in piles.iter_mut() {
                if !pile.is_safe(world, max_height).await {
                    pile.randomize(area);
                    has_collisions = true;
                }
            }
        }
        iteration += 1;
    }

    if min_distance.is_infinite() {
        min_distance = 0.0;
    }
    if iteration >= MAX_ITERATIONS {
        return Err(min_distance);
    }
    Ok(())
}

/// The distance from a pile to its closest neighbour.
fn closest_distance(piles: &[Pile], index: usize) -> f64 {
    piles
        .iter()
        .enumerate()
        .filter(|&(other, _)| other != index)
        .map(|(_, other)| piles[index].distance(other))
        .fold(f64::MAX, f64::min)
}

/// Which pile every target goes to: its own one, or its team's (vanilla
/// `setPlayerPositions`; everything but players counts as teamless).
fn assign_piles(teams: Option<Vec<Option<String>>>, targets: usize) -> Vec<usize> {
    let Some(teams) = teams else {
        return (0..targets).collect();
    };
    let mut seen: Vec<Option<String>> = Vec::new();
    teams
        .into_iter()
        .map(|team| {
            seen.iter()
                .position(|other| *other == team)
                .unwrap_or_else(|| {
                    seen.push(team);
                    seen.len() - 1
                })
        })
        .collect()
}

/// Java's `%.2f`.
fn two_decimals(value: f64) -> TextComponent {
    TextComponent::text(if value.is_infinite() {
        "Infinity".to_string()
    } else {
        format!("{value:.2}")
    })
}

struct SpreadPlayersExecutor {
    has_max_height: bool,
}

impl CommandExecutor for SpreadPlayersExecutor {
    #[expect(clippy::too_many_lines)]
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let center = Vec2ArgumentType::get_vector2(context, ARG_CENTER)?;
        let spread_distance = f64::from(FloatArgumentType::get(context, ARG_SPREAD_DISTANCE)?);
        let max_range = f64::from(FloatArgumentType::get(context, ARG_MAX_RANGE)?);
        let respect_teams = BoolArgumentType::get(context, ARG_RESPECT_TEAMS)?;
        let targets = EntityArgumentType::get_entities(context, ARG_TARGETS)?;

        let center_x = center.x;
        let center_z = center.y;
        let area = SpreadArea {
            min_x: center_x - max_range,
            min_z: center_z - max_range,
            max_x: center_x + max_range,
            max_z: center_z + max_range,
        };

        let world = context.source.world().clone();
        let min_y = world.min_y;
        let max_height = if self.has_max_height {
            let val = IntegerArgumentType::get(context, ARG_MAX_HEIGHT)?;
            if val < min_y {
                return Err(INVALID_MAX_HEIGHT_ERROR_TYPE.create_without_context(
                    TextComponent::text(val.to_string()),
                    TextComponent::text(min_y.to_string()),
                ));
            }
            val
        } else {
            // Vanilla `getMaxY() + 1`.
            min_y + world.dimension.height
        };

        let assigned = assign_piles(
            respect_teams.then(|| {
                targets
                    .iter()
                    .map(|target| target.get_player().and_then(|_| target.get_team_name()))
                    .collect()
            }),
            targets.len(),
        );
        let pile_count = assigned.iter().max().map_or(0, |last| last + 1);
        // Vanilla prints the center's floats as they are.
        let center_text = [center_x, center_z].map(|value| format!("{:?}", value as f32));
        let [center_x_text, center_z_text] = center_text.clone();
        let error_type = if respect_teams {
            &FAILED_TEAMS_ERROR_TYPE
        } else {
            &FAILED_ENTITIES_ERROR_TYPE
        };
        let spread_failure = move |min_distance: f64| {
            error_type.create_without_context(
                TextComponent::text(pile_count.to_string()),
                TextComponent::text(center_text[0].clone()),
                TextComponent::text(center_text[1].clone()),
                two_decimals(min_distance),
            )
        };
        // A safe ground block must be strictly below max_height.
        if max_height == min_y {
            return Err(spread_failure(0.0));
        }

        // Vanilla loads and generates every chunk it checks. Pumpkin fetches chunks
        // asynchronously, so the spread finishes in a task and reports from there.
        let source = (*context.source).clone();
        context.server().clone().spawn_task(async move {
            let mut piles = vec![Pile::default(); pile_count];
            for pile in &mut piles {
                pile.randomize(&area);
            }

            if let Err(min_distance) =
                spread_positions(&world, &mut piles, spread_distance, max_height, &area).await
            {
                source.send_error(spread_failure(min_distance).message);
                return;
            }

            let mut distance = 0.0;
            for (target, &index) in targets.iter().zip(&assigned) {
                let pile = piles[index];
                let (y, _) = pile.read_column(&world, max_height).await;
                target.teleport(
                    Vector3::new(pile.x.floor() + 0.5, f64::from(y), pile.z.floor() + 0.5),
                    None,
                    None,
                    world.clone(),
                );
                distance += closest_distance(&piles, index);
            }

            #[expect(clippy::cast_precision_loss)]
            let average_distance = if targets.len() < 2 {
                0.0
            } else {
                distance / targets.len() as f64
            };

            let success_key = if respect_teams {
                translation::java::COMMANDS_SPREADPLAYERS_SUCCESS_TEAMS
            } else {
                translation::java::COMMANDS_SPREADPLAYERS_SUCCESS_ENTITIES
            };

            source.send_feedback(
                TextComponent::translate_cross(
                    success_key,
                    success_key,
                    [
                        TextComponent::text(pile_count.to_string()),
                        TextComponent::text(center_x_text.clone()),
                        TextComponent::text(center_z_text.clone()),
                        two_decimals(average_distance),
                    ],
                ),
                true,
            );
        });

        #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        Ok(pile_count as i32)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    dispatcher.register(
        command("spreadplayers", DESCRIPTION)
            .requires(PERMISSION)
            .then(
                argument(ARG_CENTER, Vec2ArgumentType::Default).then(
                    argument(ARG_SPREAD_DISTANCE, FloatArgumentType::with_min(0.0)).then(
                        argument(ARG_MAX_RANGE, FloatArgumentType::with_min(1.0))
                            .then(argument(ARG_RESPECT_TEAMS, BoolArgumentType).then(
                                argument(ARG_TARGETS, EntityArgumentType::Entities).executes(
                                    SpreadPlayersExecutor {
                                        has_max_height: false,
                                    },
                                ),
                            ))
                            .then(
                                literal("under").then(
                                    argument(ARG_MAX_HEIGHT, IntegerArgumentType::any()).then(
                                        argument(ARG_RESPECT_TEAMS, BoolArgumentType).then(
                                            argument(ARG_TARGETS, EntityArgumentType::Entities)
                                                .executes(SpreadPlayersExecutor {
                                                    has_max_height: true,
                                                }),
                                        ),
                                    ),
                                ),
                            ),
                    ),
                ),
            ),
    );
}
