//! Per-player state for one connection, and the packet dispatch.

use super::*;
use bedrock::protocol::ProtoVersionPackets;
use players::Event;
use std::ops::ControlFlow;

/// What a handler tells the session loop: keep going or end the session.
pub(crate) type Flow = ControlFlow<()>;
pub(crate) const GO: Flow = ControlFlow::Continue(());
pub(crate) const END: Flow = ControlFlow::Break(());

pub(crate) type Transaction = <Protocol as ProtoVersionPackets>::InventoryTransactionPacket;
pub(crate) type ItemUse = <Protocol as bedrock::protocol::ProtoVersionTypes>::ItemUseTransactionData;

pub(crate) struct Session {
    pub conn: dims::DimConn,
    pub chunks: ChunkTracker,
    pub server: players::Server,
    pub id: i64,
    pub name: String,
    pub inv: inventory::Inventory,
    pub mode: GameType,
    pub events: tokio::sync::broadcast::Receiver<Event>,
    // Commands to run here: (line, who to answer, None = us).
    pub cmd_tx: tokio::sync::mpsc::UnboundedSender<(String, Option<i64>)>,
    pub cmd_rx: tokio::sync::mpsc::UnboundedReceiver<(String, Option<i64>)>,
    pub regen: tokio::time::Interval,
    pub regen_ticks: u32,
    pub selected_slot: u32, // hotbar slot in hand, for pick block
    pub window_id: i8, // container windows; PNX starts at 2
    pub open_container: Option<(i32, i32, i32)>, // chest/barrel this player has open
    pub open_kind: Option<(containers::Kind, ContainerEnumName)>,
    /// Block position of the open table-style screen (beacon), which has no stored slots.
    pub open_table: Option<(i32, i32, i32)>,
    pub open_pair: Option<(i32, i32, i32)>, // other half of an open double chest
    pub hp: health::Health,
    pub flying: bool,
    pub sneaking: bool,
    pub sprinting: bool,
    pub head_in_water: bool,
    pub in_lava: bool,
    pub in_fire: bool,
    pub air: i16, // ticks of air left (vanilla 15s)
    pub food: hunger::Hunger,
    pub effects: effects::Effects,
    pub table_changed: bool,
    pub enchant_changed: bool,
    pub next_offer_id: u32,
    // A trade just happened: refresh the screen (uses, level) afterwards.
    pub traded_job: Option<(i64, villagers::Job)>,
    pub xp: xp::Xp,
    pub last_pearl: Instant,
    // When the player started drawing a bow or raising a trident.
    pub drawing: Option<Instant>,
    pub last_pos: Option<(f32, f32, f32)>,
    /// Seconds since this player last moved or looked around (for player-idle-timeout).
    pub idle: u64,
    /// The last item use plugins were asked about: when, which item, and their answer.
    pub last_item_use: Option<(Instant, i16, bool)>,
    // Input ticks spent standing in a nether portal, and when the last trip ended.
    pub portal_ticks: u32,
    pub portal_done: Instant,
    /// Mob this player is riding.
    pub riding: Option<i64>,
    /// Gliding with an elytra.
    pub gliding: bool,
    /// A plugin menu is open: the fake chest's position and the real block there.
    pub menu_at: Option<((i32, i32, i32), i32)>,
    /// Other players this client has spawned, so ones it dropped (far teleport, death) come back.
    pub seen: std::collections::HashSet<i64>,
    /// Where `show_players` last ran, to spot teleports.
    pub last_view: Option<(f32, f32, f32)>,
    /// Block being mined, so moving onto the next one restarts the cracks.
    pub mining: Option<(i32, i32, i32)>,
    /// When that block's mining started, and whether the last action on it was the start
    /// (an instant break sometimes sends only the start: PNX PlayerAuthInputHandler).
    pub mining_since: (Instant, bool),
    /// Last mining hit sound, so it plays every 4 ticks.
    pub mining_hit: Instant,
    /// /fog stack: (name, fog id), bottom first.
    pub fog: Vec<(String, String)>,
    /// /inputpermission: disabled ClientInputLocks bits.
    pub input_locks: u32,
    /// Going down since the last movement packet (a hit now is a critical hit).
    pub falling: bool,
    /// Swimming, crawling: either shrinks the hitbox to 0.6 so 1x1 gaps fit.
    pub swimming: bool,
    pub crawling: bool,
    /// Seconds left burning (fire aspect, flame, after leaving lava or fire).
    pub burning: u32,
    /// Movement checks (guard.rs), and where a refused move was put back to, until they're there.
    pub movement: crate::guard::Movement,
    pub set_back: Option<((f32, f32, f32), Instant)>,
    /// Flood limits: every packet, movement inputs, chat and commands, hits.
    pub packets: crate::guard::Bucket,
    pub inputs: crate::guard::Bucket,
    pub talk: crate::guard::Bucket,
    pub hits: crate::guard::Bucket,
    /// When they last finished eating or drinking: nothing takes less than 0.8 s.
    pub ate: Option<Instant>,
    /// Last console line about this player's cheating, so it isn't spammed.
    pub warned: Option<Instant>,
}

