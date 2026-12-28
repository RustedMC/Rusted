//! Where mobs can walk: how high each block stands, what hurts, and finding a way (A*).

use crate::overworld::feature::blocks;
use crate::world::World;
use std::collections::HashMap;

type Pos = (i32, i32, i32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Plain,
    Water,
    Lava,
    /// Fire, cactus, magma, berry bushes...
    Hurts,
    /// A closed door a mob with hands can open.
    Door,
}

/// A block as something walking sees it.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    /// How high it stands: 0 = walk through it, 1 = a full block, 1.5 = fences and walls.
    pub height: f32,
    pub what: What,
}

/// `b` as something walking sees it.
pub fn cell(b: i32) -> Cell {
    static ALL: std::sync::OnceLock<HashMap<i32, Cell>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| crate::blocks::ids().iter().map(|&b| (b, look(b))).collect());
    all.get(&b).copied().unwrap_or_else(|| look(b))
}

fn look(b: i32) -> Cell {
    let n = blocks::short(b);
    let open = crate::blocks::state(b, "open_bit") == Some(&crate::blocks::State::Bool(true));
    let top = matches!(crate::blocks::state(b, "minecraft:vertical_half"), Some(crate::blocks::State::Str(s)) if s == "top");
    let what = match n {
        _ if blocks::is_water(b) => What::Water,
        _ if blocks::is_lava(b) => What::Lava,
        "fire" | "soul_fire" | "cactus" | "magma" | "sweet_berry_bush" | "wither_rose" | "campfire" | "soul_campfire" | "powder_snow" => What::Hurts,
        _ if (n.ends_with("_door") || n == "wooden_door") && n != "iron_door" && !open => What::Door,
        _ => What::Plain,
    };
    let height = match n {
        "powder_snow" => 0.0,
        _ if !(blocks::is_solid(b) || blocks::is_leaves(b)) => 0.0,
        _ if open && (n.ends_with("door") || n.ends_with("fence_gate")) => 0.0,
        _ if n.ends_with("_fence") || n.ends_with("_wall") || n.ends_with("fence_gate") => 1.5,
        _ if n.ends_with("trapdoor") && crate::blocks::state(b, "upside_down_bit") != Some(&crate::blocks::State::Bool(true)) => 0.1875,
        _ if n.ends_with("_slab") && !n.contains("double") && !top => 0.5,
        "bed" => 0.5625,
        "cake" => 0.5,
        "daylight_detector" | "daylight_detector_inverted" => 0.375,
        "campfire" | "soul_campfire" => 0.4375,
        "enchanting_table" => 0.75,
        "stonecutter_block" => 0.5625,
        "chest" | "trapped_chest" | "ender_chest" | "soul_sand" => 0.875,
        "farmland" | "grass_path" | "honey_block" => 0.9375,
        _ => 1.0,
    };
    Cell { height, what }
}

/// What a mob can do on its way.
#[derive(Clone, Copy, Debug)]
pub struct Walker {
    /// Blocks of headroom it needs.
    pub tall: i32,
    pub doors: bool,
    pub fireproof: bool,
    /// Doesn't mind water.
    pub swims: bool,
}

impl Default for Walker {
    fn default() -> Self {
        Walker { tall: 2, doors: false, fireproof: false, swims: false }
    }
}

/// The height a walker's feet are at when standing in block `p`, or None if it can't.
pub fn stand(w: &World, p: Pos, who: &Walker) -> Option<f32> {
    let at = |dy: i32| cell(w.get(p.0, p.1 + dy, p.2));
    let open = |c: Cell| (c.height == 0.0 || c.what == What::Door && who.doors) && (who.fireproof || !matches!(c.what, What::Lava | What::Hurts));
    let here = at(0);
    // Low blocks (slabs, beds, chests) are stood on from inside their own block.
    let low = here.height > 0.0 && here.height < 0.95 && here.what != What::Door;
    if !(low && (here.what != What::Hurts || who.fireproof) || open(here)) || !(1..who.tall + low as i32).all(|dy| open(at(dy))) {
        return None;
    }
    if low {
        return Some(p.1 as f32 + here.height);
    }
    let below = at(-1);
    match below.what {
        What::Water => Some(p.1 as f32),
        What::Lava if who.fireproof => Some(p.1 as f32),
        _ => (below.height > 0.0 && below.height <= 1.0).then_some((p.1 - 1) as f32 + below.height),
    }
}

