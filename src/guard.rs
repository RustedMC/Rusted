//! Limits on what a client may claim: reach, movement, how fast it sends things. Every check
//! leaves slack for lag, because blocking an honest player is worse than missing a small cheat.
//! `anti-cheat=false` turns the reach, movement and break-time checks off; the flood limits stay.

use crate::world::World;
use std::time::{Duration, Instant};

type Pos = (f32, f32, f32);

/// Allows `burst` things at once, then `per_sec` a second.
pub struct Bucket {
    left: f32,
    last: Instant,
}

impl Bucket {
    pub fn full(burst: f32) -> Bucket {
        Bucket { left: burst, last: Instant::now() }
    }

    pub fn take(&mut self, burst: f32, per_sec: f32) -> bool {
        self.take_at(burst, per_sec, Instant::now())
    }

    fn take_at(&mut self, burst: f32, per_sec: f32, now: Instant) -> bool {
        self.left = (self.left + now.saturating_duration_since(self.last).as_secs_f32() * per_sec).min(burst);
        self.last = now;
        let ok = self.left >= 1.0;
        if ok {
            self.left -= 1.0;
        }
        ok
    }
}

/// Coordinates a real client can send.
pub fn sane(p: Pos) -> bool {
    [p.0, p.1, p.2].iter().all(|v| v.is_finite() && v.abs() < 32_000_000.0)
}

fn far(a: Pos, b: Pos) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)).sqrt()
}

/// Whether a player whose eyes are at `eye` can touch the block at `b` (PNX canInteract: 7
/// blocks, 13 in creative).
pub fn reaches_block(eye: Pos, b: (i32, i32, i32), creative: bool) -> bool {
    far(eye, (b.0 as f32 + 0.5, b.1 as f32 + 0.5, b.2 as f32 + 0.5)) <= if creative { 13.0 } else { 7.0 }
}

/// Whether they can hit or click an entity standing at `feet`, `size` blocks (width, height) big.
pub fn reaches_entity(eye: Pos, feet: Pos, size: (f32, f32), creative: bool) -> bool {
    let y = eye.1.clamp(feet.1, feet.1 + size.1);
    far(eye, (feet.0, y, feet.2)) <= size.0 / 2.0 + if creative { 9.0 } else { 6.5 }
}

/// Whether `eye` has a clear line to any part of an entity standing at `feet` (its feet, middle
/// or top). Only full blocks count as walls.
pub fn sees(w: &World, eye: Pos, feet: Pos, height: f32) -> bool {
    [0.1, 0.5, 0.95].iter().any(|k| {
        let to = (feet.0, feet.1 + height * k, feet.2);
        let n = (far(eye, to) * 4.0).ceil().max(1.0) as i32;
        // Not the last bit: a mob may stand partly inside a block.
        (1..n - 1).all(|i| {
            let t = i as f32 / n as f32;
            let at = |a: f32, b: f32| (a + (b - a) * t).floor() as i32;
            !crate::overworld::feature::blocks::is_full(w.get(at(eye.0, to.0), at(eye.1, to.1), at(eye.2, to.2)))
        })
    })
}

/// Anything to stand on, hold or swim in around `feet`.
pub fn supported(w: &World, feet: Pos) -> bool {
    [-1.1f32, -0.1, 0.9, 1.7].iter().any(|dy| {
        [-0.7f32, 0.0, 0.7].iter().any(|dx| {
            [-0.7f32, 0.0, 0.7]
                .iter()
                .any(|dz| w.get((feet.0 + dx).floor() as i32, (feet.1 + dy).floor() as i32, (feet.2 + dz).floor() as i32) != crate::world::AIR)
        })
    })
}

/// What a player is doing that changes how fast they may move.
#[derive(Clone, Copy, Default)]
pub struct State {
    pub gliding: bool,
    /// Speed effect level, 0 without it.
    pub speed: i32,
    /// Levitation, slow falling or jump boost: rising and hovering are expected.
    pub floaty: bool,
}

/// Input ticks a speed measurement covers.
const WINDOW: u32 = 40;

