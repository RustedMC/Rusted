# Changelog

## 0.8.7

**Mobs use several CPU cores**

- Mobs around players in different places now run at the same time, on up to half of the computer's cores (8 at most). With 4 players apart and 600 mobs, a mob tick takes about 35 ms instead of 76 ms (16-thread PC).
- Mobs close to each other still run one after another, so farms and fights behave the same. A server where everyone is in one place gains little.
- Looking up blocks no longer makes different parts of the server wait for each other.

**Fixed**

- The fly check could throw a player back to where they were before a teleport (`/tp`, homes, warps).

## 0.8.6

**Bring your own world**

- Rusted opens worlds from Minecraft itself. Put the `.mcworld` file (or the world folder) in `worlds/`, set `level-name`, and start. See [Importing a Minecraft world](importing.md).
- Comes along: every chunk of all three dimensions with its biomes and water, chests and what's in them, signs, item frames, beds, heads, mob spawners, animals and villagers, the seed and the spawn point. Old block names are translated.
- New chunks are generated from the world's own seed.
- Your original is only read, never changed.

**Speed**

- Worlds with many mobs run much faster: pressure plates looked under every mob in the world 20 times a second, now only under those near players.
- The limit of 300 animals is counted around each player. Before, one full farm stopped animals from appearing anywhere else.

## 0.8.5

**Mobs that behave like mobs**

**Seeing you**
- Hostile mobs have to see you: no more being hunted or shot at through walls. Out of sight they go where they last saw you, and give up after 3 seconds (zombies after 17).
- Sneaking and invisibility make them notice you later. Blazes, ghasts and phantoms spot you from further away.
- Skeletons circle around you and back off when you get close, and spiders leap.

**Getting around**
- Fences and walls hold animals in: before, they could hop over them. They walk through open doors and gates, and up slabs without jumping.
- They go around fire, cactus, berry bushes, magma and lava.
- Villagers open doors and shut them behind them. On hard difficulty zombies and vindicators break them down.
- Mobs push each other apart instead of standing in one spot, and make a new plan when they're stuck.

**The world hurts them**
- Falls, lava, fire, magma, cactus, berry bushes, drowning and being buried. So mob grinders work, and mobs that burn in the sun leave their drops.
- Zombies sink, and turn into drowned after 45 seconds under water; husks turn into zombies. Water hurts endermen, blazes, striders and snow golems.

**Villagers**
- They have a day: work, meet at the bell late in the morning, and sleep in their own bed at night.

## 0.8.4

**Nothing is lost or doubled when the server crashes, and no more walking through walls**

**Saving**
- Players, chests, blocks and mobs are saved in one step: after a crash or power cut the whole world is as it was at one moment. Before, a crash at the wrong time could leave an item both in a chest and on the player, or in neither.
- A save that was cut off is finished, or ignored, at the next start.
- Leaving with an item on the cursor or in a crafting grid no longer loses it.
- Backups never copy a save that's halfway.

**Anti-cheat**
- Walking or dashing through walls is stopped and put back (`noclip` in the `on_cheat` event). Falling sand and pistons don't set it off.

**Bad clients**
- If one player's packet crashes something, only that player is disconnected, with everything saved. Before, they stayed behind as a ghost and lost what they did since the last save.
- Packet reading is tested with random data for every packet id.

**Downloads**
- The ARM and Mac builds are added when they're ready and no longer hold up a release. The 0.8.3 download never came out because of that, so this is also the first one with everything in 0.8.3.

## 0.8.3

**A big batch of leftovers: vanilla details, moderation, hosting and plugin tools**

**Moderation**
- `/ban <player> [time] [reason]` and `/mute <player> [time] [reason]`, with times like `30m`, `12h` or `7d`. They end by themselves and follow the player's Xbox account, so a new name doesn't help. `/unmute` and `/mutelist` too. Old bans still count.
- `/reload` reads `server.properties` and the ops, allowlist, ban and mute lists again without a restart.
- The anti-cheat also stops hitting through walls and eating too fast.

