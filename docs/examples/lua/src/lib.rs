//! Lua scripting for Rusted, as an ordinary `.wasm` plugin (nothing built into the server).
//! Loads every `.lua` file in `plugins/lua/` at start. Scripts use:
//!
//! ```lua
//! on("join", function(e) broadcast("Hi " .. e.player.name) end)
//! command("heal", "Heals you", function(e) effect(e.player.id, 6, 4, 1) end)
//! on("chat", function(e) if e.message:find("bad") then return false end end) -- false cancels
//! ```
//!
//! Globals: log, tell, broadcast, run, run_as, reply, give, teleport, set_block, spawn_mob,
//! play_sound, effect, damage, give_xp, kick, title, actionbar, show_form, query, get_data, set_data.
//! Events are only turned into Lua tables for kinds some script listens to.

mod pattern;

use piccolo::{Callback, CallbackReturn, Closure, Context, Executor, Lua, StashedExecutor, Table, Value as LuaValue};
use rusted_plugin::{Event, Value, plugin};
use std::cell::RefCell;
use std::collections::HashSet;

thread_local! {
    static LUA: RefCell<Option<Lua>> = const { RefCell::new(None) };
    static WANTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

const PRELUDE: &str = r#"
-- piccolo's stdlib is small; fill in what plugins use most.
function table.insert(t, a, b)
  if b == nil then t[#t + 1] = a else for i = #t, a, -1 do t[i + 1] = t[i] end; t[a] = b end
end
function table.remove(t, i)
  local n = #t; i = i or n; local v = t[i]
  for j = i, n - 1 do t[j] = t[j + 1] end; t[n] = nil; return v
end
function table.concat(t, sep)
  sep = sep or ""; local s = ""
  for i, v in ipairs(t) do if i > 1 then s = s .. sep end; s = s .. tostring(v) end
  return s
end
function string.rep(s, n) local r = ""; for _ = 1, n do r = r .. s end; return r end
function string.find(s, p, init, plain)
  if plain then return __find(s, p, init) end
  return __match(s, p, init)
end
function string.match(s, p, init)
  local r = table.pack(__match(s, p, init))
  if r[1] == nil then return nil end
  if r.n == 2 then return string.sub(s, r[1], r[2]) end
  return table.unpack(r, 3, r.n)
end
function string.gmatch(s, p)
  local at = 1
  return function()
    if at > #s + 1 then return nil end
    local r = table.pack(__match(s, p, at))
    if r[1] == nil then at = #s + 2; return nil end
    -- an empty match moves on by one, or it would never end
    if r[2] >= at then at = r[2] + 1 else at = at + 1 end
    if r[2] < r[1] then at = r[1] + 1 end
    if r.n == 2 then return string.sub(s, r[1], r[2]) end
    return table.unpack(r, 3, r.n)
  end
end
function string.gsub(s, p, to, max)
  local out, at, n = "", 1, 0
  while at <= #s + 1 and (max == nil or n < max) do
    local r = table.pack(__match(s, p, at))
    if r[1] == nil then break end
    n = n + 1
    local whole = string.sub(s, r[1], r[2])
    local first = r.n == 2 and whole or r[3]
    local new
    if type(to) == "function" then
      if r.n == 2 then new = to(whole) else new = to(table.unpack(r, 3, r.n)) end
    elseif type(to) == "table" then
      new = to[first]
    else
      local caps = { [0] = whole }
      for i = 3, r.n do caps[i - 2] = r[i] end
      if r.n == 2 then caps[1] = whole end
      new = __expand(to, caps[0], tostring(caps[1]), tostring(caps[2] or ""), tostring(caps[3] or ""), tostring(caps[4] or ""))
    end
    out = out .. string.sub(s, at, r[1] - 1) .. ((new == nil or new == false) and whole or tostring(new))
    if r[2] < r[1] then
      out = out .. string.sub(s, r[1], r[1])
      at = r[1] + 1
    else
      at = r[2] + 1
    end
    if string.sub(p, 1, 1) == "^" then break end
  end
  return out .. string.sub(s, at), n
end
function string.split(s, sep)
  local out, at = {}, 1
  while true do
    local a, b = __find(s, sep, at)
    if not a then out[#out + 1] = string.sub(s, at); return out end
    out[#out + 1] = string.sub(s, at, a - 1)
    at = b + 1
  end
end
function mobs_near(x, y, z, radius) return __mobs(x, y, z, radius) end
string.format = __format
local handlers = {}
function on(kind, f)
  if not handlers[kind] then handlers[kind] = {}; __want(kind) end
  table.insert(handlers[kind], f)
end
local commands = {}
function command(name, desc, f)
  __register(name, desc or "")
  commands[name] = f
end
on("command", function(e) local f = commands[e.command]; if f then return f(e) end end)
function __dispatch(kind, e)
  for _, f in ipairs(handlers[kind] or {}) do
    if f(e) == false then return false end
  end
  return true
end
"#;

fn json_to_lua<'gc>(ctx: Context<'gc>, v: &Value) -> LuaValue<'gc> {
    match v {
        Value::Null => LuaValue::Nil,
        Value::Bool(b) => LuaValue::Boolean(*b),
        Value::Number(n) => n.as_i64().map_or_else(|| LuaValue::Number(n.as_f64().unwrap_or(0.0)), LuaValue::Integer),
        Value::String(s) => LuaValue::String(ctx.intern(s.as_bytes())),
        Value::Array(a) => {
            let t = Table::new(&ctx);
            for (i, x) in a.iter().enumerate() {
                let _ = t.set(ctx, i as i64 + 1, json_to_lua(ctx, x));
            }
            t.into()
        }
        Value::Object(o) => {
            let t = Table::new(&ctx);
            for (k, x) in o {
                let _ = t.set(ctx, ctx.intern(k.as_bytes()), json_to_lua(ctx, x));
            }
            t.into()
        }
    }
}

#[derive(gc_arena::Collect)]
#[collect(require_static)]
struct Static<T: 'static>(T);

/// A Lua value as JSON text; a string is taken to be JSON already. Tables with a 1 are lists.
fn to_json<'gc>(ctx: Context<'gc>, v: LuaValue<'gc>) -> String {
    if let LuaValue::String(s) = v {
        return String::from_utf8_lossy(s.as_bytes()).into_owned();
    }
    lua_to_json(ctx, v, 0).to_string()
}

fn lua_to_json<'gc>(ctx: Context<'gc>, v: LuaValue<'gc>, depth: u32) -> Value {
    match v {
        LuaValue::Boolean(b) => Value::Bool(b),
        LuaValue::Integer(i) => i.into(),
        LuaValue::Number(n) => serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number),
        LuaValue::String(s) => Value::String(String::from_utf8_lossy(s.as_bytes()).into_owned()),
        LuaValue::Table(t) if depth < 32 => {
            let len = t.length();
            if len > 0 {
                return Value::Array((1..=len).map(|i| lua_to_json(ctx, t.get_value(ctx, LuaValue::Integer(i)), depth + 1)).collect());
            }
            let map: serde_json::Map<String, Value> = t
                .iter()
                .filter_map(|(k, v)| match k {
                    LuaValue::String(k) => Some((String::from_utf8_lossy(k.as_bytes()).into_owned(), lua_to_json(ctx, v, depth + 1))),
                    LuaValue::Integer(k) => Some((k.to_string(), lua_to_json(ctx, v, depth + 1))),
                    _ => None,
                })
                .collect();
            Value::Object(map)
        }
        _ => Value::Null,
    }
}

