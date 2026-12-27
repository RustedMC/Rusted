//! Bed colours (PNX BlockEntityBed): every bed is the same block, its colour is a block entity.
//! Saved to worlds/<level>/beds.dat, one "x y z colour" line per half.

use crate::Protocol;
use crate::blocks::{State, state};
use crate::overworld::feature::blocks::short;
use crate::world::World;
use bedrock::protocol::v944::types::NetworkBlockPosition;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

type Pos = (i32, i32, i32);

static COLORS: Mutex<Option<HashMap<Pos, u8>>> = Mutex::new(None);
static DIRTY: AtomicBool = AtomicBool::new(false);

fn with<T>(f: impl FnOnce(&mut HashMap<Pos, u8>) -> T) -> T {
    f(COLORS.lock().get_or_insert_with(HashMap::new))
}

pub fn set(p: Pos, color: u8) {
    with(|m| m.insert(p, color & 15));
    DIRTY.store(true, Ordering::Relaxed);
}

/// White when it was never set (beds in generated villages), like PNX.
pub fn color(p: Pos) -> u8 {
    with(|m| m.get(&p).copied()).unwrap_or(0)
}

pub fn forget(p: Pos) {
    if with(|m| m.remove(&p)).is_some() {
        DIRTY.store(true, Ordering::Relaxed);
    }
}

/// Where the other half of bed half `b` at `p` is. None if `b` isn't a bed.
fn partner(b: i32, p: Pos) -> Option<Pos> {
    if short(b) != "bed" {
        return None;
    }
    let Some(State::Int(d)) = state(b, "direction") else { return None };
    let (dx, dz) = [(0, 1), (-1, 0), (0, -1), (1, 0)][(d & 3) as usize];
    let s = if matches!(state(b, "head_piece_bit"), Some(State::Bool(true))) { -1 } else { 1 };
    Some((p.0 + dx * s, p.1, p.2 + dz * s))
}

/// The bed half left over after the one at `p` was removed, if any.
pub fn orphan(w: &World, p: Pos) -> Option<Pos> {
    if short(w.get(p.0, p.1, p.2)) == "bed" {
        return None;
    }
    [(0, 1), (-1, 0), (0, -1), (1, 0)].iter().map(|d| (p.0 + d.0, p.1, p.2 + d.1)).find(|&q| partner(w.get(q.0, q.1, q.2), q) == Some(p))
}

/// Block-entity data for the bed half at `p`.
pub fn data(p: Pos) -> Protocol {
    use nbtx::Value as V;
    let mut tags: HashMap<String, V> = HashMap::new();
    tags.insert("id".into(), V::String("Bed".into()));
    tags.insert("x".into(), V::Int(p.0));
    tags.insert("y".into(), V::Int(p.1));
    tags.insert("z".into(), V::Int(p.2));
    tags.insert("color".into(), V::Byte(color(p) as i8));
    Protocol::BlockActorDataPacket(Box::new(bedrock::protocol::v662::packets::BlockActorDataPacket {
        block_position: NetworkBlockPosition { x: p.0, y: p.1, z: p.2 },
        actor_data_tags: tags,
    }))
}

/// Bed data for the chunks being sent.
pub fn in_chunks(w: &World, chunks: &[(i32, i32)]) -> Vec<Protocol> {
    let at: Vec<Pos> = with(|m| m.keys().filter(|p| chunks.contains(&(p.0 >> 4, p.2 >> 4))).copied().collect());
    at.into_iter().filter(|p| short(w.get(p.0, p.1, p.2)) == "bed").map(data).collect()
}

pub fn save_if_dirty(path: &std::path::Path) -> std::io::Result<()> {
    if !DIRTY.swap(false, Ordering::Relaxed) {
        return Ok(());
    }
    let out: String = with(|m| m.iter().map(|(p, c)| format!("{} {} {} {c}\n", p.0, p.1, p.2)).collect());
    let tmp = path.with_extension("tmp");
    let r = crate::saves::write_synced(&tmp, out.as_bytes()).and_then(|()| std::fs::rename(&tmp, path));
    if r.is_err() {
        DIRTY.store(true, Ordering::Relaxed);
    }
    r
}

/// Missing file = no coloured beds yet; a bad line is skipped (that bed shows white).
pub fn load(path: &std::path::Path) {
    let Ok(text) = std::fs::read_to_string(path) else { return };
    with(|m| {
        for line in text.lines() {
            let f: Vec<i32> = line.split(' ').filter_map(|v| v.parse().ok()).collect();
            if let [x, y, z, c] = f[..] {
                m.insert((x, y, z), c as u8 & 15);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colored_beds_drop_once_and_save() {
        crate::blocks::init();
        let server = crate::players::Server::new();
        let click = crate::placement::Click { face: 1, click_y: 0.0, yaw: 90.0, pitch: 0.0 };
        let place = |at: Pos| {
            let bed = crate::blocks::any_state("minecraft:bed").unwrap();
            let parts: Vec<(Pos, i32)> = crate::placement::orient(bed, &click).into_iter().map(|((x, y, z), b)| ((at.0 + x, at.1 + y, at.2 + z), b)).collect();
            for &(p, b) in &parts {
                server.world.set(p.0, p.1, p.2, b);
                set(p, 14);
            }
            [parts[0].0, parts[1].0]
        };
        // Broken by either half: one red bed drops, the other half goes.
        for half in 0..2 {
            let ends = place((700, -50, 700));
            let p = ends[half];
            let d = crate::drops::drops(server.world.get(p.0, p.1, p.2), p, None);
            assert_eq!(d.iter().map(|(i, n)| (crate::items::name_of(i.id), i.aux_value as i32, *n)).collect::<Vec<_>>(), [(Some("minecraft:bed"), 14, 1)]);
            crate::blockops::break_block(&server, 0, p, None, &[]);
            for q in ends {
                assert_eq!(server.world.get(q.0, q.1, q.2), crate::world::AIR);
                assert_eq!(color(q), 0, "forgotten");
            }
        }
        let ends = place((720, -50, 720));
        let path = std::env::temp_dir().join(format!("rusted_beds_{}.dat", std::process::id()));
        save_if_dirty(&path).unwrap();
        forget(ends[0]);
        load(&path);
        let _ = std::fs::remove_file(path);
        assert_eq!(color(ends[0]), 14);
        assert_eq!(in_chunks(&server.world, &[(720 >> 4, 720 >> 4), (719 >> 4, 720 >> 4)]).len(), 2);
    }
}