**Vanilla**
- Explorer maps from cartographers point at a real structure.
- Tipped arrows, potions with effects and enchanted gear in loot chests.
- Axes knock a shield down for 5 seconds.
- Vines, glow lichen and sculk veins cling to the face you click and fall when it goes. Tripwire hooks, cocoa and coral wall fans pop off too. Bells hang from ceilings.
- Note block pitches and jukebox discs survive a restart, and so do daylight detectors.
- Comparators read cakes, composters, cauldrons, end portal frames, beehives, respawn anchors and jukeboxes.
- `/structure save`, `load` and `delete`, in game.

**Hosting**
- A Docker image and compose file in `deploy/`.
- `metrics-address` serves players, TPS, tick times, memory and time per plugin for Prometheus and Grafana.
- The server saves and shuts down properly on `docker stop` and `systemctl stop`.
- Downloads for ARM Linux and Apple silicon Macs. These are new and untested on real machines.

**Plugins**
- `.wasm`, Lua and JavaScript plugins can open chest menus (`show_menu`, `menu_click`), find, move, hurt, heal and remove mobs, and message each other.
- Lua has patterns: `string.match`, `gmatch`, `gsub` and `find`, plus `string.split`. **`string.find` now reads its text as a pattern**, like real Lua: for plain text with signs like `.` or `%`, use `string.find(s, x, 1, true)`.
- Fixed: a Lua function called with fewer arguments than it takes could get leftover values instead of `nil`.
- Type files for editors in `docs/types`.
- A plugin built for a newer Rusted is refused with a clear message. Use the new `lua.wasm` and `js.wasm` with this version.

**Fixes**
- A damaged world file stops the start with a clear message and is left alone. Before, some kinds crashed the server without one. Every loader is now tested with thousands of damaged files.

## 0.8.2

**Big security update: please update if anyone but your friends can reach your server**

**Before you update**
- Players now have to be signed in to Xbox Live (`online-mode=true`), checked with Microsoft. The server needs internet access for that. On a private network without it, set `online-mode=false` in `server.properties`.

**Signing in**
- Before, anyone could join under any name, an operator's included, and get that player's items and powers.
- At most 15 logins in 10 seconds from one address, and a login that stalls is dropped.
- Names in other alphabets each get their own save file. Before, names of the same length shared one.

**Free items**
- Survival players with a modified client could take anything from the creative menu, craft without using up the ingredients, and place blocks they didn't have. All closed: the server takes the ingredients itself and only believes its own inventory.
- Stonecutters, smithing tables, anvils, looms, grindstones, enchanting, beacons and cartography tables are checked the same way.
- Crafting from the recipe book works again in survival (0.8.0 broke it), renaming a whole stack in an anvil keeps the whole stack, and dyeing a shulker box keeps its contents.

**Anti-cheat**
- Impossible reach, block breaking, speed, flying and teleporting are stopped and put back. Lag, knockback, elytra, ice, slime and the like get plenty of room. `anti-cheat=false` turns these off.
- Survival players can't claim to be flying to avoid fall damage.
- Plugins get a new event, `on_cheat` (`cheat`), and can let a player through.

