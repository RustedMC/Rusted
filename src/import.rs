//! Vanilla Bedrock worlds. A level folder with a `db/` (or a `worlds/<level-name>.mcworld` file)
//! and no world.dat is converted once at startup: chunks go into imported.dat, which never
//! changes afterwards and sits under the players' edits the way generated terrain does; chests,
//! signs, frames, beds, mobs and the spawn point go into Rusted's own files. The `db/` itself is
//! only read (from a copy, since opening a LevelDB writes to it).

use std::collections::HashMap;
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;

use parking_lot::Mutex;

use crate::blocks::State;
use crate::inventory::Stack;
use crate::itemdata::{ItemData, Tag, compound};
use crate::world::AIR;

type Nbt = [(String, Tag)];
type Pos = (i32, i32, i32);
/// (dimension, chunk x, chunk z)
type Key = (u8, i32, i32);

pub const FILE: &str = "imported.dat";
const MAGIC: &[u8; 8] = b"RSTDIMP1";

/// (lowest y, sub-chunks) of a dimension.
fn shape(dim: u8) -> (i32, usize) {
    match dim {
        crate::dims::NETHER => (0, 8),
        crate::dims::END => (0, 16),
        _ => (-64, 24),
    }
}

/// 4096 values, packed the way Bedrock stores them (order x, z, y).
struct Storage {
    bits: u8,
    words: Vec<u32>,
    palette: Vec<i32>,
}

fn word_count(bits: u8) -> usize {
    if bits == 0 { 0 } else { 4096usize.div_ceil(32 / bits as usize) }
}

impl Storage {
    fn get(&self, i: usize) -> i32 {
        if self.bits == 0 {
            return self.palette[0];
        }
        let per = 32 / self.bits as usize;
        let p = self.words[i / per] >> ((i % per) * self.bits as usize) & ((1 << self.bits) - 1);
        self.palette.get(p as usize).copied().unwrap_or(self.palette[0])
    }

    /// Bedrock's disk format; `entry` reads one palette entry. `None` is damaged data, `Some(None)`
    /// means "same as the one below" (biomes only).
    fn from_disk(b: &mut &[u8], mut entry: impl FnMut(&mut &[u8]) -> Option<i32>) -> Option<Option<Self>> {
        let bits = take(b, 1)?[0] >> 1;
        if bits == 0x7f {
            return Some(None);
        }
        if bits > 16 {
            return None;
        }
        let words = take(b, word_count(bits) * 4)?.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect();
        let n = if bits == 0 { 1 } else { int(b)? };
        if !(1..=4096).contains(&n) {
            return None;
        }
        Some(Some(Self { bits, words, palette: (0..n).map(|_| entry(b)).collect::<Option<_>>()? }))
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.push(self.bits << 1);
        self.words.iter().for_each(|w| out.extend(w.to_le_bytes()));
        if self.bits != 0 {
            out.extend((self.palette.len() as i32).to_le_bytes());
        }
        self.palette.iter().for_each(|p| out.extend(p.to_le_bytes()));
    }
}

fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (a, rest) = b.split_at_checked(n)?;
    *b = rest;
    Some(a)
}

fn int(b: &mut &[u8]) -> Option<i32> {
    take(b, 4).map(|v| i32::from_le_bytes(v.try_into().unwrap()))
}

/// One imported chunk.
#[derive(Default)]
pub struct Column {
    min_y: i32,
    /// `None` is all air.
    blocks: Vec<Option<Storage>>,
    /// Water in the second block layer (waterlogged blocks, kelp...), one bit a block.
    wet: Vec<Option<Vec<u64>>>,
    /// Empty when the world had none.
    biomes: Vec<Storage>,
}

impl Column {
    fn new(dim: u8) -> Self {
        let (min_y, n) = shape(dim);
        Self { min_y, blocks: (0..n).map(|_| None).collect(), wet: vec![None; n], biomes: vec![] }
    }

    fn at(&self, x: i32, y: i32, z: i32) -> Option<(usize, usize)> {
        let y = y - self.min_y;
        (y >= 0 && y < self.blocks.len() as i32 * 16).then(|| ((y >> 4) as usize, (x << 8 | z << 4 | y & 15) as usize))
    }

    /// `x`, `z` in the chunk, `y` as the dimension counts it.
    pub fn get(&self, x: i32, y: i32, z: i32) -> i32 {
        self.at(x, y, z).and_then(|(s, i)| Some(self.blocks[s].as_ref()?.get(i))).unwrap_or(AIR)
    }

    pub fn wet(&self, x: i32, y: i32, z: i32) -> bool {
        self.at(x, y, z).and_then(|(s, i)| Some(self.wet[s].as_ref()?[i / 64] >> (i % 64) & 1 == 1)).unwrap_or(false)
    }

    /// Every wet spot, as (x, y, z) in the chunk.
    pub fn all_wet(&self) -> Vec<Pos> {
        let mut out = vec![];
        for (s, bits) in self.wet.iter().enumerate() {
            for i in bits.iter().flat_map(|b| (0..4096).filter(|&i| b[i / 64] >> (i % 64) & 1 == 1)) {
                out.push(((i >> 8) as i32, self.min_y + s as i32 * 16 + (i & 15) as i32, (i >> 4 & 15) as i32));
            }
        }
        out
    }

    pub fn biome(&self, x: i32, y: i32, z: i32) -> Option<u16> {
        let y = y.clamp(self.min_y, self.min_y + self.blocks.len() as i32 * 16 - 1);
        let (s, i) = self.at(x, y, z)?;
        self.biomes.get(s).or(self.biomes.last()).map(|b| b.get(i) as u16)
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut b = vec![self.biomes.len() as u8];
        for (blocks, wet) in self.blocks.iter().zip(&self.wet) {
            b.push(blocks.is_some() as u8 | (wet.is_some() as u8) << 1);
            if let Some(s) = blocks {
                s.write(&mut b);
            }
            wet.iter().flatten().for_each(|w| b.extend(w.to_le_bytes()));
        }
        self.biomes.iter().for_each(|s| s.write(&mut b));
        let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        let _ = e.write_all(&b);
        e.finish().unwrap_or_default()
    }