/// Packets a client may have waiting (a lag spike arrives all at once) and send a second. A
/// real one sends about 25 a second.
const PACKET_BURST: f32 = 3000.0;
const PACKETS_PER_SEC: f32 = 400.0;
/// Movement inputs: 20 a second, with room for clocks that run fast.
pub(super) const INPUT_BURST: f32 = 300.0;
pub(super) const INPUTS_PER_SEC: f32 = 25.0;
/// Chat lines and commands.
const TALK_BURST: f32 = 8.0;
const TALK_PER_SEC: f32 = 2.0;

impl Session {
    /// Whether this player may chat or run a command now (ops always can). Tells them if not.
    pub(super) async fn may_talk(&mut self) -> bool {
        if self.talk.take(TALK_BURST, TALK_PER_SEC) || commands::is_op(&self.name) {
            return true;
        }
        let _ = self.conn.send(&[chat_packet(String::new(), "§cSlow down!".to_string())]).await;
        false
    }

    /// Whether the movement, reach and break-time checks apply to this player.
    pub(super) fn checked(&self) -> bool {
        config::get().anti_cheat && !matches!(self.mode, GameType::Spectator)
    }

    /// A check failed. Tells plugins and the console; false when a plugin lets it pass.
    pub(super) fn caught(&mut self, check: &str, detail: &str) -> bool {
        if let Some(me) = self.server.get(self.id)
            && !self.server.plugins.cheat(&self.server, &me, check, detail)
        {
            return false;
        }
        if self.warned.is_none_or(|t| t.elapsed().as_secs() >= 5) {
            self.warned = Some(Instant::now());
            println!("{} failed the {check} check: {detail}", self.name);
        }
        true
    }

    /// Whether this player can touch the block at `p` from where the server knows they are.
    pub(super) fn can_reach(&mut self, p: (i32, i32, i32)) -> bool {
        let Some(me) = self.server.get(self.id) else { return false };
        !self.checked()
            || crate::guard::reaches_block(me.pos, p, matches!(self.mode, GameType::Creative))
            || !self.caught("reach", &format!("a block at {p:?} from {:.0} {:.0} {:.0}", me.pos.0, me.pos.1, me.pos.2))
    }

    /// The same for an entity (mob or player).
    pub(super) fn can_reach_entity(&mut self, id: i64) -> bool {
        let Some(me) = self.server.get(self.id) else { return false };
        let target = match (self.server.mobs.pos_of(id), self.server.get(id)) {
            (Some(at), _) => Some((at, self.server.mobs.kind_of(id).map_or((1.0, 2.0), |k| k.size()))),
            (_, Some(p)) => Some(((p.pos.0, p.pos.1 - 1.62, p.pos.2), (0.6, 1.8))),
            _ => None,
        };
        let Some((at, size)) = target else { return true };
        !self.checked()
            || crate::guard::reaches_entity(me.pos, at, size, matches!(self.mode, GameType::Creative))
            || !self.caught("reach", &format!("an entity at {:.0} {:.0} {:.0}", at.0, at.1, at.2))
    }

