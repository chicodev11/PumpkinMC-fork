use std::borrow::Cow;
use std::sync::Arc;

use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::click::ClickEvent;
use pumpkin_util::text::color::RGBColor;
use pumpkin_util::text::hover::HoverEvent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::hex_color::HexColorArgumentType;
use crate::command::argument_types::identifier::IdentifierArgumentType;
use crate::command::argument_types::team_color::TeamColorArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::entity::EntityBase;
use crate::world::waypoints::{DEFAULT_STYLE, LocatorBarIcon};

const DESCRIPTION: &str = "List or modify waypoints.";
const PERMISSION: &str = "minecraft:command.waypoint";

/// Vanilla `WaypointArgument.ERROR_NOT_A_WAYPOINT`
const ERROR_NOT_A_WAYPOINT: CommandErrorType<0> = CommandErrorType::new(
    translation::java::ARGUMENT_WAYPOINT_INVALID,
    translation::java::ARGUMENT_WAYPOINT_INVALID,
);

/// Vanilla `WaypointArgument.getWaypoint`: a living entity.
fn get_waypoint(context: &CommandContext) -> Result<Arc<dyn EntityBase>, CommandSyntaxError> {
    let entity = EntityArgumentType::get_entity(context, "waypoint")?;
    if entity.get_living_entity().is_none() {
        return Err(ERROR_NOT_A_WAYPOINT.create_without_context());
    }
    Ok(entity)
}

const fn rgb_of(color: i32) -> RGBColor {
    let [_, red, green, blue] = color.to_be_bytes();
    RGBColor::new(red, green, blue)
}

/// Vanilla `WaypointCommand.listWaypoints`
struct ListExecutor;

impl CommandExecutor for ListExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let world = context.source.world();
        let dimension = world.dimension.minecraft_name.to_string();
        let transmitters = world
            .waypoints
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .transmitters(world);
        if transmitters.is_empty() {
            context.source.send_feedback(
                TextComponent::translate_cross(
                    translation::java::COMMANDS_WAYPOINT_LIST_EMPTY,
                    translation::java::COMMANDS_WAYPOINT_LIST_EMPTY,
                    [TextComponent::text(dimension)],
                ),
                false,
            );
            return Ok(0);
        }
        let mut list = TextComponent::text("");
        for (index, transmitter) in transmitters.iter().enumerate() {
            if index > 0 {
                list = list.add_child(TextComponent::text(", "));
            }
            let pos = transmitter.get_entity().block_pos.load();
            let color = transmitter
                .get_living_entity()
                .and_then(|living| {
                    living
                        .locator_bar_icon
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .color
                })
                .unwrap_or(0xFF_FFFF);
            list = list.add_child(
                transmitter
                    .get_display_name()
                    .click_event(ClickEvent::SuggestCommand {
                        command: Cow::from(format!(
                            "/execute in {dimension} run tp @s {} {} {}",
                            pos.0.x, pos.0.y, pos.0.z
                        )),
                    })
                    .hover_event(HoverEvent::show_text(TextComponent::translate_cross(
                        translation::java::CHAT_COORDINATES_TOOLTIP,
                        translation::java::CHAT_COORDINATES_TOOLTIP,
                        [],
                    )))
                    .color_rgb(rgb_of(color)),
            );
        }
        let count = transmitters.len();
        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_WAYPOINT_LIST_SUCCESS,
                translation::java::COMMANDS_WAYPOINT_LIST_SUCCESS,
                [
                    TextComponent::text(count.to_string()),
                    TextComponent::text(dimension),
                    list,
                ],
            ),
            false,
        );
        Ok(i32::try_from(count).unwrap_or(i32::MAX))
    }
}

