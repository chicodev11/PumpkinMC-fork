use crate::command::{
    CommandSource,
    argument_types::argument_type::{ArgumentType, JavaClientArgumentType},
    context::command_context::CommandContext,
    errors::command_syntax_error::CommandSyntaxError,
    errors::error_types::CommandErrorType,
    string_reader::StringReader,
    suggestion::suggestions::{Suggestions, SuggestionsBuilder},
};
use crate::world::score_criteria;
use pumpkin_data::translation;
use pumpkin_util::text::TextComponent;

const INVALID_CRITERIA_ERROR: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENT_CRITERIA_INVALID,
    translation::java::ARGUMENT_CRITERIA_INVALID,
);

/// Vanilla `ObjectiveCriteriaArgument`: the full name of a scoreboard criterion.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct ObjectiveCriteriaArgumentType;

impl ArgumentType<CommandSource> for ObjectiveCriteriaArgumentType {
    type Item = String;

    fn parse(&self, reader: &mut StringReader) -> Result<Self::Item, CommandSyntaxError> {
        let start = reader.cursor();
        let mut name = String::new();
        while let Some(c) = reader.peek().filter(|c| *c != ' ') {
            name.push(c);
            reader.skip();
        }
        score_criteria::by_name(&name).ok_or_else(|| {
            reader.set_cursor(start);
            INVALID_CRITERIA_ERROR.create(reader, TextComponent::text(name))
        })
    }

    fn client_side_parser(&'_ self) -> JavaClientArgumentType {
        JavaClientArgumentType::ObjectiveCriteria
    }

    fn list_suggestions(
        &self,
        _context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> Suggestions {
        for name in score_criteria::names() {
            builder = builder.filter_and_suggest_one(name.as_str());
        }
        builder.build()
    }

    fn examples(&self) -> Vec<String> {
        ["dummy", "teamkill.red", "minecraft.mined:minecraft.dirt"]
            .map(str::to_string)
            .to_vec()
    }
}
