use arc_swap::ArcSwap;
use pumpkin_data::{packet::CURRENT_MC_VERSION, translation};
use pumpkin_protocol::{
    ConnectionState, Label, Link, LinkType,
    java::client::{
        config::{
            CCodeOfConduct, CConfigAddResourcePack, CConfigServerLinks, CFeatureFlags,
            CFinishConfig, CKnownPacks, CRegistryData, CUpdateTags,
        },
        login::{CLoginSuccess, CSetCompression},
    },
    java::server::login::{
        SEncryptionResponse, SLoginCookieResponse, SLoginPluginResponse, SLoginStart,
    },
};
use pumpkin_util::text::TextComponent;
use std::sync::Arc;
use tracing::debug;
use uuid::Uuid;

use crate::{
    net::{
        EncryptionError, GameProfile, PacketHandlerResult,
        authentication::{self, AuthError},
        is_valid_player_name,
        java::pending::{ConfigurationTask, PendingConnection},
        offline_uuid,
        proxy::{bungeecord, velocity, vine},
    },
    server::Server,
};

pub mod cookie_response;
pub mod encryption_response;
pub mod key;
pub mod known_packs;
pub mod login_acknowledged;
pub mod login_start;
pub mod plugin_response;
pub mod session_keys;
