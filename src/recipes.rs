//! Crafting and smelting results, read from the vanilla CraftingData we replay on join
//! so the recipe book always matches the server.

use std::collections::HashMap;
use std::sync::OnceLock;

use bedrock::protocol::v2168::types::NetworkItemStackDescriptorV2;

pub struct Recipes {
    /// recipe net id -> first output (item, count)
    crafting: HashMap<u32, (NetworkItemStackDescriptorV2, i8)>,
    /// Furnace table, input id -> output. 1.26 doesn't send furnace recipes so these are
    /// our own list of the common ones.
    furnace: HashMap<i16, (NetworkItemStackDescriptorV2, i8)>,
    /// (potion id, aux, reagent id) -> (potion id, aux)
    potion_mixes: HashMap<(i32, i32, i32), (i32, i32)>,
    /// (potion id, reagent id) -> potion id, for splash/lingering
    container_mixes: HashMap<(i32, i32), i32>,
    /// smithing transform recipes (netherite) by net id -> result
    pub smithing: HashMap<u32, NetworkItemStackDescriptorV2>,
    /// armor trim recipe net ids
    pub trims: std::collections::HashSet<u32>,
    /// Crafting table recipes with their inputs, for crafters and to check players' crafting.
    grid: Vec<GridRecipe>,
    /// Every other recipe's inputs by net id, and whether it's a stonecutter one.
    other: HashMap<u32, (Vec<Input>, bool)>,
    /// Every output of recipes that make several things (a cake also gives its buckets back).
    several: HashMap<u32, Vec<(NetworkItemStackDescriptorV2, i8)>>,
    /// Smithing transforms' template, base and addition by net id.
    smithing_needs: HashMap<u32, [Input; 3]>,
}

/// One input slot: an item (with aux, `None` = any), a tag like `minecraft:planks`, or empty.
#[derive(Clone, Debug, PartialEq)]
enum Input {
    Empty,
    Item(String, Option<i16>),
    Tag(String),
}

struct GridRecipe {
    /// The id the client crafts it by.
    id: u32,
    /// `Some((w, h))` for shaped recipes, inputs row by row; `None` for shapeless.
    shape: Option<(usize, usize)>,
    inputs: Vec<Input>,
    out: (NetworkItemStackDescriptorV2, i8),
}

fn input(i: &bedrock::protocol::v2168::types::CraftingRecipeIngredient) -> Input {
    use bedrock::protocol::v2168::types::CraftingItemDescriptor as D;
    match &i.descriptor {
        D::Name { item_id, aux_value } => Input::Item(item_id.clone(), (*aux_value != 0x7fff && *aux_value != -1).then_some(*aux_value as i16)),
        D::ItemTag { item_tag } => Input::Tag(item_tag.clone()),
        _ => Input::Empty,
    }
}

