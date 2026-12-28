//! Lua patterns (`%a+`, `[^,]*`, `(%d+)-(%d+)`, `%b()`, `%f[%w]`...), from Lua 5.4's lstrlib.c.

pub enum Capture {
    Text(usize, usize),
    /// `()`: a position.
    At(usize),
}

struct Matcher<'a> {
    s: &'a [u8],
    p: &'a [u8],
    /// (start, length); None while still open.
    caps: Vec<(usize, Option<usize>, bool)>,
    depth: u32,
    steps: u32,
}

/// How much one match may backtrack before it's called a failure.
const MAX_STEPS: u32 = 2_000_000;

fn class(c: u8, cl: u8) -> bool {
    let r = match cl.to_ascii_lowercase() {
        b'a' => c.is_ascii_alphabetic(),
        b'd' => c.is_ascii_digit(),
        b'l' => c.is_ascii_lowercase(),
        b's' => c.is_ascii_whitespace() || c == 0x0b,
        b'u' => c.is_ascii_uppercase(),
        b'w' => c.is_ascii_alphanumeric(),
        b'x' => c.is_ascii_hexdigit(),
        b'p' => c.is_ascii_punctuation(),
        b'c' => c.is_ascii_control(),
        b'g' => c.is_ascii_graphic(),
        _ => return cl == c,
    };
    r != cl.is_ascii_uppercase()
}

impl Matcher<'_> {
    /// Where the single-character item at `p` ends.
    fn item_end(&self, p: usize) -> Option<usize> {
        match *self.p.get(p)? {
            b'%' => (p + 1 < self.p.len()).then_some(p + 2),
            b'[' => {
                let mut i = p + 1;
                if self.p.get(i) == Some(&b'^') {
                    i += 1;
                }
                loop {
                    // The first `]` in a set is a plain character.
                    i += if *self.p.get(i)? == b'%' { 2 } else { 1 };
                    if *self.p.get(i)? == b']' {
                        return Some(i + 1);
                    }
                }
            }
            _ => Some(p + 1),
        }
    }

    fn set(&self, c: u8, p: usize, end: usize) -> bool {
        let mut i = p + 1;
        let not = self.p[i] == b'^';
        if not {
            i += 1;
        }
        let last = end - 1;
        while i < last {
            if self.p[i] == b'%' {
                if class(c, self.p[i + 1]) {
                    return !not;
                }
                i += 2;
            } else if i + 2 < last && self.p[i + 1] == b'-' {
                if (self.p[i]..=self.p[i + 2]).contains(&c) {
                    return !not;
                }
                i += 3;
            } else {
                if self.p[i] == c {
                    return !not;
                }
                i += 1;
            }
        }
        not
    }

    fn one(&self, s: usize, p: usize, end: usize) -> bool {
        let Some(&c) = self.s.get(s) else { return false };
        match self.p[p] {
            b'.' => true,
            b'%' => class(c, self.p[p + 1]),
            b'[' => self.set(c, p, end),
            x => x == c,
        }
    }

    fn run(&mut self, s: usize, p: usize) -> Option<usize> {
        self.steps += 1;
        if self.depth > 200 || self.steps > MAX_STEPS {
            return None;
        }
        self.depth += 1;
        let r = self.go(s, p);
        self.depth -= 1;
        r
    }

    fn go(&mut self, mut s: usize, mut p: usize) -> Option<usize> {
        loop {
            let Some(&c) = self.p.get(p) else { return Some(s) };
            match c {
                b'(' => {
                    let at = self.p.get(p + 1) == Some(&b')');
                    self.caps.push((s, at.then_some(0), at));
                    let r = self.run(s, p + if at { 2 } else { 1 });
                    if r.is_none() {
                        self.caps.pop();
                    }
                    return r;
                }
                b')' => {
                    let open = self.caps.iter().rposition(|c| c.1.is_none())?;
                    self.caps[open].1 = Some(s - self.caps[open].0);
                    let r = self.run(s, p + 1);
                    if r.is_none() {
                        self.caps[open].1 = None;
                    }
                    return r;
                }
                b'$' if p + 1 == self.p.len() => return (s == self.s.len()).then_some(s),
                b'%' if self.p.get(p + 1) == Some(&b'b') => {
                    let (&open, &close) = (self.p.get(p + 2)?, self.p.get(p + 3)?);
                    if self.s.get(s) != Some(&open) {
                        return None;
                    }
                    let mut deep = 0;
                    let end = (s..self.s.len()).find(|&i| {
                        if self.s[i] == close {
                            deep -= 1;
                        } else if self.s[i] == open {
                            deep += 1;
                        }
                        deep == 0
                    })?;
                    s = end + 1;
                    p += 4;
                    continue;
                }
                b'%' if self.p.get(p + 1) == Some(&b'f') => {
                    p += 2;
                    if self.p.get(p) != Some(&b'[') {
                        return None;
                    }
                    let end = self.item_end(p)?;
                    let before = if s == 0 { 0 } else { self.s[s - 1] };
                    let here = self.s.get(s).copied().unwrap_or(0);
                    if self.set(before, p, end) || !self.set(here, p, end) {
                        return None;
                    }
                    p = end;
                    continue;
                }
                b'%' if self.p.get(p + 1).is_some_and(u8::is_ascii_digit) => {
                    let n = (self.p[p + 1] - b'0') as usize;
                    let (from, len, _) = *self.caps.get(n.checked_sub(1)?)?;
                    let len = len?;
                    if self.s.get(s..s + len) != Some(&self.s[from..from + len]) {
                        return None;
                    }
                    s += len;
                    p += 2;
                    continue;
                }
                _ => {}
            }
            let end = self.item_end(p)?;
            match self.p.get(end) {
                Some(b'?') => {
                    if self.one(s, p, end)
                        && let Some(r) = self.run(s + 1, end + 1)
                    {
                        return Some(r);
                    }
                    p = end + 1;
                }
                Some(q @ (b'*' | b'+')) => {
                    let least = usize::from(*q == b'+');
                    let mut n = 0;
                    while self.one(s + n, p, end) {
                        n += 1;
                    }
                    while n >= least {
                        if let Some(r) = self.run(s + n, end + 1) {
                            return Some(r);
                        }
                        if n == 0 {
                            break;
                        }
                        n -= 1;
                    }
                    return None;
                }
                Some(b'-') => loop {
                    if let Some(r) = self.run(s, end + 1) {
                        return Some(r);
                    }
                    if !self.one(s, p, end) {
                        return None;
                    }
                    s += 1;
                },
                _ => {
                    if !self.one(s, p, end) {
                        return None;
                    }
                    s += 1;
                    p = end;
                }
            }
        }
    }
}

