//! `/structure`: saves an area of blocks to worlds/<level>/structures/<name>.txt and puts copies
//! of it anywhere. The file is a size line, then one block network id per line (x, then y, then
//! z); those ids are hashes of the block's name and states, so they mean the same on any server.

use crate::players::Server;
use crate::world::World;

/// Most blocks in one structure (a 64 x 64 x 64 cube).
const MAX: i64 = 262_144;

fn file(name: &str) -> Option<std::path::PathBuf> {
    // `mystructure:house` is how Bedrock writes names.
    let name = name.trim_start_matches("mystructure:");
    let fine = !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    fine.then(|| std::path::Path::new("worlds").join(&crate::config::get().level_name).join("structures").join(format!("{name}.txt")))
}

type Pos = (i32, i32, i32);

/// The area between two corners as text. Err says why not.
fn copy(w: &World, a: Pos, b: Pos) -> Result<String, String> {
    let lo = (a.0.min(b.0), a.1.min(b.1), a.2.min(b.2));
    let size = ((a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1, (a.2 - b.2).abs() + 1);
    let n = size.0 as i64 * size.1 as i64 * size.2 as i64;
    if n > MAX {
        return Err(format!("Too many blocks in that area ({n} > {MAX})"));
    }
    let mut out = format!("{} {} {}\n", size.0, size.1, size.2);
    for x in 0..size.0 {
        for y in 0..size.1 {
            for z in 0..size.2 {
                out += &format!("{}\n", w.get(lo.0 + x, lo.1 + y, lo.2 + z));
            }
        }
    }
    Ok(out)
}

/// The blocks in a saved structure: (offset, block). None if the file is damaged.
fn read(text: &str) -> Option<Vec<(Pos, i32)>> {
    let mut lines = text.lines();
    let s: Vec<i32> = lines.next()?.split(' ').map(|v| v.parse().ok()).collect::<Option<_>>()?;
    let [w, h, d] = s[..] else { return None };
    if w < 1 || h < 1 || d < 1 || w as i64 * h as i64 * d as i64 > MAX {
        return None;
    }
    let mut out = Vec::new();
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let b = lines.next()?.parse().ok()?;
                // Unknown blocks (a removed custom block) become air instead of breaking clients.
                out.push(((x, y, z), if crate::blocks::entry(b).is_some() { b } else { crate::world::AIR }));
            }
        }
    }
    Some(out)
}

fn floor(p: (f32, f32, f32)) -> Pos {
    (p.0.floor() as i32, p.1.floor() as i32, p.2.floor() as i32)
}

pub fn save(w: &World, name: &str, a: (f32, f32, f32), b: (f32, f32, f32)) -> String {
    let Some(path) = file(name) else { return "§cStructure names use letters, numbers, _ and -".into() };
    let text = match copy(w, floor(a), floor(b)) {
        Ok(t) => t,
        Err(e) => return format!("§c{e}"),
    };
    match std::fs::create_dir_all(path.with_file_name("")).and_then(|()| crate::saves::write_atomic(&path, text)) {
        Ok(()) => format!("Saved structure {name}"),
        Err(e) => format!("§cCould not save it: {e}"),
    }
}

pub fn load(server: &Server, name: &str, at: (f32, f32, f32)) -> String {
    let Some(text) = file(name).and_then(|p| std::fs::read_to_string(p).ok()) else { return format!("§cThere is no structure called {name}") };
    let Some(blocks) = read(&text) else { return format!("§cStructure {name} is damaged") };
    let at = floor(at);
    let n = blocks.len();
    for ((x, y, z), b) in blocks {
        server.set_block_quiet(0, at.0 + x, at.1 + y, at.2 + z, b);
    }
    format!("Loaded structure {name} ({n} blocks)")
}

pub fn delete(name: &str) -> String {
    match file(name).map(std::fs::remove_file) {
        Some(Ok(())) => format!("Deleted structure {name}"),
        _ => format!("§cThere is no structure called {name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_an_area_exactly() {
        crate::blocks::init();
        let w = World::default();
        let b = |n: &str| crate::blocks::any_state(n).unwrap();
        w.set(6000, 80, 6000, b("minecraft:stone"));
        w.set(6001, 81, 6002, b("minecraft:oak_stairs"));
        let text = copy(&w, (6001, 81, 6002), (6000, 80, 6000)).unwrap();
        let blocks = read(&text).unwrap();
        assert_eq!(blocks.len(), 2 * 2 * 3);
        assert!(blocks.contains(&((0, 0, 0), b("minecraft:stone"))) && blocks.contains(&((1, 1, 2), b("minecraft:oak_stairs"))));
        assert!(read(&text[..text.len() / 2]).is_none(), "cut short");
        assert!(read("99999 99999 99999\n").is_none());
        assert!(copy(&w, (0, 0, 0), (100, 100, 100)).is_err());
        assert!(file("../../ops").is_none() && file("mystructure:house-1").is_some());
    }
}