    fn from_bytes(dim: u8, data: &[u8]) -> Option<Self> {
        let mut raw = Vec::new();
        flate2::read::DeflateDecoder::new(data).read_to_end(&mut raw).ok()?;
        let b = &mut &raw[..];
        let mut c = Self::new(dim);
        let biomes = take(b, 1)?[0];
        for s in 0..c.blocks.len() {
            let flags = take(b, 1)?[0];
            if flags & 1 != 0 {
                c.blocks[s] = Storage::from_disk(b, int)?;
            }
            if flags & 2 != 0 {
                c.wet[s] = Some(take(b, 512)?.chunks_exact(8).map(|w| u64::from_le_bytes(w.try_into().unwrap())).collect());
            }
        }
        c.biomes = (0..biomes).map(|_| Storage::from_disk(b, int)?).collect::<Option<_>>()?;
        Some(c)
    }
}

/// imported.dat: magic, the chunks, then the index (24 bytes each: dim, x, z, offset, length), the
/// mob spawners (dim's stored x, y, z and a name), the two counts and where the index starts.
pub struct Imported {
    file: Mutex<File>,
    index: HashMap<Key, (u64, u32)>,
    cache: crate::world::Parts<crate::overworld::density::FxMap<Key, Arc<Column>>>,
}

impl Imported {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let bad = || Error::new(ErrorKind::InvalidData, format!("{}: damaged", path.display()));
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut magic = [0; 8];
        file.read_exact(&mut magic)?;
        if len < 24 || &magic != MAGIC {
            return Err(bad());
        }
        file.seek(SeekFrom::Start(len - 16))?;
        let mut tail = [0; 16];
        file.read_exact(&mut tail)?;
        let t = &mut &tail[..];
        let (chunks, spawners) = (int(t).ok_or_else(bad)?, int(t).ok_or_else(bad)?);
        let start = u64::from_le_bytes((*t).try_into().map_err(|_| bad())?);
        if start > len - 16 {
            return Err(bad());
        }
        file.seek(SeekFrom::Start(start))?;
        let mut raw = vec![0; (len - 16 - start) as usize];
        file.read_exact(&mut raw)?;
        let b = &mut &raw[..];
        let mut read = || {
            let mut index = HashMap::new();
            for _ in 0..chunks {
                let key = (int(b)? as u8, int(b)?, int(b)?);
                index.insert(key, (u64::from_le_bytes(take(b, 8)?.try_into().ok()?), int(b)? as u32));
            }
            for _ in 0..spawners {
                let at = (int(b)?, int(b)?, int(b)?);
                let n = int(b)? as usize;
                let kind = crate::mobs::Kind::from_name(std::str::from_utf8(take(b, n)?).ok()?);
                if let Some(k) = kind {
                    crate::loot::spawners().lock().insert(at, k.identifier().trim_start_matches("minecraft:"));
                }
            }
            Some(index)
        };
        let index = read().ok_or_else(bad)?;
        Ok(Self { file: Mutex::new(file), index, cache: Default::default() })
    }

    pub fn column(&self, dim: u8, cx: i32, cz: i32) -> Option<Arc<Column>> {
        let key = (dim, cx, cz);
        let &(at, len) = self.index.get(&key)?;
        if let Some(c) = self.cache.of(cx, cz).lock().get(&key) {
            return Some(c.clone());
        }
        let mut raw = vec![0; len as usize];
        let read = {
            let mut f = self.file.lock();
            f.seek(SeekFrom::Start(at)).and_then(|_| f.read_exact(&mut raw))
        };
        let c = read.ok().and_then(|()| Column::from_bytes(dim, &raw)).unwrap_or_else(|| {
            println!("Imported chunk {cx}, {cz} (dimension {dim}) can't be read and shows as air.");
            Column::new(dim)
        });
        let mut m = self.cache.of(cx, cz).lock();
        if m.len() >= crate::world::part_limit() {
            crate::world::evict(&mut m, |&(_, x, z)| (x, z));
        }
        Some(m.entry(key).or_insert(Arc::new(c)).clone())
    }
}

fn get<'a>(c: &'a Nbt, k: &str) -> Option<&'a Tag> {
    c.iter().find(|(key, _)| key == k).map(|(_, v)| v)
}

fn text<'a>(c: &'a Nbt, k: &str) -> Option<&'a str> {
    match get(c, k)? {
        Tag::String(s) => Some(s),
        _ => None,
    }
}

fn number(c: &Nbt, k: &str) -> Option<i32> {
    get(c, k)?.int()
}

fn list<'a>(c: &'a Nbt, k: &str) -> &'a [Tag] {
    match get(c, k) {
        Some(Tag::List(_, v)) => v,
        _ => &[],
    }
}

fn block_states(c: &Nbt) -> Vec<(String, State)> {
    let Some(Tag::Compound(st)) = get(c, "states") else { return vec![] };
    st.iter()
        .filter_map(|(k, v)| {
            Some((k.clone(), match v {
                Tag::Byte(b) => State::Bool(*b != 0),
                Tag::Int(i) => State::Int(*i),
                Tag::String(s) => State::Str(s.clone()),
                _ => return None,
            }))
        })
        .collect()
}

