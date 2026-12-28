//! Player files under players/.

use super::*;

use parking_lot::Mutex;
use std::path::{Path, PathBuf};

/// Player files as they should be on disk, waiting for the next `together`. Written along with
/// the chests and the world, or a crash in between would leave an item in both or in neither.
static STAGED: Mutex<std::collections::BTreeMap<PathBuf, Vec<u8>>> = Mutex::new(std::collections::BTreeMap::new());
/// Held while items move between a player and a container, and while both are read for a save.
pub(crate) static MOVING: Mutex<()> = Mutex::new(());
/// One save (or backup) at a time.
pub(crate) static SAVING: Mutex<()> = Mutex::new(());
/// Counts players staged for `Event::SaveAll`, so the save knows when everyone has.
pub(crate) static STAGES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Files written as `<path>.new` by a save that failed halfway: the next one swaps them in too.
static CARRIED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

thread_local! {
    /// Inside `together`: the files written so far.
    static JOINT: std::cell::RefCell<Option<Vec<PathBuf>>> = const { std::cell::RefCell::new(None) };
}

fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(end);
    p.into()
}

/// Writes a file so a crash can't leave it half written: into `<path>.tmp`, then swapped in.
/// Inside `together` it's swapped in with all the others at the end.
pub(crate) fn write_atomic(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    let path = path.as_ref();
    if JOINT.with_borrow(Option::is_some) {
        write_synced(&with_end(path, ".new"), data.as_ref())?;
        JOINT.with_borrow_mut(|j| j.iter_mut().for_each(|j| j.push(path.to_path_buf())));
        return Ok(());
    }
    let tmp = with_end(path, ".tmp");
    write_synced(&tmp, data.as_ref()).and_then(|()| std::fs::rename(&tmp, path))
}

/// Writes `path` and waits until it's really on the disk (for files about to be swapped in).
fn write_synced(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(data)?;
    f.sync_all()
}

/// Runs `save` so that all its `write_atomic`s take effect together or not at all, even if the
/// power goes. `marker` lists them once they're all on disk; `finish` swaps them in, now or at the
/// next start. `save` returns false when something couldn't be written: then nothing changes
/// until a later save gets everything out.
pub(crate) fn together(marker: &Path, save: impl FnOnce() -> bool) -> std::io::Result<()> {
    struct Leave;
    impl Drop for Leave {
        fn drop(&mut self) {
            JOINT.set(None);
        }
    }
    let _one = SAVING.lock();
    let leave = Leave;
    JOINT.set(Some(Vec::new()));
    let ok = save();
    let new = JOINT.take().unwrap_or_default();
    drop(leave);
    let mut all = CARRIED.lock();
    for p in new {
        if !all.contains(&p) {
            all.push(p);
        }
    }
    if !ok {
        return Err(std::io::Error::other("a file couldn't be written; everything stays as it was until the next save"));
    }
    if all.is_empty() {
        return Ok(());
    }
    let list: String = all.iter().map(|p| format!("{}\n", p.display())).collect();
    write_synced(marker, (list + "end\n").as_bytes())?;
    finish(marker)?;
    all.clear();
    Ok(())
}

/// Swaps in the files a complete `marker` lists. Run at startup too, before anything loads: a
/// crash may have come in the middle.
pub(crate) fn finish(marker: &Path) -> std::io::Result<()> {
    let Ok(list) = std::fs::read_to_string(marker) else { return Ok(()) };
    // Cut short: the save never got to the point where it counted.
    if let Some(files) = list.strip_suffix("end\n") {
        for f in files.lines().map(Path::new) {
            let new = with_end(f, ".new");
            if new.exists() {
                std::fs::rename(&new, f)?;
            }
        }
    }
    std::fs::remove_file(marker)
}

/// A player file's newest contents: what's waiting to be written, or what's on disk.
pub(crate) fn read_player(path: &Path) -> Option<Vec<u8>> {
    if let Some(b) = STAGED.lock().get(path) {
        return Some(b.clone());
    }
    std::fs::read(path).ok()
}

