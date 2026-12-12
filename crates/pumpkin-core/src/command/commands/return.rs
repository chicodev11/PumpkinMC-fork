use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::context::command_source::ReturnValue;
use crate::command::frame;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{
    CommandExecutor, CommandExecutorResult, RedirectModifier, RedirectModifierResult, Redirection,
};
use std::sync::Arc;

const DESCRIPTION: &str = "Controls execution flow in functions and sets return values.";
const PERMISSION: &str = "minecraft:command.return";

/// Vanilla `ReturnCommand.ReturnValueCustomExecutor`.
struct ReturnValueExecutor;

impl CommandExecutor for ReturnValueExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let value = IntegerArgumentType::get(context, "value")?;
        context
            .source
            .command_result_taker
            .call(ReturnValue::Success(value));
        frame::return_success(value);
        frame::discard();
        Ok(value)
    }

    fn is_custom(&self) -> bool {
        true
    }
}

/// Vanilla `ReturnCommand.ReturnFailCustomExecutor`.
struct ReturnFailExecutor;

impl CommandExecutor for ReturnFailExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        context
            .source
            .command_result_taker
            .call(ReturnValue::Failure);
        frame::return_failure();
        frame::discard();
        Ok(0)
    }

    fn is_custom(&self) -> bool {
        true
    }
}

/// Vanilla `ReturnCommand.ReturnFromCommandCustomModifier`: the rest of the function is
/// dropped and the following command runs in return mode.
#[expect(clippy::unnecessary_wraps)]
fn return_run_modifier(context: &CommandContext) -> RedirectModifierResult {
    frame::discard();
    Ok(vec![Arc::new(
        context.source.as_ref().clone().with_return_mode(),
    )])
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    dispatcher.register(
        command("return", DESCRIPTION)
            .requires(PERMISSION)
            .then(argument("value", IntegerArgumentType::any()).executes(ReturnValueExecutor))
            .then(literal("fail").executes(ReturnFailExecutor))
            .then(literal("run").redirect_with_modifier(
                Redirection::Root,
                RedirectModifier::CustomExecutor(Arc::new(return_run_modifier)),
            )),
    );
}