const WOODS: [&str; 12] = ["oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "bamboo", "crimson", "warped", "pale_oak"];

/// Whether `name` is in item tag `tag`.
// shortcut: Rusted doesn't load Bedrock's item tag lists, so tags match by name
// (`minecraft:planks` -> anything ending in `_planks`); load the real tag data if a recipe misses.
fn in_tag(tag: &str, name: &str) -> bool {
    let t = tag.trim_start_matches("minecraft:");
    let n = name.trim_start_matches("minecraft:");
    match t {
        "planks" => n.ends_with("_planks"),
        "logs" | "logs_that_burn" => n.ends_with("_log") || n.ends_with("_wood") || n.ends_with("_stem") || n.ends_with("_hyphae"),
        "wool" => n.ends_with("_wool"),
        "coals" => n == "coal" || n == "charcoal",
        "stone_tool_materials" | "stone_crafting_materials" => matches!(n, "cobblestone" | "blackstone" | "cobbled_deepslate"),
        "wooden_slabs" => n.strip_suffix("_slab").is_some_and(|w| WOODS.contains(&w) || w == "bamboo_mosaic"),
        "egg" => matches!(n, "egg" | "brown_egg" | "blue_egg"),
        "metal_nuggets" => matches!(n, "iron_nugget" | "gold_nugget" | "copper_nugget"),
        "mushrooms_for_stew" => matches!(n, "red_mushroom" | "brown_mushroom"),
        "soul_fire_base_blocks" => matches!(n, "soul_sand" | "soul_soil"),
        _ => n == t || n.ends_with(&format!("_{}", t.trim_end_matches('s'))),
    }
}

impl GridRecipe {
    fn fits(&self, grid: &[Option<(&str, i16)>; 9]) -> bool {
        let filled: Vec<usize> = (0..9).filter(|&i| grid[i].is_some()).collect();
        let (Some(&first), Some(&last)) = (filled.first(), filled.last()) else { return false };
        let x0 = filled.iter().map(|i| i % 3).min().unwrap_or(0);
        let x1 = filled.iter().map(|i| i % 3).max().unwrap_or(0);
        let (y0, y1) = (first / 3, last / 3);
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        let cell = |x: usize, y: usize| grid[(y0 + y) * 3 + x0 + x];
        match self.shape {
            Some((rw, rh)) if self.inputs.len() == rw * rh => {
                // Some recipes come padded with empty rows or columns: compare their used part.
                let used: Vec<usize> = (0..rw * rh).filter(|&i| self.inputs[i] != Input::Empty).collect();
                let rx0 = used.iter().map(|i| i % rw).min().unwrap_or(0);
                let rx1 = used.iter().map(|i| i % rw).max().unwrap_or(0);
                let ry0 = used.first().map_or(0, |i| i / rw);
                let ry1 = used.last().map_or(0, |i| i / rw);
                if (rx1 - rx0 + 1, ry1 - ry0 + 1) != (w, h) {
                    return false;
                }
                let want = |x: usize, y: usize| &self.inputs[(ry0 + y) * rw + rx0 + x];
                let fits = |mirror: bool| (0..h).all(|y| (0..w).all(|x| want(if mirror { w - 1 - x } else { x }, y).matches(cell(x, y))));
                fits(false) || fits(true)
            }
            Some(_) => false,
            None => {
                let mut left: Vec<Option<(&str, i16)>> = filled.iter().map(|&i| grid[i]).collect();
                let wanted: Vec<&Input> = self.inputs.iter().filter(|i| **i != Input::Empty).collect();
                wanted.len() == left.len()
                    && wanted.iter().all(|want| match left.iter().position(|s| want.matches(*s)) {
                        Some(i) => {
                            left.swap_remove(i);
                            true
                        }
                        None => false,
                    })
            }
        }
    }
}

impl Input {
    fn matches(&self, slot: Option<(&str, i16)>) -> bool {
        match (self, slot) {
            (Input::Empty, None) => true,
            (Input::Item(want, aux), Some((name, a))) => want == name && aux.is_none_or(|x| x == a),
            (Input::Tag(tag), Some((name, _))) => in_tag(tag, name),
            _ => false,
        }
    }
}

fn to_stack(d: &bedrock::protocol::v2168::types::NetworkItemInstanceDescriptor) -> (NetworkItemStackDescriptorV2, i8) {
    let item = NetworkItemStackDescriptorV2 {
        id: d.id as i16,
        stack_size: 1,
        aux_value: if d.aux_value == 0x7fff { 0 } else { d.aux_value },
        net_id: None,
        block_runtime_id: d.block_runtime_id as u32,
        user_data_buffer: vec![0; 10],
    };
    (item, d.stack_size.max(1) as i8)
}

pub fn get() -> &'static Recipes {
    static R: OnceLock<Recipes> = OnceLock::new();
    R.get_or_init(|| {
        let mut r = Recipes { crafting: HashMap::new(), furnace: HashMap::new(), potion_mixes: HashMap::new(), container_mixes: HashMap::new(), smithing: HashMap::new(), trims: Default::default(), grid: vec![], other: HashMap::new(), several: HashMap::new(), smithing_needs: HashMap::new() };
        let batch = crate::vanilla::batches().nth(8).expect("crafting data frame");
        let decoded = bedrock::network::codec::decode_packets_each::<crate::Protocol>(
            batch, None, None, usize::MAX, bedrock::network::codec::UnreadBytes::Warn,
        );
        let Some(crate::Protocol::CraftingDataPacket(p)) = decoded.ok().and_then(|mut d| d.pop()).and_then(|(_, p)| p.ok()) else {
            println!("recipes: could not read the vanilla crafting data");
            return r;
        };
        for t in &p.smithing_transform_recipes {
            r.smithing.insert(t.network_id, to_stack(&t.result).0);
            r.smithing_needs.insert(t.network_id, [input(&t.template_ingredient), input(&t.base_ingredient), input(&t.addition_ingredient)]);
        }
        for t in &p.smithing_trim_recipes {
            r.trims.insert(t.network_id);
        }
        for m in &p.potion_mixes {
            r.potion_mixes.insert((m.input_potion_id, m.input_item_aux, m.reagent_item_id), (m.output_potion_id, m.output_item_aux));
        }
        for m in &p.container_mixes {
            r.container_mixes.insert((m.input_item_id, m.reagent_item_id), m.output_item_id);
        }
        for s in p.shaped_recipes.iter().chain(&p.shaped_chemistry_recipes) {
            if let Some(out) = s.production_list.first() {
                r.crafting.insert(s.network_id, to_stack(out));
                if s.production_list.len() > 1 {
                    r.several.insert(s.network_id, s.production_list.iter().map(to_stack).collect());
                }
                if s.recipe_tag == "crafting_table" && s.width >= 1 && s.height >= 1 {
                    let shape = Some((s.width as usize, s.height as usize));
                    r.grid.push(GridRecipe { id: s.network_id, shape, inputs: s.ingredients.iter().map(input).collect(), out: to_stack(out) });
                } else {
                    r.other.insert(s.network_id, (s.ingredients.iter().map(input).collect(), s.recipe_tag == "stonecutter"));
                }
            }
        }
        for s in p.shapeless_recipes.iter().chain(&p.shapeless_chemistry_recipes).chain(&p.user_data_shapeless_recipes) {
            if let Some(out) = s.production_list.first() {
                r.crafting.insert(s.network_id, to_stack(out));
                if s.production_list.len() > 1 {
                    r.several.insert(s.network_id, s.production_list.iter().map(to_stack).collect());
                }
                if s.recipe_tag == "crafting_table" {
                    r.grid.push(GridRecipe { id: s.network_id, shape: None, inputs: s.ingredient_list.iter().map(input).collect(), out: to_stack(out) });
                } else {
                    r.other.insert(s.network_id, (s.ingredient_list.iter().map(input).collect(), s.recipe_tag == "stonecutter"));
                }
            }
        }
        for (from, to) in SMELTING {
            for from in from.split('|') {
                if let (Some(a), Some(b)) = (crate::items::item_by_name(&format!("minecraft:{from}")), crate::items::item_by_name(&format!("minecraft:{to}"))) {
                    r.furnace.insert(a.id, (b, 1));
                }
            }
        }
        r
    })
}