/// The block a saved palette entry means today. Worlds keep old names until a chunk is saved
/// again, so blocks since split up (planks into oak_planks...) and renamed states are translated.
fn block_id(name: &str, states: &[(String, State)]) -> Option<i32> {
    let old = name.trim_start_matches("minecraft:");
    let s = |k: &str| states.iter().find_map(|(key, v)| match v { State::Str(t) if key == k => Some(t.as_str()), _ => None });
    let on = |k: &str| states.iter().any(|(key, v)| key == k && *v == State::Bool(true));
    let n = |k: &str| states.iter().find_map(|(key, v)| match v { State::Int(i) if key == k => Some(*i), _ => None });
    let wood = || s("wood_type").unwrap_or("oak");
    let color = || s("color").map_or("white", |c| if c == "silver" { "light_gray" } else { c });
    let coral = || match s("coral_color") { Some("pink") => "brain", Some("purple") => "bubble", Some("red") => "fire", Some("yellow") => "horn", _ => "tube" };
    let dead = || if on("dead_bit") { "dead_" } else { "" };
    let new = match old {
        "grass" => "grass_block".into(),
        "dirt" if s("dirt_type") == Some("coarse") => "coarse_dirt".into(),
        "stone" => match s("stone_type") {
            None | Some("stone") => "stone".into(),
            Some(t) => t.strip_suffix("_smooth").map_or(t.into(), |t| format!("polished_{t}")),
        },
        "sand" if s("sand_type") == Some("red") => "red_sand".into(),
        "planks" => format!("{}_planks", wood()),
        "log" | "log2" => format!("{}_log", s("old_log_type").or(s("new_log_type")).unwrap_or("oak")),
        "leaves" | "leaves2" => format!("{}_leaves", s("old_leaf_type").or(s("new_leaf_type")).unwrap_or("oak")),
        "wood" => format!("{}{}_wood", if on("stripped_bit") { "stripped_" } else { "" }, wood()),
        "sapling" => format!("{}_sapling", s("sapling_type").unwrap_or("oak")),
        "fence" => format!("{}_fence", wood()),
        "wooden_slab" => format!("{}_slab", wood()),
        "double_wooden_slab" => format!("{}_double_slab", wood()),
        "wool" | "carpet" | "concrete" | "stained_glass" | "stained_glass_pane" | "shulker_box" | "candle" if s("color").is_some() => format!("{}_{old}", color()),
        "concretePowder" | "concrete_powder" => format!("{}_concrete_powder", color()),
        "stained_hardened_clay" => format!("{}_terracotta", color()),
        "stonebrick" => match s("stone_brick_type") {
            Some(t @ ("mossy" | "cracked" | "chiseled")) => format!("{t}_stone_bricks"),
            _ => "stone_bricks".into(),
        },
        "sandstone" | "red_sandstone" => match s("sand_stone_type") {
            Some("heiroglyphs") => format!("chiseled_{old}"),
            Some(t @ ("cut" | "smooth")) => format!("{t}_{old}"),
            _ => old.into(),
        },
        "quartz_block" => match s("chisel_type") {
            Some("chiseled") => "chiseled_quartz_block".into(),
            Some("lines") => "quartz_pillar".into(),
            Some("smooth") => "smooth_quartz".into(),
            _ => old.into(),
        },
        "purpur_block" if s("chisel_type") == Some("lines") => "purpur_pillar".into(),
        "prismarine" => match s("prismarine_block_type") {
            Some("dark") => "dark_prismarine".into(),
            Some("bricks") => "prismarine_bricks".into(),
            _ => old.into(),
        },
        o if o.contains("stone_slab") && !o.contains("sandstone") && s("stone_slab_type").or(s("stone_slab_type_2")).or(s("stone_slab_type_3")).or(s("stone_slab_type_4")).is_some()
            || o.contains("stone_block_slab") =>
        {
            let t = match s("stone_slab_type").or(s("stone_slab_type_2")).or(s("stone_slab_type_3")).or(s("stone_slab_type_4")).unwrap_or("smooth_stone") {
                "wood" => "petrified_oak",
                "prismarine_rough" => "prismarine",
                "prismarine_dark" => "dark_prismarine",
                "stone" => "normal_stone",
                t => t,
            };
            format!("{t}_{}slab", if o.contains("double") { "double_" } else { "" })
        }
        "cobblestone_wall" => match s("wall_block_type") {
            None | Some("cobblestone") => old.into(),
            Some("end_brick") => "end_stone_brick_wall".into(),
            Some(t) => format!("{t}_wall"),
        },
        "monster_egg" => match s("monster_egg_stone_type") {
            Some("cobblestone") => "infested_cobblestone".into(),
            Some("stone_brick") => "infested_stone_bricks".into(),
            Some(t) if t.ends_with("_stone_brick") => format!("infested_{t}s"),
            _ => "infested_stone".into(),
        },
        "yellow_flower" => "dandelion".into(),
        "red_flower" => match s("flower_type").unwrap_or("poppy") {
            "orchid" => "blue_orchid".into(),
            "houstonia" => "azure_bluet".into(),
            "oxeye" => "oxeye_daisy".into(),
            t => t.strip_prefix("tulip_").map_or(t.into(), |c| format!("{c}_tulip")),
        },
        "tallgrass" => if s("tall_grass_type") == Some("fern") { "fern" } else { "short_grass" }.into(),
        "double_plant" => match s("double_plant_type").unwrap_or("sunflower") {
            "syringa" => "lilac",
            "grass" => "tall_grass",
            "fern" => "large_fern",
            "rose" => "rose_bush",
            "paeonia" => "peony",
            _ => "sunflower",
        }
        .into(),
        "coral" => format!("{}{}_coral", dead(), coral()),
        "coral_block" => format!("{}{}_coral_block", dead(), coral()),
        "coral_fan" => format!("{}{}_coral_fan", dead(), coral()),
        "coral_fan_dead" => format!("dead_{}_coral_fan", coral()),
        "coral_fan_hang" | "coral_fan_hang2" | "coral_fan_hang3" => {
            let kind = match (old, on("coral_hang_type_bit")) {
                ("coral_fan_hang", false) => "tube",
                ("coral_fan_hang", true) => "brain",
                ("coral_fan_hang2", false) => "bubble",
                ("coral_fan_hang2", true) => "fire",
                _ => "horn",
            };
            format!("{}{kind}_coral_wall_fan", dead())
        }
        "anvil" => match s("damage") {
            Some("slightly_damaged") => "chipped_anvil",
            Some("very_damaged") => "damaged_anvil",
            _ => "anvil",
        }
        .into(),
        "brown_mushroom_block" | "red_mushroom_block" if matches!(n("huge_mushroom_bits"), Some(10 | 15)) => "mushroom_stem".into(),
        "light_block" => format!("light_block_{}", n("block_light_level").unwrap_or(15)),
        "sponge" if s("sponge_type") == Some("wet") => "wet_sponge".into(),
        "tnt" if on("allow_underwater_bit") => "underwater_tnt".into(),
        "skull" => "skeleton_skull".into(),
        "chain" => "iron_chain".into(),
        "lava_cauldron" => "cauldron".into(),
        "seaLantern" => "sea_lantern".into(),
        "invisibleBedrock" => "invisible_bedrock".into(),
        "movingBlock" => "moving_block".into(),
        "pistonArmCollision" => "piston_arm_collision".into(),
        "stickyPistonArmCollision" | "stickypistonarmcollision" => "sticky_piston_arm_collision".into(),
        "concrete_powder_silver" => "light_gray_concrete_powder".into(),
        o => o.into(),
    };
    let full = if name.contains(':') && !name.starts_with("minecraft:") { name.to_string() } else { format!("minecraft:{new}") };
    let base = crate::blocks::any_state(&full)?;
    let mut want: Vec<(&str, State)> = states.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    // Facings that used to be numbers.
    let has = |k: &str| crate::blocks::has_state(base, k) && s(k).is_none();
    if has("minecraft:cardinal_direction") {
        let side = match (n("facing_direction"), n("direction")) {
            (Some(f @ 2..=5), _) => Some(["north", "south", "west", "east"][f as usize - 2]),
            (_, Some(d @ 0..=3)) if new.ends_with("_door") => Some(["east", "south", "west", "north"][d as usize]),
            (_, Some(d @ 0..=3)) => Some(["south", "west", "north", "east"][d as usize]),
            _ => None,
        };
        want.extend(side.map(|d| ("minecraft:cardinal_direction", State::Str(d.into()))));
    }
    for k in ["minecraft:facing_direction", "minecraft:block_face"] {
        if has(k) && let Some(f @ 0..=5) = n("facing_direction") {
            want.push((k, State::Str(["down", "up", "north", "south", "west", "east"][f as usize].into())));
        }
    }
    if has("minecraft:vertical_half") {
        want.push(("minecraft:vertical_half", State::Str(if on("top_slot_bit") { "top" } else { "bottom" }.into())));
    }
    Some(crate::blocks::with(base, &want))
}

