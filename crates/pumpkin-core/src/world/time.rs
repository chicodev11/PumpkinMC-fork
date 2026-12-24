use std::sync::Arc;

use pumpkin_protocol::{bedrock::client::set_time::CSetTime, java::client::play::CUpdateTime};

use pumpkin_world::world_info::data_files::ClockState;

use super::World;

#[derive(Clone, Debug, PartialEq)]
pub struct ClockInstance {
    pub total_ticks: i64,
    pub partial_tick: f32,
    pub rate: f32,
    pub paused: bool,
}

impl Default for ClockInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl ClockInstance {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            total_ticks: 0,
            partial_tick: 0.0,
            rate: 1.0,
            paused: false,
        }
    }

    pub const fn load_from(
        &mut self,
        total_ticks: i64,
        partial_tick: f32,
        rate: f32,
        paused: bool,
    ) {
        self.total_ticks = total_ticks;
        self.partial_tick = partial_tick;
        self.rate = rate;
        self.paused = paused;
    }

    pub fn tick(&mut self) {
        if !self.paused {
            self.partial_tick += self.rate;
            let full_ticks = self.partial_tick.floor() as i32;
            self.partial_tick -= full_ticks as f32;
            self.total_ticks += full_ticks as i64;
        }
    }

    pub const fn set_total_ticks(&mut self, total_ticks: i64) {
        self.total_ticks = total_ticks;
        self.partial_tick = 0.0;
    }

    pub fn add_ticks(&mut self, ticks: i64) {
        self.total_ticks = (self.total_ticks + ticks).max(0);
    }

    pub const fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub const fn set_rate(&mut self, rate: f32) {
        self.rate = rate;
    }

    #[must_use]
    pub const fn pack_network_state(&self, advance_time: bool) -> (i64, f32, f32) {
        let paused = self.paused || !advance_time;
        let rate = if paused { 0.0 } else { self.rate };
        (self.total_ticks, self.partial_tick, rate)
    }
}

pub const OVERWORLD_CLOCK: &str = "minecraft:overworld";
pub const THE_END_CLOCK: &str = "minecraft:the_end";

/// Vanilla `DimensionType.defaultClock`.
#[must_use]
pub fn default_clock(dimension: &str) -> Option<&'static str> {
    match dimension {
        "minecraft:overworld" | "minecraft:overworld_caves" => Some(OVERWORLD_CLOCK),
        "minecraft:the_end" => Some(THE_END_CLOCK),
        _ => None,
    }
}

/// Vanilla `clockManager().getInstance(clock).totalTicks()`: the time of `clock`, which need not
/// be the one of `world`'s dimension.
#[must_use]
pub fn clock_ticks(world: &World, clock: &str) -> Option<i64> {
    let on_clock = |world: &World| {
        default_clock(world.dimension.minecraft_name).is_some_and(|name| name == clock)
    };
    if on_clock(world) {
        return Some(world.get_time_of_day());
    }
    world
        .server
        .upgrade()?
        .worlds
        .load()
        .iter()
        .find(|world| on_clock(world))
        .map(|world| world.get_time_of_day())
}

/// The `world_clock` registry id of the world's clock: the End has its own, the other
/// dimensions show the overworld's.
#[must_use]
pub fn clock_id(world: &World) -> i32 {
    i32::from(world.dimension.minecraft_name == "minecraft:the_end")
}

/// A clock with the game time. The default worlds on one clock share it (vanilla's
/// `ServerClockManager` is the server's); a world a plugin creates has its own.
#[derive(Clone, Debug)]
pub struct LevelTime {
    pub time_of_day: i64,
    pub world_age: i64,
    pub partial_tick: f32,
    pub rate: f32,
    pub paused: bool,
}

impl Default for LevelTime {
    fn default() -> Self {
        Self::new()
    }
}