impl Recipes {
    /// What a 3x3 grid (row by row: item name and aux) crafts, for crafters. Shaped recipes
    /// may sit anywhere in the grid and match mirrored too.
    pub fn craft_grid(&self, grid: &[Option<(&str, i16)>; 9]) -> Option<(NetworkItemStackDescriptorV2, i8)> {
        self.grid.iter().find(|r| r.fits(grid)).map(|r| r.out.clone())
    }

    /// A crafting-table recipe's id by what it makes (tests).
    #[cfg(test)]
    pub fn grid_id_for(&self, out: &str) -> Option<u32> {
        self.grid.iter().find(|g| crate::items::name_of(g.out.0.id) == Some(out)).map(|g| g.id)
    }

    /// Whether the grid holds what crafting-table recipe `id` needs (anti-cheat). None when
    /// `id` isn't one (stonecutter, special recipes), which other checks cover.
    pub fn grid_holds(&self, id: u32, grid: &[Option<(&str, i16)>; 9]) -> Option<bool> {
        let mut same = self.grid.iter().filter(|r| r.id == id).peekable();
        same.peek()?;
        Some(same.any(|r| r.fits(grid)))
    }

    /// Whether `used` (item, aux, count) holds everything recipe `id` needs, `times` over. For
    /// crafts taken straight from the inventory (the recipe book), where there's no grid to look at.
    pub fn covers(&self, id: u32, times: i32, used: &[(String, i16, i32)]) -> bool {
        let Some(inputs) = self.grid.iter().find(|r| r.id == id).map(|r| &r.inputs).or_else(|| self.other.get(&id).map(|o| &o.0)) else { return false };
        let mut left = used.to_vec();
        // Exact items first, so a tag doesn't use up something only one input accepts.
        let (exact, tags): (Vec<&Input>, Vec<&Input>) = inputs.iter().filter(|i| **i != Input::Empty).partition(|i| matches!(i, Input::Item(..)));
        exact.into_iter().chain(tags).all(|want| {
            let mut need = times;
            for (name, aux, n) in left.iter_mut().filter(|(name, aux, _)| want.matches(Some((name.as_str(), *aux)))) {
                let _ = (&name, &aux);
                let k = need.min(*n);
                *n -= k;
                need -= k;
            }
            need == 0
        })
    }