/// Registers a global that takes `A` and returns nothing.
fn global<A: 'static + for<'a> piccolo::FromMultiValue<'a>>(ctx: Context<'_>, name: &'static str, f: fn(A)) {
    let cb = Callback::from_fn_with(&ctx, Static(f), |f, ctx, _, mut stack| {
        let args: A = stack.consume(ctx)?;
        (f.0)(args);
        Ok(CallbackReturn::Return)
    });
    let _ = ctx.set_global(name, cb);
}

fn install(ctx: Context<'_>) {
    use rusted_plugin as r;
    global(ctx, "log", |m: String| r::log(&m));
    global(ctx, "tell", |(p, m): (i64, String)| r::tell(p, &m));
    global(ctx, "broadcast", |m: String| r::broadcast(&m));
    global(ctx, "run", |m: String| r::run_command(&m));
    global(ctx, "run_as", |(p, m): (i64, String)| r::run_as(p, &m));
    global(ctx, "reply", |m: String| r::reply(&m));
    global(ctx, "give", |(p, i, c): (i64, String, Option<i32>)| r::give(p, &i, c.unwrap_or(1)));
    global(ctx, "teleport", |(p, x, y, z): (i64, f32, f32, f32)| r::teleport(p, x, y, z));
    global(ctx, "set_block", |(x, y, z, b): (i32, i32, i32, String)| r::set_block(x, y, z, &b));
    global(ctx, "set_sign", |(x, y, z, t): (i32, i32, i32, String)| r::set_sign(x, y, z, &t));
    global(ctx, "open_ui", |(p, k, a): (i64, String, Option<String>)| r::open_ui(p, &k, &a.unwrap_or_default()));
    global(ctx, "spawn_mob", |(k, x, y, z): (String, f32, f32, f32)| r::spawn_mob(&k, x, y, z));
    global(ctx, "play_sound", |(n, x, y, z): (String, f32, f32, f32)| r::play_sound(&n, x, y, z));
    global(ctx, "effect", |(p, id, a, s): (i64, i32, i32, i32)| r::effect(p, id, a, s));
    global(ctx, "damage", |(p, a): (i64, f32)| r::damage(p, a));
    global(ctx, "give_xp", |(p, n): (i64, i32)| r::give_xp(p, n));
    global(ctx, "kick", |(p, m): (i64, String)| r::kick(p, &m));
    global(ctx, "title", |(p, m): (i64, String)| r::title(p, &m));
    global(ctx, "actionbar", |(p, m): (i64, String)| r::actionbar(p, &m));
    global(ctx, "remove_mob", |id: i64| r::remove_mob(id));
    global(ctx, "teleport_mob", |(id, x, y, z): (i64, f32, f32, f32)| r::teleport_mob(id, x, y, z));
    global(ctx, "damage_mob", |(id, n): (i64, f32)| r::damage_mob(id, n));
    global(ctx, "heal_mob", |(id, n): (i64, f32)| r::heal_mob(id, n));
    global(ctx, "send_message", |(to, text): (String, String)| r::send_message(&to, &text));
    global(ctx, "set_data", |(k, v): (String, String)| r::set_data(&k, &v));
    global(ctx, "__want", |k: String| WANTED.with(|w| w.borrow_mut().insert(k)).then_some(()).unwrap_or(()));
    global(ctx, "__register", |(n, d): (String, String)| r::register_command(&n, &d));
    let _ = ctx.set_global("tonumber", Callback::from_fn(&ctx, |ctx, _, mut stack| {
        let v: LuaValue = stack.consume(ctx)?;
        let n = match v {
            LuaValue::Integer(_) | LuaValue::Number(_) => v,
            LuaValue::String(s) => {
                let t = std::str::from_utf8(s.as_bytes()).unwrap_or("").trim();
                t.parse::<i64>().map(LuaValue::Integer).or_else(|_| t.parse::<f64>().map(LuaValue::Number)).unwrap_or(LuaValue::Nil)
            }
            _ => LuaValue::Nil,
        };
        stack.push_back(n);
        Ok(CallbackReturn::Return)
    }));
    // __match(s, pattern, init): start, end and the captures, or nil.
    let _ = ctx.set_global("__match", Callback::from_fn(&ctx, |ctx, _, mut stack| {
        let (s, p, init): (piccolo::String, piccolo::String, Option<i64>) = stack.consume(ctx)?;
        let (s, p) = (s.as_bytes(), p.as_bytes());
        let from = match init.unwrap_or(1) {
            n if n < 0 => s.len().saturating_sub(n.unsigned_abs() as usize),
            n => n.max(1) as usize - 1,
        };
        match pattern::find(s, p, from).filter(|_| from <= s.len()) {
            Some((a, b, caps)) => {
                stack.push_back(LuaValue::Integer(a as i64 + 1));
                stack.push_back(LuaValue::Integer(b as i64));
                for c in caps {
                    stack.push_back(match c {
                        pattern::Capture::Text(a, b) => LuaValue::String(ctx.intern(&s[a..b])),
                        pattern::Capture::At(a) => LuaValue::Integer(a as i64 + 1),
                    });
                }
            }
            None => stack.push_back(LuaValue::Nil),
        }
        Ok(CallbackReturn::Return)
    }));
    // __expand("%1-%0", whole, first, second, third, fourth) for gsub.
    let _ = ctx.set_global("__expand", Callback::from_fn(&ctx, |ctx, _, mut stack| {
        let (to, caps): (String, piccolo::Variadic<Vec<String>>) = stack.consume(ctx)?;
        let (mut out, mut it) = (String::new(), to.chars());
        while let Some(c) = it.next() {
            match (c, if c == '%' { it.next() } else { None }) {
                ('%', Some(d)) if d.is_ascii_digit() => out.push_str(caps.get(d as usize - '0' as usize).map_or("", String::as_str)),
                ('%', Some(d)) => out.push(d),
                _ => out.push(c),
            }
        }
        stack.push_back(LuaValue::String(ctx.intern(out.as_bytes())));
        Ok(CallbackReturn::Return)
    }));
    // Tables become JSON for menus and forms; mobs come back as a table.
    let _ = ctx.set_global("show_menu", Callback::from_fn(&ctx, |ctx, _, mut stack| {
        let (player, menu, title, items): (i64, i32, String, LuaValue) = stack.consume(ctx)?;
        rusted_plugin::show_menu(player, menu, &title, &to_json(ctx, items));
        Ok(CallbackReturn::Return)
    }));
    let _ = ctx.set_global("show_form", Callback::from_fn(&ctx, |ctx, _, mut stack| {
        let (player, id, form): (i64, i32, LuaValue) = stack.consume(ctx)?;
        rusted_plugin::show_form(player, id, &to_json(ctx, form));
        Ok(CallbackReturn::Return)
    }));
    let _ = ctx.set_global("__mobs", Callback::from_fn(&ctx, |ctx, _, mut stack| {
        let (x, y, z, r): (f64, f64, f64, f64) = stack.consume(ctx)?;
        let list: Value = serde_json::from_str(&rusted_plugin::query(&format!("mobs {x} {y} {z} {r}"))).unwrap_or(Value::Array(vec![]));
        stack.push_back(json_to_lua(ctx, &list));
        Ok(CallbackReturn::Return)
    }));
    // Plain text search.
    let _ = ctx.set_global("__find", Callback::from_fn(&ctx, |ctx, _, mut stack| {
        let (s, sub, init): (String, String, Option<i64>) = stack.consume(ctx)?;
        let from = (init.unwrap_or(1).max(1) as usize - 1).min(s.len());
        if let Some(i) = s.get(from..).and_then(|t| t.find(&sub)) {
            stack.push_back(LuaValue::Integer((from + i + 1) as i64));
            stack.push_back(LuaValue::Integer((from + i + sub.len()) as i64));
        } else {
            stack.push_back(LuaValue::Nil);
        }
        Ok(CallbackReturn::Return)
    }));
    let _ = ctx.set_global("__format", Callback::from_fn(&ctx, |ctx, _, mut stack| {
        let (fmt, args): (String, piccolo::Variadic<Vec<LuaValue>>) = stack.consume(ctx)?;
        let out = format_lua(&fmt, &args);
        stack.push_back(LuaValue::String(ctx.intern(out.as_bytes())));
        Ok(CallbackReturn::Return)
    }));
    // These two return a string.
    for (name, f) in [("query", r::query as fn(&str) -> String), ("get_data", r::get_data)] {
        let cb = Callback::from_fn_with(&ctx, Static(f), |f, ctx, _, mut stack| {
            let arg: String = stack.consume(ctx)?;
            stack.push_back(LuaValue::String(ctx.intern((f.0)(&arg).as_bytes())));
            Ok(CallbackReturn::Return)
        });
        let _ = ctx.set_global(name, cb);
    }
}