/// What didn't come over, for the report: name -> how many.
type Missing = HashMap<String, usize>;

#[derive(Default)]
struct Blocks {
    /// Palette entry as saved -> our id.
    seen: HashMap<Vec<u8>, i32>,
    missing: Missing,
}

impl Blocks {
    fn read(&mut self, b: &mut &[u8]) -> Option<i32> {
        let before = *b;
        let c = compound(b)?;
        let raw = &before[..before.len() - b.len()];
        if let Some(&id) = self.seen.get(raw) {
            return Some(id);
        }
        let name = text(&c, "name").unwrap_or("?");
        let id = block_id(name, &block_states(&c)).unwrap_or_else(|| {
            *self.missing.entry(name.into()).or_default() += 1;
            crate::blocks::any_state("minecraft:info_update").unwrap_or(AIR)
        });
        self.seen.insert(raw.to_vec(), id);
        Some(id)
    }

    /// One sub-chunk record. `None` if it's damaged or older than 1.2.13 (numeric block ids).
    fn sub_chunk(&mut self, mut b: &[u8]) -> Option<(Option<Storage>, Option<Vec<u64>>)> {
        let b = &mut b;
        let version = take(b, 1)?[0];
        let layers = match version {
            1 => 1,
            8 => take(b, 1)?[0],
            9 => take(b, 2)?[0],
            _ => return None,
        };
        if layers == 0 {
            return Some((None, None));
        }
        let blocks = Storage::from_disk(b, |b| self.read(b))??;
        let mut wet = None;
        if layers > 1 {
            let second = Storage::from_disk(b, |b| self.read(b))??;
            let water: Vec<bool> = second.palette.iter().map(|&p| crate::fluids::is_water(p)).collect();
            if water.contains(&true) {
                let mut bits = vec![0u64; 64];
                for i in (0..4096).filter(|&i| crate::fluids::is_water(second.get(i))) {
                    bits[i / 64] |= 1 << (i % 64);
                }
                wet = Some(bits);
            }
        }
        let empty = blocks.palette.iter().all(|&p| p == AIR);
        Some(((!empty).then_some(blocks), wet))
    }
}

/// Everything besides blocks and biomes.
#[derive(Default)]
struct Extras {
    containers: Vec<(Pos, Vec<Option<Stack>>)>,
    signs: Vec<(Pos, String, String)>,
    frames: Vec<(Pos, Stack, u8)>,
    beds: Vec<(Pos, u8)>,
    skulls: Vec<(Pos, &'static str)>,
    spawners: Vec<(Pos, String)>,
    /// Actor id (empty for the old format, where the chunk says the dimension), and its save line.
    mobs: Vec<(Vec<u8>, u8, (f32, f32, f32), String, String)>,
    missing: Missing,
}

impl Extras {
    fn keep(&mut self, f: impl Fn(i32, i32, i32) -> bool) {
        let f = |p: &Pos| f(p.0, p.1, p.2);
        self.containers.retain(|e| f(&e.0));
        self.signs.retain(|e| f(&e.0));
        self.frames.retain(|e| f(&e.0));
        self.beds.retain(|e| f(&e.0));
        self.skulls.retain(|e| f(&e.0));
        self.spawners.retain(|e| f(&e.0));
    }

    fn item(&mut self, c: &Nbt) -> Option<Stack> {
        let count = number(c, "Count")?.clamp(0, 127) as i8;
        let name = text(c, "Name").filter(|n| !n.is_empty())?;
        if count == 0 || name == "minecraft:air" {
            return None;
        }
        let block = || match get(c, "Block") {
            Some(Tag::Compound(b)) => crate::blocks::entry(block_id(text(b, "name")?, &block_states(b))?),
            _ => None,
        };
        let split = block().and_then(|e| crate::items::item_by_name(&e.name));
        let whole = crate::items::item_by_name(name);
        // An old "planks" item says which planks only in its block.
        let renamed = whole.is_none();
        let Some(mut item) = whole.or(split) else {
            *self.missing.entry(name.into()).or_default() += 1;
            return None;
        };
        if !renamed {
            item.aux_value = number(c, "Damage").unwrap_or(0) as _;
        }
        if let Some(Tag::Compound(tag)) = get(c, "tag") {
            let mut d = ItemData::read(&item.user_data_buffer);
            for (k, v) in tag {
                d.set(k, v.clone());
            }
            item.user_data_buffer = d.write();
        }
        Some(Stack { item, count, net_id: 0 })
    }

    fn block_entity(&mut self, dim: u8, c: &Nbt) -> Option<()> {
        let at = (number(c, "x")?, number(c, "y")? + crate::dims::base(dim), number(c, "z")?);
        match text(c, "id")? {
            "Sign" | "HangingSign" => {
                let side = |k: &str| match get(c, k) {
                    Some(Tag::Compound(s)) => text(s, "Text").unwrap_or("").to_string(),
                    _ => String::new(),
                };
                let front = text(c, "Text").map_or_else(|| side("FrontText"), str::to_string);
                self.signs.push((at, front, side("BackText")));
            }
            "ItemFrame" | "GlowItemFrame" => {
                let Some(Tag::Compound(i)) = get(c, "Item") else { return None };
                let turn = match get(c, "ItemRotation") {
                    Some(Tag::Float(f)) => (f / 45.0) as u8 & 7,
                    Some(t) => t.int()? as u8 & 7,
                    None => 0,
                };
                let item = self.item(i)?;
                self.frames.push((at, item, turn));
            }
            "Bed" => self.beds.push((at, number(c, "color")? as u8 & 15)),
            "Skull" => {
                let kinds = ["skeleton_skull", "wither_skeleton_skull", "zombie_head", "player_head", "creeper_head", "dragon_head", "piglin_head"];
                self.skulls.push((at, kinds.get(number(c, "SkullType")? as usize)?));
            }
            "MobSpawner" => self.spawners.push((at, text(c, "EntityIdentifier")?.into())),
            _ => {
                let mut slots = vec![None; crate::inventory::CHEST_SLOTS];
                // A structure's chest nobody opened yet only names its loot.
                if let Some(loot) = text(c, "LootTable") {
                    let rolled = crate::loot::roll_named(loot.trim_end_matches(".json")).unwrap_or_default();
                    slots.iter_mut().zip(rolled).for_each(|(s, i)| *s = Some(i));
                }
                for i in list(c, "Items") {
                    if let Tag::Compound(i) = i
                        && let Some(slot) = number(i, "Slot").and_then(|s| slots.get_mut(s as usize))
                    {
                        *slot = self.item(i);
                    }
                }
                if slots.iter().any(Option::is_some) {
                    self.containers.push((at, slots));
                }
            }
        }
        Some(())
    }

