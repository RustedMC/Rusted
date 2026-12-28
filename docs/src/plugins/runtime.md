# Runtime plugins (.wasm)

Runtime plugins load without rebuilding Rusted: drop a `.wasm` file into the server's
`plugins/` folder and restart. They run in a sandbox, so a broken or hostile plugin can't
crash the server or touch files. If one gets stuck or panics, Rusted turns that plugin off
and keeps going.

Compiled-in plugins (the rest of this guide) can do more: custom blocks, items and mobs,
forms and scoreboards. Runtime plugins get every event too.

## Making one

You need Rust and the WebAssembly target:

```bash
rustup target add wasm32-unknown-unknown
```

Start from `docs/examples/wasm-hello` in the Rusted repo, which uses the `docs/sdk/rusted-plugin` library:

```rust
use rusted_plugin::{Event, plugin};

fn init() {
    rusted_plugin::register_command("hello", "Says hello back");
}

fn event(e: &Event) -> bool {
    match e.kind() {
        "join" => rusted_plugin::broadcast(&format!("Welcome, {}!", e.player_name())),
        "command" if e.command() == "hello" => rusted_plugin::reply("Hello!"),
        "block_break" if e.block() == "minecraft:bedrock" => return false, // cancel it
        _ => {}
    }
    true
}

plugin!(init, event);
```

Build it and copy the file over:

```bash
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/hello.wasm /path/to/server/plugins/
```

The plugin is named after its file.

## Events

Each event is JSON. `e.kind()` tells you which one; player events have `player` with `id`,
`name`, `xuid`, `pos` and `rot`. Return `false` to cancel the ones marked *cancellable*.

