# Roadmap

Everything between today and a **production-ready Rusted 1.0**: a server you can run in public,
for months, with real players, without babysitting it.

Each patch release (0.7.1, 0.7.2...) closes one item or a small batch. A new minor version starts
when its whole section is done. 1.0.0 is the end of this list. See [PORTING.md](PORTING.md) for
where each part of the PowerNukkitX port stands.

✅ done · 🔨 in progress · ⏳ planned

**Where we are:** 0.8.7. The world generator is seed-exact with PNX, survival mostly plays like
vanilla, and the plugin API is past PNX's (231 events, Rust, `.wasm`, Lua and JavaScript). What's
left is mostly the last 10% of vanilla, hardening against bad clients, and proving it holds up
under real load.

---

## ✅ Done

### 0.1 – 0.3: a server you can join
- ✅ Login, Xbox auth, RakNet and NetherNet (console and mobile players), encryption
- ✅ Overworld, Nether and End generators ported from PNX, seed for seed, with every structure and their loot
- ✅ Chunk sending, saving and loading, block breaking and placing, inventories, crafting
- ✅ Survival basics: health, hunger, fall damage, drowning, fire, XP, death and respawn

### 0.4: vanilla gameplay
- ✅ **0.4.0** Redstone that connects and powers like vanilla, PNX pistons, block support rules, vanilla sounds, knockback, XP orbs, spawn eggs, sleeping
- ✅ **0.4.1** Skeletons and pillagers aim before shooting, vanilla spawn weights and cap, patrols
- ✅ **0.4.2** Pistons slide like vanilla (moving blocks), crushed blocks drop, mobs ride along
- ✅ **0.4.3** Tripwire, target blocks, trapped chests, copper bulbs, redstone torch burnout
- ✅ **0.4.4** PNX's per-mob spawn rules; multiplayer fixes; critical hits, sprint knockback; vanilla explosions; item physics; target selectors on every command; crawling through 1x1 gaps
- ✅ **0.4.5** 12 more mobs, golems and the wither built from blocks, wandering traders, villager breeding, leads, llama caravans, chest boats, TNT minecarts
- ✅ **0.4.6** Waterlogging (a second block layer); crawling pose; explosions hurt mobs

### 0.5: the world and custom content
- ✅ **0.5.0** Sky light, fireworks, `/execute`, `/locate`, `/function`
- ✅ **0.5.1** Multiple worlds (`/mv`) with per-world inventories
- ✅ **0.5.2** Maps drawn from the world
- ✅ **0.5.5 – 0.5.9** Custom items, mobs and blocks from plugin code, with an example and a guide
- ✅ **0.5.10** Block breaking on current clients: cracks, mining sound, no ghost breaks
- ✅ **0.5.11** Cartography table: copy, zoom and lock maps; locator maps