    fn actor(&mut self, id: &[u8], dim: u8, c: &Nbt) -> Option<()> {
        let name = text(c, "identifier")?;
        let short = name.trim_start_matches("minecraft:");
        // Hostile mobs come back by themselves; items and minecarts aren't mobs here.
        let Some(kind) = crate::mobs::Kind::from_name(name) else {
            if !matches!(short, "item" | "xp_orb" | "arrow" | "falling_block") {
                *self.missing.entry(name.into()).or_default() += 1;
            }
            return None;
        };
        let named = text(c, "CustomName").is_some_and(|n| !n.is_empty());
        if kind.hostile() && !named && number(c, "Persistent") != Some(1) {
            return None;
        }
        let float = |t: &Tag| match t { Tag::Float(v) if v.is_finite() => Some(*v), _ => None };
        let &[x, y, z] = &list(c, "Pos").iter().filter_map(float).collect::<Vec<_>>()[..] else { return None };
        let yaw = list(c, "Rotation").first().and_then(float).unwrap_or(0.0);
        let health = list(c, "Attributes").iter().find_map(|a| match a {
            Tag::Compound(a) if text(a, "Name") == Some("minecraft:health") => get(a, "Current").and_then(float),
            _ => None,
        })?;
        let flag = |k: &str| (number(c, k) == Some(1)) as u8;
        let baby = if flag("IsBaby") == 1 { crate::mobs::GROW } else { 0 };
        let tail = format!("{yaw} {health} {baby} 0 {} {} {} - {} 0 kept", flag("Sitting"), number(c, "Color").unwrap_or(0).clamp(0, 15), flag("Sheared"), flag("Saddled"));
        self.mobs.push((id.to_vec(), dim, (x, y, z), kind.identifier().into(), tail));
        Some(())
    }
}

/// The chunk being read in each dimension, and whether vanilla finished generating it.
type Open = [Option<(Column, bool)>; 3];

/// A chunk exists once it has blocks, biomes or a state; mobs alone don't make one.
fn chunk(open: &mut Open, dim: u8) -> &mut (Column, bool) {
    open[dim as usize].get_or_insert_with(|| (Column::new(dim), true))
}

/// A chunk key's (dimension, kind of record, sub-chunk index); `None` for everything else.
fn chunk_key(k: &[u8]) -> Option<(u8, u8, i8)> {
    let (dim, rest) = match k.len() {
        9 | 10 => (0, &k[8..]),
        13 | 14 => (u8::try_from(i32::from_le_bytes(k[8..12].try_into().ok()?)).ok().filter(|d| (1..=2).contains(d))?, &k[12..]),
        _ => return None,
    };
    match rest {
        [0x2f, i] => Some((dim, 0x2f, *i as i8)),
        [t @ (0x2b..=0x41 | 0x76)] => Some((dim, *t, 0)),
        _ => None,
    }
}

fn copy_db(from: &Path, to: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_dir_all(to); // left by an import that was cut short
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        if e.file_type()?.is_file() && e.file_name() != "LOCK" {
            std::fs::copy(e.path(), to.join(e.file_name()))?;
        }
    }
    Ok(())
}

fn unpack(file: &Path, to: &Path) -> std::io::Result<()> {
    let mut zip = zip::ZipArchive::new(File::open(file)?).map_err(Error::other)?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(Error::other)?;
        // enclosed_name refuses paths that would leave the folder.
        let Some(name) = f.enclosed_name().filter(|_| !f.is_dir()) else { continue };
        let out = to.join(name);
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::io::copy(&mut f, &mut File::create(out)?)?;
    }
    Ok(())
}

/// The generator for chunks the vanilla world doesn't have, from its level.dat.
fn new_world(level: &Nbt) -> crate::world::World {
    let Some(Tag::Long(seed)) = get(level, "RandomSeed") else { return crate::world::World::vanilla(0) };
    if number(level, "Generator") != Some(2) {
        return crate::world::World::vanilla(*seed as u64);
    }
    let layers = text(level, "FlatWorldLayers").and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok()).and_then(|v| {
        // Flat worlds from before 1.18 start at y 0.
        let mut out = if v["world_version"] == "version.post_1_18" { vec![] } else { vec![AIR; 64] };
        for l in v["block_layers"].as_array()? {
            let id = block_id(l["block_name"].as_str()?, &[])?;
            out.extend(std::iter::repeat_n(id, l["count"].as_u64().unwrap_or(1).min(384) as usize));
        }
        out.truncate(384);
        Some(out)
    });
    crate::world::World::flat(layers.unwrap_or_else(|| crate::world::DEFAULT_LAYERS.to_vec()))
}

