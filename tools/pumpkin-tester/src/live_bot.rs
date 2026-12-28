//! A headless player for any server of the current version, driven by lines on stdin.
//!
//! `LIVE_BOT=127.0.0.1:25599 pumpkin-tester` joins that server (offline mode, no compression)
//! instead of running the tests. `tools/vanilla-compare/live` uses it to play on a vanilla server.
//! It answers what a client must answer (teleports, keep alives, chunk batches) by itself.

use std::{net::SocketAddr, time::Duration};

use pumpkin_data::packet::CURRENT_MC_VERSION;
use pumpkin_protocol::{
    RawPacket, ServerPacket,
    codec::{item_stack_seralizer::OptionalItemStackHash, var_int::VarInt},
    java::{
        client::play::{CChunkBatchEnd, CKeepAlive, COpenScreen, CPlayerPosition, CSpawnEntity},
        server::play::{
            SAttack, SChunkBatch, SClickSlot, SClientCommand, SClientTickEnd, SCloseContainer,
            SConfirmTeleport, SContainerButtonClick, SInteract, SKeepAlive, SPlayerAction,
            SPlayerInput, SSwingArm, SUseItem, SUseItemOn, SlotActionType,
        },
    },
    packet::MultiVersionJavaPacket,
    ser::NetworkReadExt,
};
use pumpkin_util::math::{position::BlockPos, vector3::Vector3};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    time::interval,
};

use crate::bot::HeadlessBot;

struct LiveBot {
    bot: HeadlessBot,
    sequence: i32,
    /// The entity spawned last, what `attack` and `interact` act on.
    last_entity: i32,
    window: i32,
}

#[expect(clippy::print_stdout, reason = "the driver waits for these lines")]
pub async fn run(addr: &str) -> Result<(), String> {
    let addr: SocketAddr = addr
        .parse()
        .map_err(|err| format!("LIVE_BOT is not an address: {err}"))?;
    let mut live = LiveBot {
        bot: HeadlessBot::connect_and_join(addr, "LiveBot").await?,
        sequence: 0,
        last_entity: 0,
        window: 0,
    };
    println!("joined");

    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut client_tick = interval(Duration::from_millis(50));
    loop {
        tokio::select! {
            line = lines.next_line() => match line {
                Ok(Some(line)) if line != "quit" => {
                    if let Err(err) = live.command(&line).await {
                        println!("{line}: {err}");
                    }
                }
                _ => return Ok(()),
            },
            packet = live.bot.next_packet() => live.answer(&packet?).await?,
            _ = client_tick.tick() => live.bot.send_packet(&SClientTickEnd).await?,
        }
    }
}

impl LiveBot {
    async fn answer(&mut self, packet: &RawPacket) -> Result<(), String> {
        let version = CURRENT_MC_VERSION;
        let mut payload = &packet.payload[..];
        let failed = |err| format!("Failed to read packet {}: {err}", packet.id);
        if packet.id == CPlayerPosition::to_id(version) {
            let position = CPlayerPosition::read(&mut payload, &version).map_err(failed)?;
            self.bot.position = position.position;
            self.bot
                .send_packet(&SConfirmTeleport {
                    teleport_id: position.teleport_id,
                    position: position.position,
                    yaw: position.yaw,
                    pitch: position.pitch,
                })
                .await?;
        } else if packet.id == CKeepAlive::to_id(version) {
            let keep_alive_id = payload.get_i64_be().map_err(failed)?;
            self.bot.send_packet(&SKeepAlive { keep_alive_id }).await?;
        } else if packet.id == CChunkBatchEnd::to_id(version) {
            self.bot
                .send_packet(&SChunkBatch {
                    chunks_per_tick: 20.0,
                })
                .await?;
        } else if packet.id == CSpawnEntity::to_id(version) {
            self.last_entity = payload.get_var_int().map_err(failed)?.0;
        } else if packet.id == COpenScreen::to_id(version) {
            self.window = payload.get_var_int().map_err(failed)?.0;
        }
        Ok(())
    }

