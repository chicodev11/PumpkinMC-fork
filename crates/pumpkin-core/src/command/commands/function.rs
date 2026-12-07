use std::sync::{Arc, Mutex};

use pumpkin_data::translation;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::function::FunctionArgumentType;
use crate::command::argument_types::nbt::NbtCompoundArgumentType;
use crate::command::argument_types::nbt_path::{NbtPath, NbtPathArgumentType};
use crate::command::commands::data::{TargetKind, get_single_tag};
use crate::command::context::command_context::CommandContext;
use crate::command::context::command_source::{
    CommandSource, ResultValueTaker, ReturnValue, ReturnValueCallable,
};
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::{CommandErrorType, LiteralCommandErrorType};
use crate::command::frame::{self, FrameControl};
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::command::suggestion::provider::{SuggestionProvider, SuggestionProviderResult};
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use crate::data::datapack::{DatapackManager, FunctionRunError, ResolvedFunction};

const DESCRIPTION: &str = "Runs commands found in the corresponding function files.";
const PERMISSION: &str = "minecraft:command.function";

static ERROR_UNKNOWN_FUNCTION: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENTS_FUNCTION_UNKNOWN,
    translation::java::ARGUMENTS_FUNCTION_UNKNOWN,
);

static ERROR_UNKNOWN_TAG: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENTS_FUNCTION_TAG_UNKNOWN,
    translation::java::ARGUMENTS_FUNCTION_TAG_UNKNOWN,
);

static ERROR_NO_FUNCTIONS: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_FUNCTION_SCHEDULED_NO_FUNCTIONS,
    translation::java::COMMANDS_FUNCTION_SCHEDULED_NO_FUNCTIONS,
);

static ERROR_INSTANTIATION_FAILURE: CommandErrorType<2> = CommandErrorType::new(
    translation::java::COMMANDS_FUNCTION_INSTANTIATIONFAILURE,
    translation::java::COMMANDS_FUNCTION_INSTANTIATIONFAILURE,
);

static ERROR_ARGUMENT_NOT_COMPOUND: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_FUNCTION_ERROR_ARGUMENT_NOT_COMPOUND,
    translation::java::COMMANDS_FUNCTION_ERROR_ARGUMENT_NOT_COMPOUND,
);

static ERROR_CHAIN_LIMIT_EXCEEDED: LiteralCommandErrorType =
    LiteralCommandErrorType::new("Maximum number of nested function calls reached");

static ERROR_COMMAND_CHAIN_LIMIT_EXCEEDED: LiteralCommandErrorType =
    LiteralCommandErrorType::new("Maximum number of commands in a function chain reached");

pub struct FunctionSuggestionProvider;

impl SuggestionProvider for FunctionSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        let server = context.server();
        let function_names = server.datapack_manager.get_function_names();
        for name in function_names {
            builder = builder.suggest(name);
        }
        builder.build()
    }
}

/// Vanilla `FunctionArgument.getFunctions`: the functions a name or `#tag` runs.
pub fn get_functions(
    context: &CommandContext,
    name: &str,
) -> Result<Vec<ResolvedFunction>, CommandSyntaxError> {
    let name = FunctionArgumentType::get(context, name)?;
    context
        .server()
        .datapack_manager
        .resolve_functions(name)
        .map_err(|error| function_error(name, error))
}

/// Maps a function run error to the command error vanilla shows.
pub fn function_error(name: &str, error: FunctionRunError) -> CommandSyntaxError {
    match error {
        FunctionRunError::ChainLimitExceeded => ERROR_CHAIN_LIMIT_EXCEEDED.create_without_context(),
        FunctionRunError::CommandChainLimitExceeded => {
            ERROR_COMMAND_CHAIN_LIMIT_EXCEEDED.create_without_context()
        }
        FunctionRunError::Unknown(_) => name.strip_prefix('#').map_or_else(
            || ERROR_UNKNOWN_FUNCTION.create_without_context(TextComponent::text(name.to_string())),
            |tag| ERROR_UNKNOWN_TAG.create_without_context(TextComponent::text(tag.to_string())),
        ),
        FunctionRunError::Instantiation { id, message } => {
            ERROR_INSTANTIATION_FAILURE.create_without_context(TextComponent::text(id), message)
        }
    }
}