    /// Whether nothing solid is between this player and entity `id`.
    pub(super) fn can_see(&mut self, id: i64) -> bool {
        let Some(me) = self.server.get(self.id) else { return false };
        let target = match (self.server.mobs.pos_of(id), self.server.get(id)) {
            (Some(at), _) => (at, self.server.mobs.kind_of(id).map_or(2.0, |k| k.size().1)),
            (_, Some(p)) => ((p.pos.0, p.pos.1 - 1.62, p.pos.2), 1.8),
            _ => return true,
        };
        !self.checked() || crate::guard::sees(&self.server.world, me.pos, target.0, target.1) || !self.caught("wall", &format!("hit an entity at {:.0} {:.0} {:.0} through a wall", target.0.0, target.0.1, target.0.2))
    }

    /// Sends the intro, joins the server and loads saved state. None if the client went away.
    pub async fn join(
        mut conn: dims::DimConn,
        mut chunks: ChunkTracker,
        me: players::PlayerInfo,
        server: players::Server,
        inv: inventory::Inventory,
        mode: GameType,
    ) -> Option<Session> {
        let (id, name) = (me.id, me.name.clone());
        conn.owner = Some((server.clone(), id));
        // Logged in again while the old connection is still around (a client retry): drop the old one.
        for old in server.all().into_iter().filter(|p| p.name == name && p.id != id) {
            server.kick(old.id, "Logged in from another location");
            server.leave(old.id);
        }
        let events = server.events.subscribe();
        let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel::<(String, Option<i64>)>();
        // Show everyone already online (and ourselves in the player list), then announce us.
        let mut intro = vec![available_commands(&server.plugins), player_list_add(&me), commands::difficulty_packet(*commands::DIFFICULTY.lock())];
        intro.extend(commands::weather_packets(*commands::WEATHER.lock()));
        intro.extend(server.entities.spawn_packets());
        intro.extend(server.mobs.spawn_packets());
        intro.extend(ui::join_packets());
        for other in server.all() {
            intro.push(player_list_add(&other));
            intro.push(add_player(&other));
        }
        if let Err(e) = conn.send(&intro).await {
            println!("{name}: failed to send player list: {e}");
            return None;
        }
        let me_info = me.clone();
        let start_dim = dims::of_f(me.pos.1);
        let (start_pos, start_rot, start_head) = (me.pos, me.rot, me.head_yaw);
        server.join(me);
        if start_dim != dims::OVERWORLD && change_dim(&mut conn, &server, &mut chunks, id, start_dim, start_pos, start_rot, start_head).await.is_err() {
            return None;
        }
        if commands::is_op(&name) {
            commands::op_ids().lock().insert(id);
        }
        server.mobs.set_targetable(id, survival_like(&mode));
        server.mobs.owner_joined(mobs::owner_key(&name), id);
        server.plugins.join(&server, &me_info);
        println!("{name} joined");
        let joined = config::get().join_message.replace("{player}", &name);
        if !joined.is_empty() {
            let _ = server.events.send(Event::Chat { from: String::new(), message: joined });
        }
        let xp = xp::Xp::from_text(&saves::player_text(&name, "xp").unwrap_or_default());
        let _ = conn.send(&[xp.packet(id)]).await;
        Some(Session {
            conn,
            chunks,
            server,
            id,
            name,
            inv,
            mode,
            events,
            cmd_tx,
            cmd_rx,
            regen: tokio::time::interval(std::time::Duration::from_secs(1)),
            regen_ticks: 0,
            selected_slot: 0,
            window_id: 1,
            open_container: None,
            open_kind: None,
            open_table: None,
            open_pair: None,
            hp: health::Health::default(),
            flying: false,
            sneaking: false,
            sprinting: false,
            head_in_water: false,
            in_lava: false,
            in_fire: false,
            air: 300,
            food: hunger::Hunger::default(),
            effects: effects::Effects::default(),
            table_changed: false,
            enchant_changed: false,
            next_offer_id: 0x5000,
            traded_job: None,
            xp,
            last_pearl: Instant::now() - std::time::Duration::from_secs(5),
            drawing: None,
            last_pos: None,
            idle: 0,
            last_item_use: None,
            portal_ticks: 0,
            portal_done: Instant::now(),
            riding: None,
            gliding: false,
            menu_at: None,
            seen: Default::default(),
            last_view: None,
            mining: None,
            mining_since: (Instant::now(), false),
            mining_hit: Instant::now(),
            fog: Vec::new(),
            input_locks: 0,
            falling: false,
            swimming: false,
            crawling: false,
            burning: 0,
            movement: Default::default(),
            set_back: None,
            packets: crate::guard::Bucket::full(PACKET_BURST),
            inputs: crate::guard::Bucket::full(INPUT_BURST),
            talk: crate::guard::Bucket::full(TALK_BURST),
            hits: crate::guard::Bucket::full(20.0),
            ate: None,
            warned: None,
        })
    }

