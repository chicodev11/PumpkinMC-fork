use std::sync::Arc;

use pumpkin_data::dimension::Dimension;
use pumpkin_protocol::{
    bedrock::client::{CSetSpawnPosition, SpawnPositionType},
    java::client::play::CPlayerSpawnPosition,
};
use pumpkin_util::math::{position::BlockPos, vector2::Vector2};
use pumpkin_world::chunk::ChunkHeightmapType;

use super::Server;
use crate::world::World;

/// Vanilla `LevelData.RespawnData`: where players without a respawn point of their own appear.
pub struct RespawnData {
    pub world: Arc<World>,
    pub position: BlockPos,
    pub yaw: f32,
    pub pitch: f32,
}

impl RespawnData {
    /// What the compass of a Java client points at.
    #[must_use]
    pub fn java_packet(&self) -> CPlayerSpawnPosition {
        CPlayerSpawnPosition::new(
            self.position,
            self.yaw,
            self.pitch,
            self.world.dimension.minecraft_name.to_owned(),
        )
    }

    fn is_within_border(&self) -> bool {
        self.world.is_within_border(&self.position)
    }

    /// Vanilla `Level.getWorldBorderAdjustedRespawnData`: a spawn outside of the world border
    /// moves to the top of the column at its centre.
    fn adjusted_to_border(mut self) -> Self {
        if !self.is_within_border() {
            let (x, z) = self.world.border_center();
            let y = self
                .world
                .get_heightmap_height(ChunkHeightmapType::MotionBlocking, x, z);
            self.position = BlockPos::new(x, y, z);
        }
        self
    }
}

impl Server {
    /// Vanilla `findRespawnDimension`: the world the spawn is in, else the overworld.
    #[must_use]
    pub fn respawn_world(&self) -> Arc<World> {
        let info = self.level_info.load();
        let dimension =
            Dimension::from_name(&info.spawn_dimension).unwrap_or(&Dimension::OVERWORLD);
        self.get_world_from_dimension(dimension)
    }

    /// The spawn as it was set, wherever the world border is.
    #[must_use]
    pub fn set_respawn_point(&self) -> RespawnData {
        let world = self.respawn_world();
        let info = self.level_info.load();
        RespawnData {
            world,
            position: BlockPos::new(info.spawn_x, info.spawn_y, info.spawn_z),
            yaw: info.spawn_yaw,
            pitch: info.spawn_pitch,
        }
    }

    /// Vanilla `MinecraftServer.getRespawnData`.
    #[must_use]
    pub fn respawn_data(&self) -> RespawnData {
        self.set_respawn_point().adjusted_to_border()
    }

    /// [`Self::respawn_data`] with the centre of the world border loaded if the spawn moves there.
    pub async fn loaded_respawn_data(&self) -> RespawnData {
        let data = self.set_respawn_point();
        if !data.is_within_border() {
            let (x, z) = data.world.border_center();
            data.world
                .level
                .get_or_fetch_chunk(Vector2::new(x >> 4, z >> 4), |_| ())
                .await;
        }
        data.adjusted_to_border()
    }

    /// Vanilla `MinecraftServer.setRespawnData`: also turns everyone's compass.
    pub fn set_respawn_data(&self, data: &RespawnData) {
        self.level_info.rcu(|info| {
            let mut info = (**info).clone();
            info.spawn_x = data.position.0.x;
            info.spawn_y = data.position.0.y;
            info.spawn_z = data.position.0.z;
            info.spawn_yaw = data.yaw;
            info.spawn_pitch = data.pitch;
            data.world
                .dimension
                .minecraft_name
                .clone_into(&mut info.spawn_dimension);
            info
        });
        let java = data.java_packet();
        let bedrock = CSetSpawnPosition {
            spawn_position_type: SpawnPositionType::WorldRespawn,
            block_position: data.position,
            dimension_type: crate::entity::player::bedrock_dimension_id(&data.world).into(),
            spawn_block_pos: data.position,
        };
        for world in self.worlds.load().iter() {
            world.broadcast_editioned(&java, &bedrock);
        }
    }
}
