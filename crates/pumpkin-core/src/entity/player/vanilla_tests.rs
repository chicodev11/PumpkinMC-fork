//! Checks of the vanilla `Player` and `ServerPlayer` rules that need a real player in a world.

use std::sync::{Arc, atomic::Ordering};

use arc_swap::ArcSwap;
use pumpkin_config::{AdvancedConfiguration, BasicConfiguration, TelemetryConfig};
use pumpkin_data::{
    Block,
    damage::DamageType,
    data_component_impl::{IDSet, food::ConsumeEffect},
    effect::StatusEffect,
    entity::EntityType,
    potion::Effect,
};
use pumpkin_protocol::{ConnectionState, java::client::play::RenderType};
use pumpkin_util::{
    GameMode,
    math::{position::BlockPos, vector2::Vector2, vector3::Vector3},
    text::{TextComponent, color::NamedColor},
};
use pumpkin_world::{chunk::ChunkData, world::BlockFlags};
use uuid::Uuid;

use super::Player;
use crate::{
    data::VanillaData,
    entity::{EntityBase, r#type::from_type},
    net::{
        ClientPlatform, GameProfile, PacketRateLimiter, PlayerConfig,
        java::{JavaClient, pending::PendingConnection},
    },
    server::Server,
    world::{
        World,
        scoreboard::{CollisionRule, NameTagVisibility, NoTarget, ScoreboardObjective, Team},
    },
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct Fixture {
    _directory: tempfile::TempDir,
    server: Arc<Server>,
    world: Arc<World>,
    peers: Vec<tokio::io::DuplexStream>,
}

impl Fixture {
    fn new() -> TestResult<Self> {
        let directory = tempfile::tempdir()?;
        let basic = BasicConfiguration {
            default_level_name: directory
                .path()
                .join("world")
                .to_string_lossy()
                .into_owned(),
            allow_nether: false,
            allow_end: false,
            ..Default::default()
        };
        let mut advanced = AdvancedConfiguration::default();
        advanced.networking.bedrock.online_mode = false;
        let server = Server::new(
            basic,
            advanced,
            TelemetryConfig::default(),
            VanillaData::default(),
            vec![],
        )?;
        let world = server.worlds.load().first().cloned().ok_or("No world")?;
        for x in -2..=2 {
            for z in -2..=2 {
                world
                    .level
                    .loaded_chunks
                    .insert(Vector2::new(x, z), ChunkData::empty_sync(x, z));
            }
        }
        Ok(Self {
            _directory: directory,
            server,
            world,
            peers: Vec::new(),
        })
    }

    fn player(&mut self, name: &str) -> TestResult<Arc<Player>> {
        let (transport, peer) = tokio::io::duplex(1 << 20);
        self.peers.push(peer);
        let (read, write) = tokio::io::split(transport);
        let pending = PendingConnection::from_transport(
            Box::new(read),
            Box::new(write),
            "127.0.0.1:25565".parse()?,
            0,
            PacketRateLimiter::new(false, 0.0, 0.0),
            Arc::downgrade(&self.server),
        );
        let profile = GameProfile {
            id: Uuid::new_v4(),
            name: name.into(),
            properties: ArcSwap::from_pointee(vec![]),
            profile_actions: None,
        };
        let mut client =
            JavaClient::from_pending(pending, profile.clone(), PlayerConfig::default());
        client.connection_state.store(ConnectionState::Play);
        client.start_outgoing_packet_task();
        let player = Arc::new(Player::new(
            Arc::new(ClientPlatform::Java(client)),
            profile,
            PlayerConfig::default(),
            &self.world,
            GameMode::Survival,
        ));
        self.world.add_player(&player)?;
        player.set_client_loaded(true);
        player.get_entity().set_pos(Vector3::new(8.5, 200.0, 8.5));
        Ok(player)
    }

    fn follow(&self, criteria: &[&str]) {
        let mut scoreboard = self
            .world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for criterion in criteria {
            scoreboard.add_objective(
                &NoTarget,
                ScoreboardObjective::new(
                    *criterion,
                    TextComponent::text((*criterion).to_string()),
                    RenderType::Integer,
                    None,
                    *criterion,
                ),
            );
        }
    }

    fn score(&self, holder: &dyn EntityBase, criterion: &str) -> Option<i32> {
        self.world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_score_value(&holder.get_scoreboard_name(), criterion)
    }

    fn join_team(&self, holder: &dyn EntityBase, color: NamedColor) {
        self.world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .add_team(
                &NoTarget,
                Team {
                    name: color.name().to_string(),
                    display_name: TextComponent::text(color.name()),
                    options: 3,
                    nametag_visibility: NameTagVisibility::Always,
                    collision_rule: CollisionRule::Always,
                    color: Some(color),
                    player_prefix: TextComponent::empty(),
                    player_suffix: TextComponent::empty(),
                    players: vec![holder.get_scoreboard_name()],
                },
            );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn values_and_statistics_reach_their_criteria() -> TestResult {
    const JUMP: &str = "minecraft.custom:minecraft.jump";
    let mut fixture = Fixture::new()?;
    let player = fixture.player("Scores")?;
    fixture.follow(&["health", "food", "air", "xp", "level", JUMP]);

    player.tick_criteria_scores();
    player.living_entity.health.store(12.5);
    player.add_experience_points(10);
    player.set_experience_level(30, false);
    player.tick_criteria_scores();
    player.jump();
    player.jump();

    assert_eq!(fixture.score(player.as_ref(), "health"), Some(13));
    assert_eq!(fixture.score(player.as_ref(), "food"), Some(20));
    assert_eq!(fixture.score(player.as_ref(), "air"), Some(300));
    // Setting the level leaves the points ever given alone.
    assert_eq!(fixture.score(player.as_ref(), "xp"), Some(10));
    assert_eq!(fixture.score(player.as_ref(), "level"), Some(30));
    assert_eq!(fixture.score(player.as_ref(), JUMP), Some(2));

    player.add_experience_levels(-31);
    player.tick_criteria_scores();
    assert_eq!(fixture.score(player.as_ref(), "xp"), Some(0));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_kill_counts_for_both_sides() -> TestResult {
    let mut fixture = Fixture::new()?;
    let killer = fixture.player("Killer")?;
    let victim = fixture.player("Victim")?;
    fixture.follow(&[
        "deathCount",
        "totalKillCount",
        "playerKillCount",
        "teamkill.blue",
        "teamkill.white",
        "killedByTeam.white",
        "minecraft.killed:minecraft.player",
        "minecraft.killed_by:minecraft.player",
    ]);
    // White is a colour of its own, not "no colour".
    fixture.join_team(killer.as_ref(), NamedColor::White);
    fixture.join_team(victim.as_ref(), NamedColor::Blue);

    assert!(victim.damage_with_context(
        victim.as_ref(),
        1000.0,
        DamageType::PLAYER_ATTACK,
        None,
        Some(killer.as_ref()),
        Some(killer.as_ref()),
    ));

    let score = |holder: &Arc<Player>, criterion| fixture.score(holder.as_ref(), criterion);
    assert_eq!(score(&victim, "deathCount"), Some(1));
    assert_eq!(score(&victim, "killedByTeam.white"), Some(1));
    assert_eq!(
        score(&victim, "minecraft.killed_by:minecraft.player"),
        Some(1)
    );
    assert_eq!(score(&killer, "totalKillCount"), Some(1));
    assert_eq!(score(&killer, "playerKillCount"), Some(1));
    assert_eq!(score(&killer, "teamkill.blue"), Some(1));
    assert_eq!(score(&killer, "teamkill.white"), None);
    assert_eq!(score(&killer, "deathCount"), None);
    // Vanilla only counts `killed` in `LivingEntity.die`, which players do not run.
    assert_eq!(score(&killer, "minecraft.killed:minecraft.player"), None);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn an_entity_that_cannot_be_attacked_keeps_the_charge() -> TestResult {
    let mut fixture = Fixture::new()?;
    let player = fixture.player("Attacker")?;
    let pos = Vector3::new(8.5, 200.0, 8.5);
    for (entity_type, attacked) in [
        (&EntityType::ARROW, false),
        (&EntityType::FALLING_BLOCK, false),
        (&EntityType::LEASH_KNOT, false),
        (&EntityType::PIG, true),
    ] {
        let target = from_type(entity_type, pos, &fixture.world, Uuid::new_v4());
        player.last_attacked_ticks.store(100, Ordering::Relaxed);
        player.attack(&target);
        assert_eq!(
            player.last_attacked_ticks.load(Ordering::Relaxed) == 0,
            attacked,
            "{}",
            entity_type.resource_name
        );
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn remove_effects_takes_a_tag() -> TestResult {
    let mut fixture = Fixture::new()?;
    let player = fixture.player("Milk")?;
    let packs = &fixture.server.datapack_manager;
    packs.insert_tag("mob_effect", "test:slow", &["minecraft:slowness"]);
    packs.insert_tag(
        "mob_effect",
        "test:bad",
        &["minecraft:poison", "#test:slow"],
    );
    packs.insert_tag(
        "mob_effect",
        "test:broken",
        &["minecraft:speed", "#test:none"],
    );
    for effect_type in [
        &StatusEffect::POISON,
        &StatusEffect::SLOWNESS,
        &StatusEffect::SPEED,
    ] {
        assert!(player.living_entity.add_effect(Effect {
            effect_type,
            duration: 200,
            amplifier: 0,
            ambient: false,
            show_particles: true,
            show_icon: true,
            blend: false,
        }));
    }

    // A tag nobody has, and one that names a missing tag, hold nothing.
    for (tag, left) in [
        ("test:none", [true, true, true]),
        ("test:broken", [true, true, true]),
        ("test:bad", [false, false, true]),
    ] {
        player.living_entity.apply_consume_effects(
            player.as_ref(),
            &[ConsumeEffect::RemoveEffects(IDSet::Tag(tag.into()))],
        );
        let has = [
            &StatusEffect::POISON,
            &StatusEffect::SLOWNESS,
            &StatusEffect::SPEED,
        ]
        .map(|effect| player.living_entity.has_effect(effect));
        assert_eq!(has, left, "{tag}");
    }
    Ok(())
}

/// The packets sent to `peer` so far, without their length prefixes.
async fn received(peer: &mut tokio::io::DuplexStream) -> Vec<Vec<u8>> {
    use tokio::io::AsyncReadExt;

    let mut bytes = Vec::new();
    let mut buffer = [0; 4096];
    while let Ok(Ok(read @ 1..)) = tokio::time::timeout(
        std::time::Duration::from_millis(300),
        peer.read(&mut buffer),
    )
    .await
    {
        bytes.extend_from_slice(&buffer[..read]);
    }
    let mut packets = Vec::new();
    let mut rest = bytes.as_slice();
    while !rest.is_empty() {
        let (mut length, mut used) = (0, 0);
        loop {
            length |= usize::from(rest[used] & 0x7F) << (7 * used);
            used += 1;
            if rest[used - 1] < 0x80 {
                break;
            }
        }
        packets.push(rest[used..used + length].to_vec());
        rest = &rest[used + length..];
    }
    packets
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mobs_effects_are_told_to_its_riders_only() -> TestResult {
    let mut fixture = Fixture::new()?;
    let rider = fixture.player("Rider")?;
    let bystander = fixture.player("Bystander")?;
    let pig = from_type(
        &EntityType::PIG,
        Vector3::new(8.5, 200.0, 8.5),
        &fixture.world,
        Uuid::new_v4(),
    );
    fixture.world.spawn_entity(pig.clone());
    let living = pig.get_living_entity().ok_or("a pig lives")?;
    let effect = Effect {
        effect_type: &StatusEffect::SPEED,
        duration: 200,
        amplifier: 0,
        ambient: false,
        show_particles: true,
        show_icon: true,
        blend: false,
    };
    let ClientPlatform::Java(client) = rider.client.as_ref() else {
        return Err("a Java player".into());
    };
    let update = client.serialize_packet(&living.effect_packet(&effect, false))?;
    let remove = client.serialize_packet(
        &pumpkin_protocol::java::client::play::CRemoveMobEffect::new(
            living.entity.entity_id.into(),
            i32::from(StatusEffect::SPEED.id).into(),
        ),
    )?;
    let told = |packets: &[Vec<u8>], wanted: &[u8]| packets.iter().any(|p| p == wanted);

    living.add_effect(effect);
    for peer in &mut fixture.peers {
        assert!(!told(&received(peer).await, &update));
    }

    // Mounting shows the vehicle's effects, dismounting takes them away again.
    let rider_entity: Arc<dyn EntityBase> = rider.clone();
    pig.get_entity().add_passenger(pig.clone(), rider_entity);
    assert!(told(&received(&mut fixture.peers[0]).await, &update));
    pig.get_entity().remove_passenger(rider.entity_id());
    assert!(told(&received(&mut fixture.peers[0]).await, &remove));

    let rider_entity: Arc<dyn EntityBase> = rider.clone();
    pig.get_entity().add_passenger(pig.clone(), rider_entity);
    received(&mut fixture.peers[0]).await;
    living.remove_effect(&StatusEffect::SPEED);
    assert!(told(&received(&mut fixture.peers[0]).await, &remove));
    assert!(!told(&received(&mut fixture.peers[1]).await, &remove));
    assert_ne!(rider.entity_id(), bystander.entity_id());
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_drops_from_a_block_with_block_drops_off() -> TestResult {
    let fixture = Fixture::new()?;
    let pos = BlockPos::new(8, 200, 8);
    let items = || {
        fixture
            .world
            .entities
            .load()
            .iter()
            .filter(|entity| entity.get_entity().entity_type == &EntityType::ITEM)
            .count()
    };
    let break_dirt = |drops: bool| {
        fixture.world.level_info.rcu(|info| {
            let mut info = (**info).clone();
            info.game_rules.block_drops = drops;
            info
        });
        fixture
            .world
            .set_block_state(&pos, Block::DIRT.default_state.id, BlockFlags::NOTIFY_ALL);
        fixture
            .world
            .break_block(&pos, None, BlockFlags::NOTIFY_ALL);
    };

    break_dirt(false);
    assert_eq!(items(), 0);
    break_dirt(true);
    assert_eq!(items(), 1);
    Ok(())
}