    pub async fn on_batch(&mut self, batch: Vec<Protocol>) -> Flow {
        let watch = self.server.plugins.has_any();
        for packet in batch {
            if !self.packets.take(PACKET_BURST, PACKETS_PER_SEC) {
                println!("{} sent too many packets", self.name);
                let _ = self.conn.send(&[disconnect_packet(players::Kick::Kicked, "Too many packets")]).await;
                return END;
            }
            if watch
                && let Some(me) = self.server.get(self.id)
                && !self.server.plugins.packet_receive(&self.server, &me, &crate::plugin::packet_name(&packet))
            {
                continue;
            }
            self.on_packet(packet).await?;
        }
        GO
    }

    async fn on_packet(&mut self, packet: Protocol) -> Flow {
        match packet {
            Protocol::RequestChunkRadiusPacket(r) => return self.on_chunk_radius(&r).await,
            Protocol::PlayerAuthInputPacket(input) => return self.on_input(&input).await,
            Protocol::ModalFormResponsePacket(f) => {
                if let Some(me) = self.server.get(self.id) {
                    self.server.plugins.form_response(&self.server, &me, f.form_id, f.json_response.as_deref());
                }
                ui::answered(&self.server, self.id, f.form_id, f.json_response.as_deref());
            }
            Protocol::NpcRequestPacket(r) => {
                use bedrock::protocol::v662::packets::RequestType;
                match r.request_type {
                    RequestType::ExecuteAction => ui::dialog_answered(&self.server, self.id, &r.scene_name, usize::try_from(r.action_index).ok()),
                    RequestType::ExecuteClosingCommands => ui::dialog_answered(&self.server, self.id, &r.scene_name, None),
                    _ => {} // editing NPCs isn't allowed
                }
            }
            Protocol::CommandRequestPacket(cmd) => self.on_command_request(&cmd).await,
            Protocol::TextPacket(text) => self.on_chat(*text).await,
            Protocol::InventoryTransactionPacket(t) if matches!(&t.data, InventoryTransactionData::ItemRelease(r) if r.action_type == 0) => {
                self.on_release().await;
            }
            Protocol::InventoryTransactionPacket(t) if matches!(&t.data, InventoryTransactionData::ItemRelease(r) if r.action_type == 1) => {
                // A crossbow reports its finished charge as a "consume" (PNX ItemCrossbow.onUse).
                if self.inv.held(self.selected_slot as usize).and_then(|s| items::name_of(s.item.id)) == Some("minecraft:crossbow") {
                    self.on_release().await;
                } else {
                    self.on_consume().await;
                }
            }
            Protocol::InventoryTransactionPacket(t) if matches!(t.data, InventoryTransactionData::Normal) => self.on_drop(&t).await,
            Protocol::InventoryTransactionPacket(t) if matches!(&t.data, InventoryTransactionData::ItemUseOnEntity(e) if e.action_type == 0) => {
                self.on_mob_use(&t).await;
            }
            Protocol::InventoryTransactionPacket(t) if matches!(&t.data, InventoryTransactionData::ItemUseOnEntity(e) if e.action_type == 1) => {
                self.on_attack(&t).await;
            }
            Protocol::InventoryTransactionPacket(t) => self.on_item_use(t).await,
            // The client steers the boat or horse it drives and reports where it went.
            Protocol::MoveActorAbsolutePacket(m) if self.riding == Some(m.move_data.actor_runtime_id.0 as i64) => {
                let yaw = m.move_data.rotation_y as u8 as f32 * 360.0 / 256.0;
                self.server.mobs.client_move(m.move_data.actor_runtime_id.0 as i64, self.id, m.move_data.position, yaw);
            }
            Protocol::BlockActorDataPacket(b) => {
                let p = (b.block_position.x, b.block_position.y, b.block_position.z);
                let me = self.server.get(self.id);
                // A plugin's sign input: give the lines to the plugin and take the fake sign away.
                if let Some(m) = &me
                    && let Some(real) = ui::sign_input_done(&self.server, m, p, &signs::text_of(&b.actor_data_tags, "FrontText"))
                {
                    let _ = self.conn.send(&[update_block(p.0, p.1, p.2, real)]).await;
                    return GO;
                }
                let filter = |front: &mut String, back: &mut String| me.as_ref().is_none_or(|me| self.server.plugins.sign_change(&self.server, me, p, front, back));
                if spawn::can_build(&self.mode) && let Some(packet) = signs::edited(&self.server.world, p, &b.actor_data_tags, filter) {
                    let _ = self.server.events.send(Event::Relay { from: 0, packet: Box::new(packet) });
                }
            }
            Protocol::SetLocalPlayerAsInitializedPacket(_) => {
                if let Some(me) = self.server.get(self.id) {
                    self.server.plugins.player_spawn(&self.server, &me);
                }
                // Physics flags (gravity, collision), attributes, abilities, inventory.
                let _ = self.conn.send(&spawn::after_load(self.id, &self.name, self.inv.all_packets(), &self.mode)).await;
                // Back to how they left: health, hunger, air, fire, held slot and effects.
                if let Some((health, food, air, burning, slot, fx)) = load_state(&self.name) {
                    if health > 0.0 {
                        self.hp.health = health.min(self.hp.max);
                    }
                    self.food = food;
                    self.air = air;
                    self.burning = burning;
                    self.selected_slot = slot.min(8);
                    let mut out = vec![spawn::health_packet(self.id, self.hp.health), self.food.packet(self.id), spawn::air_packet(self.id, self.air.max(0))];
                    for (id, e) in fx {
                        if self.effects.add(id, e) {
                            out.push(effect_packet(self.id, id, Some(e)));
                        }
                    }
                    out.push(movement_packet(self.id, self.effects.speed()));
                    out.push(Protocol::PlayerHotbarPacket(Box::new(bedrock::protocol::v662::packets::PlayerHotbarPacket {
                        selected_slot: self.selected_slot,
                        container_id: bedrock::protocol::v662::enums::ContainerID(0),
                        should_select_slot: true,
                    })));
                    let _ = self.conn.send(&out).await;
                }
            }
            Protocol::InteractPacket(i) if matches!(i.action, InteractAction::OpenInventory) => self.on_open_inventory().await,
            Protocol::InteractPacket(i) if matches!(i.action, InteractAction::StopRiding) => self.get_off(),
            // Holding a map: the client asks for its picture.
            Protocol::MapInfoRequestPacket(m) => {
                if self.server.get(self.id).is_none_or(|me| self.server.plugins.map_request(&self.server, &me, m.map_unique_id.0))
                    && let Some(p) = crate::maps::packet(&self.server, m.map_unique_id.0)
                {
                    let _ = self.conn.send(&[p]).await;
                }
            }
            Protocol::LecternUpdatePacket(l) => {
                // Page turned: everyone sees the lectern open at it.
                let p = &l.position_of_lectern_to_update;
                let pos = (p.x, p.y, p.z);
                if let Some(book) = self.server.containers.get(pos).into_iter().next().flatten() {
                    let page = (l.new_page_to_show as i32).clamp(0, crate::lectern::pages(&book).max(1) - 1);
                    crate::lectern::pages_open().lock().insert(pos, page);
                    if let Some(me) = self.server.get(self.id) {
                        self.server.plugins.lectern_page(&self.server, &me, pos, page);
                    }
                    crate::redstone::mark(pos); // comparators read the page
                    let _ = self.server.events.send(Event::Relay { from: self.id, packet: Box::new(crate::lectern::data(pos, Some(&book), page)) });
                }
            }
            Protocol::ContainerClosePacket(c) => self.on_container_close(c).await,
            Protocol::ItemStackRequestPacket(r) => self.on_stack_request(&r).await,
            // Relayed packets below: a client only speaks for itself, whatever id it wrote.
            Protocol::MobEquipmentPacket(mut m) => {
                m.target_runtime_id = ActorRuntimeID(self.id as u64);
                self.selected_slot = m.selected_slot.clamp(0, 8) as u32;
                if items::name_of(m.item.id) != Some("minecraft:fishing_rod") {
                    crate::fishing::retract(&self.server, self.id); // put the rod away: the line comes in
                }
                self.inv.selected = self.selected_slot as usize;
                self.server.mobs.set_held(self.id, items::name_of(m.item.id));
                if let Some(me) = self.server.get(self.id) {
                    self.server.plugins.held_change(&self.server, &me, self.selected_slot, items::name_of(m.item.id));
                }
                // Others see what we're holding.
                let _ = self.server.events.send(Event::Relay { from: self.id, packet: Box::new(Protocol::MobEquipmentPacket(m)) });
            }
            Protocol::AnimatePacket(mut a) => {
                a.target_runtime_id = ActorRuntimeID(self.id as u64);
                if let Some(me) = self.server.get(self.id)
                    && !self.server.plugins.animation(&self.server, &me, a.action.clone() as i32)
                {
                    return GO;
                }
                let _ = self.server.events.send(Event::Relay { from: self.id, packet: Box::new(Protocol::AnimatePacket(a)) });
            }
            Protocol::BlockPickRequestPacket(r) => self.on_block_pick(&r).await,
            Protocol::RespawnPacket(r) if self.hp.dead && matches!(r.state, PlayerRespawnState::ClientReadyToSpawn) => return self.on_respawn().await,
            Protocol::PlayerActionPacket(a) if self.hp.dead && matches!(a.action, PlayerActionType::Respawn) => return self.on_respawn().await,
            Protocol::PlayerActionPacket(a) => self.on_player_action(&a).await,
            Protocol::BookEditPacket(b) => self.on_book_edit(&b).await,
            // Emotes and skin changes go to everyone else (they were dropped before).
            Protocol::EmotePacket(mut e) => {
                e.actor_runtime_id = ActorRuntimeID(self.id as u64);
                if let Some(me) = self.server.get(self.id)
                    && self.server.plugins.emote(&self.server, &me, &e.emote_id)
                {
                    let _ = self.server.events.send(Event::Relay { from: self.id, packet: Box::new(Protocol::EmotePacket(e)) });
                }
            }
            Protocol::PlayerSkinPacket(mut skin) => {
                if let Some(me) = self.server.get(self.id) {
                    skin.uuid = me.uuid;
                    self.server.plugins.skin_change(&self.server, &me, &skin.new_skin_name);
                }
                let _ = self.server.events.send(Event::Relay { from: self.id, packet: Box::new(Protocol::PlayerSkinPacket(skin)) });
            }
            other => {
                let _ = other;
            }
        }
        GO
    }