    async fn player_action(&mut self, status: i32, position: BlockPos) -> Result<(), String> {
        self.sequence += 1;
        self.bot
            .send_packet(&SPlayerAction {
                status: VarInt(status),
                position,
                face: 1,
                sequence: VarInt(self.sequence),
            })
            .await
    }

    /// `name number...`, see the match arms.
    async fn command(&mut self, line: &str) -> Result<(), String> {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or_default();
        let numbers = words
            .map(|w| w.parse::<f64>().map_err(|err| format!("{w}: {err}")))
            .collect::<Result<Vec<_>, _>>()?;
        let number = |i: usize| numbers.get(i).copied().unwrap_or_default();
        let int = |i: usize| number(i) as i32;
        let block = BlockPos::new(int(0), int(1), int(2));
        match name {
            "slot" => self.bot.set_held_item(int(0) as i16).await,
            "move" => {
                let position = Vector3::new(number(0), number(1), number(2));
                self.bot.move_to(position, number(3) != 0.0).await
            }
            "input" => {
                let input = int(0) as i8;
                self.bot.send_packet(&SPlayerInput { input }).await
            }
            "use" => {
                self.sequence += 1;
                self.bot
                    .send_packet(&SUseItemOn {
                        hand: VarInt(0),
                        position: block,
                        face: VarInt(numbers.get(3).map_or(1, |face| *face as i32)),
                        cursor_pos: Vector3::new(0.5, 1.0, 0.5),
                        inside_block: false,
                        is_against_world_border: false,
                        sequence: VarInt(self.sequence),
                    })
                    .await
            }
            "item" => {
                self.sequence += 1;
                self.bot
                    .send_packet(&SUseItem {
                        hand: VarInt(int(0)),
                        sequence: VarInt(self.sequence),
                        yaw: number(1) as f32,
                        pitch: number(2) as f32,
                    })
                    .await
            }
            // Statuses of `SPlayerAction`: 0 start, 1 cancel, 2 finish, 3 drop stack, 4 drop,
            // 5 release the item in use, 6 swap hands.
            "action" => {
                let position = BlockPos::new(int(1), int(2), int(3));
                self.player_action(int(0), position).await
            }
            "attack" => {
                let entity_id = VarInt(self.last_entity);
                self.bot.send_packet(&SAttack { entity_id }).await?;
                self.bot.send_packet(&SSwingArm { hand: VarInt(0) }).await
            }
            "interact" => {
                self.bot
                    .send_packet(&SInteract {
                        entity_id: VarInt(self.last_entity),
                        r#type: VarInt(2),
                        target_position: Some(Vector3::new(0.0, 0.5, 0.0)),
                        hand: Some(VarInt(0)),
                        sneaking: int(0) != 0,
                    })
                    .await
            }
            // slot, button, mode
            "click" => {
                let mode = SlotActionType::try_from(int(2)).map_err(|_| "bad mode".to_string())?;
                self.bot
                    .send_packet(&SClickSlot {
                        sync_id: VarInt(self.window),
                        revision: VarInt(0),
                        slot: int(0) as i16,
                        button: int(1) as i8,
                        mode,
                        length_of_array: VarInt(0),
                        array_of_changed_slots: Vec::new(),
                        carried_item: OptionalItemStackHash(None),
                    })
                    .await
            }
            "button" => {
                self.bot
                    .send_packet(&SContainerButtonClick {
                        window_id: VarInt(self.window),
                        button_id: VarInt(int(0)),
                    })
                    .await
            }
            "close" => {
                let window_id = VarInt(self.window);
                self.window = 0;
                self.bot.send_packet(&SCloseContainer { window_id }).await
            }
            "client" => {
                let packet = SClientCommand::new(VarInt(int(0)));
                self.bot.send_packet(&packet).await
            }
            _ => Err("unknown command".into()),
        }
    }
}
