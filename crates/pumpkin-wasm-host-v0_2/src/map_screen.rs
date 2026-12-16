//! `map-screen`: RGB frames turned into map colors natively and sent as map patches.

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use bytes::Bytes;
use pumpkin_data::map_color::MapColor;
use pumpkin_protocol::VarInt;
use pumpkin_protocol::java::client::play::{CMapItemData, MapPatch};
use pumpkin_wasm_host_common::state::PluginHostState;
use rayon::prelude::*;
use tokio::sync::Mutex;
use wasmtime::component::{Accessor, HasSelf, Resource};

use crate::AccessorExt;
use crate::pumpkin::plugin::map_screen::{self, DitherMode, Screen};
use crate::pumpkin::plugin::uuid::Uuid;
use crate::uuid::UuidExt;

const MAP_SIZE: usize = 128;
/// Bits per channel of the color lookup table.
const LUT_BITS: u32 = 6;
const LUT_SIDE: usize = 1 << LUT_BITS;

/// Vanilla `MapColor.Brightness` multipliers, by shade (`LOW`, `NORMAL`, `HIGH`, `LOWEST`).
const BRIGHTNESS: [u32; 4] = [180, 220, 255, 135];

/// Every opaque map color: (packed id, red, green, blue), like vanilla
/// `MapColor.calculateARGBColor`.
static PALETTE: LazyLock<Vec<(u8, i32, i32, i32)>> = LazyLock::new(|| {
    let mut palette = Vec::new();
    for color in MapColor::ALL {
        if color.col == 0 {
            continue;
        }
        let (r, g, b) = color.rgb;
        for (shade, brightness) in BRIGHTNESS.iter().enumerate() {
            let scale = |c: u8| (u32::from(c) * brightness / 255) as i32;
            palette.push((color.id * 4 + shade as u8, scale(r), scale(g), scale(b)));
        }
    }
    palette
});

fn nearest(r: i32, g: i32, b: i32) -> (u8, i32, i32, i32) {
    let mut best = PALETTE[0];
    let mut best_distance = i32::MAX;
    for &entry in PALETTE.iter() {
        let (dr, dg, db) = (entry.1 - r, entry.2 - g, entry.3 - b);
        // Weighted for the eye's sensitivity (red 2, green 4, blue 3).
        let distance = 2 * dr * dr + 4 * dg * dg + 3 * db * db;
        if distance < best_distance {
            best_distance = distance;
            best = entry;
        }
    }
    best
}

/// The nearest palette entry for every color quantized to `LUT_BITS` per channel.
static LUT: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let step = 256 / LUT_SIDE as i32;
    (0..LUT_SIDE * LUT_SIDE * LUT_SIDE)
        .into_par_iter()
        .map(|index| {
            let r = (index / (LUT_SIDE * LUT_SIDE)) as i32 * step + step / 2;
            let g = (index / LUT_SIDE % LUT_SIDE) as i32 * step + step / 2;
            let b = (index % LUT_SIDE) as i32 * step + step / 2;
            nearest(r, g, b).0
        })
        .collect()
});

/// RGB of a packed map color id, for error diffusion.
static ID_RGB: LazyLock<[(i32, i32, i32); 256]> = LazyLock::new(|| {
    let mut table = [(0, 0, 0); 256];
    for &(id, r, g, b) in PALETTE.iter() {
        table[id as usize] = (r, g, b);
    }
    table
});

#[inline]
fn lookup(r: i32, g: i32, b: i32) -> u8 {
    let q = |c: i32| (c.clamp(0, 255) as usize) >> (8 - LUT_BITS);
    LUT[(q(r) * LUT_SIDE + q(g)) * LUT_SIDE + q(b)]
}

/// 4x4 Bayer matrix, centered on zero, in color steps.
const BAYER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
const BAYER_STRENGTH: i32 = 24;

