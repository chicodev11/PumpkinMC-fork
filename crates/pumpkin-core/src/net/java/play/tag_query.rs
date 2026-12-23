#[allow(clippy::wildcard_imports)]
use super::*;
use pumpkin_nbt::{Nbt, compound::NbtCompound};
use pumpkin_protocol::java::{
    client::play::CTagQueryResponse,
    server::play::{SBlockEntityTagQuery, SEntityTagQuery},
};

impl JavaClient {
    pub fn handle_block_entity_tag_query(&self, player: &Player, packet: &SBlockEntityTagQuery) {
        if player.permission_lvl.load() < PermissionLvl::Two {
            return;
        }

        let nbt_bytes = player
            .world()
            .get_block_entity(&packet.location)
            .map_or_else(
                // No tag at all is a lone end tag.
                || vec![0].into(),
                |block_entity| {
                    let mut compound = NbtCompound::new();
                    block_entity.write_nbt(&mut compound);
                    Nbt::new(String::new(), compound).write_unnamed()
                },
            );
        self.try_send_packet(&CTagQueryResponse::new(packet.transaction_id, &nbt_bytes));
    }

    pub fn handle_entity_tag_query(&self, player: &Player, packet: &SEntityTagQuery) {
        if player.permission_lvl.load() < PermissionLvl::Two {
            return;
        }

        let world = player.world();
        let Some(entity) = world
            .get_player_by_id(packet.entity_id.0)
            .map(|player| player as Arc<dyn EntityBase>)
            .or_else(|| world.get_entity_by_id(packet.entity_id.0))
        else {
            return;
        };
        let mut compound = NbtCompound::new();
        entity.write_nbt(&mut compound);

        let nbt_bytes = Nbt::new(String::new(), compound).write_unnamed();
        self.try_send_packet(&CTagQueryResponse::new(packet.transaction_id, &nbt_bytes));
    }
}