/// Vanilla `WaypointCommand.mutateIcon`: untrack, change the icon, track again.
fn mutate_icon(
    context: &CommandContext,
    waypoint: &Arc<dyn EntityBase>,
    mutate: impl FnOnce(&mut LocatorBarIcon),
) {
    let world = context.source.world();
    let mut manager = world
        .waypoints
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    manager.untrack(waypoint.get_entity().entity_id);
    if let Some(living) = waypoint.get_living_entity() {
        mutate(
            &mut living
                .locator_bar_icon
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
    }
    manager.track(waypoint.clone());
}

enum ColorAction {
    Named,
    Hex,
    Reset,
}

struct ColorExecutor(ColorAction);

impl CommandExecutor for ColorExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let waypoint = get_waypoint(context)?;
        let message = match self.0 {
            ColorAction::Named => {
                let color = TeamColorArgumentType::get(context, "color")?;
                let rgb = color.to_rgb();
                mutate_icon(context, &waypoint, |icon| {
                    icon.color = Some(i32::from_be_bytes([0, rgb.red, rgb.green, rgb.blue]));
                });
                TextComponent::translate_cross(
                    translation::java::COMMANDS_WAYPOINT_MODIFY_COLOR,
                    translation::java::COMMANDS_WAYPOINT_MODIFY_COLOR,
                    [TextComponent::text(color.name()).color_named(color)],
                )
            }
            ColorAction::Hex => {
                let rgb = HexColorArgumentType::get(context, "color")?;
                let value = i32::from_be_bytes([0, rgb.red, rgb.green, rgb.blue]);
                mutate_icon(context, &waypoint, |icon| icon.color = Some(value));
                TextComponent::translate_cross(
                    translation::java::COMMANDS_WAYPOINT_MODIFY_COLOR,
                    translation::java::COMMANDS_WAYPOINT_MODIFY_COLOR,
                    [TextComponent::text(format!(
                        "{:02X}{:02X}{:02X}",
                        rgb.red, rgb.green, rgb.blue
                    ))
                    .color_rgb(rgb_of(value))],
                )
            }
            ColorAction::Reset => {
                mutate_icon(context, &waypoint, |icon| icon.color = None);
                TextComponent::translate_cross(
                    translation::java::COMMANDS_WAYPOINT_MODIFY_COLOR_RESET,
                    translation::java::COMMANDS_WAYPOINT_MODIFY_COLOR_RESET,
                    [],
                )
            }
        };
        context.source.send_feedback(message, false);
        Ok(0)
    }
}

enum StyleAction {
    Set,
    Reset,
}

struct StyleExecutor(StyleAction);

impl CommandExecutor for StyleExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let waypoint = get_waypoint(context)?;
        let style = match self.0 {
            StyleAction::Set => IdentifierArgumentType::get(context, "style")?.to_string(),
            StyleAction::Reset => DEFAULT_STYLE.to_string(),
        };
        mutate_icon(context, &waypoint, |icon| icon.style = style);
        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_WAYPOINT_MODIFY_STYLE,
                translation::java::COMMANDS_WAYPOINT_MODIFY_STYLE,
                [],
            ),
            false,
        );
        Ok(0)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let color_node = literal("color")
        .then(argument("color", TeamColorArgumentType).executes(ColorExecutor(ColorAction::Named)))
        .then(literal("hex").then(
            argument("color", HexColorArgumentType).executes(ColorExecutor(ColorAction::Hex)),
        ))
        .then(literal("reset").executes(ColorExecutor(ColorAction::Reset)));

    let style_node = literal("style")
        .then(literal("reset").executes(StyleExecutor(StyleAction::Reset)))
        .then(literal("set").then(
            argument("style", IdentifierArgumentType).executes(StyleExecutor(StyleAction::Set)),
        ));

    let modify_node = literal("modify").then(
        argument("waypoint", EntityArgumentType::Entity)
            .then(color_node)
            .then(style_node),
    );

    dispatcher.register(
        command("waypoint", DESCRIPTION)
            .requires(PERMISSION)
            .then(literal("list").executes(ListExecutor))
            .then(modify_node),
    );
}