/// string.format with %s %d %i %f %.Nf %x %%.
fn format_lua(fmt: &str, args: &[LuaValue]) -> String {
    let text = |v: &LuaValue| match v {
        LuaValue::String(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        LuaValue::Integer(i) => i.to_string(),
        LuaValue::Number(n) => n.to_string(),
        LuaValue::Boolean(b) => b.to_string(),
        LuaValue::Nil => "nil".into(),
        _ => "?".into(),
    };
    let num = |v: Option<&LuaValue>| match v {
        Some(LuaValue::Integer(i)) => *i as f64,
        Some(LuaValue::Number(n)) => *n,
        Some(LuaValue::String(s)) => std::str::from_utf8(s.as_bytes()).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0.0),
        _ => 0.0,
    };
    let (mut out, mut it, mut chars) = (String::new(), args.iter(), fmt.chars().peekable());
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut prec = None;
        if chars.peek() == Some(&'.') {
            chars.next();
            let mut d = String::new();
            while let Some(x) = chars.peek().filter(|x| x.is_ascii_digit()) {
                d.push(*x);
                chars.next();
            }
            prec = d.parse::<usize>().ok();
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('s') => out.push_str(&it.next().map(text).unwrap_or_default()),
            Some('d' | 'i') => out.push_str(&(num(it.next()) as i64).to_string()),
            Some('x') => out.push_str(&format!("{:x}", num(it.next()) as i64)),
            Some('f') => out.push_str(&format!("{:.*}", prec.unwrap_or(6), num(it.next()))),
            Some(o) => {
                out.push('%');
                out.push(o);
            }
            None => out.push('%'),
        }
    }
    out
}

