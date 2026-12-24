use std::path::Path;

use pumpkin_protocol::java::client::play::CLowDiskSpaceWarning;
use pumpkin_util::PermissionLvl;
use tracing::warn;

use super::Server;

/// Vanilla `LevelStorageAccess.checkForLowDiskSpace`.
const LOW_DISK_SPACE: u64 = 64 * 1024 * 1024;

/// The free space of the disk that holds `path`, if it can be told.
fn available_space(path: &Path) -> Option<u64> {
    let path = path.canonicalize().ok()?;
    sysinfo::Disks::new_with_refreshed_list()
        .ok()?
        .iter()
        .filter(|disk| path.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(sysinfo::Disk::available_space)
}

impl Server {
    /// Vanilla `warnOnLowDiskSpace`: tells the console and the admins.
    pub fn warn_on_low_disk_space(&self) {
        let Some(space) = available_space(&self.basic_config.get_world_path()) else {
            return;
        };
        if space >= LOW_DISK_SPACE {
            return;
        }
        warn!("Low disk space! Might not be able to save the world.");
        for player in self.get_all_players() {
            if player.permission_lvl.load() >= PermissionLvl::Three {
                player.try_send_client_packet(&CLowDiskSpaceWarning::new());
            }
        }
    }
}