| Event | Extra fields | |
|---|---|---|
| `server_start`, `server_stop` | | |
| `join`, `leave`, `respawn` | | |
| `chat` | `message` | cancellable; `reply(text)` changes the message |
| `command_preprocess` | `line` | cancellable; `reply(text)` rewrites the command |
| `command` | `command`, `args` | one of your commands; `reply(text)` answers |
| `block_break`, `block_place` | `pos`, `block` | cancellable |
| `interact` | `pos`, `item` | cancellable |
| `player_damage` | `cause`, `amount` | cancellable |
| `player_death` | `message` | `reply(text)` changes the death message |
| `sneak` | `on` | |
| `mount` | `mob` | |
| `trade` | `villager`, `index`, `times` | |
| `tick` |  | 20 times a second, keep it quick |
| `gamemode_change` | `mode` | cancellable |
| `item_drop` | `item`, `count` | cancellable |
| `entity_damage` | `mob`, `kind`, `damage` | cancellable |
| `entity_death` | `kind`, `pos`, `killer` |  |
| `entity_spawn` | `kind`, `pos` | cancellable |
| `explosion` | `pos`, `power` | cancellable |
| `weather_change` | `weather` | cancellable |
| `item_use` | `item`, `count` | cancellable |
| `move` | `to` | cancellable; every movement packet, keep it quick |
| `item_pickup` | `item`, `count` | cancellable |
| `sprint` | `sprinting` |  |
| `container_open` | `pos`, `block` | cancellable |
| `consume` | `item` | cancellable |
| `held_change` | `slot`, `item` |  |
| `dimension_change` | `to` |  |
| `teleport` | `to` |  |
| `xp_change` | `points` | `reply(n)` sets the points |
| `sign_change` | `pos`, `front`, `back` | cancellable; reply with the front and back separated by a line break to rewrite them |
| `bed_enter` | `pos` | cancellable |
| `bed_leave` |  |  |
| `bucket_fill` | `pos`, `filled` | cancellable |
| `bucket_empty` | `pos`, `bucket` | cancellable |
| `fish` | `item` | cancellable |
| `glide` | `gliding` |  |
| `swim` | `swimming` |  |
| `container_close` | `kind` |  |
| `item_break` | `item` |  |
| `kick` | `message` |  |
| `dismount` |  |  |
| `craft` | `item`, `count` | cancellable |
| `projectile_hit` | `shooter`, `target` (`{"mob": id}` or `{"player": id}`) | cancellable |
| `block_grow` | `pos`, `from`, `to` | cancellable |
| `mob_target` | `mob`, `kind` | cancellable |
| `block_burn` | `pos`, `block`, `spread` | cancellable |
| `explosion_blocks` | `at`, `blocks` | `reply("[[x,y,z],...]")` replaces the list |
| `entity_tame` | `mob`, `kind` | cancellable |
| `entity_breed` | `kind`, `parents` | cancellable |
| `portal_create` | `kind` | cancellable |
| `mob_damage` | `mob`, `kind`, `damage`, `from` | cancellable |
| `inventory_action` | `action`, `container` | cancellable |
| `chunk_load` | `chunk` |  |
| `entity_click` | `entity`, `attack` |  |
| `jump` |  |  |
| `toggle_flight` | `flying` |  |
| `animation` | `action` | cancellable (hides it from other players) |
| `form_response` | `form_id`, `answer` | `answer` is the raw JSON, null when closed |
| `packet_receive` | `packet` | cancellable; every packet but movement (use `move`) |
| `world_save` |  |  |
| `liquid_flow` | `pos`, `block` | cancellable |
| `projectile_launch` | `trident`, `force` |  |
| `table_craft` | `table`, `item`, `levels` | enchanting, anvil, grindstone, smithing, loom, stonecutter, cartography, crafting table |
| `brew` | `pos` |  |
| `entity_combust` | `mob`, `kind` |  |
| `entity_despawn` | `mob`, `kind` |  |
| `piston` | `pos`, `extending` |  |
| `health_regain` | `health` | cancellable |
| `food_change` | `food` |  |
| `leaves_decay` | `pos`, `block` | cancellable |
| `block_spread` | `pos`, `from`, `to` | cancellable |
| `block_form` | `pos`, `block` | cancellable; snow, ice, and obsidian or cobblestone from lava |
| `block_fade` | `pos`, `from`, `to` | cancellable; snow and ice melting |
| `block_toggle` | `pos`, `block`, `on` | cancellable; doors, trapdoors, gates, levers |
| `vehicle_place` | `kind`, `pos` | cancellable |
| `vehicle_destroy` | `kind`, `pos`, `killer` |  |
| `emote` | `emote` | cancellable (others don't see it) |
| `skin_change` | `skin` |  |
| `lightning` | `pos` | cancellable |
| `item_despawn` | `item`, `count`, `pos` |  |
| `entity_transform` | `mob`, `from`, `to`, `new_mob` |  |
| `mob_shoot` | `mob`, `kind` |  |
| `chunk_unload` | `chunk` |  |
| `toggle_crawl` | `crawling` |  |
| `player_spawn` |  |  |
| `map_request` | `map` | cancellable |
| `block_pick` | `pos`, `block` | cancellable |
| `lectern_page` | `pos`, `page` |  |
| `beacon_change` | `pos`, `primary`, `secondary` | cancellable |
| `farmland_trample` | `pos` | cancellable |
| `crafter_craft` | `pos`, `item`, `count` | cancellable |
| `dispense` | `pos`, `block` | cancellable |
| `note_play` | `pos` | cancellable |
| `bell_ring` | `pos`, `player` |  |
| `raid_start` | `center` | cancellable |
| `raid_wave` | `center`, `wave` |  |
| `raid_end` | `center`, `victory` |  |
| `totem_use` |  | cancellable |
| `sheep_shear` | `player`, `mob` |  |
| `sheep_regrow` | `mob` |  |
| `leash` | `player`, `mob`, `attached` |  |
| `villager_level_up` | `villager`, `tier` |  |
| `spawner_spawn` | `pos`, `kind` | cancellable |
| `creeper_power` | `mob` |  |
| `rcon_command` | `addr`, `line` | cancellable |
| `console_command` | `line` | cancellable |
| `furnace_smelt` | `pos` |  |
| `tnt_prime` | `pos` | cancellable |
| `effect_add` | `effect`, `amplifier`, `ticks` | cancellable |
| `effect_remove` | `effect` |  |
| `ender_pearl` | `to` | cancellable |
| `item_spawn` | `item`, `count`, `pos` | cancellable |
| `xp_orb_pickup` | `value` |  |
| `golem_build` | `kind`, `pos` | cancellable |
| `trader_spawn` | `pos` | cancellable |
| `patrol_spawn` | `pos` | cancellable |
| `shriek` | `pos`, `player` |  |
| `warden_summon` | `pos` | cancellable |
| `vault_open` | `pos` | cancellable |
| `trial_spawn` | `pos`, `kind`, `mob` |  |
| `gamerule_change` | `rule`, `value` | cancellable |
| `difficulty_change` | `difficulty` | cancellable |
| `op_change` | `name`, `op` | cancellable |
| `ban` | `name`, `reason` | cancellable |
| `unban` | `name` | cancellable |
| `ban_ip` | `ip` | cancellable |
| `whitelist_change` | `name`, `added` | cancellable |
| `world_change` | `world` | cancellable |
| `backup` | `path` |  |
| `dragon_perch` | `mob` |  |
| `night_skip` |  | cancellable |
| `bonemeal` | `pos`, `player` |  |
| `anchor_charge` | `pos`, `player` |  |
| `xp_level_change` | `old`, `new` |  |
| `shield_block` | `damage` | cancellable |
| `cake_eat` | `pos`, `player` |  |
| `dragon_egg_teleport` | `pos`, `to` | cancellable |
| `end_portal_fill` | `pos`, `player` |  |
| `composter_use` | `pos`, `player` |  |
| `mob_heal` | `mob`, `amount` |  |
| `spawn_point_set` | `pos` | cancellable |
| `view_distance` | `chunks` | `reply(n)` sets it |
| `chunk_generate` | `chunk` |  |
| `time_set` | `time` | cancellable |
| `sit_toggle` | `mob`, `sitting` |  |
| `slow_tick` | `ms` |  |
| `armor_change` | `slot`, `item` |  |
| `player_combust` |  |  |
| `death_drops` |  | cancellable |
| `portal_enter` | `to` | cancellable |
| `firework_explode` | `pos`, `stars` |  |
| `tnt_minecart_prime` | `mob` |  |
| `fishing_cast` |  | cancellable |
| `elytra_boost` |  | cancellable |
| `item_throw` | `item` | cancellable |
| `block_explode` | `pos`, `block` | cancellable |
| `sign_open` | `pos` |  |
| `mob_expire` | `mob`, `kind` |  |
| `sapling_grow` | `pos`, `sapling` | cancellable |
| `block_ignite` | `pos` | cancellable |
| `button_press` | `pos`, `block` | cancellable |
| `pressure_plate` | `pos`, `signal` |  |
| `tripwire_trigger` | `pos` |  |
| `target_hit` | `pos`, `signal` |  |
| `sculk_sensor` | `pos`, `player` |  |
| `log_strip` | `pos`, `player` |  |
| `copper_wax` | `pos`, `player`, `waxed` |  |
| `copper_scrape` | `pos`, `player` |  |
| `path_create` | `pos`, `player` |  |
| `till` | `pos`, `player` |  |
| `campfire_extinguish` | `pos`, `player` |  |
| `villager_restock` | `villager` |  |
| `pvp_attack` | `attacker`, `victim`, `damage` | cancellable |
| `mending_repair` | `points` |  |
| `idle_kick` |  | cancellable |
| `spawn_protection` | `name`, `pos` | cancellable |
| `hopper_move` | `from`, `to` |  |
| `jukebox_play` | `pos`, `record`, `player` |  |
| `note_tune` | `pos`, `player` |  |
| `honey_harvest` | `pos`, `player` |  |
| `pumpkin_carve` | `pos`, `player` |  |
| `berry_pick` | `pos`, `player` |  |
| `spawn_egg_use` | `kind`, `pos` | cancellable |
| `mob_feed` | `player`, `mob` |  |
| `baby_feed` | `player`, `mob` |  |
| `mob_saddle` | `player`, `mob` |  |
| `cow_milk` | `mob` | cancellable |
| `creeper_ignite` | `player`, `mob` |  |
| `cure_start` | `player`, `mob` |  |
| `map_create` |  | cancellable |
| `dialog_open` | `npc` | cancellable |
| `dialog_answer` | `scene`, `button` |  |
| `player_kill` | `killer`, `victim` |  |
| `say_command` | `sender`, `args` | cancellable |
| `me_command` | `sender`, `args` | cancellable |
| `whisper_command` | `sender`, `args` | cancellable |
| `give_command` | `sender`, `args` | cancellable |
| `summon_command` | `sender`, `args` | cancellable |
| `setblock_command` | `sender`, `args` | cancellable |
| `fill_command` | `sender`, `args` | cancellable |
| `kill_command` | `sender`, `args` | cancellable |
| `enchant_command` | `sender`, `args` | cancellable |
| `clear_command` | `sender`, `args` | cancellable |
| `setworldspawn_command` | `sender`, `args` | cancellable |
| `title_command` | `sender`, `args` | cancellable |
| `tellraw_command` | `sender`, `args` | cancellable |
| `scoreboard_command` | `sender`, `args` | cancellable |
| `effect_command` | `sender`, `args` | cancellable |
| `damage_modify` | `cause`, `amount` | `reply("2.5")` sets the damage; 0 cancels it |
| `mob_damage_modify` | `mob`, `kind`, `attacker`, `amount` | `reply("2.5")` sets the damage |
| `block_drops` | `pos`, `block`, `drops` | `reply('[["minecraft:diamond", 1]]')` replaces the drops; `[]` for none |
| `mob_drops` | `kind`, `pos`, `killer`, `drops` | same as `block_drops` |
| `block_xp` | `pos`, `block`, `xp` | `reply("10")` sets the XP |
| `mob_xp` | `kind`, `pos`, `killer`, `xp` | `reply("10")` sets the XP |
| `knockback` | `knock` | `reply("[0, 0.4, 0]")` sets the motion |
| `packet_send` | `packet` | cancellable; not sent for chunks, movement and other busy packets |
| `permission_check` | `player`, `node`, `allowed` | `reply("true")` or `reply("false")` decides |
| `plugin_enable` | `name` |  |
| `menu_click` | `player`, `menu`, `slot`, `item` |  |
| `plugin_message` | `from`, `text` |  |
| `cheat` | `player`, `check` (reach, wall, break speed, eating, speed, fly, noclip, teleport), `detail` | yes (lets it pass) |
| `book_edit` | `page`, `text` | cancellable |
| `book_sign` | `title` | cancellable |
| `frame_place` | `pos`, `item` | cancellable |
| `frame_rotate` | `pos`, `rotation` | cancellable |
| `frame_take` | `pos`, `item` | cancellable |
| `armor_stand_place` | `pos` | cancellable |
| `armor_stand_change` | `mob`, `item` | cancellable; `item` is "" when taking something off |
| `armor_stand_break` | `mob`, `pos`, `killer` |  |

### Changing values

Events whose last field is a value to change (`damage_modify`, `block_drops`, `mob_xp`,
`knockback`, `permission_check` and the like) take the new value as your `reply(...)`: a number,
`true`/`false`, or JSON for lists and positions, as the table shows. No reply leaves it as it is.

## What a plugin can do

| Function | Does |
|---|---|
| `log(text)` | writes to the server console |
| `tell(player_id, text)` | messages one player |
| `broadcast(text)` | messages everyone |
| `run_command(line)` | runs a command as the console |
| `run_as(player_id, line)` | runs a command as a player |
| `reply(text)` | answers a command, or edits a chat or death message |
| `register_command(name, description)` | adds a command (in `init` only) |
| `set_block(x, y, z, block)` | places a block ("stone" or "minecraft:stone") |
| `set_sign(x, y, z, text)` | writes a sign's front text (place the sign first; newlines split lines) |
| `open_ui(player_id, kind, arg)` | opens a client screen: `"profile"` (arg: xuid, `""` for their own), `"store"` / `"dressing_room"` / `"server_page"` (arg: offer UUID), `"toast"` (`"title|text"`), `"sign"` (`"x y z"`) |
| `give(player_id, item, count)` | gives items, up to a full stack |
| `teleport(player_id, x, y, z)` | moves a player |
| `spawn_mob(kind, x, y, z)` | spawns a mob ("zombie") |
| `play_sound(name, x, y, z)` | plays a sound there |
| `effect(player_id, id, amplifier, seconds)` | gives an effect by Bedrock id |
| `damage(player_id, amount)` | hurts a player |
| `give_xp(player_id, points)` | gives (or takes) experience |
| `kick(player_id, message)` | kicks a player |
| `title(player_id, text)` / `actionbar(player_id, text)` | big screen text, or text over the hotbar |
| `show_form(player_id, form_id, json)` | opens a Bedrock form; the answer arrives as a `form_response` event (use ids over 1000000) |
| `show_menu(player_id, menu_id, title, items)` | opens a chest menu (27 slots) players can click but not take from; clicks arrive as `menu_click` events. `items` is a JSON list like `[{"slot": 0, "item": "diamond", "count": 1, "name": "Buy", "lore": ["Costs 5"]}]` (a normal table or array in Lua and JS) |
| `remove_mob(id)`, `teleport_mob(id, x, y, z)`, `damage_mob(id, amount)`, `heal_mob(id, amount)` | act on a mob; ids come from mob events or the `mobs` query |
| `send_message(plugin, text)` | sends another plugin a `plugin_message` event (the name is its file's, so `"lua"` reaches all Lua scripts) |
| `query(request)` | asks the server: `"block x y z"`, `"player <name>"`, `"players"`, `"mobs x y z radius"` (id, kind, pos, health, nearest first), `"time"` (of day), `"now"` (seconds since 1970) |
| `get_data(key)` / `set_data(key, value)` | the plugin's own saved data, kept in `plugins/<name>.data.json` (up to 1 MB) |

Actions happen right after your event handler returns, in order. Queries answer straight away.
The example plugin in `docs/examples/wasm-hello` uses most of these: a once-per-player `/kit`, a
join counter in saved data and a welcome title.

## Who to trust

- **Rust plugins compiled into the server** can do anything the server can: read and delete files,
  use the network, run programs. Only build in code you've read or trust.
- **`.wasm`, Lua and JavaScript plugins are sandboxed.** They can't touch your files, network or
  other programs. They only have the functions on this page, plus their own saved data.
- Sandboxed doesn't mean harmless in the game: these plugins can run any command as the console,
  including `op`, `stop` and `ban`. Don't install one from someone you wouldn't make an operator.

## Reloading

`/plugins reload` (or `/plugins reload <name>`) loads runtime plugins again without a restart,
scripts in `plugins/lua/` and `plugins/js/` included. The old copy gets `server_stop` and the new
one `server_start`, so save what you need with `set_data`: anything kept only in variables is
lost. The name is the `.wasm` file's, so `/plugins reload lua` reloads all Lua scripts.

Script errors are printed in the server console. A brand-new `.wasm` file, and Rust plugins
compiled into the server, still need a restart.

## Lua and JavaScript

Don't want to write Rust? Two optional plugins run scripts. They're ordinary `.wasm` plugins, so
nothing extra is built into the server: a server that doesn't use them pays nothing.

1. Download `lua.wasm` or `js.wasm` from the [releases page](https://github.com/RustedMC/Rusted/releases) and put it in `plugins/`.
2. Put your scripts in `plugins/lua/` (`.lua`) or `plugins/js/` (`.js`). Every file loads at start, in name order.

```lua
-- plugins/lua/welcome.lua
on("join", function(e) title(e.player.id, "Welcome, " .. e.player.name) end)
command("heal", "Heals you", function(e) effect(e.player.id, 6, 4, 1); reply("Healed!") end)
on("chat", function(e) if string.find(e.message, "griefing") then return false end end)
```

```js
// plugins/js/welcome.js
on("join", e => title(e.player.id, `Welcome, ${e.player.name}`));
command("heal", "Heals you", e => { effect(e.player.id, 6, 4, 1); reply("Healed!"); });
on("chat", e => { if (e.message.includes("griefing")) return false; });
```

- `on(event, fn)` listens to any event in the table above; `e` has the same fields. Returning
  `false` cancels it. `command(name, description, fn)` adds a command.
- Every function in the table above is there by the same name, except `run_command` is `run`.
  `give`'s count is optional. In JS, `off(event)` stops listening.
- Only events some script listens to are turned into Lua or JS values, so unused events cost
  almost nothing.
- Both share the plugin's limits: a script stuck in a loop runs out of fuel and that loader is
  switched off, not the server.

- `mobs_near(x, y, z, radius)` gives a list of mobs. In Lua, `string.split(s, ",")` splits text.
- For completion and checks in your editor, use the type files in
  [`docs/types`](https://github.com/RustedMC/Rusted/tree/main/docs/types): `rusted.d.ts` for
  JavaScript, `rusted.lua` for Lua. Each says at the top how to set it up.

A small shop:

```lua
local SHOP = 1
command("shop", "Opens the shop", function(e)
  show_menu(e.player.id, SHOP, "Shop", { { slot = 13, item = "diamond", name = "A free diamond" } })
end)
on("menu_click", function(e)
  if e.menu == SHOP and e.item == "minecraft:diamond" then give(e.player.id, "diamond", 1) end
end)
```

Which one? Lua (`lua.wasm`, 0.9 MB) is small and starts fast. It has `string.find`, `match`,
`gmatch` and `gsub` with Lua patterns, but call them as `string.find(s, x)`, not `s:find(x)`.
JavaScript (`js.wasm`, 6.5 MB, the [Boa](https://boajs.dev) engine) has the full modern
language. For speed-critical plugins, write them in Rust.

Build them yourself with `cargo build --release --target wasm32-unknown-unknown` in
`docs/examples/lua` or `docs/examples/js`.
