use pumpkin_data::packet::clientbound::play::EXPLODE;
use pumpkin_macros::java_packet;
use pumpkin_util::{math::vector3::Vector3, version::JavaMinecraftVersion};

use crate::ser::NetworkWriteExt;
use crate::{ClientPacket, IdOr, SoundEvent, codec::var_int::VarInt};

/// Notifies the client that an explosion has occurred.
///
/// This is a high-level packet that handles the visual, auditory, and physical
/// effects of an explosion in a single call. It triggers the explosion particles,
/// plays the sound at the source, and applies knockback to the player.
#[java_packet(EXPLODE)]
#[derive(Clone, PartialEq)]
pub struct CExplosion {
    /// The center coordinates of the explosion.
    pub center: Vector3<f64>,
    /// The strength/radius of the explosion.
    /// Higher values increase the visual size of the particle effect.
    pub radius: f32,
    /// The number of blocks affected/destroyed.
    pub block_count: i32,
    /// The impulse/knockback applied to the player receiving this packet.
    /// If None, no velocity change is applied.
    pub knockback: Option<Vector3<f64>>,
    /// The ID of the particle to use for the explosion (e.g., `minecraft:explosion_emitter`).
    /// Optional since 26.4.
    pub particle: Option<VarInt>,
    /// The sound to play (e.g., `minecraft:entity.generic.explode`).
    /// Optional since 26.4.
    pub sound: Option<IdOr<SoundEvent>>,
    /// Vanilla `blockParticles` (1.21.9+): the weighted debris particles the client picks
    /// from for every destroyed block, as `(particle id, scaling, speed, weight)`.
    /// Only particles without options are supported.
    pub block_particles: Vec<(VarInt, f32, f32, VarInt)>,
}

impl CExplosion {
    #[must_use]
    pub const fn new(
        center: Vector3<f64>,
        radius: f32,
        block_count: i32,
        knockback: Option<Vector3<f64>>,
        particle: Option<VarInt>,
        sound: Option<IdOr<SoundEvent>>,
    ) -> Self {
        Self {
            center,
            radius,
            block_count,
            knockback,
            particle,
            sound,
            block_particles: Vec::new(),
        }
    }

    /// Sets the debris particle pool.
    #[must_use]
    pub fn with_block_particles(
        mut self,
        block_particles: Vec<(VarInt, f32, f32, VarInt)>,
    ) -> Self {
        self.block_particles = block_particles;
        self
    }
}

