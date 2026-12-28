---@meta
-- Types for Rusted Lua plugins, for the "Lua" (LuaLS) extension in VS Code and other editors.
-- Add this file's folder to Lua.workspace.library in the editor's settings. Don't put it in
-- plugins/lua/: it's for the editor, not the server.

---@class RustedPlayer
---@field id integer
---@field name string
---@field xuid string
---@field pos number[] feet position: x, y, z
---@field rot number[] pitch and yaw

---@class RustedMob
---@field id integer
---@field kind string like "minecraft:pig"
---@field pos number[]
---@field health number

---What an event carries depends on its kind: see the table in the runtime plugin docs.
---@class RustedEvent
---@field event string
---@field player RustedPlayer
---@field message string chat
---@field command string command
---@field args string[] command
---@field block string block events
---@field form_id integer form_response
---@field answer string? form_response
---@field menu integer menu_click
---@field slot integer menu_click
---@field item string menu_click
---@field from string plugin_message
---@field text string plugin_message
---@field [string] any

---@class RustedMenuItem
---@field slot integer? 0-26; without it, items go in order
---@field item string
---@field count integer?
---@field name string?
---@field lore string[]?

---Listens to an event. Return false to cancel it, when it can be.
---@param event string
---@param handler fun(e: RustedEvent): boolean?
function on(event, handler) end
---@param name string
---@param description string
---@param handler fun(e: RustedEvent)
function command(name, description, handler) end

---@param text string
function log(text) end
---@param player integer the player's id
---@param text string
function tell(player, text) end
---@param text string
function broadcast(text) end
---Answers a command, or changes the value an event asks about.
---@param text string
function reply(text) end
---Runs a command as the console.
---@param line string
function run(line) end
---@param player integer the player's id
---@param line string
function run_as(player, line) end

---@param player integer the player's id
---@param item string
---@param count integer?
function give(player, item, count) end
---@param player integer the player's id
---@param x number
---@param y number
---@param z number
function teleport(player, x, y, z) end
---@param player integer the player's id
---@param id integer Bedrock effect id
---@param amplifier integer
---@param seconds integer
function effect(player, id, amplifier, seconds) end
---@param player integer the player's id
---@param amount number
function damage(player, amount) end
---@param player integer the player's id
---@param points integer
function give_xp(player, points) end
---@param player integer the player's id
---@param message string
function kick(player, message) end
---@param player integer the player's id
---@param text string
function title(player, text) end
---@param player integer the player's id
---@param text string
function actionbar(player, text) end

---The answer comes as a "form_response" event. Use ids over 1000000.
---@param player integer the player's id
---@param form_id integer
---@param form string|table Bedrock form JSON, or the same as a table
function show_form(player, form_id, form) end
---A chest menu; clicks come as "menu_click" events.
---@param player integer the player's id
---@param menu integer
---@param title string
---@param items RustedMenuItem[]
function show_menu(player, menu, title, items) end
---@param player integer the player's id
---@param kind "profile"|"store"|"dressing_room"|"server_page"|"toast"|"sign"
---@param arg string?
function open_ui(player, kind, arg) end

---@param x number
---@param y number
---@param z number
---@param block string
function set_block(x, y, z, block) end
---@param x number
---@param y number
---@param z number
---@param text string
function set_sign(x, y, z, text) end
---@param name string
---@param x number
---@param y number
---@param z number
function play_sound(name, x, y, z) end

---@param kind string
---@param x number
---@param y number
---@param z number
function spawn_mob(kind, x, y, z) end
---@param x number
---@param y number
---@param z number
---@param radius number
---@return RustedMob[]
function mobs_near(x, y, z, radius) end
---@param id integer
function remove_mob(id) end
---@param id integer
---@param x number
---@param y number
---@param z number
function teleport_mob(id, x, y, z) end
---@param id integer
---@param amount number
function damage_mob(id, amount) end
---@param id integer
---@param amount number
function heal_mob(id, amount) end

---Sends another plugin a "plugin_message" event.
---@param plugin string
---@param text string
function send_message(plugin, text) end
---"block x y z", "player <name>", "players", "mobs x y z radius", "time", "now".
---@param request string
---@return string
function query(request) end
---@param key string
---@return string
function get_data(key) end
---@param key string
---@param value string
function set_data(key, value) end

---Splits at every `sep` (plain text).
---@param s string
---@param sep string
---@return string[]
function string.split(s, sep) end