    /// The stonecutter recipe `id` cuts `item`. None when `id` isn't a stonecutter recipe.
    pub fn cuts(&self, id: u32, item: Option<(&str, i16)>) -> Option<bool> {
        let (inputs, cutter) = self.other.get(&id)?;
        cutter.then(|| item.is_some() && inputs.iter().any(|i| i.matches(item)))
    }

    /// Everything recipe `id` makes, when that's more than one thing.
    pub fn several(&self, id: u32) -> Option<&Vec<(NetworkItemStackDescriptorV2, i8)>> {
        self.several.get(&id)
    }

    /// Whether these three items are what smithing recipe `id` (an upgrade or a trim) takes.
    pub fn smiths(&self, id: u32, template: Option<(&str, i16)>, base: Option<(&str, i16)>, addition: Option<(&str, i16)>) -> bool {
        if let Some([t, b, a]) = self.smithing_needs.get(&id) {
            return t.matches(template) && b.matches(base) && a.matches(addition);
        }
        let short = |i: Option<(&str, i16)>| i.map_or(String::new(), |i| i.0.trim_start_matches("minecraft:").to_string());
        let (t, b, a) = (short(template), short(base), short(addition));
        self.trims.contains(&id)
            && t.ends_with("_armor_trim_smithing_template")
            && ["_helmet", "_chestplate", "_leggings", "_boots"].iter().any(|s| b.ends_with(s))
            && matches!(a.as_str(), "iron_ingot" | "copper_ingot" | "gold_ingot" | "lapis_lazuli" | "emerald" | "diamond" | "netherite_ingot" | "redstone" | "amethyst_shard" | "quartz" | "resin_brick")
    }

    /// Brewing result (PNX BrewingRecipe / ContainerRecipe).
    pub fn brewed(&self, potion: &NetworkItemStackDescriptorV2, reagent: i16) -> Option<NetworkItemStackDescriptorV2> {
        let (id, aux, r) = (potion.id as i32, potion.aux_value as i32, reagent as i32);
        if let Some(&(oid, oaux)) = self.potion_mixes.get(&(id, aux, r)) {
            return Some(NetworkItemStackDescriptorV2 { id: oid as i16, aux_value: oaux as u32, ..potion.clone() });
        }
        self.container_mixes.get(&(id, r)).map(|&oid| NetworkItemStackDescriptorV2 { id: oid as i16, ..potion.clone() })
    }

    pub fn crafted(&self, network_id: u32) -> Option<(NetworkItemStackDescriptorV2, i8)> {
        self.crafting.get(&network_id).cloned()
    }

    pub fn smelted(&self, input: &NetworkItemStackDescriptorV2) -> Option<(NetworkItemStackDescriptorV2, i8)> {
        self.furnace.get(&input.id).cloned()
    }
}

