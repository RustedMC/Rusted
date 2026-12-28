// Types for Rusted JavaScript plugins, so editors complete and check the API.
// Put this file next to your scripts' folder and start a script with:
//   /// <reference path="../rusted.d.ts" />

interface RustedPlayer {
  id: number;
  name: string;
  xuid: string;
  /** Feet position. */
  pos: [number, number, number];
  /** Pitch and yaw. */
  rot: [number, number];
}

interface RustedMob {
  id: number;
  /** Like "minecraft:pig". */
  kind: string;
  pos: [number, number, number];
  health: number;
}

/** What an event carries depends on its kind: see the table in the runtime plugin docs. */
interface RustedEvent {
  event: string;
  player: RustedPlayer;
  /** chat */
  message: string;
  /** command */
  command: string;
  args: string[];
  /** block events */
  block: string;
  /** form_response */
  form_id: number;
  answer: string | null;
  /** menu_click */
  menu: number;
  slot: number;
  item: string;
  /** plugin_message */
  from: string;
  text: string;
  [field: string]: any;
}

interface RustedMenuItem {
  /** 0-26, left to right, top to bottom. Without it, items go in order. */
  slot?: number;
  item: string;
  count?: number;
  name?: string;
  lore?: string[];
}

/** Listens to an event. Return false to cancel it, when it can be. */
declare function on(event: string, handler: (e: RustedEvent) => boolean | void): void;
/** Stops listening to an event. */
declare function off(event: string): void;
declare function command(name: string, description: string, handler: (e: RustedEvent) => void): void;

declare function log(text: string): void;
declare function tell(player: number, text: string): void;
declare function broadcast(text: string): void;
/** Answers a command, or changes the value an event asks about. */
declare function reply(text: string): void;
/** Runs a command as the console. */
declare function run(line: string): void;
declare function run_as(player: number, line: string): void;

declare function give(player: number, item: string, count?: number): void;
declare function teleport(player: number, x: number, y: number, z: number): void;
declare function effect(player: number, id: number, amplifier: number, seconds: number): void;
declare function damage(player: number, amount: number): void;
declare function give_xp(player: number, points: number): void;
declare function kick(player: number, message: string): void;
declare function title(player: number, text: string): void;
declare function actionbar(player: number, text: string): void;

/** Bedrock form JSON. The answer comes as a "form_response" event. Use ids over 1000000. */
declare function show_form(player: number, form_id: number, json: string): void;
/** A chest menu; clicks come as "menu_click" events. */
declare function show_menu(player: number, menu: number, title: string, items: RustedMenuItem[]): void;
declare function open_ui(player: number, kind: "profile" | "store" | "dressing_room" | "server_page" | "toast" | "sign", arg?: string): void;

declare function set_block(x: number, y: number, z: number, block: string): void;
declare function set_sign(x: number, y: number, z: number, text: string): void;
declare function play_sound(name: string, x: number, y: number, z: number): void;

declare function spawn_mob(kind: string, x: number, y: number, z: number): void;
declare function mobs_near(x: number, y: number, z: number, radius: number): RustedMob[];
declare function remove_mob(id: number): void;
declare function teleport_mob(id: number, x: number, y: number, z: number): void;
declare function damage_mob(id: number, amount: number): void;
declare function heal_mob(id: number, amount: number): void;

/** Sends another plugin a "plugin_message" event. */
declare function send_message(plugin: string, text: string): void;
/** "block x y z", "player <name>", "players", "mobs x y z radius", "time", "now". */
declare function query(request: string): string;
declare function get_data(key: string): string;
declare function set_data(key: string, value: string): void;