/// Has `path` written with the next save.
pub(crate) fn stage(path: PathBuf, data: impl Into<Vec<u8>>) {
    STAGED.lock().insert(path, data.into());
}

/// Saves everything: players, chests, blocks, mobs and the rest, in one step.
pub(crate) fn save_all(server: &players::Server, level: &Path) {
    let mut world = false;
    let mut staged = Default::default();
    let result = together(&level.join("save.commit"), || {
        let mut ok = true;
        let mut check = |what: &str, r: std::io::Result<()>| {
            if let Err(e) = r {
                println!("{what} save failed: {e}");
                ok = false;
            }
        };
        {
            let _still = MOVING.lock();
            staged = STAGED.lock().clone();
            check("container", server.containers.save_if_dirty(&level.join("containers.dat")).map(|_| ()));
        }
        check("player folder", std::fs::create_dir_all("players"));
        for (path, data) in &staged {
            check("player", write_atomic(path, data));
        }
        let r = perf::time("world save", || server.world.save_if_dirty(&level.join("world.dat")));
        world = matches!(r, Ok(true));
        check("world", r.map(|_| ()));
        check("note block and jukebox", useblock::save_if_dirty(&level.join("notes.txt")));
        check("bed", beds::save_if_dirty(&level.join("beds.dat")));
        check("item frame", frames::save_if_dirty(&level.join("frames.dat")));
        check("mob", server.mobs.save(&level.join("mobs.txt"), &owner_keys(server)));
        ok
    });
    match result {
        Ok(()) => {
            // What's on disk now needn't be kept, unless it changed again meanwhile.
            STAGED.lock().retain(|p, d| staged.get(p) != Some(d));
            if world {
                server.plugins.world_save(server);
            }
        }
        Err(e) => println!("save failed: {e}"),
    }
}

