//! JavaScript scripting for Rusted, as an ordinary `.wasm` plugin (nothing built into the server).
//! Loads every `.js` file in `plugins/js/` at start. Scripts use:
//!
//! ```js
//! on("join", e => broadcast("Hi " + e.player.name));
//! command("heal", "Heals you", e => effect(e.player.id, 6, 4, 1));
//! on("chat", e => { if (e.message.includes("bad")) return false; }); // false cancels
//! ```
//!
//! Globals: log, tell, broadcast, run, run_as, reply, give, teleport, set_block, spawn_mob,
//! play_sound, effect, damage, give_xp, kick, title, actionbar, show_form, query, get_data, set_data.
//! Events are only turned into JS objects for kinds some script listens to.

use boa_engine::{Context, JsResult, JsValue, NativeFunction, Source, js_string, object::builtins::JsFunction};
use rusted_plugin::{self as r, Event, Value, plugin};
use std::cell::RefCell;
use std::collections::HashSet;

thread_local! {
    static JS: RefCell<Option<Context>> = const { RefCell::new(None) };
    static WANTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

const PRELUDE: &str = r#"
const __h = {};
function on(kind, f) { if (!__h[kind]) { __h[kind] = []; __want(kind); } __h[kind].push(f); }
const __c = {};
function off(kind) { delete __h[kind]; __unwant(kind); }
function command(name, desc, f) { __register(name, desc || ""); __c[name] = f; }
function show_menu(player, menu, title, items) { __menu(player, menu, title, typeof items === "string" ? items : JSON.stringify(items)); }
function mobs_near(x, y, z, radius) { return JSON.parse(query(`mobs ${x} ${y} ${z} ${radius}`) || "[]"); }
on("command", e => { const f = __c[e.command]; if (f) return f(e); });
function __dispatch(kind, e) {
  for (const f of (__h[kind] || [])) if (f(e) === false) return false;
  return true;
}
"#;

type Args<'a> = &'a [JsValue];

fn s(a: Args, i: usize, c: &mut Context) -> JsResult<String> {
    Ok(a.get(i).cloned().unwrap_or_default().to_string(c)?.to_std_string_escaped())
}
fn n(a: Args, i: usize, c: &mut Context) -> JsResult<f64> {
    a.get(i).cloned().unwrap_or_default().to_number(c)
}

fn def(c: &mut Context, name: &str, f: fn(Args, &mut Context) -> JsResult<()>) {
    // fn pointers can't capture, so the real function rides along as the callable's data.
    let native = unsafe {
        NativeFunction::from_closure(move |_, a, c| {
            f(a, c)?;
            Ok(JsValue::undefined())
        })
    };
    let _ = c.register_global_callable(js_string!(name), 0, native);
}

fn install(c: &mut Context) {
    def(c, "log", |a, c| Ok(r::log(&s(a, 0, c)?)));
    def(c, "tell", |a, c| Ok(r::tell(n(a, 0, c)? as i64, &s(a, 1, c)?)));
    def(c, "broadcast", |a, c| Ok(r::broadcast(&s(a, 0, c)?)));
    def(c, "run", |a, c| Ok(r::run_command(&s(a, 0, c)?)));
    def(c, "run_as", |a, c| Ok(r::run_as(n(a, 0, c)? as i64, &s(a, 1, c)?)));
    def(c, "reply", |a, c| Ok(r::reply(&s(a, 0, c)?)));
    def(c, "give", |a, c| {
        let count = if a.len() > 2 { n(a, 2, c)? as i32 } else { 1 };
        Ok(r::give(n(a, 0, c)? as i64, &s(a, 1, c)?, count))
    });
    def(c, "teleport", |a, c| Ok(r::teleport(n(a, 0, c)? as i64, n(a, 1, c)? as f32, n(a, 2, c)? as f32, n(a, 3, c)? as f32)));
    def(c, "set_block", |a, c| Ok(r::set_block(n(a, 0, c)? as i32, n(a, 1, c)? as i32, n(a, 2, c)? as i32, &s(a, 3, c)?)));
    def(c, "set_sign", |a, c| Ok(r::set_sign(n(a, 0, c)? as i32, n(a, 1, c)? as i32, n(a, 2, c)? as i32, &s(a, 3, c)?)));
    def(c, "open_ui", |a, c| {
        let arg = if a.len() > 2 { s(a, 2, c)? } else { String::new() };
        Ok(r::open_ui(n(a, 0, c)? as i64, &s(a, 1, c)?, &arg))
    });
    def(c, "__menu", |a, c| Ok(r::show_menu(n(a, 0, c)? as i64, n(a, 1, c)? as i32, &s(a, 2, c)?, &s(a, 3, c)?)));
    def(c, "remove_mob", |a, c| Ok(r::remove_mob(n(a, 0, c)? as i64)));
    def(c, "teleport_mob", |a, c| Ok(r::teleport_mob(n(a, 0, c)? as i64, n(a, 1, c)? as f32, n(a, 2, c)? as f32, n(a, 3, c)? as f32)));
    def(c, "damage_mob", |a, c| Ok(r::damage_mob(n(a, 0, c)? as i64, n(a, 1, c)? as f32)));
    def(c, "heal_mob", |a, c| Ok(r::heal_mob(n(a, 0, c)? as i64, n(a, 1, c)? as f32)));
    def(c, "send_message", |a, c| Ok(r::send_message(&s(a, 0, c)?, &s(a, 1, c)?)));
    def(c, "spawn_mob", |a, c| Ok(r::spawn_mob(&s(a, 0, c)?, n(a, 1, c)? as f32, n(a, 2, c)? as f32, n(a, 3, c)? as f32)));
    def(c, "play_sound", |a, c| Ok(r::play_sound(&s(a, 0, c)?, n(a, 1, c)? as f32, n(a, 2, c)? as f32, n(a, 3, c)? as f32)));
    def(c, "effect", |a, c| Ok(r::effect(n(a, 0, c)? as i64, n(a, 1, c)? as i32, n(a, 2, c)? as i32, n(a, 3, c)? as i32)));
    def(c, "damage", |a, c| Ok(r::damage(n(a, 0, c)? as i64, n(a, 1, c)? as f32)));
    def(c, "give_xp", |a, c| Ok(r::give_xp(n(a, 0, c)? as i64, n(a, 1, c)? as i32)));
    def(c, "kick", |a, c| Ok(r::kick(n(a, 0, c)? as i64, &s(a, 1, c)?)));
    def(c, "title", |a, c| Ok(r::title(n(a, 0, c)? as i64, &s(a, 1, c)?)));
    def(c, "actionbar", |a, c| Ok(r::actionbar(n(a, 0, c)? as i64, &s(a, 1, c)?)));
    def(c, "show_form", |a, c| Ok(r::show_form(n(a, 0, c)? as i64, n(a, 1, c)? as i32, &s(a, 2, c)?)));
    def(c, "set_data", |a, c| Ok(r::set_data(&s(a, 0, c)?, &s(a, 1, c)?)));
    def(c, "__want", |a, c| {
        let k = s(a, 0, c)?;
        WANTED.with(|w| w.borrow_mut().insert(k));
        Ok(())
    });
    def(c, "__unwant", |a, c| {
        let k = s(a, 0, c)?;
        WANTED.with(|w| w.borrow_mut().remove(&k));
        Ok(())
    });
    def(c, "__register", |a, c| Ok(r::register_command(&s(a, 0, c)?, &s(a, 1, c)?)));
    // These two return a string.
    for (name, f) in [("query", r::query as fn(&str) -> String), ("get_data", r::get_data)] {
        let native = unsafe { NativeFunction::from_closure(move |_, a, c| Ok(js_string!(f(&s(a, 0, c)?)).into())) };
        let _ = c.register_global_callable(js_string!(name), 1, native);
    }
}

fn run(c: &mut Context, file: &str, code: &str) {
    if let Err(e) = c.eval(Source::from_bytes(code)) {
        r::log(&format!("{file}: {e}"));
    }
}

fn init() {
    let mut c = Context::default();
    install(&mut c);
    run(&mut c, "prelude", PRELUDE);
    let scripts: Vec<Value> = serde_json::from_str(&r::query("scripts")).unwrap_or_default();
    let mut count = 0;
    for sc in &scripts {
        let file = sc["file"].as_str().unwrap_or("");
        if file.ends_with(".js") {
            run(&mut c, file, sc["code"].as_str().unwrap_or(""));
            count += 1;
        }
    }
    r::log(&format!("js: loaded {count} script(s) from plugins/js/"));
    JS.with(|j| *j.borrow_mut() = Some(c));
}

fn event(e: &Event) -> bool {
    if !WANTED.with(|w| w.borrow().contains(e.kind())) {
        return true;
    }
    JS.with(|j| {
        let mut j = j.borrow_mut();
        let Some(c) = j.as_mut() else { return true };
        let call = |c: &mut Context| -> JsResult<bool> {
            let f = c.global_object().get(js_string!("__dispatch"), c)?;
            let f = JsFunction::from_object(f.as_object().ok_or_else(|| boa_engine::JsNativeError::typ())?.clone()).ok_or_else(|| boa_engine::JsNativeError::typ())?;
            let ev = JsValue::from_json(&e.0, c)?;
            Ok(f.call(&JsValue::undefined(), &[js_string!(e.kind()).into(), ev], c)?.to_boolean())
        };
        call(c).unwrap_or_else(|err| {
            r::log(&format!("js {}: {err}", e.kind()));
            true
        })
    })
}

plugin!(init, event);

// The server gives no randomness; Math.random only needs to be varied, not secure.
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
#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(dest: *mut u8, len: usize) -> Result<(), getrandom03::Error> {
    fill(unsafe { std::slice::from_raw_parts_mut(dest, len) });
    Ok(())
}
