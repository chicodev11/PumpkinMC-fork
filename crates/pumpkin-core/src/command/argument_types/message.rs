use super::argument_type::{ArgumentType, JavaClientArgumentType};
use super::entity::ENTITY_SELECTOR_PERMISSION;
use super::entity_selector::EntitySelector;
use super::entity_selector::parser::{
    EntitySelectorParser, MISSING_SELECTOR_TYPE_ERROR_TYPE, UNKNOWN_SELECTOR_TYPE_ERROR_TYPE,
};
use crate::command::context::command_context::CommandContext;
use crate::command::context::command_source::CommandSource;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::string_reader::StringReader;
use crate::net::chat::PlayerChatMessage;
use pumpkin_data::translation;
use pumpkin_util::text::TextComponent;

/// Longest message in UTF-16 units.
const MAX_LENGTH: usize = 256;

const TOO_LONG_ERROR_TYPE: CommandErrorType<2> = CommandErrorType::new(
    translation::java::ARGUMENT_MESSAGE_TOO_LONG,
    translation::java::ARGUMENT_MESSAGE_TOO_LONG,
);

/// Vanilla `MessageArgument.Message`: the rest of the line, with the selectors in it.
pub struct Message {
    text: String,
    parts: Vec<Part>,
}

/// A selector with its place in the text.
struct Part {
    start: usize,
    end: usize,
    selector: EntitySelector,
}

impl Message {
    fn parse(reader: &mut StringReader, allow_selectors: bool) -> Result<Self, CommandSyntaxError> {
        let length = reader.remaining_part().encode_utf16().count();
        if length > MAX_LENGTH {
            return Err(TOO_LONG_ERROR_TYPE.create(
                reader,
                TextComponent::text(length.to_string()),
                TextComponent::text(MAX_LENGTH.to_string()),
            ));
        }
        let text = reader.remaining_part().to_owned();
        let mut parts = Vec::new();
        if !allow_selectors {
            reader.set_cursor(reader.total_length());
            return Ok(Self { text, parts });
        }
        let offset = reader.cursor();
        while let Some(char) = reader.peek() {
            if char != '@' {
                reader.skip();
                continue;
            }
            let start = reader.cursor();
            match EntitySelectorParser::new(reader, true).parse_and_consume() {
                Ok(selector) => parts.push(Part {
                    start: start - offset,
                    end: reader.cursor() - offset,
                    selector,
                }),
                // A lone `@` or one before other text is just that.
                Err(error)
                    if error.is(&MISSING_SELECTOR_TYPE_ERROR_TYPE)
                        || error.is(&UNKNOWN_SELECTOR_TYPE_ERROR_TYPE) =>
                {
                    reader.set_cursor(start + 1);
                }
                Err(error) => return Err(error),
            }
        }
        Ok(Self { text, parts })
    }

    /// The message with its selectors replaced by the names of what they select.
    fn resolve(&self, source: &CommandSource) -> Result<TextComponent, CommandSyntaxError> {
        let Some(first) = self.parts.first() else {
            return Ok(TextComponent::text(self.text.clone()));
        };
        if !source.has_permission(ENTITY_SELECTOR_PERMISSION) {
            return Ok(TextComponent::text(self.text.clone()));
        }
        let mut component = TextComponent::text(self.text[..first.start].to_owned());
        let mut end = first.start;
        for part in &self.parts {
            if end < part.start {
                component = component.add_text(self.text[end..part.start].to_owned());
            }
            let names = part
                .selector
                .find_entities(source)?
                .iter()
                .map(|entity| entity.get_display_name())
                .collect();
            component = component.add_child(TextComponent::join_with_comma(names));
            end = part.end;
        }
        if end < self.text.len() {
            component = component.add_text(self.text[end..].to_owned());
        }
        Ok(component)
    }
}

/// Vanilla `MessageArgument`. Clients sign these arguments.
pub struct MessageArgumentType;

impl ArgumentType<CommandSource> for MessageArgumentType {
    type Item = Message;

    fn parse(&self, reader: &mut StringReader) -> Result<Message, CommandSyntaxError> {
        Message::parse(reader, true)
    }

    fn parse_with_source(
        &self,
        reader: &mut StringReader,
        source: &CommandSource,
    ) -> Result<Message, CommandSyntaxError> {
        Message::parse(reader, source.has_permission(ENTITY_SELECTOR_PERMISSION))
    }

    fn client_side_parser(&self) -> JavaClientArgumentType {
        JavaClientArgumentType::Message
    }

    fn examples(&self) -> Vec<String> {
        examples!("Hello world!", "foo", "@e", "Hello @p :)")
    }
}

impl MessageArgumentType {
    /// Vanilla `MessageArgument.getMessage`.
    pub fn get_message(
        context: &CommandContext,
        name: &str,
    ) -> Result<TextComponent, CommandSyntaxError> {
        context
            .get_argument::<Message>(name)?
            .resolve(context.source.as_ref())
    }

    /// Vanilla `MessageArgument.resolveChatMessage`: the message the player signed, or a
    /// system message.
    pub fn resolve_chat_message(
        context: &CommandContext,
        name: &str,
    ) -> Result<PlayerChatMessage, CommandSyntaxError> {
        let message = context.get_argument::<Message>(name)?;
        let component = message.resolve(context.source.as_ref())?;
        let signed = context
            .source
            .signed_arguments
            .as_ref()
            .and_then(|arguments| arguments.get(name).cloned());
        Ok(signed
            .unwrap_or_else(|| PlayerChatMessage::system(message.text.clone()))
            .with_unsigned_content(component))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str, allow_selectors: bool) -> Result<Message, CommandSyntaxError> {
        Message::parse(&mut StringReader::new(text), allow_selectors)
    }

    #[test]
    fn selectors_are_found_in_the_text() {
        let message = parse("hi @a[limit=1], mail a@b or @", true).unwrap();
        assert_eq!(message.parts.len(), 1);
        assert_eq!(
            &message.text[message.parts[0].start..message.parts[0].end],
            "@a[limit=1]"
        );
        assert!(parse("hi @a", false).unwrap().parts.is_empty());
        assert!(parse("hi @a[nope=1]", true).is_err());
    }

    #[test]
    fn long_messages_are_refused() {
        assert!(parse(&"a".repeat(256), true).is_ok());
        assert!(parse(&"a".repeat(257), true).is_err());
    }
}
