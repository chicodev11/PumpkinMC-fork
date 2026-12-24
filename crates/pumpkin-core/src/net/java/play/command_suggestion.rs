#[allow(clippy::wildcard_imports)]
use super::*;

/// Vanilla sends at most this many suggestions.
const MAX_SUGGESTIONS: usize = 1000;

/// The start and length of `start..end` (bytes) of `command` as the client counts them, in
/// UTF-16 units.
fn client_range(command: &str, start: usize, end: usize) -> (i32, i32) {
    let units = |from: usize, to: usize| {
        command
            .get(from..to)
            .map_or(0, |text| text.encode_utf16().count() as i32)
    };
    let end = end.min(command.len());
    let start = start.min(end);
    (units(0, start), units(start, end))
}

impl JavaClient {
    pub fn handle_command_suggestion(
        &self,
        player: &Arc<Player>,
        packet: &SCommandSuggestion<'_>,
        server: &Arc<Server>,
    ) {
        // The command block screen asks without a slash.
        let cmd = packet.command.strip_prefix('/').unwrap_or(packet.command);
        let slash = packet.command.len() - cmd.len();
        // What a plugin's completions replace: the last word, like Bukkit.
        let last_word = packet
            .command
            .char_indices()
            .rfind(|(_, c)| c.is_whitespace())
            .map_or(slash, |(index, c)| index + c.len_utf8());
        let mut range = (last_word, packet.command.len());

        let buffer = packet.command.to_string();
        let names = |suggestions: &[pumpkin_protocol::java::client::play::CommandSuggestion]| {
            suggestions
                .iter()
                .map(|suggestion| suggestion.suggestion.clone())
                .collect::<Vec<_>>()
        };
        let from_names = |names: Vec<String>| {
            names
                .into_iter()
                .map(|name| {
                    pumpkin_protocol::java::client::play::CommandSuggestion::new(name, None)
                })
                .collect::<Vec<_>>()
        };

        // Paper `AsyncTabCompleteEvent`: a handled event replaces the dispatcher's suggestions
        let mut suggestions = None;
        if let Some(event) = player.plugin_event(|player| {
            crate::plugin::api::events::server::async_tab_complete::AsyncTabCompleteEvent {
                player,
                buffer: buffer.clone(),
                completions: Vec::new(),
                is_command: true,
                handled: false,
                cancelled: false,
            }
        }) {
            if event.cancelled {
                return;
            }
            if event.handled {
                suggestions = Some(from_names(event.completions));
            }
        }
        let mut suggestions = suggestions.unwrap_or_else(|| {
            let found = server
                .command_dispatcher
                .load()
                .suggest_with_range(cmd, &player.get_command_source(server));
            range = (found.range.start + slash, found.range.end + slash);
            found
                .suggestions
                .into_iter()
                .take(MAX_SUGGESTIONS)
                .map(|suggestion| {
                    pumpkin_protocol::java::client::play::CommandSuggestion::new(
                        suggestion.text.cached_text().clone(),
                        suggestion.tooltip,
                    )
                })
                .collect()
        });

        // Paper `TabCompleteEvent`
        if let Some(event) = player.plugin_event(|player| {
            crate::plugin::api::events::server::tab_complete::TabCompleteEvent {
                player,
                buffer: buffer.clone(),
                completions: names(&suggestions),
                cancelled: false,
            }
        }) {
            if event.cancelled {
                return;
            }
            if event.completions != names(&suggestions) {
                suggestions = from_names(event.completions);
            }
        }

        // Paper `AsyncPlayerSendSuggestionsEvent`
        if let Some(event) = player.plugin_event(|player| {
            crate::plugin::api::events::player::async_player_send_suggestions::AsyncPlayerSendSuggestionsEvent {
                player,
                buffer: buffer.clone(),
                suggestions: names(&suggestions),
                cancelled: false,
            }
        }) {
            if event.cancelled {
                return;
            }
            if event.suggestions != names(&suggestions) {
                suggestions = from_names(event.suggestions);
            }
        }

        let (start, length) = client_range(packet.command, range.0, range.1);
        let response =
            CCommandSuggestions::new(packet.id, start.into(), length.into(), suggestions.into());

        player.try_send_client_packet(&response);
    }
}

#[cfg(test)]
mod tests {
    use super::client_range;

    #[test]
    fn ranges_are_counted_like_the_client() {
        assert_eq!(client_range("/give @s stone[dam", 15, 18), (15, 3));
        // Three bytes, but one UTF-16 unit each.
        assert_eq!(client_range("/msg \u{d55c}\u{ae00} ab", 12, 14), (8, 2));
        assert_eq!(client_range("/say", 9, 12), (4, 0));
    }
}
