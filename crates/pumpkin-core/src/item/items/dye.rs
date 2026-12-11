use std::sync::Arc;

use crate::block::entities::{BlockEntity, sign::Text};
use pumpkin_data::data_component_impl::DyeImpl;
use pumpkin_data::tag;

use crate::{
    block::{UseWithItemArgs, registry::BlockActionResult},
    item::{ItemBehaviour, ItemMetadata},
};

pub struct DyeItem;

impl ItemMetadata for DyeItem {
    fn ids() -> Box<[u16]> {
        tag::Item::C_DYES.built_in_ids().into()
    }
}

impl ItemBehaviour for DyeItem {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl DyeItem {
    pub fn apply_to_sign(
        &self,
        args: &UseWithItemArgs<'_>,
        block_entity: &Arc<dyn BlockEntity>,
        text: &Text,
    ) -> BlockActionResult {
        if !text.has_message(args.player.is_text_filtering_enabled()) {
            return BlockActionResult::PassToDefaultBlockAction;
        }
        let Some(dye) = args.item_stack.get_data_component::<DyeImpl>() else {
            return BlockActionResult::PassToDefaultBlockAction;
        };
        let dye_color = dye.color;
        if text.get_color() == dye_color {
            return BlockActionResult::PassToDefaultBlockAction;
        }

        text.set_color(dye_color);

        args.world.update_block_entity(block_entity);
        args.world.play_block_sound(
            pumpkin_data::sound::Sound::ItemDyeUse,
            pumpkin_data::sound::SoundCategory::Blocks,
            *args.position,
        );
        BlockActionResult::Success
    }
}
