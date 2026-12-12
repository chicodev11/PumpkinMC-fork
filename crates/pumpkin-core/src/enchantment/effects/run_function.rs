use std::sync::Arc;

use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::text::TextComponent;

use super::EnchantmentEntityEffectExt;
use crate::command::CommandSender;
use crate::command::context::command_source::CommandSource;
use crate::entity::Entity;
use crate::entity::player::Player;
use crate::world::World;

/// Enchantment entity effect that executes a datapack function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunFunction {
    pub function: String,
}

impl RunFunction {
    #[must_use]
    pub fn new(function: impl Into<String>) -> Self {
        Self {
            function: function.into(),
        }
    }

    pub fn apply(
        &self,
        world: &Arc<World>,
        position: Vector3<f64>,
        _owner: Option<&Arc<Player>>,
        entity: Option<&Entity>,
    ) {
        let Some(server) = world.server.upgrade() else {
            return;
        };

        let rotation = entity.map_or_else(Vector2::default, |e| {
            Vector2::new(e.yaw.load(), e.pitch.load())
        });

        // Vanilla `RunFunction.apply`: the server source of the level at permission level 2,
        // output suppressed, as the affected entity at the effect position.
        let mut source = CommandSource::new(
            CommandSender::Console,
            world.clone(),
            None,
            position,
            rotation,
            "Server".to_string(),
            TextComponent::text("Server"),
            server.clone(),
        )
        .with_maximum_permission(pumpkin_util::permission::PermissionLvl::Two)
        .with_silent();
        if let Some(target) = entity.and_then(|entity| {
            world.get_entity_by_id(entity.entity_id).or_else(|| {
                world
                    .get_player_by_id(entity.entity_id)
                    .map(|player| player as Arc<dyn crate::entity::EntityBase>)
            })
        }) {
            source = source
                .with_entity(target)
                .with_position(position)
                .with_rotation(rotation);
        }

        if let Err(err) = server
            .datapack_manager
            .execute_function(&server, &source, &self.function)
        {
            tracing::error!(
                "Enchantment run_function effect failed for non-existent function {}: {err}",
                self.function
            );
        }
    }
}

impl EnchantmentEntityEffectExt for RunFunction {
    fn apply(
        &self,
        world: &Arc<World>,
        _enchantment_level: i32,
        owner: Option<&Arc<Player>>,
        entity: Option<&Entity>,
        position: Vector3<f64>,
    ) {
        self.apply(world, position, owner, entity);
    }
}