/// Vanilla `TagType.getName` for the not-a-compound error.
const fn tag_type_name(tag: &NbtTag) -> &'static str {
    match tag {
        NbtTag::End => "END",
        NbtTag::Byte(_) => "BYTE",
        NbtTag::Short(_) => "SHORT",
        NbtTag::Int(_) => "INT",
        NbtTag::Long(_) => "LONG",
        NbtTag::Float(_) => "FLOAT",
        NbtTag::Double(_) => "DOUBLE",
        NbtTag::ByteArray(_) => "BYTE[]",
        NbtTag::String(_) => "STRING",
        NbtTag::List(_) => "LIST",
        NbtTag::Compound(_) => "COMPOUND",
        NbtTag::IntArray(_) => "INT[]",
        NbtTag::LongArray(_) => "LONG[]",
    }
}

#[derive(Clone, Copy)]
enum Arguments {
    None,
    Compound,
    /// `with <block|entity|storage> <target> [path]`.
    Data(TargetKind, bool),
}

/// Vanilla `FunctionCommand.Callbacks.signalResult` (`FULL_CONTEXT_CALLBACKS`) in front of the
/// caller's callback (`decorateOutputIfNeeded`).
struct SignalResult {
    source: CommandSource,
    id: String,
}

impl ReturnValueCallable for SignalResult {
    fn call(&self, value: ReturnValue) {
        self.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_FUNCTION_RESULT,
                translation::java::COMMANDS_FUNCTION_RESULT,
                [
                    TextComponent::text(self.id.clone()),
                    TextComponent::text(value.result_value().to_string()),
                ],
            ),
            true,
        );
    }
}

fn decorate_output(
    source: &CommandSource,
    id: &str,
    callback: &ResultValueTaker,
) -> ResultValueTaker {
    if source.silent {
        return callback.clone();
    }
    let signal = ResultValueTaker(vec![Arc::new(SignalResult {
        source: source.clone(),
        id: id.to_string(),
    })]);
    ResultValueTaker::merge(&signal, callback)
}

/// Vanilla `FunctionCommand$1Accumulator`: sums the results of a tag's functions.
#[derive(Default)]
struct Accumulator(Mutex<(bool, i32)>);

impl ReturnValueCallable for Accumulator {
    fn call(&self, value: ReturnValue) {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.0 = true;
        state.1 = state.1.wrapping_add(value.result_value());
    }
}

/// Vanilla `FunctionCommand.queueFunctions`: runs `functions` for `original` with the lines
/// executed by `executor` (callbacks cleared).
pub fn queue_functions(
    context: &CommandContext,
    functions: &[ResolvedFunction],
    args: Option<&NbtCompound>,
    original: &CommandSource,
    executor: &CommandSource,
) -> Result<(), CommandSyntaxError> {
    let server = context.server();
    let executor = executor
        .clone()
        .with_command_result_taker(ResultValueTaker::new());
    let call = |function: &ResolvedFunction, callback: ResultValueTaker, control: FrameControl| {
        DatapackManager::call_function(server, &executor, function, args, callback, control)
            .map(|_| ())
            .map_err(|error| function_error(&function.id, error))
    };

    if original.return_mode {
        // `queueFunctionsAsReturn`: the first function that returns ends the calling function
        // with its value; none returning ends it with a failure (`FallthroughTask`). Calls for
        // further sources are dropped either way.
        if !frame::begin_return_call() {
            return Ok(());
        }
        let callback = ResultValueTaker::merge(
            &original.command_result_taker,
            &frame::return_value_consumer(),
        );
        let control = FrameControl::new();
        for function in functions {
            call(
                function,
                decorate_output(original, &function.id, &callback),
                control.clone(),
            )?;
            if control.is_discarded() {
                return Ok(());
            }
        }
        frame::return_failure();
        frame::discard();
        return Ok(());
    }

    // `queueFunctionsNoReturn`.
    let callback = &original.command_result_taker;
    if functions.len() == 1 || callback.0.is_empty() {
        for function in functions {
            call(
                function,
                decorate_output(original, &function.id, callback),
                FrameControl::new(),
            )?;
        }
        return Ok(());
    }
    let accumulator = Arc::new(Accumulator::default());
    let accumulate = ResultValueTaker(vec![accumulator.clone()]);
    for function in functions {
        call(
            function,
            decorate_output(original, &function.id, &accumulate),
            FrameControl::new(),
        )?;
    }
    let (any_result, sum) = *accumulator
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if any_result {
        callback.call(ReturnValue::Success(sum));
    }
    Ok(())
}

