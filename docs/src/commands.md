# Commands

Rusted uses the vanilla Bedrock commands and syntax, so most guides for vanilla commands
apply here. A few examples:

| Command | Example |
|---|---|
| `/gamemode` | `/gamemode creative @s` |
| `/tp` | `/tp Steve 0 80 0` |
| `/give` | `/give @p diamond 5` |
| `/time` | `/time set night` |
| `/weather` | `/weather rain` |
| `/gamerule` | `/gamerule keepInventory true` |
| `/effect` | `/effect @a speed 30 1` |
| `/summon` | `/summon zombie ~ ~ ~` |
| `/scoreboard` | `/scoreboard objectives add kills playerKillCount Kills` |
| `/whitelist` | `/whitelist add Steve` |
| `/execute` | `/execute as @a at @s if block ~ ~-1 ~ gold_block run effect @s speed 5` |
| `/locate` | `/locate village` |
| `/function` | `/function welcome` runs `functions/welcome.mcfunction` |
| `/ban-ip` | `/ban-ip Steve griefing` |

These are Rusted's own:

- `/pl` lists loaded plugins
- `/ver` shows the Rusted version
- `/perf` shows TPS, memory and what's taking time (`/perf parts` for more)
- `/ban <player> [time] [reason]` and `/mute <player> [time] [reason]`: the time is like `30m`, `12h` or `7d`,
  and without one it's for good. They follow the player's Xbox account, so a new name doesn't help. `/unban`,
  `/unmute`, `/banlist` and `/mutelist` do what they say
- `/reload` reads `server.properties` and the ops, allowlist, ban and mute lists again
- `/structure save <name> <from> <to>` saves an area of blocks, `/structure load <name> <to>` puts a copy down
- `/backup` backs up the world and players now, `/backup list` shows the backups, and `/backup restore <name>`
  puts one back at the next start (what it replaces is kept in `backups/`)
- `/timings` shows how much time each plugin takes (`/timings reset` starts over)
- `/mv` makes extra worlds, like Multiverse: `/mv create skyblock void`, `/mv tp skyblock`,
  `/mv list`. Types are `void`, `flat` and `normal` (add a seed after it). Each extra world
  keeps its own inventory; the main world shares one with its Nether and End.

## Target selectors

`@p` (nearest), `@a` (everyone), `@r` (random) and `@s` (yourself) work, with filters like
`name=`, `r=`, `c=` and `scores=`:

```
/tp @a[name=!Steve] 0 80 0
/give @a[r=10] bread 3
```

Selectors only pick players for now. `@e` works like `@a`, mobs aren't selectable yet.

## Not there yet

`/execute`, `/locate` and `/function` aren't ported yet. See [Porting status](porting.md).
