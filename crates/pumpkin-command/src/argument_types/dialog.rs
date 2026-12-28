use pumpkin_data::translation;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::java::client::dialog_codec::validate_dialog;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::text::TextComponent;

use crate::{
    argument_types::{
        FromStringReader,
        argument_type::{ArgumentType, JavaClientArgumentType},
        nbt::NbtCompoundArgumentType,
    },
    context::command_context::CommandContext,
    errors::{command_syntax_error::CommandSyntaxError, error_types::CommandErrorType},
    string_reader::StringReader,
};

const ERROR_FAILED_TO_PARSE: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_RESOURCE_OR_ID_FAILED_TO_PARSE,
    translation::java::ARGUMENT_RESOURCE_OR_ID_FAILED_TO_PARSE,
);

#[derive(Clone, Debug, PartialEq)]
pub enum DialogArg {
    Id(Identifier),
    Nbt(NbtCompound),
}

pub struct DialogArgumentType;

impl<S: crate::source::CommandSource> ArgumentType<S> for DialogArgumentType {
    type Item = DialogArg;

    fn parse(&self, reader: &mut StringReader) -> Result<Self::Item, CommandSyntaxError> {
        if reader.peek() == Some('{') {
            let compound = ArgumentType::<S>::parse(&NbtCompoundArgumentType, reader)?;
            validate_dialog(&compound).map_err(|message| {
                ERROR_FAILED_TO_PARSE.create(reader, TextComponent::text(message))
            })?;
            Ok(DialogArg::Nbt(compound))
        } else {
            let id = Identifier::from_reader(reader)?;
            Ok(DialogArg::Id(id))
        }
    }

    fn client_side_parser(&'_ self) -> JavaClientArgumentType {
        JavaClientArgumentType::Dialog
    }

    fn examples(&self) -> Vec<String> {
        examples!(
            "minecraft:server_links",
            "custom:my_dialog",
            "{type:\"minecraft:notice\",title:\"Hello\"}"
        )
    }
}

impl DialogArgumentType {
    /// Returns the parsed [`DialogArg`] from the name of the argument.
    pub fn get<'a, S: crate::source::CommandSource>(
        context: &'a CommandContext<S>,
        name: &'_ str,
    ) -> Result<&'a DialogArg, CommandSyntaxError> {
        context.get_argument(name)
    }
}