/// A* toward `goal`: 8 directions, up a block, down up to 3, around lava, fire, cactus and
/// fences, through doors for those who can open them. Gives up after `budget` steps and returns
/// the way to the closest point it found.
pub fn path(who: &Walker, w: &World, start: Pos, goal: Pos, budget: usize) -> Vec<Pos> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    // Someone jumping or flying: the ground under them.
    let goal = (0..4).map(|d| (goal.0, goal.1 - d, goal.2)).find(|&g| stand(w, g, who).is_some()).unwrap_or(goal);
    let h = |p: Pos| {
        let (dx, dz) = ((p.0 - goal.0).unsigned_abs(), (p.2 - goal.2).unsigned_abs());
        10 * dx.max(dz) + 4 * dx.min(dz) + 10 * (p.1 - goal.1).unsigned_abs()
    };
    let clear = |p: Pos| {
        let c = cell(w.get(p.0, p.1, p.2));
        (c.height == 0.0 || c.what == What::Door && who.doors) && c.what != What::Lava
    };
    let mut open = BinaryHeap::new();
    let mut came: HashMap<Pos, (Pos, u32)> = HashMap::new();
    came.insert(start, (start, 0));
    open.push(Reverse((h(start), start)));
    let (mut best, mut best_h) = (start, h(start));
    let mut expanded = 0;
    while let Some(Reverse((_, p))) = open.pop() {
        expanded += 1;
        if p == goal || expanded > budget {
            break;
        }
        let g = came[&p].1;
        let level = stand(w, p, who).unwrap_or(p.1 as f32);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let diag = dx != 0 && dz != 0;
            // Diagonals only when both sides are open (no corner cutting).
            if diag && !(clear((p.0 + dx, p.1, p.2)) && clear((p.0, p.1, p.2 + dz))) {
                continue;
            }
            let next = [0, 1, -1, -2, -3].into_iter().map(|dy| (p.0 + dx, p.1 + dy, p.2 + dz)).find(|&q| {
                let Some(l) = stand(w, q, who) else { return false };
                // Up: room to jump. Down: nothing in the way of the drop.
                if q.1 > p.1 { l - level <= 1.2 && clear((p.0, p.1 + who.tall, p.2)) } else { l - level <= 1.2 && (q.1 + who.tall..p.1 + who.tall).all(|y| clear((q.0, y, q.2))) }
            });
            let Some(q) = next else { continue };
            let mut cost = g + if diag { 14 } else { 10 } + ((p.1 - q.1).max(0) as u32) * 4;
            if !who.swims && cell(w.get(q.0, q.1, q.2)).what == What::Water {
                cost += 20;
            }
            if !who.fireproof {
                // Keeps a step away from what hurts when it can.
                if cell(w.get(q.0, q.1 - 1, q.2)).what == What::Hurts {
                    cost += 160;
                }
                if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(x, z)| [0, -1].iter().any(|y| matches!(cell(w.get(q.0 + x, q.1 + y, q.2 + z)).what, What::Hurts | What::Lava))) {
                    cost += 40;
                }
            }
            if came.get(&q).is_none_or(|&(_, c)| cost < c) {
                came.insert(q, (p, cost));
                let hq = h(q);
                if hq < best_h {
                    (best, best_h) = (q, hq);
                }
                open.push(Reverse((cost + hq, q)));
            }
        }
    }
    let end = if came.contains_key(&goal) { goal } else { best };
    let mut out = vec![];
    let mut c = end;
    while c != start {
        out.push(c);
        c = came[&c].0;
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{State, any_state, with};

    #[test]
    fn mobs_go_around_fences_and_fire_and_through_doors() {
        crate::blocks::init();
        let w = World::default(); // flat: stand at y -60
        let who = Walker::default();
        let b = |n: &str| any_state(&format!("minecraft:{n}")).unwrap();
        // A pen: nothing gets out, until its gate opens.
        for i in -3..=3 {
            for (x, z) in [(i, -3), (i, 3), (-3, i), (3, i)] {
                w.set(7000 + x, -60, z, b("oak_fence"));
            }
        }
        let out = |who: &Walker| path(who, &w, (7000, -60, 0), (7008, -60, 0), 2000);
        assert!(out(&who).last().is_none_or(|p| p.0 < 7003), "the pen holds: {:?}", out(&who));
        w.set(7003, -60, 0, with(b("fence_gate"), &[("open_bit", State::Bool(true))]));
        assert_eq!(out(&who).last(), Some(&(7008, -60, 0)), "out through the open gate");
        // A door in a wall: only for those who open doors, unless it's open.
        w.set(7003, -60, 0, b("stone"));
        for i in -3..=3 {
            for (x, z) in [(i, -3), (i, 3), (-3, i), (3, i)] {
                for y in -60..-57 {
                    w.set(7000 + x, y, z, b("stone"));
                }
            }
        }
        let door = |open: bool| {
            for (y, upper) in [(-60, false), (-59, true)] {
                w.set(7003, y, 0, with(b("wooden_door"), &[("open_bit", State::Bool(open)), ("upper_block_bit", State::Bool(upper))]));
            }
        };
        door(false);
        assert!(out(&who).last().is_none_or(|p| p.0 < 7003));
        assert_eq!(out(&Walker { doors: true, ..who }).last(), Some(&(7008, -60, 0)));
        door(true);
        assert_eq!(out(&who).last(), Some(&(7008, -60, 0)));
        // Fire, cactus and lava across the way: around them. Slabs: over them.
        for z in -2..=2 {
            w.set(7105, -60, z, b(["fire", "cactus", "sweet_berry_bush"][(z + 2) as usize % 3]));
            w.set(7108, -61, z, b("lava"));
            w.set(7111, -60, z, b("oak_slab"));
        }
        let p = path(&who, &w, (7100, -60, 0), (7115, -60, 0), 3000);
        assert_eq!(p.last(), Some(&(7115, -60, 0)));
        assert!(!p.iter().any(|q| (q.0 == 7105 || q.0 == 7108) && q.2.abs() <= 2), "{p:?}");
        assert_eq!(stand(&w, (7111, -60, 0), &who), Some(-59.5));
    }
}