/// Vanilla `FunctionCommand.FunctionCustomExecutor`.
struct FunctionExecutor(Arguments);

impl FunctionExecutor {
    fn arguments(
        &self,
        context: &CommandContext,
    ) -> Result<Option<NbtCompound>, CommandSyntaxError> {
        Ok(match self.0 {
            Arguments::None => None,
            Arguments::Compound => Some(context.get_argument::<NbtCompound>("arguments")?.clone()),
            Arguments::Data(kind, has_path) => {
                let accessor = kind.access(context, "source")?;
                if has_path {
                    let path = context.get_argument::<NbtPath>("path")?;
                    match get_single_tag(path, accessor.as_ref())? {
                        NbtTag::Compound(compound) => Some(compound),
                        other => {
                            return Err(ERROR_ARGUMENT_NOT_COMPOUND.create_without_context(
                                TextComponent::text(tag_type_name(&other)),
                            ));
                        }
                    }
                } else {
                    Some(accessor.get_data()?)
                }
            }
        })
    }
}

impl CommandExecutor for FunctionExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name = FunctionArgumentType::get(context, "name")?;
        let functions = get_functions(context, "name")?;
        if functions.is_empty() {
            return Err(
                ERROR_NO_FUNCTIONS.create_without_context(TextComponent::text(name.to_string()))
            );
        }
        let args = self.arguments(context)?;
        let source = context.source.as_ref();
        // `modifySenderForExecution`: output suppressed, at most game master permissions.
        let executor = source
            .clone()
            .with_silent()
            .with_maximum_permission(pumpkin_util::permission::PermissionLvl::Two);

        let message = if functions.len() == 1 {
            TextComponent::translate_cross(
                translation::java::COMMANDS_FUNCTION_SCHEDULED_SINGLE,
                translation::java::COMMANDS_FUNCTION_SCHEDULED_SINGLE,
                [TextComponent::text(functions[0].id.clone())],
            )
        } else {
            let ids: Vec<&str> = functions.iter().map(|f| f.id.as_str()).collect();
            TextComponent::translate_cross(
                translation::java::COMMANDS_FUNCTION_SCHEDULED_MULTIPLE,
                translation::java::COMMANDS_FUNCTION_SCHEDULED_MULTIPLE,
                [TextComponent::text(ids.join(", "))],
            )
        };
        source.send_feedback(message, true);

        queue_functions(context, &functions, args.as_ref(), source, &executor)?;
        Ok(functions.len() as i32)
    }

    fn is_custom(&self) -> bool {
        true
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let mut with = literal("with");
    for (kind, name) in [
        (TargetKind::Block, "block"),
        (TargetKind::Entity, "entity"),
        (TargetKind::Storage, "storage"),
    ] {
        with = with.then(
            literal(name).then(
                crate::command::commands::data::make_target_arg(kind, "source")
                    .executes(FunctionExecutor(Arguments::Data(kind, false)))
                    .then(
                        argument("path", NbtPathArgumentType)
                            .executes(FunctionExecutor(Arguments::Data(kind, true))),
                    ),
            ),
        );
    }

    dispatcher.register(
        command("function", DESCRIPTION).requires(PERMISSION).then(
            argument("name", FunctionArgumentType)
                .suggests(FunctionSuggestionProvider)
                .executes(FunctionExecutor(Arguments::None))
                .then(
                    argument("arguments", NbtCompoundArgumentType)
                        .executes(FunctionExecutor(Arguments::Compound)),
                )
                .then(with),
        ),
    );
}