/// inputs (|-separated) -> output
const SMELTING: &[(&str, &str)] = &[
    ("raw_iron|iron_ore|deepslate_iron_ore", "iron_ingot"),
    ("raw_gold|gold_ore|deepslate_gold_ore|nether_gold_ore", "gold_ingot"),
    ("raw_copper|copper_ore|deepslate_copper_ore", "copper_ingot"),
    ("coal_ore|deepslate_coal_ore", "coal"),
    ("diamond_ore|deepslate_diamond_ore", "diamond"),
    ("emerald_ore|deepslate_emerald_ore", "emerald"),
    ("lapis_ore|deepslate_lapis_ore", "lapis_lazuli"),
    ("redstone_ore|deepslate_redstone_ore", "redstone"),
    ("quartz_ore", "quartz"),
    ("ancient_debris", "netherite_scrap"),
    ("sand|red_sand", "glass"),
    ("cobblestone", "stone"),
    ("stone", "smooth_stone"),
    ("cobbled_deepslate", "deepslate"),
    ("sandstone", "smooth_sandstone"),
    ("red_sandstone", "smooth_red_sandstone"),
    ("quartz_block", "smooth_quartz"),
    ("clay_ball", "brick"),
    ("clay", "hardened_clay"),
    ("netherrack", "netherbrick"),
    ("stone_bricks", "cracked_stone_bricks"),
    ("oak_log|spruce_log|birch_log|jungle_log|acacia_log|dark_oak_log|mangrove_log|cherry_log|pale_oak_log|oak_wood|spruce_wood|birch_wood|jungle_wood|acacia_wood|dark_oak_wood", "charcoal"),
    ("beef", "cooked_beef"),
    ("porkchop", "cooked_porkchop"),
    ("chicken", "cooked_chicken"),
    ("mutton", "cooked_mutton"),
    ("rabbit", "cooked_rabbit"),
    ("cod", "cooked_cod"),
    ("salmon", "cooked_salmon"),
    ("potato", "baked_potato"),
    ("kelp", "dried_kelp"),
    ("cactus", "green_dye"),
    ("sea_pickle", "lime_dye"),
    ("wet_sponge", "sponge"),
    ("chorus_fruit", "popped_chorus_fruit"),
];

/// Fuel burn time in seconds, vanilla values.
pub fn fuel_secs(name: &str) -> Option<f32> {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    Some(match n {
        "lava_bucket" => 1000.0,
        "coal_block" => 800.0,
        "dried_kelp_block" => 200.0,
        "blaze_rod" => 120.0,
        "coal" | "charcoal" => 80.0,
        "stick" | "bamboo" => 5.0,
        n if n.ends_with("_log") || n.ends_with("_planks") || n.ends_with("_wood") || n.ends_with("_stem") || n.ends_with("_hyphae") => 15.0,
        n if n.starts_with("wooden_") || n.ends_with("_sapling") || n.ends_with("_slab") && n.contains("wood") => 10.0,
        "crafting_table" | "bookshelf" | "chest" | "trapped_chest" | "barrel" | "ladder" | "fence" | "jukebox" | "note_block" => 15.0,
        n if n.ends_with("_fence") || n.ends_with("_fence_gate") || n.ends_with("_stairs") && !n.contains("stone") => 15.0,
        n if n.ends_with("_wool") || n.ends_with("_carpet") => 5.0,
        _ => return None,
    })
}

pub const SMELT_SECS: f32 = 10.0;

/// Slots are 0 input, 1 fuel, 2 output. Updated lazily, `catch_up` runs the time since
/// it was last closed.
#[derive(Clone, Default, Debug)]
pub struct Furnace {
    /// fuel left in the current item
    pub burn_left: f32,
    /// progress on the current item
    pub progress: f32,
    /// total burn time of the current fuel, for the flame icon
    pub burn_total: f32,
    pub kind: Oven,
}

/// Smokers only do food and blast furnaces only ores/metal, both twice as fast.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Oven {
    #[default]
    Furnace,
    Smoker,
    Blast,
}

impl Oven {
    fn speed(self) -> f32 {
        if self == Oven::Furnace { 1.0 } else { 2.0 }
    }

    fn allows(self, input: &NetworkItemStackDescriptorV2, out: &NetworkItemStackDescriptorV2) -> bool {
        let (i, o) = (crate::items::name_of(input.id).unwrap_or(""), crate::items::name_of(out.id).unwrap_or(""));
        match self {
            Oven::Furnace => true,
            Oven::Smoker => crate::hunger::food(o).is_some(),
            Oven::Blast => o.ends_with("_ingot") || o.ends_with("_nugget") || i.contains("ore") || i.contains("raw_"),
        }
    }
}

