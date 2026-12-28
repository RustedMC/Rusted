//! Player files under players/.

use super::*;

/// Writes a file so a crash can't leave it half written: into `<path>.tmp`, then swapped in.
pub(crate) fn write_atomic(path: impl AsRef<std::path::Path>, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    let path = path.as_ref();
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, data).and_then(|()| std::fs::rename(&tmp, path))
}

/// Writes `path` and waits until it's really on the disk (for files about to be swapped in).
pub(crate) fn write_synced(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(data)?;
    f.sync_all()
}

/// players/<name>.dat: eye position (3 x f32), then the inventory. Letters outside a-z become
/// `_` plus a code for the whole name, or every such name of the same length would share a file.
pub(crate) fn player_path(name: &str) -> std::path::PathBuf {
    let mut safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if !name.is_ascii() {
        let code = name.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        safe += &format!("-{code:016x}");
    }
    std::path::Path::new("players").join(format!("{safe}.dat"))
}

pub(crate) fn load_player(name: &str, spawn: (f32, f32, f32)) -> ((f32, f32, f32), inventory::Inventory) {
    let fresh = (spawn, inventory::Inventory::default());
    let Ok(b) = std::fs::read(player_path(name)) else { return fresh };
    let f = |i: usize| b.get(i..i + 4).map(|x| f32::from_le_bytes(x.try_into().unwrap()));
    match (f(0), f(4), f(8), b.get(12..).and_then(inventory::Inventory::from_bytes)) {
        (Some(x), Some(y), Some(z), Some(inv)) if x.is_finite() && y.is_finite() && z.is_finite() => ((x, y, z), inv),
        _ => {
            // Kept, so an owner can try to recover it: the next save would write over it.
            let kept = player_path(name).with_extension("damaged");
            let _ = std::fs::copy(player_path(name), &kept);
            println!("{name}: player save is damaged; starting fresh (the old file is kept as {})", kept.display());
            fresh
        }
    }
}

pub(crate) fn save_xp(name: &str, xp: xp::Xp) {
    let _ = std::fs::create_dir_all("players").and_then(|()| crate::saves::write_atomic(player_path(name).with_extension("xp"), xp.to_text()));
}