### 0.6: servers and plugins
- ✅ **0.6.0** The remaining vanilla commands, carver caves, canyons, dungeons, trial spawners, vaults, villager gossip, runtime `.wasm` plugins, camera control, NPC dialogs
- ✅ **0.6.1** Furnaces and brewing stands keep their progress over a restart
- ✅ **0.6.2** Fire Protection works against lava and fire
- ✅ **0.6.3** Runtime plugins get every event
- ✅ **0.6.4** Overworld springs flow
- ✅ **0.6.5** Drinkable ominous bottles
- ✅ **0.6.6** Load tester (50 bots); fair chunk generation, player-sized caches, no world-loop stalls
- ✅ **0.6.7 – 0.6.15** Plugin events in batches, up to 213 (past PNX's ~200)
- ✅ **0.6.16** Books; plugins can change damage, drops, XP, knockback and permissions (225 events)
- ✅ **0.6.17** Item frames and armor stands (231 events)
- ✅ **0.6.18** Runtime plugins can act on the world, query it and save data
- ✅ **0.6.19** Lua and JavaScript plugins, as optional `.wasm` loaders
- ✅ **0.6.20** Leaner download, sign writing for plugins
- ✅ **0.6.21** Plugins can open profiles, the Marketplace, the Dressing Room, toasts and the sign editor
- ✅ **0.6.22** Shields only block hits from the front

---

## ⏳ 0.7: the last of vanilla gameplay

Close every known gap where Rusted is simpler than vanilla or PNX.

### Blocks and the world
- ⏳ Block entities everywhere they're still missing: spawners placed by structures, banners, brewing stands in structures, loot containers in every structure
- ✅ **0.7.0** Attached blocks pop off when their support goes: frames, lanterns, hanging plants, amethyst, bells, coral, candles and more
- ✅ **0.8.3** Coral wall fans, cocoa, vines, glow lichen, sculk veins and tripwire hooks pop off too
- ⏳ Bells on walls
- ⏳ Per-face solidity (stairs, slabs and fences hold the right things on the right faces)
- ⏳ Lava from structures spreads like PNX
- ✅ **0.7.4** Springs in `/mv` worlds flow without being touched first
- ⏳ Far-off springs (past 20,000 waiting) flow without being touched first
- ✅ Snow and ice melt near light
- ⏳ Snow depth from biome snow noise
- ⏳ Sky light updated live everywhere (not only "open sky = 15 by day"), so spawning and growth match vanilla
- ✅ **0.7.2** Composters wait 20 ticks before turning ready; dispensers wear out flint and steel
- ✅ **0.8.3** Daylight detectors, note block pitches and jukebox discs survive a restart
- ⏳ Other redstone parts in unloaded chunks are found again on restart (scan on chunk load)
- ✅ Ticking areas (`/tickingarea`) that keep chunks running with no one near
- ✅ **0.7.3** Chunks remember which mobs they already spawned; shulkers are saved

### Items and combat
- ✅ **0.7.11** Pistons break beds whole instead of splitting them
- ✅ **0.7.10** Survival pick block selects or swaps in the block you carry
- ✅ **0.7.9** Beds drop and keep their colour; survival pick-block and shulker box fixes
- ✅ **0.7.8** Frames, hoppers, brewing stands, hanging signs, campfires and more drop in survival
- ✅ **0.7.1** Fishing treasure comes enchanted: bows, rods and enchanted books
- ✅ **0.7.6** Treasure enchantments (Mending, Frost Walker, curses) in fishing loot
- ✅ **0.8.3** Tipped arrows and potions with effects in loot
- ✅ **0.8.3** Explorer maps point at a real structure
- ✅ **0.7.5** Armor stands give back the piece you click on
- ⏳ Every Bedrock item tag (not matched by name), so every recipe that uses tags works
- ⏳ All enchantments checked one by one against vanilla (Riptide, Impaling, Loyalty, Channeling, Soul Speed, Swift Sneak, Frost Walker, Wind Burst, Density, Breach)
- ⏳ Mace, wind charges and breeze rods behaving like vanilla
- ✅ **0.8.3** Shields disabled by axes (Bedrock has no attack cooldown or sweeping)
- ⏳ The end credits screen after the dragon (needs bedrock-rs to export it)

### Mobs
- ✅ **0.8.5** Mob AI on goals, memory and sensors: line of sight, last seen spot, circling, schedules
- ✅ **0.8.5** Path-finding around doors, fences, water, fire and lava
- ✅ **0.8.5** Falls, lava, fire, cactus, drowning and suffocation hurt mobs; mobs push each other apart
- ⏳ Wide mobs (ravagers, spiders, horses) need wide enough gaps
- ⏳ Every mob checked against vanilla: drops, health, speed, attack, special abilities
- ⏳ The newer mobs: creaking (and creaking hearts), bogged, breeze, armadillo, sniffer, frog and tadpole behaviour in full
- ✅ **0.8.5** Villager schedules: work, gather, sleep, panic
- ⏳ Job site claiming in full, zombie villager curing in full
- ⏳ Raids match vanilla wave by wave, including ravagers and evokers' vexes
- ⏳ Warden: sniffing, digging, anger and the darkness effect
- ⏳ Ender dragon fight checked in full: phases, crystals, respawning the dragon, the exit portal and gateways
- ⏳ Mob biome spawning split exactly like PNX (sheep colours, wolves, rabbits, llamas, drowned, pandas)

### Redstone
- ⏳ Every common contraption tested against vanilla: clocks, flying machines, item sorters, piston doors, TNT cannons, farms
- ⏳ Quasi-connectivity and update order matched to Bedrock
- ✅ **0.8.3** Comparators read cakes, end portal frames, composters, cauldrons, beehives, respawn anchors and jukeboxes
- ⏳ Chiseled bookshelves, and comparators reading them

### Commands
- ⏳ Every vanilla command checked against Bedrock's syntax and output, one by one
- ✅ `/schedule` with real schedules
- ✅ **0.8.3** `/structure` save, load and delete
- ⏳ `/scoreboard` in full (every operation and display slot)

---

## ⏳ 0.8: safe to run in public

A public server gets bad clients, hacked clients and attacks. Rusted must survive all of them.

### Anti-cheat (server-authoritative)
- ✅ **0.8.0** Crafting checked against the recipe grid
- ✅ **0.8.2** Items from nowhere: creative menu, crafting, every table, placing
- ✅ **0.8.4** Duping across a crash (player and chest saves in one step)
- ✅ **0.8.2** Movement checked: speed, flying, teleporting
- ✅ **0.8.4** No-clip and phasing through blocks
- ⏳ Step height; tighter speed limits
- ✅ **0.8.2** Reach for hits, clicks and block breaking
- ✅ **0.8.3** Line of sight for hits
- ⏳ Line of sight for block breaking
- ✅ **0.8.2** Block breaking speed checked against the tool and effects
- ⏳ Real hardness for every block (unlisted ones are not checked)
- ✅ **0.8.2** Hits limited to 20 a second
- ✅ **0.8.3** Fast eating
- ⏳ Fast place and kill-aura detection
- ✅ **0.8.2** `anti-cheat` setting, and a plugin event when a check fires
- ⏳ Settings for each check

### Network and protocol hardening
- ⏳ Every incoming packet checked for bad values: sizes, counts, positions, ids
- ✅ **0.8.2** Rate limits: packets, chat, commands, and logins per IP
- ✅ **0.8.2** Login floods and stalled logins
- ⏳ Oversized packets, and floods below the login (RakNet)
- ✅ **0.8.3** World, chest, mob, item and player loaders tested with damaged files
- ✅ **0.8.4** Fuzz testing of the packet decoders; a crash in one session stays there
- ✅ A cap on the render distance a client can ask for (`view-distance`)

### Accounts and moderation
- ✅ **0.8.2** Xbox sign-in required by default, with offline mode clearly marked as unsafe
- ✅ **0.8.3** Ban and mute by name and XUID, with reasons and durations
- ⏳ Bans by device
- ⏳ Chat filter and command spy hooks for moderators
- ⏳ A security review of RCON, the plugin sandbox and file paths

---

## ⏳ 0.9: never lose a world

### Saving and data
- ✅ **0.8.2** Crash-safe saves everywhere: write to a temp file, then swap
- ⏳ A checked world format with a version number and upgrades between versions
- ⏳ Detect and repair corrupted chunks instead of crashing
- ✅ **0.8.4** Player data, containers, signs, frames and stands all in one consistent save
- ✅ **0.8.2** Backups with players included, restored with one command
- ✅ **0.8.6** Import worlds from vanilla Bedrock (LevelDB)
- ⏳ Import players from vanilla worlds, and worlds from PNX
- ⏳ Export worlds back to vanilla Bedrock

### Long-running stability
- ⏳ Run for 30 days with players and bots without a restart: no memory growth, no stalls
- ⏳ Memory caps for every cache (chunks, structures, maps, lighting) with LRU instead of clearing
- ✅ Watchdog that reports when a tick hangs
- ✅ Crash reports
- ✅ **0.8.3** A graceful shutdown that always saves, even on Ctrl-C or a service stop

---

## ⏳ 0.10: fast at scale

### Performance
- ⏳ Load test at 100 and 200 real-behaving bots, on lighter bots that don't need a second PC
- ✅ **0.8.7** Mobs spread over several CPU cores (per area)
- ⏳ Redstone, liquids and random ticks spread over several CPU cores
- ⏳ Faster chunk generation, lighting and compression
- ⏳ Plugins on a compiling engine (wasmtime) if they show up as a bottleneck
- ⏳ Tick time budgets: the server stays at 20 TPS and sheds work instead of lagging
- ✅ **0.8.1** `/timings` shows CPU time per plugin
- ✅ `/perf parts` breaks down the server's own tick (world, mobs, redstone)

### Hosting
- ✅ **0.8.3** Docker image and a docker-compose example
- ✅ **0.8.3** Prometheus metrics (players, TPS, tick times, RAM, chunks, plugins)
- ✅ **0.8.3** Hot reload of `server.properties` and permissions without a restart
- ⏳ Proxy support: WaterdogPE and other Bedrock proxies, with player IP forwarding
- ⏳ Resource packs over a CDN URL instead of through the game connection
- 🔨 ARM builds (Raspberry Pi, ARM VPS) and macOS builds: built since 0.8.3, not tested on real machines yet

---

## ⏳ 0.11: players everywhere

- ⏳ Several client versions at once (the current one and the one before it)
- ⏳ Same-day updates for new Bedrock versions
- ⏳ Translations of server messages, using the player's language
- ⏳ Education Edition features off by default and working when turned on
- ⏳ Tested on every platform: Windows, Android, iOS, Xbox, PlayStation, Switch

---

## ⏳ 0.12: a stable plugin API

- ⏳ Freeze the plugin API: names and arguments only change in a major version
- ✅ **0.8.3** A version number for the runtime plugin API, and the server refuses plugins built for a newer one
- ✅ **0.8.3** Plugins can message each other
- ✅ **0.7.7** Hot reload: `/plugins reload` picks up changed `.wasm`, Lua and JS plugins without a restart
- ⏳ Hot reload also finds brand-new `.wasm` files
- ⏳ An async task API: plugins run slow work (files, web requests, big calculations) off the tick and get the result back
- ✅ **0.8.3** Type definitions for Lua and TypeScript, so editors autocomplete the plugin API
- ✅ **0.8.2** A clear trust model in the docs: compiled-in Rust plugins can do anything, `.wasm`, Lua and JS plugins are sandboxed
- ✅ **0.8.3** Chest menus from runtime, Lua and JavaScript plugins
- ⏳ Player inventories from runtime plugins
- ✅ **0.8.3** Mob queries and control from runtime plugins
- ✅ **0.8.3** Lua patterns
- ⏳ Lua string methods (`s:find(x)`)
- ⏳ A plugin listing on the docs site, and a template repository for new plugins
- ⏳ Every event and function documented with an example

---

## ⏳ 1.0: production ready

### Legal and data
- ⏳ Block, item and creative data from properly licensed files (pmmp/BedrockData, CC0) or with permission
- ⏳ A license review of every file and dependency
- ⏳ Recorded vanilla data replaced by sources that are clear to share

### Quality
- ✅ **0.8.3** CI runs the tests on Windows and Linux
- ⏳ Tests for every ported behaviour
- ⏳ Long-running tests with real players on a public test server
- ⏳ A public bug tracker cleared of every known crash and data-loss bug
- ⏳ Benchmarks against PNX and BDS refreshed for the release

### Docs and support
- ⏳ Full server guide: install, configure, secure, back up, update, move hosts
- ⏳ Full plugin guide in Rust, Lua and JavaScript
- ⏳ An upgrade guide between versions, and release notes for every release
- ⏳ A support policy: which versions get fixes and for how long