impl Furnace {
    /// `secs` of smelting on [input, fuel, output, ...].
    pub fn catch_up(&mut self, slots: &mut [Option<crate::inventory::Stack>], mut secs: f32) {
        let recipes = get();
        while secs > 0.0 {
            let Some(input) = slots[0].clone() else { self.progress = 0.0; break };
            let Some((out, n)) = recipes.smelted(&input.item) else { break };
            if !self.kind.allows(&input.item, &out) {
                break;
            }
            let room = match &slots[2] {
                None => true,
                Some(o) => o.item.id == out.id && o.item.aux_value == out.aux_value && o.count + n <= crate::items::max_stack(out.id),
            };
            if !room {
                break;
            }
            if self.burn_left <= 0.0 {
                let fuel = slots[1].as_ref().and_then(|f| crate::items::name_of(f.item.id)).and_then(fuel_secs);
                let Some(f) = fuel else { break };
                self.burn_left = f / self.kind.speed();
                self.burn_total = self.burn_left;
                let fuel_name = slots[1].as_ref().and_then(|f| crate::items::name_of(f.item.id)).unwrap_or("");
                if fuel_name == "minecraft:lava_bucket" {
                    if let (Some(s), Some(b)) = (slots[1].as_mut(), crate::items::item_by_name("minecraft:bucket")) {
                        s.item = b; // the bucket stays behind
                    }
                } else {
                    take_one(&mut slots[1]);
                }
            }
            let step = secs.min(self.burn_left).min((SMELT_SECS - self.progress) / self.kind.speed());
            secs -= step;
            self.burn_left -= step;
            self.progress += step * self.kind.speed();
            if self.progress >= SMELT_SECS - 1e-3 {
                self.progress = 0.0;
                take_one(&mut slots[0]);
                match &mut slots[2] {
                    Some(o) => o.count += n,
                    None => slots[2] = Some(crate::inventory::Stack { item: out, count: n, net_id: 0 }),
                }
            }
        }
        if slots[0].is_none() {
            self.progress = 0.0;
        }
        // idle furnaces still burn off fuel that's already lit
        self.burn_left = (self.burn_left - secs.max(0.0)).max(0.0);
    }
}