/// Runs `code` (named `file` in errors) to the end; logs instead of failing.
fn run(lua: &mut Lua, file: &str, code: &str) {
    let ex: Result<StashedExecutor, _> = lua.try_enter(|ctx| {
        let c = Closure::load(ctx, Some(file), code.as_bytes())?;
        Ok(ctx.stash(Executor::start(ctx, c.into(), ())))
    });
    if let Err(e) = ex.and_then(|ex| lua.execute::<()>(&ex)) {
        rusted_plugin::log(&format!("{file}: {e}"));
    }
}

fn init() {
    let mut lua = Lua::full();
    lua.enter(install);
    run(&mut lua, "prelude", PRELUDE);
    let scripts: Vec<Value> = serde_json::from_str(&rusted_plugin::query("scripts")).unwrap_or_default();
    let mut n = 0;
    for s in &scripts {
        let file = s["file"].as_str().unwrap_or("");
        if file.ends_with(".lua") {
            run(&mut lua, file, s["code"].as_str().unwrap_or(""));
            n += 1;
        }
    }
    rusted_plugin::log(&format!("lua: loaded {n} script(s) from plugins/lua/"));
    LUA.with(|l| *l.borrow_mut() = Some(lua));
}

fn event(e: &Event) -> bool {
    if !WANTED.with(|w| w.borrow().contains(e.kind())) {
        return true;
    }
    LUA.with(|l| {
        let mut l = l.borrow_mut();
        let Some(lua) = l.as_mut() else { return true };
        let ex = lua.try_enter(|ctx| {
            let f: piccolo::Function = ctx.get_global("__dispatch")?;
            let args = (ctx.intern(e.kind().as_bytes()), json_to_lua(ctx, &e.0));
            Ok(ctx.stash(Executor::start(ctx, f, args)))
        });
        match ex.and_then(|ex| lua.execute::<bool>(&ex)) {
            Ok(keep) => keep,
            Err(err) => {
                rusted_plugin::log(&format!("lua {}: {err}", e.kind()));
                true
            }
        }
    })
}

plugin!(init, event);

// The server gives no randomness; Lua's math.random only needs to be varied, not secure.
fn fill(buf: &mut [u8]) {
    static SEED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    for b in buf {
        let mut x = SEED.fetch_add(0x9E37_79B9_7F4A_7C15, std::sync::atomic::Ordering::Relaxed);
        x ^= x >> 31;
        *b = x.wrapping_mul(0xBF58_476D_1CE4_E5B9) as u8;
    }
}
fn rand02(buf: &mut [u8]) -> Result<(), getrandom02::Error> {
    fill(buf);
    Ok(())
}
getrandom02::register_custom_getrandom!(rand02);