/// Has every player stage their inventory, then saves it all.
pub(crate) async fn everyone(server: players::Server, level: PathBuf) {
    use std::sync::atomic::Ordering::Relaxed;
    let (before, online) = (STAGES.load(Relaxed), server.all().len());
    let _ = server.events.send(players::Event::SaveAll);
    // Right after the last one, so nobody gets to place a block in between.
    for _ in 0..100 {
        if STAGES.load(Relaxed).wrapping_sub(before) >= online {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    let _ = tokio::task::spawn_blocking(move || save_all(&server, &level)).await;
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
    let Some(b) = read_player(&player_path(name)) else { return fresh };
    let f = |i: usize| b.get(i..i + 4).map(|x| f32::from_le_bytes(x.try_into().unwrap()));
    match (f(0), f(4), f(8), b.get(12..).and_then(inventory::Inventory::from_bytes)) {
        (Some(x), Some(y), Some(z), Some(inv)) if x.is_finite() && y.is_finite() && z.is_finite() => ((x, y, z), inv),
        _ => {
            // Kept, so an owner can try to recover it: the next save would write over it.
            let kept = player_path(name).with_extension("damaged");
            let _ = std::fs::write(&kept, &b);
            println!("{name}: player save is damaged; starting fresh (the old file is kept as {})", kept.display());
            fresh
        }
    }
}

pub(crate) fn save_xp(name: &str, xp: xp::Xp) {
    stage(player_path(name).with_extension("xp"), xp.to_text());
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
    stage(player_path(name).with_extension("state"), t);
}

/// What `save_state` wrote, if anything.
pub(crate) fn load_state(name: &str) -> Option<(f32, hunger::Hunger, i16, u32, u32, Vec<(i32, effects::Effect)>)> {
    let t = String::from_utf8(read_player(&player_path(name).with_extension("state"))?).ok()?;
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
    stage(player_path(name).with_extension("mode"), m);
}

pub(crate) fn save_player(name: &str, pos: (f32, f32, f32), inv: &inventory::Inventory) {
    let mut b = Vec::new();
    for v in [pos.0, pos.1, pos.2] {
        b.extend(v.to_le_bytes());
    }
    b.extend(inv.to_bytes());
    stage(player_path(name), b);
}

/// A text file of this player's (`xp`, `mode`).
pub(crate) fn player_text(name: &str, ext: &str) -> Option<String> {
    String::from_utf8(read_player(&player_path(name).with_extension(ext))?).ok()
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

    /// Everything in a save counts, or nothing does, wherever it's cut off.
    #[test]
    fn saves_happen_together() {
        let dir = std::env::temp_dir().join(format!("rusted_joint_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (chest, player, marker) = (dir.join("chest"), dir.join("player"), dir.join("save.commit"));
        let look = || (std::fs::read_to_string(&chest).unwrap(), std::fs::read_to_string(&player).unwrap());
        let put = |c: &str, p: &str| (write_atomic(&chest, c).is_ok(), write_atomic(&player, p).is_ok()) == (true, true);
        together(&marker, || put("diamond", "nothing")).unwrap();
        assert_eq!(look(), ("diamond".into(), "nothing".into()));
        // Something failed after the chest was written: neither changes.
        assert!(together(&marker, || write_atomic(&chest, "nothing").is_ok() && false).is_err());
        assert_eq!(look(), ("diamond".into(), "nothing".into()));
        // The next save brings the rest, and the chest it held back.
        together(&marker, || write_atomic(&player, "diamond").is_ok()).unwrap();
        assert_eq!(look(), ("nothing".into(), "diamond".into()));
        // Crash before the list was complete: ignored at the next start.
        std::fs::write(with_end(&chest, ".new"), "diamond").unwrap();
        std::fs::write(&marker, format!("{}\n", chest.display())).unwrap();
        finish(&marker).unwrap();
        assert_eq!(look().0, "nothing");
        // Crash after it, with only the chest swapped in: the start finishes the job.
        std::fs::write(with_end(&player, ".new"), "nothing").unwrap();
        std::fs::write(&chest, "diamond").unwrap();
        std::fs::remove_file(with_end(&chest, ".new")).unwrap();
        std::fs::write(&marker, format!("{}\n{}\nend\n", chest.display(), player.display())).unwrap();
        finish(&marker).unwrap();
        assert_eq!(look(), ("diamond".into(), "nothing".into()));
        assert!(!marker.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn staged_players_are_what_a_rejoin_loads() {
        let mut inv = inventory::Inventory::default();
        inv.set_slot(0, items::item_by_name("minecraft:dirt").unwrap(), 7);
        save_player("staged_test", (1.0, 2.0, 3.0), &inv);
        assert!(!player_path("staged_test").exists(), "not on disk before the save");
        let (pos, back) = load_player("staged_test", (0.0, 0.0, 0.0));
        assert_eq!((pos, back.held(0).map(|s| s.count)), ((1.0, 2.0, 3.0), Some(7)));
    }

    /// Random bytes as every kind of packet: refused or read, never a crash.
    #[test]
    fn packet_decoders_survive_garbage() {
        use bedrock::protocol::Packets;
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let (mut read, mut bad) = (0, std::collections::BTreeSet::new());
        for round in 0..120_000u32 {
            let id = round % 360;
            // The header: the packet id as a varint.
            let mut b = if id < 128 { vec![id as u8] } else { vec![id as u8 | 0x80, (id >> 7) as u8] };
            let small = next() % 2 == 0;
            b.extend((0..next() % 200).map(|_| if small { (next() % 4) as u8 } else { next() as u8 }));
            match std::panic::catch_unwind(|| Protocol::deserialize(&mut std::io::Cursor::new(&b)).is_ok()) {
                Ok(ok) => read += ok as u32,
                Err(_) => {
                    bad.insert(id);
                }
            }
        }
        assert!(bad.is_empty(), "packet ids that crash the decoder: {bad:?}");
        assert!(read > 1000, "some of it is readable ({read})");
    }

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
