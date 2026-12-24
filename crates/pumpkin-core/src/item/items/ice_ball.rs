use crate::block::registry::BlockActionResult;
use rand::{RngExt, rng};
use std::sync::Arc;

use crate::entity::Entity;
use crate::entity::EntityBase;
use crate::entity::player::Player;
use crate::entity::projectile::ice_ball::IceBallEntity;
use crate::item::{ItemBehaviour, ItemMetadata};
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::statistic::StatisticCategory;

/// Vanilla 26.4 `IceBallItem`.
pub struct IceBallItem;

impl ItemMetadata for IceBallItem {
    fn ids() -> Box<[u16]> {
        [Item::ICE_BALL.id].into()
    }
}

/// Vanilla `IceBallItem.PROJECTILE_SHOOT_POWER`.
const POWER: f32 = 1.5;

impl ItemBehaviour for IceBallItem {
    fn normal_use(&self, item: &Item, player: &Player) -> BlockActionResult {
        let (yaw, pitch) = player.rotation();
        self.normal_use_with_hand(item, player, yaw, pitch, pumpkin_util::Hand::Right)
    }

    fn normal_use_with_hand(
        &self,
        _item: &Item,
        player: &Player,
        yaw: f32,
        pitch: f32,
        hand: pumpkin_util::Hand,
    ) -> BlockActionResult {
        let mut stack = match hand {
            pumpkin_util::Hand::Right => player.inventory.held_item(),
            pumpkin_util::Hand::Left => player.inventory.off_hand_item(),
        };
        if stack.is_empty() || stack.item.id != Item::ICE_BALL.id {
            return BlockActionResult::Pass;
        }

        let position = player.position();
        let world = player.world();
        world.play_sound_fine(
            Sound::EntityIceBallThrow,
            SoundCategory::Players,
            &position,
            0.5,
            0.4 / rng().random::<f32>().mul_add(0.4, 0.8),
        );
        let entity = Entity::new(world.clone(), position, &EntityType::ICE_BALL);
        let ice_ball = IceBallEntity::new_shot(entity, player.get_entity());
        ice_ball.set_item_stack(stack.copy_with_count(1));
        ice_ball
            .thrown
            .shoot_from_rotation(player.get_entity(), pitch, yaw, 0.0, POWER, 1.0);
        let projectile: Arc<dyn crate::entity::EntityBase> = Arc::new(ice_ball);
        // Paper `PlayerLaunchProjectileEvent`
        let Some(consume) = player.launch_projectile_event(&stack, &projectile) else {
            return BlockActionResult::Pass;
        };
        world.spawn_entity(projectile);

        let item_id = stack.item.id;
        if consume {
            stack.decrement_unless_creative(player.gamemode.load(), 1);
        }
        match hand {
            pumpkin_util::Hand::Right => player.inventory.set_held_item(stack),
            pumpkin_util::Hand::Left => player
                .inventory
                .set_stack_in_hand(pumpkin_util::Hand::Left, stack),
        }
        player.increment_stat(StatisticCategory::Used, i32::from(item_id), 1);
        BlockActionResult::Success
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
