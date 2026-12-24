//! Vanilla `TicketStorage`'s saved data, `data/minecraft/chunk_tickets.dat`.

use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_util::math::vector2::Vector2;
use rustc_hash::{FxHashMap, FxHashSet};

pub const SAVED_DATA: &str = "chunk_tickets";
/// `TeleportTransition.PLACE_PORTAL_TICKET` adds its ticket with this radius.
pub const PORTAL_RADIUS: i8 = 3;

/// `ChunkMap.FORCED_TICKET_LEVEL`.
const FORCED_LEVEL: i32 = 31;
/// `ChunkLevel.byStatus(FullChunkStatus.FULL)`.
const FULL_LEVEL: i32 = 33;

fn ticket(pos: Vector2<i32>, ticket_type: &str, level: i32, ticks_left: i32) -> NbtTag {
    let mut nbt = NbtCompound::new();
    nbt.put("chunk_pos", NbtTag::IntArray(vec![pos.x, pos.y]));
    nbt.put_string("type", ticket_type.to_string());
    nbt.put_int("level", level);
    if ticks_left != 0 {
        nbt.put_long("ticks_left", i64::from(ticks_left));
    }
    NbtTag::Compound(nbt)
}

/// `TicketStorage.packTickets`: of the ticket types here only forced and portal ones persist.
pub fn to_nbt(
    forced: &FxHashSet<Vector2<i32>>,
    timed: &FxHashMap<(Vector2<i32>, i8), i32>,
) -> NbtCompound {
    let mut tickets: Vec<NbtTag> = forced
        .iter()
        .map(|&pos| ticket(pos, "minecraft:forced", FORCED_LEVEL, 0))
        .collect();
    tickets.extend(
        timed
            .iter()
            .filter(|((_, radius), _)| *radius == PORTAL_RADIUS)
            .map(|(&(pos, radius), &ticks)| {
                ticket(
                    pos,
                    "minecraft:portal",
                    FULL_LEVEL - i32::from(radius),
                    ticks,
                )
            }),
    );
    let mut nbt = NbtCompound::new();
    nbt.put_list("tickets", tickets);
    nbt
}

/// The forced chunks, and the portal chunks with the ticks they have left.
pub fn from_nbt(nbt: &NbtCompound) -> (FxHashSet<Vector2<i32>>, Vec<(Vector2<i32>, i32)>) {
    let mut forced = FxHashSet::default();
    let mut portals = Vec::new();
    for ticket in nbt.get_list("tickets").unwrap_or_default() {
        let Some(ticket) = ticket.extract_compound() else {
            continue;
        };
        let Some(&[x, z]) = ticket.get_int_array("chunk_pos") else {
            continue;
        };
        let pos = Vector2::new(x, z);
        match ticket.get_string("type").unwrap_or_default() {
            "minecraft:forced" | "forced" => {
                forced.insert(pos);
            }
            "minecraft:portal" | "portal" => {
                let ticks = ticket.get_long("ticks_left").unwrap_or(0);
                portals.push((pos, i32::try_from(ticks).unwrap_or(i32::MAX)));
            }
            _ => {}
        }
    }
    (forced, portals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_and_portal_tickets_survive_a_save() {
        let forced = FxHashSet::from_iter([Vector2::new(3, -7), Vector2::new(0, 0)]);
        let timed = FxHashMap::from_iter([
            ((Vector2::new(1, 2), PORTAL_RADIUS), 120),
            // An ender pearl ticket is not saved.
            ((Vector2::new(5, 5), 2), 40),
        ]);
        let nbt = to_nbt(&forced, &timed);
        assert_eq!(from_nbt(&nbt), (forced, vec![(Vector2::new(1, 2), 120)]));
    }
}