impl ClientPacket for CExplosion {
    fn write_packet_data(
        &self,
        mut write: impl std::io::Write,
        version: &JavaMinecraftVersion,
    ) -> Result<(), crate::ser::WritingError> {
        // 26.4 moved the knockback to `ClientboundAddEntityMotionPacket` and made the particle and
        // sound optional.
        let modern = *version >= JavaMinecraftVersion::V_26_4;
        let particle = self.particle.or((!modern).then_some(VarInt(0)));
        let no_sound = IdOr::Value(SoundEvent {
            sound_name: "minecraft:intentionally_empty".into(),
            range: None,
        });
        let sound = self.sound.as_ref().or((!modern).then_some(&no_sound));

        if *version >= JavaMinecraftVersion::V_1_19_3 {
            write.write_f64_be(self.center.x)?;
            write.write_f64_be(self.center.y)?;
            write.write_f64_be(self.center.z)?;
        } else {
            write.write_f32_be(self.center.x as f32)?;
            write.write_f32_be(self.center.y as f32)?;
            write.write_f32_be(self.center.z as f32)?;
        }

        if *version >= JavaMinecraftVersion::V_1_21_2 {
            if *version >= JavaMinecraftVersion::V_1_21_9 {
                write.write_f32_be(self.radius)?;
                write.write_i32_be(self.block_count)?;
            }

            if !modern {
                write.write_option(&self.knockback, |w, k| {
                    w.write_f64_be(k.x)?;
                    w.write_f64_be(k.y)?;
                    w.write_f64_be(k.z)?;
                    Ok(())
                })?;
            }

            if modern {
                write.write_bool(particle.is_some())?;
            }
            if let Some(particle) = &particle {
                write.write_var_int(particle)?;
            }

            if modern {
                write.write_bool(sound.is_some())?;
            }
            if let Some(sound) = sound {
                crate::IdOr::<crate::SoundEvent>::write(sound, &mut write, |w, e| {
                    w.write_string(&e.sound_name)?;
                    w.write_option(&e.range, |w2, r| w2.write_f32_be(*r))
                })?;
            }

            if *version >= JavaMinecraftVersion::V_1_21_9 {
                write.write_var_int(&VarInt(self.block_particles.len() as i32))?;
                for (particle, scaling, speed, weight) in &self.block_particles {
                    write.write_var_int(particle)?;
                    write.write_f32_be(*scaling)?;
                    write.write_f32_be(*speed)?;
                    write.write_var_int(weight)?;
                }
            }

            // Whether the explosion sound is played, only in 26.3
            if *version == JavaMinecraftVersion::V_26_3 {
                write.write_bool(true)?;
            }
        } else {
            write.write_f32_be(self.radius)?;

            if *version >= JavaMinecraftVersion::V_1_17 {
                write.write_var_int(&VarInt(0))?;
            } else {
                write.write_i32_be(0)?;
            }

            if let Some(knockback) = self.knockback {
                write.write_f32_be(knockback.x as f32)?;
                write.write_f32_be(knockback.y as f32)?;
                write.write_f32_be(knockback.z as f32)?;
            } else {
                write.write_f32_be(0.0)?;
                write.write_f32_be(0.0)?;
                write.write_f32_be(0.0)?;
            }

            if *version >= JavaMinecraftVersion::V_1_20_3 {
                // Block interaction: 1 = DESTROY_BLOCKS
                write.write_var_int(&VarInt(1))?;

                let small_particle = VarInt(pumpkin_data::particle::Particle::Explosion as i32);
                write.write_var_int(&small_particle)?;

                write.write_var_int(&particle.unwrap_or(VarInt(0)))?;
                let sound = sound.unwrap_or(&no_sound);

                if *version >= JavaMinecraftVersion::V_1_20_5 {
                    crate::IdOr::<crate::SoundEvent>::write(sound, &mut write, |w, e| {
                        w.write_string(&e.sound_name)?;
                        w.write_option(&e.range, |w2, r| w2.write_f32_be(*r))
                    })?;
                } else {
                    let (sound_name, range) = match sound {
                        IdOr::Id(id) => {
                            let name = pumpkin_data::sound::Sound::NAMES
                                .get(*id as usize)
                                .copied()
                                .unwrap_or("minecraft:entity.generic.explode");
                            (name, None)
                        }
                        IdOr::Value(event) => (event.sound_name.as_str(), event.range),
                    };
                    write.write_string(sound_name)?;
                    write.write_option(&range, |w, r| w.write_f32_be(*r))?;
                }
            }

            // Block count: 0
            write.write_var_int(&VarInt(0))?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Seek, SeekFrom};

    use pumpkin_data::particle::Particle;
    use pumpkin_util::{math::vector3::Vector3, version::JavaMinecraftVersion};

    use crate::{ClientPacket, IdOr, VarInt};

    use super::CExplosion;

    fn encoded_particle_id(version: JavaMinecraftVersion) -> VarInt {
        let packet = CExplosion::new(
            Vector3::new(0.0, 0.0, 0.0),
            4.0,
            0,
            None,
            Some(VarInt(Particle::ExplosionEmitter as i32)),
            Some(IdOr::Id(0)),
        );
        let mut bytes = Vec::new();
        packet.write_packet_data(&mut bytes, &version).unwrap();

        let mut cursor = Cursor::new(bytes);
        cursor.seek(SeekFrom::Start(33)).unwrap();
        VarInt::decode(&mut cursor).unwrap()
    }

    #[test]
    fn explosion_particle_id_stays_latest_for_26_3() {
        assert_eq!(
            encoded_particle_id(JavaMinecraftVersion::V_26_3),
            VarInt(29)
        );
    }
}