fn take_one(s: &mut Option<crate::inventory::Stack>) {
    if let Some(st) = s {
        st.count -= 1;
        if st.count <= 0 {
            *s = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(name: &str, count: i8) -> Option<crate::inventory::Stack> {
        Some(crate::inventory::Stack { item: crate::items::item_by_name(name).unwrap(), count, net_id: 0 })
    }

    /// Every crafting-table recipe, built from real items, passes the anti-cheat check:
    /// a gap here would stop players crafting it.
    #[test]
    fn every_table_recipe_can_pass_the_grid_check() {
        crate::blocks::init();
        let names = crate::items::names();
        let r = get();
        let mut bad = Vec::new();
        for g in &r.grid {
            let concrete: Option<Vec<Option<(String, i16)>>> = g
                .inputs
                .iter()
                .map(|i| match i {
                    Input::Empty => Some(None),
                    Input::Item(n, aux) => Some(Some((n.clone(), aux.unwrap_or(0)))),
                    Input::Tag(t) => names.iter().find(|n| in_tag(t, n)).map(|n| Some((n.clone(), 0))),
                })
                .collect();
            let Some(concrete) = concrete else {
                bad.push(format!("{} (no item for a tag)", g.id));
                continue;
            };
            let w = g.shape.map_or(3, |s| s.0);
            let mut grid: [Option<(&str, i16)>; 9] = [None; 9];
            for (k, c) in concrete.iter().enumerate().take(9) {
                grid[(k / w) * 3 + k % w] = c.as_ref().map(|(n, a)| (n.as_str(), *a));
            }
            if r.grid_holds(g.id, &grid) != Some(true) {
                bad.push(format!("{} -> {:?}", g.id, crate::items::name_of(g.out.0.id)));
            }
        }
        assert!(bad.is_empty(), "{} of {} recipes fail: {:?}", bad.len(), r.grid.len(), &bad[..bad.len().min(20)]);
        // Every one also passes when crafted from the recipe book, twice over.
        for g in &r.grid {
            let used: Vec<(String, i16, i32)> = g
                .inputs
                .iter()
                .filter_map(|i| match i {
                    Input::Empty => None,
                    Input::Item(n, aux) => Some((n.clone(), aux.unwrap_or(0), 2)),
                    Input::Tag(t) => names.iter().find(|n| in_tag(t, n)).map(|n| (n.clone(), 0, 2)),
                })
                .collect();
            assert!(r.covers(g.id, 2, &used), "{} from the book", g.id);
            assert!(!r.covers(g.id, 3, &used), "{} needs three of each", g.id);
        }
        // Smithing upgrades and stonecutter recipes accept their own ingredients.
        let pick = |i: &Input| match i {
            Input::Item(n, a) => (n.clone(), a.unwrap_or(0)),
            Input::Tag(t) => (names.iter().find(|n| in_tag(t, n)).cloned().unwrap_or_default(), 0),
            Input::Empty => Default::default(),
        };
        assert!(!r.smithing_needs.is_empty());
        for (id, needs) in &r.smithing_needs {
            let [t, b, a] = needs.each_ref().map(pick);
            let s = |i: &(String, i16)| (i.0.clone(), i.1);
            let (t, b, a) = (s(&t), s(&b), s(&a));
            assert!(r.smiths(*id, Some((&t.0, t.1)), Some((&b.0, b.1)), Some((&a.0, a.1))), "smithing {id}: {needs:?}");
            assert!(!r.smiths(*id, None, Some((&b.0, b.1)), Some((&a.0, a.1))), "needs its template");
        }
        let cutting: Vec<_> = r.other.iter().filter(|(_, o)| o.1).collect();
        assert!(cutting.len() > 100, "{} stonecutter recipes", cutting.len());
        for (id, (inputs, _)) in cutting {
            let (n, a) = pick(&inputs[0]);
            assert_eq!(r.cuts(*id, Some((&n, a))), Some(true));
            assert_eq!(r.cuts(*id, Some(("minecraft:dirt", 0))), Some(false));
        }
        // and the wrong items don't
        let planks = r.grid.iter().find(|g| crate::items::name_of(g.out.0.id) == Some("minecraft:crafting_table")).unwrap();
        let dirt = Some(("minecraft:dirt", 0));
        assert_eq!(r.grid_holds(planks.id, &[dirt, dirt, None, dirt, dirt, None, None, None, None]), Some(false));
    }

    #[test]
    fn recipes_load_and_furnace_smelts() {
        let r = get();
        assert!(r.crafting.len() > 500, "vanilla crafting recipes: {}", r.crafting.len());
        let iron = crate::items::item_by_name("minecraft:raw_iron").unwrap();
        let out = r.smelted(&iron).expect("raw iron smelts");
        assert_eq!(crate::items::name_of(out.0.id), Some("minecraft:iron_ingot"));

        let mut slots = vec![stack("minecraft:raw_iron", 3), stack("minecraft:coal", 1), None];
        let mut f = Furnace::default();
        f.catch_up(&mut slots, 25.0);
        assert_eq!(slots[2].as_ref().unwrap().count, 2, "2 smelted in 25s");
        assert_eq!(slots[0].as_ref().unwrap().count, 1);
        assert!(slots[1].is_none(), "coal consumed");
        f.catch_up(&mut slots, 100.0);
        assert_eq!(slots[2].as_ref().unwrap().count, 3);
        assert_eq!(fuel_secs("minecraft:oak_planks"), Some(15.0));
    }
}

#[cfg(test)]
mod crafter_tests {
    #[test]
    fn grid_matches_shaped_shapeless_and_tags() {
        crate::blocks::init();
        let r = super::get();
        let name = |out: Option<(bedrock::protocol::v2168::types::NetworkItemStackDescriptorV2, i8)>| out.and_then(|(i, n)| crate::items::name_of(i.id).map(|s| (s.to_string(), n)));
        let p = Some(("minecraft:oak_planks", 0));
        // Two planks stacked anywhere make 4 sticks (shaped, planks tag).
        let sticks = name(r.craft_grid(&[None, None, None, None, p, None, None, p, None]));
        assert_eq!(sticks, Some(("minecraft:stick".into(), 4)));
        // A full 2x2 of planks is a crafting table, wherever it sits.
        let table = name(r.craft_grid(&[p, p, None, p, p, None, None, None, None]));
        assert_eq!(table.map(|t| t.0), Some("minecraft:crafting_table".into()));
        // Nonsense makes nothing.
        assert!(r.craft_grid(&[Some(("minecraft:dirt", 0)), None, None, None, None, None, None, None, None]).is_none());
        assert!(r.craft_grid(&[None; 9]).is_none());
    }
}