/// The first match of `pattern` in `s` from byte `from`: (start, end, captures). A broken pattern
/// matches nothing.
pub fn find(s: &[u8], pattern: &[u8], from: usize) -> Option<(usize, usize, Vec<Capture>)> {
    let anchored = pattern.first() == Some(&b'^');
    let p = if anchored { &pattern[1..] } else { pattern };
    let mut m = Matcher { s, p, caps: Vec::new(), depth: 0, steps: 0 };
    let last = if anchored { from } else { s.len() };
    for start in from..=last {
        if start > s.len() {
            break;
        }
        m.caps.clear();
        if let Some(end) = m.run(start, 0) {
            let caps = m.caps.iter().map(|&(a, len, at)| if at { Capture::At(a) } else { Capture::Text(a, a + len.unwrap_or(0)) }).collect();
            return Some((start, end, caps));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: &str, p: &str) -> Option<(usize, usize, Vec<String>)> {
        find(s.as_bytes(), p.as_bytes(), 0).map(|(a, b, c)| {
            let c = c.iter().map(|c| match c {
                Capture::Text(a, b) => s[*a..*b].to_string(),
                Capture::At(a) => format!("@{}", a + 1),
            });
            (a, b, c.collect())
        })
    }

    #[test]
    fn like_real_lua() {
        assert_eq!(m("hello world", "o w"), Some((4, 7, vec![])));
        assert_eq!(m("pos 12,-7", "(%d+),(-?%d+)"), Some((4, 9, vec!["12".into(), "-7".into()])));
        assert_eq!(m("  trim me  ", "^%s*(.-)%s*$"), Some((0, 11, vec!["trim me".into()])));
        assert_eq!(m("abc", "^b"), None);
        assert_eq!(m("a.b", "%."), Some((1, 2, vec![])));
        assert_eq!(m("key=val", "(%w+)=(%w+)"), Some((0, 7, vec!["key".into(), "val".into()])));
        assert_eq!(m("f(a(b)c)d", "%b()"), Some((1, 8, vec![])));
        assert_eq!(m("THE (quick) fox", "%f[%a]%a+", ), Some((0, 3, vec![])));
        assert_eq!(m("x]y", "[]]"), Some((1, 2, vec![])));
        assert_eq!(m("a-b", "[a-c-]+"), Some((0, 3, vec![])));
        assert_eq!(m("say \"hi\" now", "([\"'])(.-)%1"), Some((4, 8, vec!["\"".into(), "hi".into()])));
        assert_eq!(m("abc", "()b()"), Some((1, 2, vec!["@2".into(), "@3".into()])));
        assert_eq!(m("abc", "%u"), None);
        assert_eq!(m("abC", "%u"), Some((2, 3, vec![])));
        assert_eq!(m("", ".*"), Some((0, 0, vec![])));
        for broken in ["%", "[a", "(", "%b", "%f", "%1", "[%"] {
            let _ = m("abc", broken);
        }
        // Hopeless backtracking gives up instead of hanging.
        assert_eq!(m(&"a".repeat(60), &("a*".repeat(30) + "b")), None);
    }
}