**Floods**
- Chat and commands are limited to about two a second after a short burst (operators aren't), and a client that floods the server with packets is kicked.

**Backups and saves**
- `/backup` makes a backup now, `/backup list` shows them, and `/backup restore <name>` puts one back at the next start. What it replaces is kept.
- Backups include the players' inventories. Before, only the world was saved.
- Every save file is written so that a crash or power cut can't leave it half written, and a damaged player file is kept instead of overwritten.

**Console**
- `give`, `gamemode`, `tp`, `effect` and other commands that act on a player work from the console, RCON and plugins.

## 0.8.1

**`/timings`: which plugin is slowing the server**
- `/timings` lists every plugin with the time it spent handling events, busiest first, in red when it takes a real share of each tick. `/timings reset` starts counting again. Ops and the console only.
- Works for every kind of plugin: built-in, `.wasm`, Lua and JavaScript.

## 0.8.0

**Crafting can't be faked**
- The server now checks that the crafting grid really holds a recipe's ingredients before it hands out the result. Before, a modified client could ask for any recipe, a diamond block for example, from whatever was in the grid.
- Crafting several at once (shift-click) needs enough of every ingredient for all of them.
- All 4,128 crafting table recipes are checked to still work, so honest crafting is unchanged. Creative players aren't checked.
- Recipes that use mushrooms, nuggets, soul sand or soil, eggs or wooden slabs match the right items now, and crafters can make the wooden hoe.

## 0.7.11

**Pistons and beds**
- A piston pushing into a bed breaks it, like vanilla: the bed drops once, in its colour, and both halves go. Before, it pushed one half and left the other behind.

## 0.7.10

**Pick block in survival**
- Middle-click a block to grab it if you carry it: it's selected when it's in your hotbar, or swapped into your hand from your inventory, like vanilla.

## 0.7.9

**Important survival fixes: please update**
- Picking a block (middle click) in survival gave a free full stack of it. It only works in creative now.
- Placing your last shulker box in survival lost everything inside it. The items stay in the box now.

**Beds**
- Beds drop when broken, from either half, and the other half goes with it. Before, they dropped nothing.
- Beds keep their colour: in the world, in what they drop, and after a restart. Beds placed before this update show white.

## 0.7.8

**Blocks that dropped nothing**
- Item frames, hoppers, brewing stands, flower pots, hanging signs, kelp, nether wart, campfires (charcoal), candle cakes and stems now drop in survival. Before, breaking them lost them.

**Item frames and armor stands**
- In survival, one hit takes the item out of a frame, and frames break in under half a second like vanilla.
- Armor stands don't turn red, get knocked back or give XP, and they play their own sounds. Broken in creative, a stand leaves no item.
- An empty-handed click on an armor stand always gives something back if it holds anything.

**Plugins**
- Lua and JavaScript plugins were switched off at random, because the time limit was too low for their memory clean-up and for big commands. The limit is 25 times higher.
- Commands of a plugin that was switched off now say so, instead of doing nothing.

## 0.7.7

**Reload plugins without a restart**
- `/plugins reload` loads every `.wasm`, Lua and JavaScript plugin again while players stay online. `/plugins reload <name>` does just one. Ops and the console only.
- New and changed commands show up in chat right away. A plugin that was switched off after an error starts working again.
- If a changed `.wasm` file doesn't load, the old plugin keeps running.

## 0.7.6

**Fish up Mending**
- Enchanted treasure from fishing can now have Mending, Frost Walker and the curses, like vanilla. The enchanting table still can't give them.

## 0.7.5

**Armor stands give back what you click**
- With an empty hand, click an armor stand's head, chest, legs or feet to take that piece. Click anywhere else to take what it holds. Before, it always gave back the held item first, then armor from the head down.

## 0.7.4

**Springs flow in every world**
- Water and lava springs in worlds made with `/mv` now start flowing on their own, like in the main world. Before, they sat still until something touched them.

## 0.7.3

**Mobs don't come back after a restart**
- End city shulkers are saved with the world and spawn only once. Before, every restart brought back every shulker, even the ones you killed.
- The server remembers which chunks already got their animals, so restarts don't add new herds.

## 0.7.2

**Composters and dispensers like vanilla**
- A full composter waits a second before it turns ready, then plays the ready sound, like vanilla.
- Dispensers wear out flint and steel, one use per fire (Unbreaking helps). Before, it lasted forever.

## 0.7.1

**Fishing treasure comes enchanted**
- Bows and fishing rods you fish up are enchanted, and books come out as enchanted books, as if enchanted at level 30 (like vanilla).

## 0.7.0

**Blocks fall off when what holds them goes**
- Item frames pop off with their item when the wall behind them breaks.
- Lanterns, pointed dripstone and mangrove propagules hanging from a block fall when it goes. So do weeping vines, cave vines, hanging roots, spore blossoms and pale hanging moss.
- Amethyst buds and clusters, standing and hanging bells, coral, sea pickles, seagrass, kelp, bamboo, candles, Nether fungi and roots, and the newer plants (leaf litter, wildflowers, bushes, eyeblossoms, dry grass, pitcher plants) pop too.
- Lanterns placed under a block now hang instead of standing upside down, and amethyst grows out of the face you clicked.

## 0.6.22

**Shields work like vanilla**
- A raised shield only blocks hits from in front of you. Before, it blocked mobs and arrows from every side, even behind you.

## 0.6.21

**Open the game's own screens from plugins**
- New `open_ui`: show a player someone's Xbox profile, a Marketplace or Dressing Room offer, a featured server's page, a toast pop-up, or the sign editor.
- Works from Rust, `.wasm`, Lua and JavaScript plugins.

## 0.6.20

**Cleaner download**
- The server download now holds only what you need: the server, its start script, `data/`, and a `licenses/` folder.

**Plugins**
- Plugins can write sign text (`set_sign`), from Rust, Lua or JavaScript.
- JavaScript scripts can stop listening to an event with `off(...)`.

## 0.6.19

**Lua and JavaScript plugins**
- Two optional plugins, `lua.wasm` and `js.wasm`, let you write plugins as plain scripts: drop one in `plugins/` and your scripts in `plugins/lua/` or `plugins/js/`.
- Scripts listen to any event with `on(...)`, add commands with `command(...)`, and can use everything Rust plugins can (blocks, items, teleports, titles, forms, saved data).
- They're plugins, not part of the server, so servers that don't use them pay nothing. Both are separate downloads on the release page.

## 0.6.18

**Runtime plugins can do a lot more**
- `.wasm` plugins could only chat and run commands. Now they can place blocks, give items, teleport players, spawn mobs, play sounds, give effects, hurt, give XP, kick, show titles and actionbars, and open forms.
- They can ask the server things: what block is somewhere, who's online, where a player is, and the time.
- Each plugin gets its own saved data (`get_data` and `set_data`), kept over restarts.
- The example plugin shows them off: a once-per-player `/kit`, a join counter and a welcome title.

## 0.6.17

**Item frames**
- Put any item in an item frame or glow item frame, click to turn it (8 steps), hit to take it out. Maps show their picture.
- Frames keep their items over a restart, and drop them when broken.

**Armor stands**
- Place them facing you. Click with armor to dress them, with any other item to put it in their hand, with an empty hand to take things back.
- Two hits break one: it drops itself and everything it wore. They stay put, never despawn, and are saved.

**Plugin events (231 in all)**
- `on_frame_place`, `on_frame_rotate`, `on_frame_take`, `on_armor_stand_place`, `on_armor_stand_change` and `on_armor_stand_break`. All but the last can be cancelled.

## 0.6.16

**Books work**
- Write in a book and quill: add, change, delete and move pages. Sign it to make a written book with your name as the author.

**Plugins can change things, not just stop them**
- `on_damage_modify` and `on_mob_damage_modify`: change how much damage players and mobs take (0 makes it harmless)
- `on_block_drops` and `on_mob_drops`: change, add or remove drops
- `on_block_xp` and `on_mob_xp`: change the XP from blocks and mobs
- `on_knockback`: change or remove knockback
- `on_permission_check`: plugins can decide permissions themselves (ranks, VIP perks), on top of `permissions.txt`

**More plugin events (225 in all)**
- `on_packet_send`: see every packet going to a player, and hold it back
- `on_plugin_enable`: every plugin hears which plugins loaded
- `on_book_edit` and `on_book_sign`
- Runtime `.wasm` plugins get all of these. They change values with `reply(...)`, see [Runtime plugins](plugins/runtime.md).

## 0.6.15

- 25 more plugin events: 213 now, past PowerNukkitX's ~200.
  - Mobs: `on_mob_feed`, `on_baby_feed`, `on_mob_saddle`, `on_cow_milk`, `on_creeper_ignite`, `on_cure_start`
  - Players: `on_player_kill` (PvP kills), `on_map_create`, `on_dialog_open`, `on_dialog_answer`
  - Commands, for players, the console and RCON alike: `on_say_command`, `on_me_command`, `on_whisper_command`, `on_give_command`, `on_summon_command`, `on_setblock_command`, `on_fill_command`, `on_kill_command`, `on_enchant_command`, `on_clear_command`, `on_setworldspawn_command`, `on_title_command`, `on_tellraw_command`, `on_scoreboard_command`, `on_effect_command`
- 18 of them can be cancelled (every command one), so a plugin can limit who may /give, /fill or /summon without a permissions plugin. Runtime `.wasm` plugins get them all.

## 0.6.14

- 25 more plugin events (188 now):
  - Redstone: `on_button_press`, `on_pressure_plate`, `on_tripwire_trigger`, `on_target_hit`, `on_sculk_sensor`, `on_hopper_move`
  - Tools on blocks: `on_block_ignite`, `on_log_strip`, `on_copper_wax`, `on_copper_scrape`, `on_path_create`, `on_till`, `on_campfire_extinguish`, `on_honey_harvest`, `on_pumpkin_carve`, `on_berry_pick`, `on_jukebox_play`, `on_note_tune`
  - Players: `on_pvp_attack` (cancel it for PvP-free players or areas), `on_mending_repair`, `on_idle_kick`, `on_spawn_protection` (let chosen players build at spawn), `on_spawn_egg_use`
  - World: `on_sapling_grow` (stops the whole tree), `on_villager_restock`
- 7 of them can be cancelled. Runtime `.wasm` plugins get them all.

## 0.6.13

- 25 more plugin events (163 now):
  - Players: `on_xp_level_change`, `on_shield_block`, `on_spawn_point_set`, `on_view_distance` (change the distance a player gets), `on_armor_change`, `on_player_combust`, `on_death_drops` (cancel to keep items), `on_portal_enter`, `on_fishing_cast`, `on_elytra_boost`, `on_item_throw`, `on_sign_open`
  - Blocks: `on_cake_eat`, `on_dragon_egg_teleport`, `on_end_portal_fill`, `on_composter_use`, `on_block_explode` (respawn anchors)
  - Mobs: `on_mob_heal`, `on_sit_toggle`, `on_tnt_minecart_prime`, `on_mob_expire`, `on_firework_explode`
  - Server: `on_chunk_generate`, `on_time_set`, `on_slow_tick` (a tick ran over 50 ms)
- 10 of them can be cancelled. Runtime `.wasm` plugins get them all.

## 0.6.12

- 25 more plugin events (138 now):
  - Players: `on_effect_add`, `on_effect_remove`, `on_ender_pearl`, `on_xp_orb_pickup`, `on_vault_open`, `on_world_change`
  - World: `on_item_spawn`, `on_golem_build`, `on_trader_spawn`, `on_patrol_spawn`, `on_night_skip`, `on_bonemeal`, `on_anchor_charge`
  - Sculk and trials: `on_shriek`, `on_warden_summon`, `on_trial_spawn`, `on_dragon_perch`
  - Server admin: `on_gamerule_change`, `on_difficulty_change`, `on_op_change`, `on_ban`, `on_unban`, `on_ban_ip`, `on_whitelist_change`, `on_backup`
- 17 of them can be cancelled, including every admin change, so a plugin can lock down ops, bans and game rules. Runtime `.wasm` plugins get them all.

## 0.6.11

- 25 more plugin events (113 now):
  - Players: `on_toggle_crawl`, `on_player_spawn`, `on_map_request`, `on_block_pick`, `on_lectern_page`, `on_beacon_change`, `on_farmland_trample`, `on_totem_use`
  - Blocks: `on_crafter_craft`, `on_dispense`, `on_note_play`, `on_bell_ring`, `on_furnace_smelt`, `on_tnt_prime`
  - Raids: `on_raid_start`, `on_raid_wave`, `on_raid_end`
  - Mobs: `on_sheep_shear`, `on_sheep_regrow`, `on_leash`, `on_villager_level_up`, `on_spawner_spawn`, `on_creeper_power`
  - Server: `on_rcon_command`, `on_console_command`
- 13 of them can be cancelled (stop TNT, totems, trampling, raids, spawners, dispensers and more). Runtime `.wasm` plugins get them all.

## 0.6.10

- Emotes and in-game skin changes now show to other players (they were dropped before).
- 7 more plugin events (88 now): `on_emote` (cancellable), `on_skin_change`, `on_lightning` (cancellable), `on_item_despawn`, `on_entity_transform`, `on_mob_shoot` and `on_chunk_unload`. Runtime `.wasm` plugins get them too.

## 0.6.9

- 7 more plugin events (81 now): `on_leaves_decay`, `on_block_spread`, `on_block_form` (snow, ice, and obsidian or cobblestone from lava), `on_block_fade`, `on_block_toggle` (doors, trapdoors, gates, levers), `on_vehicle_place` and `on_vehicle_destroy`. All but the last can be cancelled, and runtime `.wasm` plugins get them too.
- `on_block_grow` is now only for real growth (crops, saplings and the like). Leaves decaying, grass spreading and snow or ice forming or melting have their own events.

## 0.6.8

- 7 more plugin events (74 now): `on_table_craft` (enchanting, anvil, grindstone, smithing, loom, stonecutter, cartography and crafting tables, with the XP cost), `on_brew`, `on_entity_combust`, `on_entity_despawn`, `on_piston`, `on_health_regain` (cancellable) and `on_food_change`. Runtime `.wasm` plugins get them too.
- Mob and piston events are fired once per tick, after the mob list is unlocked, so plugins can look at mobs from them safely.

## 0.6.7

- 8 more plugin events (67 now): `on_jump`, `on_toggle_flight`, `on_animation` (cancellable), `on_form_response`, `on_packet_receive` (every packet by name, cancellable), `on_world_save`, `on_liquid_flow` (cancellable) and `on_projectile_launch`. Runtime `.wasm` plugins get them too.

## 0.6.6

**Load testing**
- New load tester (`loadtest`) that connects fake players who walk around and keep loading new chunks, and reads the server's tick times over RCON: `loadtest 127.0.0.1:19132 50 180 25575 <rcon password>` (address, bots, seconds, RCON port, password).
- `/status` and `logs/perf.log` show tick times for the last minute (p50, p95, p99, max), mobs and RAM.

**Faster with many players** (found with the load tester, 50 players on one PC)
- Chunk generation is shared fairly between players: at most one chunk per CPU core at once, instead of every player starting their own threads. Work for players who left is dropped.
- The chunk caches grow with the number of players and keep the chunks nearest to players, so chunks people stand in aren't thrown away and built again.
- A chunk wanted by several players at once is only generated once.
- Springs wait until the chunks around them exist before flowing. In 0.6.4 they could make the world loop generate terrain for up to 15 seconds.
- Result: 50 of 50 players joined with none dropped (45 of 50 before), almost 3x the chunks delivered, normal ticks under 1 ms at the 95th percentile, and no more 16 s stalls.

## 0.6.5

- Ominous bottles can be drunk. They give Bad Omen at the bottle's level (I to V) for 100 minutes, so you can start a raid without hunting a patrol captain.

## 0.6.4

- Water and lava springs in cave walls and cliffs now flow when you find them, instead of sitting as still source blocks.

## 0.6.3

- Runtime plugins (`.wasm`) get every server event now, not just the first 16: crafting, fishing, mob spawns and deaths, explosions, signs, buckets, beds, XP, ticks and more. See [Runtime plugins](plugins/runtime.md) for the full list.

## 0.6.2

- Fire Protection and Protection now reduce lava and fire damage, like vanilla.

## 0.6.1

- Lit furnaces, smokers, blast furnaces and brewing stands keep going after a restart instead of pausing or losing their brew.
- Fixed a rare crash in world generation when noise coordinates got very large.

## 0.6.0

**Plugins**
- Plugins load at runtime from `plugins/*.wasm`. They run sandboxed (WebAssembly, with a time limit per call), so a broken plugin can't crash the server. See [Runtime plugins](plugins/runtime.md).
- About 60 plugin events, including bed leave, bucket fill and empty, fishing, gliding, swimming, container close, item break, kick, trading, mounting and dismounting.
- NPC dialogs with buttons, and scenes loaded from `dialogues/<scene>.json`.

**Commands**
- The remaining vanilla commands: `/camera`, `/aimassist`, `/controlscheme`, `/ride`, `/dialogue`, `/hud`, `/fog`, `/playanimation`, `/inputpermission`, `/replaceitem entity`, `/loot`, `/particle`, `/spreadplayers`, `/testforblocks`, `/schedule`, `/clearspawnpoint`, `/tickingarea`, `/music`, `/setmaxplayers` and `/recipe`.

**World generation**
- Caves, extra underground caves and canyons are carved out like in PowerNukkitX.
- Dungeons (monster rooms) with spawners and chests.
- Every PowerNukkitX world feature: springs, geodes, dripstone clusters, sculk patches, azalea roots and the sulfur features.
- Trial chambers now join up and down properly and have working trial spawners and vaults, including ominous vaults.

**Mobs**
- Villager gossip: villagers remember who cured, hurt, killed or traded with them, pass it on to each other, and change their prices to match.
- Lightning makes charged creepers, which explode harder.
- The ender dragon lands on the portal now and then.

## 0.5.11

- The cartography table: make, copy, zoom out (4 levels) and lock maps. Locator maps.

## 0.5.10

- Block breaking works on current clients: slow blocks break, the miner sees crack progress and hears the mining sound, and there are no more ghost breaks.
- Spawn protection only applies once someone is op.
- Air bubbles hide when you're out of water.
- Dropped items land on leaves instead of falling through.

## 0.5.9

- Custom blocks can face the player and have variants. Their light counts for spawning and plant growth.

## 0.5.8

- Example custom content (a block, items and a mob with a resource pack) and a custom content guide.

## 0.5.7

- Custom blocks from plugin code: texture, hardness, light, render method and extra components.

## 0.5.6

- Custom item damage, durability, food, armor, glint and raw extra components.
- New `on_tick` plugin hook.

## 0.5.5

- Custom items and mobs from plugin code, with their looks from a resource pack.

## 0.5.2

- Maps: empty maps become maps of the area, drawn from the world.

## 0.5.1

- Multiple worlds (`/mv`), with separate inventories per world.

## 0.5.0

- Sky light, used for spawning and growth.
- Fireworks launched from the ground, with their effects.
- `/execute`, `/locate` and `/function`.

## 0.4.7

- The 19 bundled gameplay plugins (lifesteal, economy, ranks, lobby and others) are gone. The plugin API stays for your own plugins.
- `/ban-ip`, `/unban-ip` and `/banlist ips`. Banned addresses are refused at login.

## 0.4.6

- Waterlogging, with a second block layer in chunks and saves.
- Crawling pose.
- Explosions hurt mobs.

## 0.4.5

- 12 more mob types. Snow golems, iron golems and the wither can be built from blocks.
- Wandering traders with trades and visits, villager breeding, leads and llama caravans, and polar bears guarding their cubs.
- Chest boats and TNT minecarts.

## 0.4.4

- Mob spawning follows PowerNukkitX's Bedrock spawn rules for each mob (biome, light, surface or cave, herds).
- Buttons on every face, and pistons break attached blocks.
- Multiplayer fixes: players, items and mobs reappear after teleports and deaths, chests sync live, ender chests are per player, and everyone sees break cracks.
- Critical hits, sprint knockback and bottles o' enchanting.
- Vanilla explosions (rays and blast resistance) and item physics (ice, currents, burning).
- Trapdoors and fence gates, selectors on every command, sign input for plugins, and swimming or crawling through 1x1 gaps.

## 0.4.3

- Tripwire and tripwire hooks, target blocks, trapped chests, copper bulbs and redstone torch burnout.

## 0.4.2

- Pistons slide blocks like vanilla. Crushed blocks drop, and mobs ride along.

## 0.4.1

- Skeletons draw and pillagers charge before shooting.
- Vanilla spawn weights and mob cap, and rarer patrols.

## 0.4.0

- Redstone connects and powers like vanilla.
- PowerNukkitX pistons, including slime, honey and containers.
- Block support rules, vanilla sounds, knockback, mobs jumping, XP orbs, spawn eggs and sleeping.

## 0.3.0

**Mobs**
- Mob speeds and attack timing follow PowerNukkitX.
- Wolves, cats, iron golems and flying mobs use the mob brain. Pets sit, fight, follow their owner and catch up when left far behind.
- Skeletons, pillagers, vindicators and piglins hold their weapons.

**Blocks and items**
- Water and lava flow toward drops and wash away plants, torches and rails, which drop as items. Lava meeting water makes obsidian, cobblestone or stone.
- Pressure plates feel mobs and items. Weighted plates give a signal by count.
- Sculk sensors hear footsteps and blocks changing nearby, and give a redstone signal. Shriekers shriek, give Darkness and call a warden on the fourth warning.
- Firework rockets: craft them, launch them from the ground, fire them from crossbows, and see them while gliding. Bursts with stars hurt what's nearby.
- Arrows fall at vanilla speed.

**World generation**
- Nether ruined portals.
- End city chests have loot.
- Nether lava springs flow.
- Mineshafts have chest minecarts with loot. Hoppers empty them, and they keep their items over a restart.

**Fixes from testing**
- Fences, iron bars, glass panes, walls, redstone dust and stairs join their neighbours. Bedrock now expects the server to work these out.
- Structures have their fences back.
- Zombies don't burn at night anymore. The server's clock stops with `doDaylightCycle` off and resyncs with players every 12 seconds.
- Survival mining works like vanilla: other players see the cracks, and breaks finish properly.
- Breaking either half of tall grass or a large fern removes both halves.

**For server owners**
- `start.bat` and `start.sh` open a console you can type commands into, like PocketMine and PowerNukkitX. They restart the server after a crash.
- Automatic world backups (`backup-interval`, `backup-keep`).
- RCON for hosting panels (`enable-rcon`, `rcon.port`, `rcon.password`).
- `spawn-protection`, `player-idle-timeout`, and custom `join-message` and `leave-message`.
- New settings are added to an existing `server.properties` automatically.
- Quieter console output by default. Set `RUST_LOG=debug` for everything.

**Commands and plugins**
- Command replies use vanilla wording.
- New plugin events: `on_mob_damage`, `on_inventory_action` and `on_chunk_load`. `on_container_open` also fires for chest minecarts.

## 0.2.0

**Riding and vehicles**
- You now sit in the right spot on horses, donkeys, mules, pigs, striders, camels, boats and minecarts. Before, riders sank into the mob and drifted down into the void.
- Boats and minecarts no longer throw you off with a horse sound.
- In a boat you can only turn your head sideways and forward, as in vanilla.

**Blocks**
- Placing a block into water, lava, grass or snow layers replaces it.
- Torches, flowers, rails and other blocks you can walk through can be placed where you're standing.
- Redstone dust, repeaters, comparators, string and sugar cane are now placed by the server, so they power and light up.
- New rails now show their turned shape to everyone.
- Flint and steel only makes its own ignite sound.

**Items and combat**
- Shields and totems go in the offhand. Crouching with a shield raises it.
- A totem of undying plays its pop animation and sound.
- Crossbows load when fully charged.
- Fishing works as in vanilla: a fish swims toward the bobber and bites, and the catch flies out of the water to you. Switching slots reels the line in.
- Beacon effects now apply.
- The creative menu has banners, fireworks, firework stars, enchanted books and other items with data.
- Skeletons, pillagers, vindicators and piglins hold their weapons.
- Knockback uses PowerNukkitX's formula.

**World and mobs**
- Hostile mobs no longer spawn in daylight under leaves.
- More blocks give off light.
- Creative and spectator players only die from `/kill` and the void.
- Villagers run from zombies, go to their job block by day and look for cover at night.
- Fish dart away from players.

**Server**
- Going to the Nether or the End loads much faster. It uses the same dimension handshake as PowerNukkitX.
- Logging in again while your old connection is still open drops the old one, so "joined the game" no longer shows twice.
- Command autocomplete shows vanilla arguments, such as `/tp <victim> <destination>` and `/give <player> <item>`.
- `/version` no longer lists credits.

## 0.1.0

First release.
