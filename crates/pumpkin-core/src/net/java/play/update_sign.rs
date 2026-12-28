#[allow(clippy::wildcard_imports)]
use super::*;

/// Vanilla `ChatFormatting.stripFormatting`: removes `§` followed by a format code.
pub(crate) fn strip_formatting(line: &str) -> String {
    let mut stripped = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '§'
            && chars
                .peek()
                .is_some_and(|code| "0123456789abcdefklmnor".contains(code.to_ascii_lowercase()))
        {
            chars.next();
        } else {
            stripped.push(c);
        }
    }
    stripped
}

impl JavaClient {
    pub fn handle_sign_update(&self, player: &Player, sign_data: &SUpdateSign<'_>) {
        // `ServerGamePacketListenerImpl#updateSignText` resets the action time before validating.
        player.update_last_action_time();

        let world = player.get_entity().world.load_full();
        // Vanilla checks the chunk before looking up the block entity. The reusable
        // `may_update_text` gate repeats this for the Bedrock path, which has no pre-check.
        if !world
            .level
            .is_chunk_loaded(&sign_data.location.chunk_position())
        {
            return;
        }

        let Some(block_entity) = world.get_block_entity(&sign_data.location) else {
            // Paper `UncheckedSignChangeEvent`: an edit of a sign that is not in the world (a
            // fake sign a plugin showed the player)
            if let Some(player) = world.get_player_by_uuid(player.gameprofile.id) {
                player.plugin_event(|player| {
                    crate::plugin::api::events::player::unchecked_sign_change::UncheckedSignChangeEvent {
                        player,
                        location: sign_data.location,
                        side: if sign_data.is_front_text { "FRONT" } else { "BACK" }.to_string(),
                        lines: vec![
                            sign_data.line_1.to_string(),
                            sign_data.line_2.to_string(),
                            sign_data.line_3.to_string(),
                            sign_data.line_4.to_string(),
                        ],
                        cancelled: false,
                    }
                });
            }
            return;
        };
        let Some(sign_entity) =
            crate::block::entities::sign::SignEntityRef::from_block_entity(&*block_entity)
        else {
            return;
        };
        if !sign_entity.may_update_text(&world, player) {
            warn!(
                "Player {} just tried to change non-editable sign",
                player.gameprofile.name
            );
            return;
        }

        let lines = vec![
            strip_formatting(sign_data.line_1),
            strip_formatting(sign_data.line_2),
            strip_formatting(sign_data.line_3),
            strip_formatting(sign_data.line_4),
        ];

        if let Some(player_arc) = world.get_player_by_uuid(player.gameprofile.id) {
            let mut event = crate::plugin::api::events::block::sign_change::SignChangeEvent::new(
                player_arc,
                sign_data.location,
                lines,
            );
            if let Some(server) = world.server.upgrade() {
                server.plugin_manager.fire_blocking(&server, &mut event);
            }
            if event.cancelled {
                return;
            }
        }

        let text = sign_entity.get_text(sign_data.is_front_text);

        let new_messages = [
            strip_formatting(sign_data.line_1).into_boxed_str(),
            strip_formatting(sign_data.line_2).into_boxed_str(),
            strip_formatting(sign_data.line_3).into_boxed_str(),
            strip_formatting(sign_data.line_4).into_boxed_str(),
        ];

        text.set_client_messages(&new_messages);
        *sign_entity
            .currently_editing_player()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        world.update_block_entity(&block_entity);
    }
}

#[cfg(test)]
mod tests {
    use super::strip_formatting;

    #[test]
    fn only_format_codes_are_stripped() {
        assert_eq!(strip_formatting("§aGreen §Lbold§r"), "Green bold");
        assert_eq!(strip_formatting("§z 5§"), "§z 5§");
    }
}
