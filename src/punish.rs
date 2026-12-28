//! Bans and mutes with reasons and end dates, kept in punishments.txt, one per line:
//! `ban|mute <tab> name <tab> xuid <tab> ends (unix time, 0 = never) <tab> reason`.
//! They follow the player's XUID, so changing gamertag doesn't get around one.

use parking_lot::Mutex;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Ban,
    Mute,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub kind: Kind,
    pub name: String,
    /// Empty until known (banned while offline): filled in when they try to join.
    pub xuid: String,
    /// Unix time it ends, 0 = never.
    pub until: u64,
    pub reason: String,
}

const FILE: &str = "punishments.txt";

static LIST: Mutex<Option<Vec<Record>>> = Mutex::new(None);

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn parse(text: &str) -> Vec<Record> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(5, '\t').collect();
            let [kind, name, xuid, until, reason] = f[..] else { return None };
            let kind = match kind {
                "ban" => Kind::Ban,
                "mute" => Kind::Mute,
                _ => return None,
            };
            Some(Record { kind, name: name.into(), xuid: xuid.into(), until: until.parse().ok()?, reason: reason.into() })
        })
        .collect()
}

fn text(list: &[Record]) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    list.iter()
        .map(|r| format!("{}\t{}\t{}\t{}\t{}\n", if r.kind == Kind::Ban { "ban" } else { "mute" }, clean(&r.name), clean(&r.xuid), r.until, clean(&r.reason)))
        .collect()
}

fn with<T>(f: impl FnOnce(&mut Vec<Record>) -> (T, bool)) -> T {
    let mut g = LIST.lock();
    let list = g.get_or_insert_with(|| if cfg!(test) { vec![] } else { parse(&std::fs::read_to_string(FILE).unwrap_or_default()) });
    let (out, changed) = f(list);
    if changed && !cfg!(test) && let Err(e) = crate::saves::write_atomic(FILE, text(list)) {
        println!("failed to save {FILE}: {e}");
    }
    out
}

/// Reads the file again (`/reload`).
pub fn reload() {
    *LIST.lock() = None;
}

/// `30m`, `12h`, `7d`... in seconds. None if it isn't a length of time.
pub fn duration(s: &str) -> Option<u64> {
    let unit = match s.chars().last()? {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86_400,
        'w' => 604_800,
        'y' => 31_536_000,
        _ => return None,
    };
    let n: u64 = s[..s.len() - 1].parse().ok().filter(|n| *n > 0)?;
    n.checked_mul(unit)
}

