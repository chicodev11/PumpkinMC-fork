#[allow(clippy::wildcard_imports)]
use super::*;

impl JavaClient {
    /// Vanilla `handleRecipeBookSeenRecipePacket`: the recipe stops being highlighted.
    pub fn handle_recipe_book_seen_recipe(
        &self,
        server: &Arc<Server>,
        player: &Arc<Player>,
        packet: &SRecipeBookSeenRecipe,
    ) {
        player.recipe_book_seen(server, packet.recipe_display_id.0);
    }
}