/// Follows one player's movement. Feed it every input; it names what's impossible.
pub struct Movement {
    /// No checks until then: just joined, teleported, hit, launched.
    pub grace: Instant,
    /// Where they last stood on something, to put cheaters back.
    pub ground: Option<Pos>,
    ticks: u32,
    dist: f32,
    glided: bool,
    hover: u32,
}

impl Default for Movement {
    fn default() -> Self {
        Movement { grace: Instant::now() + Duration::from_secs(5), ground: None, ticks: 0, dist: 0.0, glided: false, hover: 0 }
    }
}

impl Movement {
    /// The server moved or launched this player: trust what comes next for a while.
    pub fn trust(&mut self, secs: f32) {
        self.grace = self.grace.max(Instant::now() + Duration::from_secs_f32(secs));
    }

    fn reset(&mut self) {
        (self.ticks, self.dist, self.glided, self.hover) = (0, 0.0, false, 0);
    }

    /// One input from `from` to `to` (eye positions). Some(what's wrong) when it can't be real.
    pub fn check(&mut self, from: Pos, to: Pos, s: State, on_something: bool) -> Option<&'static str> {
        if on_something {
            self.ground = Some(to);
        }
        if Instant::now() < self.grace {
            self.reset();
            return None;
        }
        let step = ((to.0 - from.0).powi(2) + (to.2 - from.2).powi(2)).sqrt();
        let dy = to.1 - from.1;
        if step > if s.gliding { 12.0 } else { 8.0 } || dy.abs() > 12.0 {
            self.reset();
            return Some("teleport");
        }
        self.glided |= s.gliding;
        self.ticks += 1;
        self.dist += step;
        if self.ticks >= WINDOW {
            // Sprint-jumping on ice under a low roof is the fastest real way on foot (~17 b/s).
            let limit = if self.glided { 90.0 } else { 22.0 * (1.0 + 0.2 * s.speed as f32) };
            let fast = self.dist / (WINDOW as f32 / 20.0) > limit;
            (self.ticks, self.dist, self.glided) = (0, 0.0, false);
            if fast {
                return Some("speed");
            }
        }
        // Nothing around and not coming down for 1.5 s: flying. A jump peaks after 6 ticks.
        self.hover = if on_something || s.gliding || s.floaty || dy < -0.05 { 0 } else { self.hover + 1 };
        if self.hover > 30 {
            self.hover = 0;
            return Some("fly");
        }
        None
    }
}