/// Health, hunger, air, burning, the held slot and active effects, as text lines:
/// `health food saturation exhaustion air burning slot`, then `effect id amplifier ticks`.
pub(crate) fn save_state(name: &str, hp: &health::Health, food: &hunger::Hunger, air: i16, burning: u32, slot: u32, fx: &effects::Effects) {
    let mut t = format!("{} {} {} {} {air} {burning} {slot}
", hp.health, food.food, food.saturation, food.exhaustion);
    for (id, e) in &fx.active {
        t.push_str(&format!("effect {id} {} {}
", e.amplifier, e.ticks));
    }
    let _ = std::fs::create_dir_all("players").and_then(|()| crate::saves::write_atomic(player_path(name).with_extension("state"), t));
}

/// What `save_state` wrote, if anything.
pub(crate) fn load_state(name: &str) -> Option<(f32, hunger::Hunger, i16, u32, u32, Vec<(i32, effects::Effect)>)> {
    let t = std::fs::read_to_string(player_path(name).with_extension("state")).ok()?;
    let mut lines = t.lines();
    let v: Vec<&str> = lines.next()?.split_whitespace().collect();
    let f = |i: usize| v.get(i).and_then(|x| x.parse::<f32>().ok());
    let mut food = hunger::Hunger::default();
    (food.food, food.saturation, food.exhaustion) = (f(1)?, f(2)?, f(3)?);
    let fx = lines
        .filter_map(|l| {
            let p: Vec<&str> = l.split_whitespace().collect();
            match p.as_slice() {
                ["effect", id, amp, ticks] => Some((id.parse().ok()?, effects::Effect { amplifier: amp.parse().ok()?, ticks: ticks.parse().ok()?, particles: true })),
                _ => None,
            }
        })
        .collect();
    Some((f(0)?.clamp(0.0, 1024.0), food, f(4)? as i16, f(5)? as u32, f(6)? as u32, fx))
}

pub(crate) fn save_mode(name: &str, mode: &GameType) {
    let m = match mode {
        GameType::Creative => "creative",
        GameType::Adventure => "adventure",
        GameType::Spectator => "spectator",
        _ => "survival",
    };
    let _ = std::fs::create_dir_all("players").and_then(|()| crate::saves::write_atomic(player_path(name).with_extension("mode"), m));
}

pub(crate) fn save_player(name: &str, pos: (f32, f32, f32), inv: &inventory::Inventory) {
    let mut b = Vec::new();
    for v in [pos.0, pos.1, pos.2] {
        b.extend(v.to_le_bytes());
    }
    b.extend(inv.to_bytes());
    let path = player_path(name);
    let tmp = path.with_extension("tmp");
    let result = std::fs::create_dir_all("players").and_then(|()| write_synced(&tmp, &b)).and_then(|()| std::fs::rename(&tmp, &path));
    if let Err(e) = result {
        println!("{name}: failed to save player: {e}");
    }
}

/// Armor points worn (vanilla Bedrock values).
pub(crate) fn armor_points(inv: &inventory::Inventory) -> f32 {
    (inventory::ARMOR..inventory::ARMOR + 4)
        .filter_map(|i| inv.held(i).and_then(|s| items::name_of(s.item.id)))
        .map(|n| match n.trim_start_matches("minecraft:") {
            _ if crate::custom::item(n).is_some() => crate::custom::item(n).and_then(|c| c.armor).map_or(0.0, |a| a.1),
            "leather_helmet" | "leather_boots" | "golden_boots" | "chainmail_boots" => 1.0,
            "leather_leggings" | "golden_helmet" | "chainmail_helmet" | "iron_helmet" | "iron_boots" | "turtle_helmet" => 2.0,
            "leather_chestplate" | "golden_leggings" | "diamond_helmet" | "netherite_helmet" | "diamond_boots" | "netherite_boots" => 3.0,
            "chainmail_leggings" => 4.0,
            "golden_chestplate" | "chainmail_chestplate" | "iron_leggings" => 5.0,
            "iron_chestplate" | "diamond_leggings" | "netherite_leggings" => 6.0,
            "diamond_chestplate" | "netherite_chestplate" => 8.0,
            _ => 0.0,
        })
        .sum()
}

/// Armor soaks mob, arrow and explosion damage (vanilla: up to 80%).
pub(crate) fn after_armor(damage: health::Damage, inv: &inventory::Inventory) -> health::Damage {
    use health::Damage::*;
    let a = armor_points(inv);
    let soak = |d: f32| d * (1.0 - (a - d / 2.0).max(a / 5.0).min(20.0) / 25.0);
    match damage {
        Mob(d, by) => Mob(soak(d), by),
        Shot(d, by) => Shot(soak(d), by),
        Explosion(d, by) => Explosion(soak(d), by),
        other => other,
    }
}

/// Online players' entity ids -> stable pet-owner keys.
pub(crate) fn owner_keys(server: &players::Server) -> HashMap<i64, i64> {
    server.all().into_iter().map(|p| (p.id, mobs::owner_key(&p.name))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Damaged and random files: every loader says no (or loads what it can), none panics.
    #[test]
    fn loaders_survive_garbage() {
        crate::blocks::init();
        let mut seed = 0x1234_5678_9abc_def1u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let dir = std::env::temp_dir().join(format!("rusted_fuzz_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("f.dat");
        // Real files to damage, so the garbage gets past the headers.
        let mut inv = inventory::Inventory::default();
        for (i, n) in ["minecraft:stone", "minecraft:diamond_sword", "minecraft:potion"].iter().enumerate() {
            inv.set_slot(i, items::item_by_name(n).unwrap(), 5);
        }
        let w = world::World::default();
        w.set(1, 2, 3, blocks::any_state("minecraft:stone").unwrap());
        w.set_water(4, 5, 6, true);
        w.save_if_dirty(&f).unwrap();
        let world_file = std::fs::read(&f).unwrap();
        let boxes = containers::Containers::default();
        boxes.put((1, 2, 3), vec![inv.held(0).cloned(); 27]);
        boxes.save_if_dirty(&f).unwrap();
        let box_file = std::fs::read(&f).unwrap();
        let good = [inv.to_bytes(), world_file, box_file, b"m minecraft:cow 1 2 3 4 5 0 0 0 0 0 - 0 0 kept\nc 1 2\n".to_vec(), vec![]];
        for round in 0..1500 {
            let mut b = good[round % good.len()].clone();
            match next() % 3 {
                0 => b.truncate(next() as usize % (b.len() + 1)),
                1 => {
                    for _ in 0..1 + next() % 8 {
                        if !b.is_empty() {
                            let i = next() as usize % b.len();
                            b[i] = next() as u8;
                        }
                    }
                }
                _ => b.extend((0..next() % 40).map(|_| next() as u8)),
            }
            let _ = inventory::Inventory::from_bytes(&b);
            let _ = crate::itemdata::ItemData::read(&b).enchants();
            let _ = crate::overworld::Chunk::from_bytes(&b);
            std::fs::write(&f, &b).unwrap();
            let _ = world::World::load(&f, || Err(std::io::Error::other("new")));
            let _ = containers::Containers::load(&f);
            mobs::Mobs::default().load(&f, &HashMap::new());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn player_files_are_their_own() {
        assert_eq!(player_path("Steve 12"), std::path::Path::new("players/Steve_12.dat"), "old names keep their file");
        assert_ne!(player_path("\u{65e5}\u{672c}"), player_path("\u{4e2d}\u{56fd}"), "two names, two files");
        assert!(player_path("../../x").starts_with("players") && !player_path("../../x").to_string_lossy().contains(".."));
        let f = std::env::temp_dir().join(format!("rusted_atomic_{}.txt", std::process::id()));
        write_atomic(&f, "one").unwrap();
        write_atomic(&f, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        assert!(!std::path::Path::new(&format!("{}.tmp", f.display())).exists());
        let _ = std::fs::remove_file(f);
    }
}