    /// Has this player written with the next save.
    pub(super) fn stage(&self) {
        if let Some(me) = self.server.get(self.id) {
            // What's on the cursor or in a crafting grid is saved as if it were put back.
            let mut inv = self.inv.clone();
            inv.return_cursor();
            inv.return_craft();
            save_player(&self.name, me.pos, &inv);
            save_state(&self.name, &self.hp, &self.food, self.air, self.burning, self.selected_slot, &self.effects);
        }
    }

    /// Saves and tells everyone we left.
    pub fn leave(mut self) {
        self.server.mobs.dismount(&self.server, self.id);
        let name = &self.name;
        {
            let _together = saves::MOVING.lock();
            if let (Some(pos), Some(slots)) = (self.open_container.take(), self.inv.open.take()) {
                close_open(&self.server, pos, slots, self.open_pair.take());
            }
            // Left with something on the cursor or in a crafting grid.
            self.inv.return_cursor();
            let spilled = self.inv.return_craft();
            if let Some(me) = self.server.get(self.id) {
                for s in spilled {
                    self.server.entities.drop_item(&self.server, s.item, s.count, me.pos);
                }
            }
            self.stage();
        }
        if let Some(me) = self.server.get(self.id) {
            self.server.plugins.leave(&self.server, &me);
            ui::left(self.id);
        }
        self.server.leave(self.id);
        commands::op_ids().lock().remove(&self.id);
        self.server.mobs.set_held(self.id, None);
        self.server.mobs.set_targetable(self.id, false);
        self.server.mobs.owner_left(self.id, mobs::owner_key(&self.name));
        println!("{name} left");
        let left = config::get().leave_message.replace("{player}", name);
        if !left.is_empty() {
            let _ = self.server.events.send(Event::Chat { from: String::new(), message: left });
        }
    }
}