impl LevelTime {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            time_of_day: 0,
            world_age: 0,
            partial_tick: 0.0,
            rate: 1.0,
            paused: false,
        }
    }

    pub const fn load_from(&mut self, time_of_day: i64, world_age: i64) {
        self.time_of_day = time_of_day;
        self.world_age = world_age;
    }

    /// The time saved in the level data for `clock`.
    #[must_use]
    pub const fn from_saved(clock: ClockState, world_age: i64) -> Self {
        Self {
            time_of_day: clock.total_ticks,
            world_age,
            partial_tick: clock.partial_tick,
            rate: clock.rate,
            paused: clock.paused,
        }
    }

    /// Vanilla `ServerClockInstance.packState`.
    #[must_use]
    pub const fn pack_state(&self) -> ClockState {
        ClockState {
            total_ticks: self.time_of_day,
            partial_tick: self.partial_tick,
            rate: self.rate,
            paused: self.paused,
        }
    }

    /// Vanilla `ServerClockManager.tick` and `ServerLevel.tickTime`. Callers that emit periodic `CUpdateTime`
    /// (`forceGameTimeSynchronization`) must do so before this increment.
    pub fn tick(&mut self, advance_time: bool) {
        self.world_age += 1;
        if advance_time && !self.paused {
            self.partial_tick += self.rate;
            let full_ticks = self.partial_tick.floor() as i32;
            self.partial_tick -= full_ticks as f32;
            self.time_of_day += full_ticks as i64;
        }
    }

    /// Tells the players of every world on `world`'s clock (vanilla `broadcastAll`; players
    /// elsewhere get this clock when they change worlds).
    pub fn send_time(&self, world: &World) {
        let Some(server) = world.server.upgrade() else {
            self.send_time_in(world);
            return;
        };
        let worlds = server.worlds.load();
        for other in worlds
            .iter()
            .filter(|other| Arc::ptr_eq(&other.level_time, &world.level_time))
        {
            self.send_time_in(other);
        }
    }

    fn send_time_in(&self, world: &World) {
        let advance_time = {
            let lock = world.level_info.load();
            lock.game_rules.advance_time
        };

        let (total_ticks, partial_tick, rate) = self.pack_network_state(advance_time);

        world.broadcast_editioned(
            &CUpdateTime::new_clock(
                self.world_age,
                clock_id(world),
                total_ticks,
                partial_tick,
                rate,
            ),
            &CSetTime::new(self.time_of_day as _),
        );
    }

    /// Vanilla `ClientboundSetTimePacket(overworld.getGameTime(), Map.of())`.
    /// Clock entries would rewind `clockManager` and can freeze client
    /// `getGameTime()` across two piston animation ticks.
    ///
    /// Vanilla `PlayerList.broadcastAll`: every player, not only this world's.
    /// Per-player serialize is intentional; version grouping is world-scoped
    /// `broadcast_editioned`.
    /// `CUpdateTime.game_time` is global, Bedrock's `CSetTime` is a day time:
    /// the overworld's would snap a Nether or End client back to it. Runs before
    /// any world ticks, so every `time_of_day` read here is this tick's.
    // Clients before 26.1 read the day time from this packet; they are not admitted (the
    // multiversion hook is the packet events), so the empty clock list is fine.
    pub fn send_game_time_sync(&self, server: &crate::server::Server) {
        let java = CUpdateTime {
            game_time: self.world_age,
            clock_updates: Vec::new(),
        };
        for world in server.worlds.load().iter() {
            let time_of_day = world.get_time_of_day();
            for player in world.players.load().iter() {
                let bedrock = CSetTime::new(player.client_time_of_day(time_of_day) as _);
                player.client.try_enqueue_packet_editioned(&java, &bedrock);
            }
        }
    }

    pub fn add_time(&mut self, time: i64) {
        self.time_of_day = (self.time_of_day + time).max(0);
    }

    pub const fn set_time(&mut self, time: i64) {
        self.time_of_day = time;
        self.partial_tick = 0.0;
    }

    pub const fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub const fn set_rate(&mut self, rate: f32) {
        self.rate = rate;
    }

    #[must_use]
    pub const fn pack_network_state(&self, advance_time: bool) -> (i64, f32, f32) {
        let paused = self.paused || !advance_time;
        let rate = if paused { 0.0 } else { self.rate };
        (self.time_of_day, self.partial_tick, rate)
    }

    #[must_use]
    pub const fn query_daytime(&self) -> i64 {
        self.time_of_day % 24000
    }

    #[must_use]
    pub const fn query_gametime(&self) -> i64 {
        self.world_age
    }

    #[must_use]
    pub const fn query_day(&self) -> i64 {
        self.time_of_day / 24000
    }

    #[must_use]
    pub const fn is_night(&self) -> bool {
        (self.time_of_day % 24000) >= 12000 && (self.time_of_day % 24000) <= 23999
    }
}

/// Bedrock `dodaylightcycle`, mirroring the `advance_time` gamerule.
#[must_use]
pub fn daylight_cycle_rule(
    advance_time: bool,
) -> pumpkin_protocol::bedrock::client::gamerules_changed::CGamerulesChanged {
    use pumpkin_protocol::bedrock::client::gamerules_changed::{
        CGamerulesChanged, GameRule, RuleValue,
    };
    CGamerulesChanged {
        rule_data: vec![GameRule {
            rule_name: "dodaylightcycle".to_string(),
            rule_can_be_modified: false,
            rule_value: RuleValue::Bool(advance_time),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::time::ClockInstance;

    #[test]
    fn clock_instance_ticking() {
        let mut clock = ClockInstance::new();
        assert_eq!(clock.total_ticks, 0);
        assert_eq!(clock.partial_tick, 0.0);
        assert_eq!(clock.rate, 1.0);
        assert!(!clock.paused);

        // Standard tick at rate 1.0
        clock.tick();
        assert_eq!(clock.total_ticks, 1);
        assert_eq!(clock.partial_tick, 0.0);

        // Half rate tick
        clock.set_rate(0.5);
        clock.tick();
        assert_eq!(clock.total_ticks, 1);
        assert_eq!(clock.partial_tick, 0.5);
        clock.tick();
        assert_eq!(clock.total_ticks, 2);
        assert_eq!(clock.partial_tick, 0.0);

        // Double rate tick
        clock.set_rate(2.0);
        clock.tick();
        assert_eq!(clock.total_ticks, 4);
        assert_eq!(clock.partial_tick, 0.0);

        // Paused clock
        clock.set_paused(true);
        clock.tick();
        assert_eq!(clock.total_ticks, 4);
    }

    #[test]
    fn saved_clock_round_trip() {
        let saved = ClockState {
            total_ticks: 13_000,
            partial_tick: 0.25,
            rate: 0.5,
            paused: true,
        };
        let time = LevelTime::from_saved(saved, 77);
        assert_eq!(time.world_age, 77);
        assert_eq!(time.pack_state(), saved);
    }

    #[test]
    fn level_time_set_and_add() {
        let mut time = LevelTime::new();
        time.set_time(1000);
        assert_eq!(time.time_of_day, 1000);
        assert_eq!(time.partial_tick, 0.0);

        time.add_time(500);
        assert_eq!(time.time_of_day, 1500);

        time.add_time(-2000);
        assert_eq!(time.time_of_day, 0);
    }
}
