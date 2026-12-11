use super::World;
use pumpkin_protocol::java::client::play::{CGameEvent, GameEvent};
use pumpkin_world::world_info::data_files::WeatherData;
use rand::RngExt;

// Weather timing constants
const RAIN_DELAY_MIN: i32 = 12_000;
const RAIN_DELAY_MAX: i32 = 180_000;
const RAIN_DURATION_MIN: i32 = 12_000;
const RAIN_DURATION_MAX: i32 = 24_000;
const THUNDER_DELAY_MIN: i32 = 12_000;
const THUNDER_DELAY_MAX: i32 = 180_000;
const THUNDER_DURATION_MIN: i32 = 3_600;
const THUNDER_DURATION_MAX: i32 = 15_600;

const WEATHER_TRANSITION_SPEED: f32 = 0.01;

pub struct Weather {
    pub clear_weather_time: i32,
    pub raining: bool,
    pub rain_time: i32,
    pub thundering: bool,
    pub thunder_time: i32,

    pub rain_level: f32,
    pub old_rain_level: f32,
    pub thunder_level: f32,
    pub old_thunder_level: f32,
}

impl Default for Weather {
    fn default() -> Self {
        Self::new()
    }
}

impl Weather {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            clear_weather_time: 0,
            raining: false,
            rain_time: 0,
            thundering: false,
            thunder_time: 0,
            rain_level: 0.0,
            old_rain_level: 0.0,
            thunder_level: 0.0,
            old_thunder_level: 0.0,
        }
    }

    /// The saved weather, with the levels of vanilla `ServerLevel.prepareWeather`.
    #[must_use]
    pub const fn from_saved(data: &WeatherData) -> Self {
        let mut weather = Self::new();
        weather.clear_weather_time = data.clear_weather_time;
        weather.rain_time = data.rain_time;
        weather.raining = data.raining;
        weather.thunder_time = data.thunder_time;
        weather.thundering = data.thundering;
        if data.raining {
            weather.rain_level = 1.0;
            if data.thundering {
                weather.thunder_level = 1.0;
            }
        }
        weather
    }

    #[must_use]
    pub const fn pack(&self, data_version: i32) -> WeatherData {
        WeatherData {
            rain_time: self.rain_time,
            raining: self.raining,
            thundering: self.thundering,
            thunder_time: self.thunder_time,
            clear_weather_time: self.clear_weather_time,
            data_version,
        }
    }

    /// Vanilla `ServerLevel.setWeatherParameters` (`/weather`): the client hears of it once
    /// the levels move in `tick_weather`.
    pub const fn set_weather_parameters(
        &mut self,
        clear_time: i32,
        rain_time: i32,
        raining: bool,
        thundering: bool,
    ) {
        self.clear_weather_time = clear_time;
        self.rain_time = rain_time;
        self.thunder_time = rain_time;
        self.raining = raining;
        self.thundering = thundering;
    }

    /// Vanilla `Level.isRaining` without the `canHaveWeather` part.
    #[must_use]
    pub fn is_raining_level(&self) -> bool {
        self.rain_level > 0.2
    }

    /// Vanilla `Level.isThundering` (`getThunderLevel` is scaled by the rain level).
    #[must_use]
    pub fn is_thundering_level(&self) -> bool {
        self.thunder_level * self.rain_level > 0.9
    }

    /// Vanilla `ServerLevel.advanceWeatherCycle`.
    pub fn tick_weather(&mut self, world: &World) {
        let can_have_weather = world.can_have_weather();
        let was_raining = can_have_weather && self.is_raining_level();
        if can_have_weather {
            if world.level_info.load().game_rules.advance_weather {
                self.advance_weather_cycle();
            }
            self.old_thunder_level = self.thunder_level;
            self.thunder_level = if self.thundering {
                self.thunder_level + WEATHER_TRANSITION_SPEED
            } else {
                self.thunder_level - WEATHER_TRANSITION_SPEED
            }
            .clamp(0.0, 1.0);
            self.old_rain_level = self.rain_level;
            self.rain_level = if self.raining {
                self.rain_level + WEATHER_TRANSITION_SPEED
            } else {
                self.rain_level - WEATHER_TRANSITION_SPEED
            }
            .clamp(0.0, 1.0);
        }

        // Level changes go to the dimension, the start and stop to everyone.
        #[expect(clippy::float_cmp, reason = "vanilla compares the floats exactly")]
        if self.old_rain_level != self.rain_level {
            world.broadcast_packet_all(&CGameEvent::new(
                GameEvent::RainLevelChange,
                self.rain_level,
            ));
        }
        #[expect(clippy::float_cmp, reason = "vanilla compares the floats exactly")]
        if self.old_thunder_level != self.thunder_level {
            world.broadcast_packet_all(&CGameEvent::new(
                GameEvent::ThunderLevelChange,
                self.thunder_level,
            ));
        }
        let is_raining = can_have_weather && self.is_raining_level();
        if was_raining != is_raining
            && let Some(server) = world.server.upgrade()
        {
            server.broadcast_packet_all(&CGameEvent::new(
                if was_raining {
                    GameEvent::EndRaining
                } else {
                    GameEvent::BeginRaining
                },
                0.0,
            ));
            server.broadcast_packet_all(&CGameEvent::new(
                GameEvent::RainLevelChange,
                self.rain_level,
            ));
            server.broadcast_packet_all(&CGameEvent::new(
                GameEvent::ThunderLevelChange,
                self.thunder_level,
            ));
        }
    }

    fn advance_weather_cycle(&mut self) {
        // Removed async since there are no await calls
        if self.clear_weather_time > 0 {
            self.clear_weather_time -= 1;
            self.thunder_time = i32::from(!self.thundering);
            self.rain_time = i32::from(!self.raining);
            self.thundering = false;
            self.raining = false;
        } else {
            // Handle thunder timing
            if self.thunder_time > 0 {
                self.thunder_time -= 1;
                if self.thunder_time == 0 {
                    self.thundering = !self.thundering;
                }
            } else if self.thundering {
                self.thunder_time =
                    rand::rng().random_range(THUNDER_DURATION_MIN..=THUNDER_DURATION_MAX);
            } else {
                self.thunder_time = rand::rng().random_range(THUNDER_DELAY_MIN..=THUNDER_DELAY_MAX);
            }

            // Handle rain timing
            if self.rain_time > 0 {
                self.rain_time -= 1;
                if self.rain_time == 0 {
                    self.raining = !self.raining;
                }
            } else if self.raining {
                self.rain_time = rand::rng().random_range(RAIN_DURATION_MIN..=RAIN_DURATION_MAX);
            } else {
                self.rain_time = rand::rng().random_range(RAIN_DELAY_MIN..=RAIN_DELAY_MAX);
            }
        }
    }

    /// Vanilla `ServerLevel.resetWeatherCycle`: the clear time is kept.
    pub const fn reset_weather_cycle(&mut self) {
        self.rain_time = 0;
        self.raining = false;
        self.thunder_time = 0;
        self.thundering = false;
    }
}

impl Clone for Weather {
    fn clone(&self) -> Self {
        Self {
            clear_weather_time: self.clear_weather_time,
            raining: self.raining,
            rain_time: self.rain_time,
            thundering: self.thundering,
            thunder_time: self.thunder_time,
            rain_level: self.rain_level,
            old_rain_level: self.old_rain_level,
            thunder_level: self.thunder_level,
            old_thunder_level: self.old_thunder_level,
        }
    }
}