/// Imports the vanilla world in `level_dir`, if there is one that hasn't been yet.
pub async fn run(level_dir: &Path) -> std::io::Result<bool> {
    let db = level_dir.join("db");
    if level_dir.join("world.dat").exists() {
        return Ok(false);
    }
    let packed = level_dir.with_file_name(format!("{}.mcworld", level_dir.file_name().unwrap_or_default().to_string_lossy()));
    if !db.is_dir() && packed.is_file() {
        println!("Unpacking {}...", packed.display());
        unpack(&packed, level_dir)?;
    }
    if !db.is_dir() {
        return Ok(false);
    }
    let started = std::time::Instant::now();
    println!("Importing the vanilla world in {}. The original in db/ stays as it is.", level_dir.display());
    let level = ["level.dat", "level.dat_old"]
        .iter()
        .find_map(|f| compound(&mut std::fs::read(level_dir.join(f)).ok()?.get(8..)?))
        .ok_or_else(|| Error::new(ErrorKind::InvalidData, "level.dat is missing or damaged"))?;
    let copy = level_dir.join("db-import.tmp");
    let done = match copy_db(&db, &copy) {
        Ok(()) => convert(level_dir, &copy, &level).await,
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_dir_all(&copy);
    let (chunks, old, extras, blocks) = done?;
    println!(
        "Imported {chunks} chunks, {} containers, {} signs and {} mobs in {:.0} s.",
        extras.containers.len(), extras.signs.len(), extras.mobs.len(), started.elapsed().as_secs_f32()
    );
    if old > 0 {
        println!("{old} chunk sections are damaged or older than Minecraft 1.2.13 and were left out.");
    }
    for (what, m) in [("Blocks", &blocks.missing), ("Items and mobs", &extras.missing)] {
        if !m.is_empty() {
            let mut names: Vec<_> = m.iter().collect();
            names.sort_by_key(|(n, c)| (std::cmp::Reverse(**c), n.as_str()));
            let names: Vec<_> = names.into_iter().take(20).map(|(n, _)| n.as_str()).collect();
            println!("{what} Rusted doesn't know: {}", names.join(", "));
        }
    }
    Ok(true)
}

async fn convert(level_dir: &Path, db: &Path, level: &Nbt) -> std::io::Result<(usize, usize, Extras, Blocks)> {
    use leveldb_tokio::compressor::{RawDeflateCompressor, ZlibCompressor};
    let options = leveldb_tokio::Options::default().register_compressor(ZlibCompressor::new(1)).compressor(RawDeflateCompressor::new(1));
    let db = leveldb_tokio::Db::open(db, options).await.map_err(|e| Error::other(e.to_string()))?;
    let part = level_dir.join("imported.dat.tmp");
    let mut out = std::io::BufWriter::new(File::create(&part)?);
    out.write_all(MAGIC)?;
    let mut offset = MAGIC.len() as u64;
    let mut index: Vec<(Key, u64, u32)> = vec![];
    let (mut blocks, mut extras, mut old) = (Blocks::default(), Extras::default(), 0);
    // Actor id -> the dimension its chunk is in.
    let mut dims: HashMap<Vec<u8>, u8> = HashMap::new();

    // A chunk's records sit next to each other: they start with its x and z.
    let mut at = Vec::new();
    let mut open: Open = [None, None, None];
    let mut close = |at: &[u8], open: &mut Open| -> std::io::Result<()> {
        for (dim, slot) in open.iter_mut().enumerate() {
            if let Some((c, true)) = slot.take() {
                let mut a = at;
                let (Some(cx), Some(cz)) = (int(&mut a), int(&mut a)) else { continue };
                let bytes = c.to_bytes();
                out.write_all(&bytes)?;
                index.push(((dim as u8, cx, cz), offset, bytes.len() as u32));
                offset += bytes.len() as u64;
                if index.len().is_multiple_of(5000) {
                    println!("  {} chunks...", index.len());
                }
            }
        }
        Ok(())
    };
    let mut records = db.iter();
    while let Some(record) = records.next().await {
        let (key, value) = record.map_err(|e| Error::other(e.to_string()))?;
        let k: &[u8] = &key;
        let mut v: &[u8] = &value;
        if let Some(id) = k.strip_prefix(b"actorprefix") {
            if let Some(c) = compound(&mut v) {
                extras.actor(id, 0, &c);
            }
            continue;
        }
        if let Some(chunk) = k.strip_prefix(b"digp") {
            let dim = chunk.get(8).map_or(0, |d| *d);
            dims.extend(v.chunks_exact(8).map(|id| (id.to_vec(), dim)));
            continue;
        }
        let Some((dim, kind, sub)) = chunk_key(k) else { continue };
        if at != k[..8] {
            close(&at, &mut open)?;
            at = k[..8].to_vec();
        }
        let (min_y, count) = shape(dim);
        match kind {
            0x2f => match (blocks.sub_chunk(v), usize::try_from(sub as i32 - (min_y >> 4))) {
                (Some((b, wet)), Ok(s)) if s < count => {
                    let c = &mut chunk(&mut open, dim).0;
                    (c.blocks[s], c.wet[s]) = (b, wet);
                }
                (None, _) => old += 1,
                _ => {}
            },
            0x2b => {
                let b = &mut v.get(512..).unwrap_or(&[]);
                let mut all: Vec<Storage> = vec![];
                while all.len() < count && !b.is_empty() {
                    match Storage::from_disk(b, int) {
                        Some(Some(s)) => all.push(s),
                        // same as the one below
                        Some(None) if !all.is_empty() => {
                            let l = &all[all.len() - 1];
                            all.push(Storage { bits: l.bits, words: l.words.clone(), palette: l.palette.clone() });
                        }
                        _ => break,
                    }
                }
                chunk(&mut open, dim).0.biomes = all;
            }
            // Before 1.18: one biome byte a column, for every height.
            0x2d => {
                if let Some(ids) = v.get(512..768) {
                    let mut words = vec![0u32; word_count(8)];
                    for i in 0..4096usize {
                        words[i / 4] |= (ids[(i >> 4 & 15) << 4 | i >> 8] as u32) << (i % 4 * 8);
                    }
                    chunk(&mut open, dim).0.biomes = vec![Storage { bits: 8, words, palette: (0..256).collect() }];
                }
            }
            0x31 => {
                while let Some(c) = compound(&mut v) {
                    extras.block_entity(dim, &c);
                }
            }
            0x32 => {
                while let Some(c) = compound(&mut v) {
                    extras.actor(&[], dim, &c);
                }
            }
            // 2 is done; chunks vanilla only started on are generated here instead.
            0x36 if int(&mut v).is_some_and(|s| s < 2) => chunk(&mut open, dim).1 = false,
            _ => {}
        }
    }
    close(&at, &mut open)?;
    drop(records);
    db.close().await.map_err(|e| Error::other(e.to_string()))?;
    if index.is_empty() {
        return Err(Error::new(ErrorKind::InvalidData, "no chunks found in db/"));
    }

    // What stood in chunks that weren't imported stays behind with them.
    let known: std::collections::HashSet<Key> = index.iter().map(|i| i.0).collect();
    extras.keep(|x, y, z| known.contains(&(crate::dims::of(y), x >> 4, z >> 4)));
    // Mobs no chunk lists are leftovers vanilla never loads.
    extras.mobs.retain(|m| m.0.is_empty() || dims.contains_key(&m.0));
    for m in &mut extras.mobs {
        m.1 = dims.get(&m.0).copied().unwrap_or(m.1);
    }
    extras.mobs.retain(|m| known.contains(&(m.1, m.2.0.floor() as i32 >> 4, m.2.2.floor() as i32 >> 4)));

    let mut tail = vec![];
    for ((dim, x, z), at, len) in &index {
        for v in [*dim as i32, *x, *z] {
            tail.extend(v.to_le_bytes());
        }
        tail.extend(at.to_le_bytes());
        tail.extend(len.to_le_bytes());
    }
    for ((x, y, z), mob) in &extras.spawners {
        for v in [*x, *y, *z, mob.len() as i32] {
            tail.extend(v.to_le_bytes());
        }
        tail.extend(mob.as_bytes());
    }
    tail.extend((index.len() as i32).to_le_bytes());
    tail.extend((extras.spawners.len() as i32).to_le_bytes());
    tail.extend(offset.to_le_bytes());
    out.write_all(&tail)?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    std::fs::rename(&part, level_dir.join(FILE))?;

    // world.dat goes last: until it's there, the next start imports again from scratch.
    let mut world = new_world(level);
    world.imported = Some(Arc::new(Imported::open(&level_dir.join(FILE))?));
    for ((x, y, z), kind) in &extras.skulls {
        let b = world.get(*x, *y, *z);
        if crate::blocks::entry(b).is_some_and(|e| e.name == "minecraft:skeleton_skull") {
            world.set(*x, *y, *z, crate::blocks::rename(b, kind));
        }
    }
    let containers = crate::containers::Containers::default();
    for (at, slots) in &extras.containers {
        if crate::containers::kind(world.get(at.0, at.1, at.2)).is_some_and(|k| !crate::containers::ui_only(k)) {
            containers.put(*at, slots.clone());
        }
    }
    containers.save_if_dirty(&level_dir.join("containers.dat"))?;
    for (at, item, turn) in &extras.frames {
        crate::frames::put(*at, item.clone());
        for _ in 0..*turn {
            crate::frames::rotate(*at);
        }
    }
    crate::frames::save_if_dirty(&level_dir.join("frames.dat"))?;
    extras.beds.iter().for_each(|&(at, color)| crate::beds::set(at, color));
    crate::beds::save_if_dirty(&level_dir.join("beds.dat"))?;
    crate::signs::import(&level_dir.join("signs.txt"), &extras.signs)?;

    let mut mobs = String::new();
    for (_, dim, p, kind, tail) in &extras.mobs {
        mobs += &format!("m {kind} {} {} {} {tail}\n", p.0, p.1 + crate::dims::base(*dim) as f32, p.2);
    }
    // These chunks already got their animals.
    for ((_, x, z), ..) in index.iter().filter(|i| i.0.0 == crate::dims::OVERWORLD) {
        mobs += &format!("c {x} {z}\n");
    }
    crate::saves::write_atomic(level_dir.join("mobs.txt"), mobs)?;

    if let (Some(x), Some(y), Some(z)) = (number(level, "SpawnX"), number(level, "SpawnY"), number(level, "SpawnZ")) {
        // 32767 means "on the ground there".
        let solid = |y: i32| crate::overworld::feature::blocks::is_solid(world.get(x, y, z));
        let y = if (-64..320).contains(&y) { y } else { (-64..320).rev().find(|&y| solid(y)).map_or(64, |y| y + 1) };
        crate::saves::write_atomic(level_dir.join("spawnpoints.txt"), format!("* {} {} {}\n", x as f32 + 0.5, y as f32 + 1.62, z as f32 + 0.5))?;
    }
    world.touch();
    world.save_if_dirty(&level_dir.join("world.dat"))?;
    Ok((index.len(), old, extras, blocks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::itemdata::root;

    fn nbt(v: Vec<(&str, Tag)>) -> Vec<(String, Tag)> {
        v.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
    }

    fn block(name: &str, states: Vec<(&str, Tag)>) -> Vec<u8> {
        root(nbt(vec![("name", Tag::String(name.into())), ("states", Tag::Compound(nbt(states))), ("version", Tag::Int(1))]))
    }

    /// Every block is palette entry 0, except (1, 2, 3) which is entry 1.
    fn storage(entries: &[Vec<u8>]) -> Vec<u8> {
        let mut words = [0u32; 128];
        let i = 1 << 8 | 3 << 4 | 2;
        words[i / 32] |= 1 << (i % 32);
        let mut b = vec![1 << 1];
        words.iter().for_each(|w| b.extend(w.to_le_bytes()));
        b.extend((entries.len() as i32).to_le_bytes());
        b.extend(entries.concat());
        b
    }

    fn key(x: i32, z: i32, dim: Option<i32>, tail: &[u8]) -> Vec<u8> {
        let mut k = [x.to_le_bytes(), z.to_le_bytes()].concat();
        k.extend(dim.iter().flat_map(|d| d.to_le_bytes()));
        k.extend(tail);
        k
    }

    #[test]
    fn a_vanilla_world_comes_over() {
        crate::blocks::init();
        let dir = std::env::temp_dir().join(format!("rusted_import_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let level = root(nbt(vec![("RandomSeed", Tag::Long(77)), ("SpawnX", Tag::Int(4)), ("SpawnY", Tag::Int(32767)), ("SpawnZ", Tag::Int(5))]));
        std::fs::write(dir.join("level.dat"), [vec![0; 8], level].concat()).unwrap();

        let air = || block("minecraft:air", vec![]);
        // Chunk (-1, 2), section y -16..-1: old planks and a waterlogged old-style slab.
        let mut section = vec![9, 2, 0xff];
        section.extend(storage(&[
            block("minecraft:planks", vec![("wood_type", Tag::String("spruce".into()))]),
            block("minecraft:stone_block_slab3", vec![("stone_slab_type_3", Tag::String("polished_granite".into())), ("top_slot_bit", Tag::Byte(1))]),
        ]));
        section.extend(storage(&[air(), block("minecraft:water", vec![("liquid_depth", Tag::Int(0))])]));
        let mut nether = vec![8, 1];
        nether.extend(storage(&[block("minecraft:netherrack", vec![]), block("minecraft:chest", vec![("facing_direction", Tag::Int(4))])]));
        let gem = Tag::Compound(nbt(vec![("Name", Tag::String("minecraft:diamond".into())), ("Count", Tag::Byte(5)), ("Damage", Tag::Short(0)), ("Slot", Tag::Byte(26))]));
        let at = |x: i32, y: i32, z: i32| vec![("x", Tag::Int(x)), ("y", Tag::Int(y)), ("z", Tag::Int(z))];
        let chest = root(nbt([vec![("id", Tag::String("Chest".into())), ("Items", Tag::List(10, vec![gem]))], at(1, 18, 3)].concat()));
        let sign = root(nbt([vec![("id", Tag::String("Sign".into())), ("Text", Tag::String("hi".into()))], at(-15, -14, 35)].concat()));
        let pig = root(nbt(vec![
            ("identifier", Tag::String("minecraft:pig".into())),
            ("Pos", Tag::List(5, vec![Tag::Float(2.5), Tag::Float(20.0), Tag::Float(2.5)])),
            ("Attributes", Tag::List(10, vec![Tag::Compound(nbt(vec![("Name", Tag::String("minecraft:health".into())), ("Current", Tag::Float(7.0))]))])),
        ]));
        let records = [
            (key(-1, 2, None, &[0x2f, 0xff]), section.clone()),
            (key(-1, 2, None, &[0x31]), sign),
            (key(-1, 2, None, &[0x36]), 2i32.to_le_bytes().to_vec()),
            (key(0, 0, Some(1), &[0x2f, 1]), nether),
            (key(0, 0, Some(1), &[0x31]), chest),
            // Vanilla never finished this one.
            (key(9, 9, None, &[0x2f, 0xff]), section),
            (key(9, 9, None, &[0x36]), 1i32.to_le_bytes().to_vec()),
            (b"actorprefix12345678".to_vec(), pig.clone()),
            (b"actorprefixleftover".to_vec(), pig), // no chunk lists it
            (key(0, 0, Some(1), &[]).into_iter().fold(b"digp".to_vec(), |mut k, b| { k.push(b); k }), b"12345678".to_vec()),
        ];
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let db = leveldb_tokio::Db::open(dir.join("db"), leveldb_tokio::Options::default().create_if_missing(true)).await.unwrap();
            for (k, v) in &records {
                db.put(k, v).await.unwrap();
            }
            db.close().await.unwrap();
            assert!(run(&dir).await.unwrap());
            assert!(!run(&dir).await.unwrap(), "only once");
        });

        let load = || crate::world::World::load(&dir.join("world.dat"), || unreachable!()).unwrap();
        let w = load();
        let name = |w: &crate::world::World, x, y, z| crate::blocks::entry(w.get(x, y, z)).unwrap().name.clone();
        assert_eq!(w.seed(), 77);
        assert_eq!(name(&w, -16, -16, 32), "minecraft:spruce_planks");
        assert_eq!(name(&w, -15, -14, 35), "minecraft:polished_granite_slab");
        assert_eq!(crate::blocks::state(w.get(-15, -14, 35), "minecraft:vertical_half"), Some(&State::Str("top".into())));
        assert!(w.waterlogged(-15, -14, 35) && !w.waterlogged(-16, -14, 35));
        assert_eq!(w.get(-16, 0, 32), AIR);
        assert_eq!(name(&w, 0, 1016, 0), "minecraft:netherrack");
        assert_eq!(crate::blocks::state(w.get(1, 1018, 3), "minecraft:cardinal_direction"), Some(&State::Str("west".into())));
        assert!(w.imported.as_ref().unwrap().column(0, 9, 9).is_none(), "unfinished chunks are generated");
        // The chest's items, the sign and the pig, in the right dimension.
        let c = crate::containers::Containers::load(&dir.join("containers.dat")).unwrap();
        let slots = c.get((1, 1018, 3));
        assert_eq!(slots[26].as_ref().map(|s| s.count), Some(5));
        assert_eq!(std::fs::read_to_string(dir.join("signs.txt")).unwrap(), "-15 -14 35\thi\t\n");
        let mobs = std::fs::read_to_string(dir.join("mobs.txt")).unwrap();
        assert!(mobs.starts_with("m minecraft:pig 2.5 1020 2.5 0 7 0 0 0 0 0 - 0 0 kept\n") && mobs.contains("c -1 2\n"), "{mobs}");
        assert_eq!(mobs.matches("minecraft:pig").count(), 1);

        // Edits sit on top, and draining the terrain's own water survives a save.
        w.set(-16, -16, 32, AIR);
        w.set_water(-15, -14, 35, false);
        w.save_if_dirty(&dir.join("world.dat")).unwrap();
        let w = load();
        assert_eq!(w.get(-16, -16, 32), AIR);
        assert_eq!(name(&w, -15, -14, 35), "minecraft:polished_granite_slab");
        assert!(!w.waterlogged(-15, -14, 35));
        w.set_water(-15, -14, 35, true);
        assert!(w.waterlogged(-15, -14, 35));
        assert_eq!(w.chunk_payload(-1, 2).1, 24);
        drop(w);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_block_names_are_translated() {
        crate::blocks::init();
        let s = |v: &str| State::Str(v.into());
        for (old, states, new) in [
            ("grass", vec![], "grass_block"),
            ("stone", vec![("stone_type", s("andesite_smooth"))], "polished_andesite"),
            ("log2", vec![("new_log_type", s("dark_oak"))], "dark_oak_log"),
            ("wool", vec![("color", s("silver"))], "light_gray_wool"),
            ("concretePowder", vec![("color", s("red"))], "red_concrete_powder"),
            ("stonebrick", vec![("stone_brick_type", s("default"))], "stone_bricks"),
            ("double_stone_block_slab", vec![("stone_slab_type", s("brick"))], "brick_double_slab"),
            ("cobblestone_wall", vec![("wall_block_type", s("end_brick"))], "end_stone_brick_wall"),
            ("red_flower", vec![("flower_type", s("tulip_pink"))], "pink_tulip"),
            ("coral_fan_hang2", vec![("coral_hang_type_bit", State::Bool(true)), ("dead_bit", State::Bool(true))], "dead_fire_coral_wall_fan"),
            ("monster_egg", vec![("monster_egg_stone_type", s("mossy_stone_brick"))], "infested_mossy_stone_bricks"),
            ("oak_stairs", vec![("weirdo_direction", State::Int(2))], "oak_stairs"),
        ] {
            let states: Vec<(String, State)> = states.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
            let id = block_id(&format!("minecraft:{old}"), &states).unwrap_or_else(|| panic!("{old} is unknown"));
            assert_eq!(crate::blocks::entry(id).unwrap().name, format!("minecraft:{new}"));
        }
        assert_eq!(block_id("someaddon:thing", &[]), None);
    }
}