fn convert(rgb: &[u8], width: usize, height: usize, dither: DitherMode) -> Vec<u8> {
    // Build the table before the parallel loop: a first touch from inside rayon workers
    // blocks them on the lock while its own parallel build waits for them.
    LazyLock::force(&LUT);
    LazyLock::force(&ID_RGB);
    let mut out = vec![0u8; width * height];
    match dither {
        DitherMode::None => {
            out.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
                for (x, pixel) in row.iter_mut().enumerate() {
                    let i = (y * width + x) * 3;
                    *pixel = lookup(rgb[i].into(), rgb[i + 1].into(), rgb[i + 2].into());
                }
            });
        }
        DitherMode::Ordered => {
            out.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
                for (x, pixel) in row.iter_mut().enumerate() {
                    let i = (y * width + x) * 3;
                    let offset = (BAYER[y % 4][x % 4] * 2 - 15) * BAYER_STRENGTH / 32;
                    *pixel = lookup(
                        i32::from(rgb[i]) + offset,
                        i32::from(rgb[i + 1]) + offset,
                        i32::from(rgb[i + 2]) + offset,
                    );
                }
            });
        }
        DitherMode::FloydSteinberg => {
            // Error rows for the current and the next line (one pixel of padding each side).
            let mut current = vec![(0i32, 0i32, 0i32); width + 2];
            let mut next = vec![(0i32, 0i32, 0i32); width + 2];
            for y in 0..height {
                for x in 0..width {
                    let i = (y * width + x) * 3;
                    let e = current[x + 1];
                    let r = i32::from(rgb[i]) + e.0 / 16;
                    let g = i32::from(rgb[i + 1]) + e.1 / 16;
                    let b = i32::from(rgb[i + 2]) + e.2 / 16;
                    let id = lookup(r, g, b);
                    out[y * width + x] = id;
                    let (pr, pg, pb) = ID_RGB[id as usize];
                    let err = (
                        r.clamp(0, 255) - pr,
                        g.clamp(0, 255) - pg,
                        b.clamp(0, 255) - pb,
                    );
                    let add = |cell: &mut (i32, i32, i32), weight: i32| {
                        cell.0 += err.0 * weight;
                        cell.1 += err.1 * weight;
                        cell.2 += err.2 * weight;
                    };
                    add(&mut current[x + 2], 7);
                    add(&mut next[x], 3);
                    add(&mut next[x + 1], 5);
                    add(&mut next[x + 2], 1);
                }
                std::mem::swap(&mut current, &mut next);
                next.fill((0, 0, 0));
            }
        }
    }
    out
}

/// One map packet, with the given part of the map.
fn map_packet(
    map_id: i32,
    tile: &[u8],
    x0: usize,
    z0: usize,
    columns: usize,
    rows: usize,
) -> Bytes {
    let mut patch = Vec::with_capacity(columns * rows);
    for z in z0..z0 + rows {
        patch.extend_from_slice(&tile[z * MAP_SIZE + x0..z * MAP_SIZE + x0 + columns]);
    }
    let packet = CMapItemData::new(
        VarInt(map_id),
        0,
        false,
        true,
        None,
        Some(MapPatch::new(
            columns as u8,
            rows as u8,
            x0 as i8,
            z0 as i8,
            &patch,
        )),
    );
    let mut buf = Vec::new();
    // Writing into a `Vec` cannot fail.
    let _ = pumpkin_core::net::java::JavaClient::write_packet_for_version(
        &packet,
        pumpkin_data::packet::CURRENT_MC_VERSION,
        &mut buf,
    );
    buf.into()
}

pub struct MapScreen {
    width: usize,
    height: usize,
    map_ids: Vec<i32>,
    dither: DitherMode,
    /// The last frame, by tile: `width * height` tiles of 128 x 128 color ids.
    last: Option<Vec<Vec<u8>>>,
    /// Players who have the last frame.
    synced: HashSet<uuid::Uuid>,
}

impl map_screen::Host for PluginHostState {
    fn closest_color(&mut self, red: u8, green: u8, blue: u8) -> wasmtime::Result<u8> {
        Ok(nearest(red.into(), green.into(), blue.into()).0)
    }
}

impl map_screen::HostScreen for PluginHostState {
    fn new(
        &mut self,
        width: u32,
        height: u32,
        map_ids: Vec<i32>,
        dither: DitherMode,
    ) -> wasmtime::Result<Resource<Screen>> {
        let (width, height) = (width as usize, height as usize);
        if width == 0 || height == 0 || map_ids.len() != width * height {
            return Err(wasmtime::Error::msg(format!(
                "a {width}x{height} map screen needs {} map ids, got {}",
                width * height,
                map_ids.len()
            )));
        }
        self.add(Arc::new(Mutex::new(MapScreen {
            width,
            height,
            map_ids,
            dither,
            last: None,
            synced: HashSet::new(),
        })))
    }

    fn set_dither(&mut self, res: Resource<Screen>, dither: DitherMode) -> wasmtime::Result<()> {
        let screen = self.get(&res)?.clone();
        if let Ok(mut screen) = screen.try_lock() {
            screen.dither = dither;
        }
        Ok(())
    }

    fn reset(&mut self, res: Resource<Screen>) -> wasmtime::Result<()> {
        let screen = self.get(&res)?.clone();
        if let Ok(mut screen) = screen.try_lock() {
            screen.synced.clear();
        }
        Ok(())
    }

    fn drop(&mut self, res: Resource<Screen>) -> wasmtime::Result<()> {
        self.drop(res)
    }
}