/// "for 2 days", "for 5 minutes", "forever".
fn left(until: u64, now: u64) -> String {
    if until == 0 {
        return "forever".into();
    }
    let s = until.saturating_sub(now).max(1);
    let (n, unit) = match s {
        0..60 => (s, "second"),
        60..3600 => (s.div_ceil(60), "minute"),
        3600..86_400 => (s.div_ceil(3600), "hour"),
        _ => (s.div_ceil(86_400), "day"),
    };
    format!("for {n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// Bans or mutes `name` (replacing an earlier one). `args` is `[time] [reason...]`. Returns how
/// long, in words, and the reason.
pub fn add(kind: Kind, name: &str, xuid: &str, args: &[&str]) -> (String, String) {
    let secs = args.first().and_then(|a| duration(a));
    let reason = args[usize::from(secs.is_some())..].join(" ");
    let until = secs.map_or(0, |s| now().saturating_add(s));
    with(|l| {
        l.retain(|r| !(r.kind == kind && r.name.eq_ignore_ascii_case(name)));
        l.push(Record { kind, name: name.into(), xuid: xuid.into(), until, reason: reason.clone() });
        ((), true)
    });
    (left(until, now()), reason)
}

/// Lifts it. False if there was none.
pub fn remove(kind: Kind, name: &str) -> bool {
    with(|l| {
        let before = l.len();
        l.retain(|r| !(r.kind == kind && r.name.eq_ignore_ascii_case(name)));
        (l.len() < before, l.len() < before)
    })
}

fn find(list: &mut Vec<Record>, kind: Kind, name: &str, xuid: &str, now: u64) -> (Option<Record>, bool) {
    let before = list.len();
    list.retain(|r| r.until == 0 || r.until > now);
    let mut changed = list.len() < before;
    let hit = list.iter_mut().find(|r| r.kind == kind && (r.name.eq_ignore_ascii_case(name) || !xuid.is_empty() && r.xuid == xuid));
    if let Some(r) = hit {
        if r.xuid.is_empty() && !xuid.is_empty() {
            r.xuid = xuid.into();
            changed = true;
        }
        return (Some(r.clone()), changed);
    }
    (None, changed)
}

/// What to tell this player if they're banned or muted now.
pub fn active(kind: Kind, name: &str, xuid: &str) -> Option<String> {
    let r = with(|l| find(l, kind, name, xuid, now()))?;
    let what = if kind == Kind::Ban { "banned from this server" } else { "muted" };
    let why = if r.reason.is_empty() { String::new() } else { format!(": {}", r.reason) };
    Some(format!("You are {what} {}{why}", left(r.until, now())))
}

/// Everyone banned or muted now, one per line.
pub fn all(kind: Kind) -> Vec<String> {
    with(|l| {
        let t = now();
        let rows = l.iter().filter(|r| r.kind == kind && (r.until == 0 || r.until > t));
        (rows.map(|r| format!("{} {}{}", r.name, left(r.until, t), if r.reason.is_empty() { String::new() } else { format!(" ({})", r.reason) })).collect(), false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_words() {
        assert_eq!((duration("30s"), duration("2h"), duration("7d")), (Some(30), Some(7200), Some(604_800)));
        assert_eq!((duration("griefing"), duration("h"), duration("0d"), duration("")), (None, None, None, None));
        assert_eq!((left(0, 5), left(100, 40), left(7300, 0)), ("forever".into(), "for 1 minute".into(), "for 3 hours".into()));
    }

    #[test]
    fn bans_follow_the_xuid_end_and_save() {
        let mut l = vec![
            Record { kind: Kind::Ban, name: "Bad".into(), xuid: "111".into(), until: 1000, reason: "grief\ting".into() },
            Record { kind: Kind::Mute, name: "Loud".into(), xuid: String::new(), until: 0, reason: String::new() },
        ];
        assert!(find(&mut l, Kind::Ban, "NewName", "111", 500).0.is_some(), "renamed");
        assert!(find(&mut l, Kind::Ban, "bad", "", 500).0.is_some(), "by name, any case");
        assert!(find(&mut l, Kind::Mute, "Bad", "111", 500).0.is_none(), "banned isn't muted");
        assert!(find(&mut l, Kind::Ban, "Other", "", 500).0.is_none(), "an empty xuid matches nobody");
        let (hit, changed) = find(&mut l, Kind::Mute, "loud", "222", 500);
        assert!(changed && hit.unwrap().xuid == "222", "learns the xuid");
        assert_eq!(parse(&text(&l)).len(), 2, "a tab in the reason doesn't break the file");
        assert!(find(&mut l, Kind::Ban, "Bad", "111", 1000).0.is_none(), "it ended");
        assert_eq!(l.len(), 1);
        // The whole way round.
        let (long, why) = add(Kind::Mute, "Punished_1", "", &["10m", "too", "loud"]);
        assert_eq!((long.as_str(), why.as_str()), ("for 10 minutes", "too loud"));
        assert_eq!(active(Kind::Mute, "punished_1", "").as_deref(), Some("You are muted for 10 minutes: too loud"));
        assert!(remove(Kind::Mute, "PUNISHED_1") && !remove(Kind::Mute, "Punished_1"));
        assert_eq!(add(Kind::Ban, "Punished_1", "", &["being", "rude"]), ("forever".into(), "being rude".into()));
        remove(Kind::Ban, "Punished_1");
    }
}
