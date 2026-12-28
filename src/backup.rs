//! World backups: every `backup-interval` minutes the level folder and the players folder are
//! copied to backups/<level>-<unix time>/, and only the newest `backup-keep` are kept.
//! `/backup restore <name>` puts one back at the next start.

use std::path::{Path, PathBuf};

/// Where the players' files go inside a backup.
const PLAYERS: &str = "players";
/// Names the backup to put back at the next start.
const PENDING: &str = "restore.txt";

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<u64> {
    std::fs::create_dir_all(to)?;
    let mut bytes = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            // An imported vanilla world's original: never read again, and it can be huge.
            if e.file_name() == "db" {
                continue;
            }
            bytes += copy_dir(&e.path(), &target)?;
        } else if e.file_name() == crate::import::FILE && std::fs::hard_link(e.path(), &target).is_ok() {
            // Never changes and can be huge, so backups share it.
        } else if e.path().extension().is_none_or(|x| x != "tmp" && x != "new") {
            bytes += std::fs::copy(e.path(), target)?;
        }
    }
    Ok(bytes)
}

fn level_name(level_dir: &Path) -> String {
    level_dir.file_name().map_or("world".into(), |n| n.to_string_lossy().into_owned())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// This level's backups, oldest first: (unix time, folder).
pub fn list(level_dir: &Path, root: &Path) -> Vec<(u64, PathBuf)> {
    let prefix = format!("{}-", level_name(level_dir));
    let mut all: Vec<_> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|e| Some((e.file_name().to_string_lossy().strip_prefix(&prefix)?.parse().ok()?, e.path())))
        .collect();
    all.sort();
    all
}

/// Copies `level_dir` and `players` into `root` (backups/) and drops the oldest past `keep`.
/// Returns the new folder.
pub fn run(level_dir: &Path, players: &Path, root: &Path, keep: usize) -> std::io::Result<PathBuf> {
    let dest = root.join(format!("{}-{}", level_name(level_dir), now()));
    // Built under another name, so a backup cut short never looks like a good one.
    let part = dest.with_extension("part");
    {
        let _still = crate::saves::SAVING.lock();
        copy_dir(level_dir, &part)?;
        if players.is_dir() {
            copy_dir(players, &part.join(PLAYERS))?;
        }
    }
    std::fs::rename(&part, &dest)?;
    let mut all = list(level_dir, root);
    while all.len() > keep {
        let (_, old) = all.remove(0);
        let _ = std::fs::remove_dir_all(old);
    }
    Ok(dest)
}

/// Marks backup `name` to be put back at the next start. Err says why not.
pub fn request(level_dir: &Path, root: &Path, name: &str) -> Result<(), String> {
    let found = list(level_dir, root).into_iter().any(|(_, p)| p.file_name().is_some_and(|n| n.to_string_lossy() == name));
    if !found {
        return Err(format!("There's no backup called {name}. /backup list shows them."));
    }
    std::fs::write(root.join(PENDING), name).map_err(|e| e.to_string())
}

/// At startup, before anything loads: puts the requested backup back. The world and players it
/// replaces are moved to backups/<level>-before-restore-<time>, never deleted.
pub fn restore_pending(level_dir: &Path, players: &Path, root: &Path) -> std::io::Result<Option<String>> {
    let marker = root.join(PENDING);
    let Ok(name) = std::fs::read_to_string(&marker) else { return Ok(None) };
    let name = name.trim().to_string();
    let from = root.join(&name);
    if !list(level_dir, root).into_iter().any(|(_, p)| p == from) {
        std::fs::remove_file(&marker)?;
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("backup {name} is gone; nothing was changed")));
    }
    // Copy first: if the disk is full, the current world is still in place.
    let fresh = root.join("restoring.part");
    let _ = std::fs::remove_dir_all(&fresh);
    copy_dir(&from, &fresh)?;
    let old = root.join(format!("{}-before-restore-{}", level_name(level_dir), now()));
    if level_dir.is_dir() {
        std::fs::rename(level_dir, &old)?;
    }
    // Backups from before players were included leave the current players alone.
    let saved = fresh.join(PLAYERS);
    if saved.is_dir() {
        if players.is_dir() {
            std::fs::create_dir_all(&old)?;
            std::fs::rename(players, old.join(PLAYERS))?;
        }
        std::fs::rename(&saved, players)?;
    }
    std::fs::rename(&fresh, level_dir)?;
    std::fs::remove_file(&marker)?;
    Ok(Some(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backs_up_prunes_and_restores() {
        let tmp = std::env::temp_dir().join(format!("rusted-backup-test-{}", std::process::id()));
        let (level, players, root) = (tmp.join("worlds/lvl"), tmp.join("players"), tmp.join("backups"));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(level.join("sub")).unwrap();
        std::fs::create_dir_all(&players).unwrap();
        std::fs::write(level.join("a.dat"), b"good world").unwrap();
        std::fs::write(level.join("sub/b.dat"), b"y").unwrap();
        std::fs::write(players.join("steve.dat"), b"rich").unwrap();
        let first = run(&level, &players, &root, 1).unwrap();
        assert!(first.join("sub/b.dat").exists() && first.join("players/steve.dat").exists());
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let second = run(&level, &players, &root, 1).unwrap();
        assert!(second.exists() && !first.exists(), "only the newest is kept");

        // Then the world is griefed and Steve loses everything.
        std::fs::write(level.join("a.dat"), b"griefed").unwrap();
        std::fs::write(players.join("steve.dat"), b"poor").unwrap();
        let name = second.file_name().unwrap().to_string_lossy().into_owned();
        assert!(request(&level, &root, "../../etc").is_err() && request(&level, &root, "lvl-1").is_err());
        assert_eq!(restore_pending(&level, &players, &root).unwrap(), None, "nothing asked for");
        request(&level, &root, &name).unwrap();
        assert_eq!(restore_pending(&level, &players, &root).unwrap(), Some(name.clone()));
        assert_eq!(std::fs::read(level.join("a.dat")).unwrap(), b"good world");
        assert_eq!(std::fs::read(players.join("steve.dat")).unwrap(), b"rich");
        assert!(!level.join("players").exists());
        assert_eq!(restore_pending(&level, &players, &root).unwrap(), None, "only once");
        let kept = std::fs::read_dir(&root).unwrap().filter_map(Result::ok).find(|e| e.file_name().to_string_lossy().contains("before-restore")).unwrap().path();
        assert_eq!(std::fs::read(kept.join("a.dat")).unwrap(), b"griefed", "what it replaced is kept");
        assert_eq!(std::fs::read(kept.join("players/steve.dat")).unwrap(), b"poor");
        assert!(second.exists(), "the backup itself stays");
        let _ = std::fs::remove_dir_all(tmp);
    }
}