impl map_screen::HostScreenWithStore<PluginHostState> for HasSelf<PluginHostState> {
    async fn push_frame(
        accessor: &Accessor<PluginHostState, Self>,
        res: Resource<Screen>,
        rgb: Vec<u8>,
        players: Vec<Uuid>,
    ) -> wasmtime::Result<Result<u32, String>> {
        let screen = accessor.get_res(&res)?;
        let server = accessor.server()?;
        let players: Vec<_> = players
            .iter()
            .filter_map(|uuid| server.get_player_by_uuid(Uuid::from_wit(uuid)))
            .collect();

        let mut screen = screen.lock_owned().await;
        let (width, height) = (screen.width * MAP_SIZE, screen.height * MAP_SIZE);
        if rgb.len() != width * height * 3 {
            return Ok(Err(format!(
                "a {}x{} map screen needs {} bytes of RGB, got {}",
                screen.width,
                screen.height,
                width * height * 3,
                rgb.len()
            )));
        }

        // Convert and diff on the blocking pool (rayon inside), off the async threads.
        let result = tokio::task::spawn_blocking(move || {
            let dither = screen.dither;
            let indexed = convert(&rgb, width, height, dither);
            let tiles: Vec<Vec<u8>> = (0..screen.height * screen.width)
                .into_par_iter()
                .map(|t| {
                    let (ty, tx) = (t / screen.width, t % screen.width);
                    let mut tile = Vec::with_capacity(MAP_SIZE * MAP_SIZE);
                    for z in 0..MAP_SIZE {
                        let start = (ty * MAP_SIZE + z) * width + tx * MAP_SIZE;
                        tile.extend_from_slice(&indexed[start..start + MAP_SIZE]);
                    }
                    tile
                })
                .collect();

            // Per tile: the full packet, and the patch of the changed rectangle if any.
            let packets: Vec<(Bytes, Option<Bytes>)> = tiles
                .par_iter()
                .enumerate()
                .map(|(t, tile)| {
                    let map_id = screen.map_ids[t];
                    let full = map_packet(map_id, tile, 0, 0, MAP_SIZE, MAP_SIZE);
                    let changed = screen.last.as_ref().map_or(
                        Some((0, 0, MAP_SIZE - 1, MAP_SIZE - 1)),
                        |last| {
                            let old = &last[t];
                            let (mut x0, mut z0, mut x1, mut z1) = (MAP_SIZE, MAP_SIZE, 0, 0);
                            for z in 0..MAP_SIZE {
                                for x in 0..MAP_SIZE {
                                    if old[z * MAP_SIZE + x] != tile[z * MAP_SIZE + x] {
                                        x0 = x0.min(x);
                                        x1 = x1.max(x);
                                        z0 = z0.min(z);
                                        z1 = z1.max(z);
                                    }
                                }
                            }
                            (x0 <= x1).then_some((x0, z0, x1, z1))
                        },
                    );
                    let patch = changed.map(|(x0, z0, x1, z1)| {
                        map_packet(map_id, tile, x0, z0, x1 - x0 + 1, z1 - z0 + 1)
                    });
                    (full, patch)
                })
                .collect();
            let changed_count = packets.iter().filter(|(_, patch)| patch.is_some()).count();

            let mut synced = HashSet::new();
            for player in &players {
                let Some(client) = player.client.java() else {
                    continue;
                };
                let uuid = player.gameprofile.id;
                let up_to_date = screen.synced.contains(&uuid);
                let mut all_queued = true;
                for (full, patch) in &packets {
                    let packet = if up_to_date {
                        patch.clone()
                    } else {
                        Some(full.clone())
                    };
                    if let Some(packet) = packet {
                        all_queued &= client.try_enqueue_packet_data_unobserved(packet);
                    }
                }
                // A player whose queue overflowed gets everything again next frame.
                if all_queued {
                    synced.insert(uuid);
                }
            }
            screen.synced = synced;
            screen.last = Some(tiles);
            u32::try_from(changed_count).unwrap_or(u32::MAX)
        })
        .await;
        Ok(result.map_err(|error| format!("frame conversion panicked: {error}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_colors_map_to_themselves() {
        for &(id, r, g, b) in PALETTE.iter() {
            assert_eq!(nearest(r, g, b).0, id, "color {r},{g},{b}");
        }
    }

    #[test]
    fn grass_base_color_is_normal_shade() {
        // Vanilla grass (127, 178, 56) at NORMAL brightness 220.
        let id = MapColor::GRASS.id * 4 + 1;
        assert_eq!(ID_RGB[id as usize], (109, 153, 48));
    }

    #[test]
    fn every_dither_mode_fills_the_frame() {
        let (width, height) = (8, 4);
        let rgb: Vec<u8> = (0..width * height * 3)
            .map(|i| (i * 7 % 256) as u8)
            .collect();
        for dither in [
            DitherMode::None,
            DitherMode::Ordered,
            DitherMode::FloydSteinberg,
        ] {
            let out = convert(&rgb, width, height, dither);
            assert_eq!(out.len(), width * height);
            assert!(out.iter().all(|&id| id >= 4), "no transparent colors");
        }
    }
}