/// Logins allowed per address: 15 in 10 seconds. Loopback is exempt (proxies, tests).
pub fn login_allowed(ip: std::net::IpAddr) -> bool {
    static SEEN: parking_lot::Mutex<Option<std::collections::HashMap<std::net::IpAddr, Bucket>>> = parking_lot::Mutex::new(None);
    if ip.is_loopback() {
        return true;
    }
    let mut seen = SEEN.lock();
    let seen = seen.get_or_insert_with(Default::default);
    if seen.len() > 10_000 {
        seen.retain(|_, b| b.last.elapsed() < Duration::from_secs(10));
    }
    seen.entry(ip).or_insert_with(|| Bucket::full(15.0)).take(15.0, 1.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_reach_and_logins() {
        let start = Instant::now();
        let mut b = Bucket { left: 3.0, last: start };
        assert_eq!((0..5).filter(|_| b.take_at(3.0, 1.0, start)).count(), 3, "a burst of three");
        assert!(b.take_at(3.0, 1.0, start + Duration::from_secs(1)), "one more a second later");
        assert!(!b.take_at(3.0, 1.0, start + Duration::from_secs(1)));
        let eye = (0.5, 65.62, 0.5);
        assert!(reaches_block(eye, (0, 64, 5), false));
        assert!(!reaches_block(eye, (0, 64, 9), false) && reaches_block(eye, (0, 64, 9), true));
        assert!(!reaches_block(eye, (0, 64, 30), true));
        assert!(reaches_entity(eye, (5.0, 64.0, 0.5), (0.6, 1.9), false));
        assert!(!reaches_entity(eye, (12.0, 64.0, 0.5), (0.6, 1.9), false));
        assert!(reaches_entity(eye, (12.0, 60.0, 0.5), (16.0, 8.0), false), "the dragon is big");
        assert!(!sane((f32::NAN, 0.0, 0.0)) && !sane((0.0, f32::INFINITY, 0.0)) && sane((-100.0, 64.0, 5.0)));
        let ip = std::net::IpAddr::from([203, 0, 113, 7]);
        assert_eq!((0..40).filter(|_| login_allowed(ip)).count(), 15);
        assert!((0..40).all(|_| login_allowed(std::net::IpAddr::from([127, 0, 0, 1]))));
    }

    fn ready() -> Movement {
        Movement { grace: Instant::now(), ..Movement::default() }
    }

    /// Feeds `ticks` inputs of `step`, returning the first complaint.
    fn walk(m: &mut Movement, ticks: u32, step: impl Fn(u32) -> (f32, f32), s: State, ground: bool) -> Option<&'static str> {
        let mut p = (0.0, 65.62, 0.0);
        (0..ticks).find_map(|t| {
            let (h, v) = step(t);
            let to = (p.0 + h, p.1 + v, p.2);
            let r = m.check(p, to, s, ground);
            p = to;
            r
        })
    }

    #[test]
    fn honest_movement_passes() {
        let none = State::default();
        assert_eq!(walk(&mut ready(), 400, |_| (0.28, 0.0), none, true), None, "sprinting");
        assert_eq!(walk(&mut ready(), 400, |_| (0.85, 0.0), none, true), None, "ice tunnel");
        assert_eq!(walk(&mut ready(), 200, |t| (0.3, (0.42 - 0.08 * t as f32).max(-3.9)), none, false), None, "a jump off a cliff");
        assert_eq!(walk(&mut ready(), 200, |_| (0.0, -3.9), none, false), None, "falling at full speed");
        assert_eq!(walk(&mut ready(), 400, |_| (3.3, 0.1), State { gliding: true, ..none }, false), None, "elytra with rockets");
        assert_eq!(walk(&mut ready(), 400, |_| (1.2, 0.0), State { speed: 2, ..none }, true), None, "speed II on ice");
        assert_eq!(walk(&mut ready(), 200, |_| (0.0, 0.05), State { floaty: true, ..none }, false), None, "levitation");
        let mut hit = ready();
        hit.trust(3.0);
        assert_eq!(walk(&mut hit, 10, |_| (9.0, 0.0), none, false), None, "just launched");
    }

    #[test]
    fn cheats_are_named() {
        let none = State::default();
        assert_eq!(walk(&mut ready(), 100, |_| (1.6, 0.0), none, true), Some("speed"));
        assert_eq!(walk(&mut ready(), 100, |_| (0.2, 0.0), none, false), Some("fly"));
        assert_eq!(walk(&mut ready(), 5, |t| (if t == 3 { 40.0 } else { 0.1 }, 0.0), none, true), Some("teleport"));
        assert_eq!(walk(&mut ready(), 5, |t| (0.0, if t == 3 { 50.0 } else { 0.0 }), none, true), Some("teleport"));
    }

    #[test]
    fn walls_block_hits() {
        crate::blocks::init();
        let w = World::default();
        let stone = crate::blocks::any_state("minecraft:stone").unwrap();
        let (eye, pig) = ((5000.5, 101.62, 0.5), (5000.5, 100.0, 4.5));
        assert!(sees(&w, eye, pig, 0.9));
        for x in 4998..5004 {
            for y in 99..103 {
                w.set(x, y, 2, stone);
            }
        }
        assert!(!sees(&w, eye, pig, 0.9), "a wall in between");
        w.set(5000, 101, 2, crate::world::AIR);
        w.set(5000, 100, 2, crate::world::AIR);
        assert!(sees(&w, eye, pig, 0.9), "through a hole in it");
    }

    #[test]
    fn support_is_anything_nearby() {
        crate::blocks::init();
        let w = World::default();
        let feet = (4000.5, 200.0, 4000.5);
        assert!(!supported(&w, feet));
        w.set(4001, 199, 4000, crate::blocks::any_state("minecraft:oak_fence").unwrap());
        assert!(supported(&w, feet), "standing at a block's edge");
    }
}
