//! Pure Rust domain logic, crop registry, progression tiers, and machine recipes
//! for the Mystical Agriculture 8.0.30 Horizon port.

pub mod catalog;

pub use catalog::{
    AUGMENTS, AWAKENING_RECIPES, CONTAINERS, CROPS, ENCHANTER_RECIPES, FURNACE_RECIPES,
    INFUSION_RECIPES, PURE_ITEMS, REPROCESSOR_RECIPES, SOULIUM_SPAWNER_RECIPES,
    SOUL_EXTRACTION_RECIPES, STATIC_BLOCKS,
};

pub const MOD_ID: &str = "mysticalagriculture";
pub const MOD_VERSION: &str = "8.0.30";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockDef {
    pub id: &'static str,
    pub template: &'static str,
    pub is_container: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropDef {
    pub id: &'static str,
    /// 0 = Elemental, 1 = Inferium, 2 = Prudentium, 3 = Tertium, 4 = Imperium, 5 = Supremium
    pub tier: u8,
    pub is_mob: bool,
    pub material: &'static str,
    pub essence: &'static str,
    pub seeds: &'static str,
    pub crop_block: &'static str,
    pub color: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContainerDef {
    pub block_id: &'static str,
    pub total_slots: usize,
    pub io_slots: usize,
    pub kind: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InfusionRecipe {
    pub center: &'static str,
    pub pedestals: &'static [&'static str],
    pub output: &'static str,
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AwakeningRecipe {
    pub center: &'static str,
    pub pedestals: &'static [&'static str],
    pub essences: &'static [(&'static str, u32)],
    pub output: &'static str,
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReprocessorRecipe {
    pub seed: &'static str,
    pub output: &'static str,
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnchanterRecipe {
    pub mat_a: &'static str,
    pub count_a: u32,
    pub mat_b: &'static str,
    pub count_b: u32,
    pub enchantment: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoulExtractionRecipe {
    pub input: &'static str,
    pub output: &'static str,
    pub souls: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SouliumSpawnerRecipe {
    pub essence: &'static str,
    pub count: u32,
    pub entity: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FurnaceRecipe {
    pub input: &'static str,
    pub output: &'static str,
    pub count: u32,
}

/// Strip `mysticalagriculture:` prefix if present.
pub fn bare_id(id: &str) -> &str {
    id.strip_prefix("mysticalagriculture:").unwrap_or(id)
}

pub fn container_for_block(block_id: &str) -> Option<&'static ContainerDef> {
    let bare = bare_id(block_id);
    CONTAINERS.iter().find(|c| c.block_id == bare)
}

pub fn crop_by_id(crop_id: &str) -> Option<&'static CropDef> {
    let bare = bare_id(crop_id);
    CROPS.iter().find(|c| c.id == bare)
}

pub fn crop_by_block(block_id: &str) -> Option<&'static CropDef> {
    let bare = bare_id(block_id);
    let cid = bare.strip_suffix("_crop")?;
    crop_by_id(cid)
}

pub fn crop_by_seed(item_id: &str) -> Option<&'static CropDef> {
    let bare = bare_id(item_id);
    let cid = bare.strip_suffix("_seeds")?;
    crop_by_id(cid)
}

pub fn is_augment(item_id: &str) -> bool {
    let bare = bare_id(item_id);
    AUGMENTS.contains(&bare)
}

/// Authentic Mystical Agriculture Growth Accelerator vertical range (blocks above).
pub fn growth_accelerator_range(block_id: &str) -> Option<i32> {
    match bare_id(block_id) {
        "inferium_growth_accelerator" => Some(12),
        "prudentium_growth_accelerator" => Some(24),
        "tertium_growth_accelerator" => Some(36),
        "imperium_growth_accelerator" => Some(48),
        "supremium_growth_accelerator" => Some(60),
        "awakened_supremium_growth_accelerator" => Some(60),
        _ => None,
    }
}

/// Authentic Mystical Agriculture Essence Farmland tier (1..=5) & bonus seed drop % (10..=35).
pub fn farmland_tier(block_id: &str) -> Option<(u8, u32)> {
    match bare_id(block_id) {
        "inferium_farmland" => Some((1, 10)),
        "prudentium_farmland" => Some((2, 15)),
        "tertium_farmland" => Some((3, 20)),
        "imperium_farmland" => Some((4, 25)),
        "supremium_farmland" => Some((5, 35)),
        _ => None,
    }
}

/// Essence item -> target Essence Farmland block id.
pub fn essence_to_farmland(item_id: &str) -> Option<&'static str> {
    match bare_id(item_id) {
        "inferium_essence" => Some("mysticalagriculture:inferium_farmland"),
        "prudentium_essence" => Some("mysticalagriculture:prudentium_farmland"),
        "tertium_essence" => Some("mysticalagriculture:tertium_farmland"),
        "imperium_essence" => Some("mysticalagriculture:imperium_farmland"),
        "supremium_essence" => Some("mysticalagriculture:supremium_farmland"),
        _ => None,
    }
}

/// Authentic Mystical Agriculture Watering Can AoE radius (0 = 1x1, 1 = 3x3, ..., 7 = 15x15).
pub fn watering_can_radius(item_id: &str) -> Option<i32> {
    match bare_id(item_id) {
        "watering_can" => Some(1),                        // 3x3
        "inferium_watering_can" => Some(2),               // 5x5
        "prudentium_watering_can" => Some(3),             // 7x7
        "tertium_watering_can" => Some(4),                // 9x9
        "imperium_watering_can" => Some(5),               // 11x11
        "supremium_watering_can" => Some(6),              // 13x13
        "awakened_supremium_watering_can" => Some(7),     // 15x15
        _ => None,
    }
}

/// Check if an item is valid solid fuel for Mystical Agriculture machines (coal, charcoal, essence coal, blaze rod, etc.).
pub fn is_machine_fuel(item_id: &str) -> bool {
    matches!(
        item_id,
        "minecraft:coal"
            | "minecraft:charcoal"
            | "minecraft:coal_block"
            | "minecraft:blaze_rod"
            | "minecraft:lava_bucket"
            | "minecraft:oak_planks"
            | "minecraft:stick"
            | "mysticalagriculture:coal_essence"
            | "mysticalagriculture:fire_essence"
            | "mysticalagriculture:inferium_essence"
            | "mysticalagriculture:prudentium_essence"
            | "mysticalagriculture:tertium_essence"
            | "mysticalagriculture:imperium_essence"
            | "mysticalagriculture:supremium_essence"
            | "mysticalagriculture:awakened_supremium_essence"
    )
}

/// Match an Infusion Altar recipe (center item + unordered 8 pedestal items).
pub fn find_infusion_recipe(center: &str, pedestals: &[&str]) -> Option<&'static InfusionRecipe> {
    let mut given: Vec<&str> = pedestals.iter().copied().filter(|s| !s.is_empty()).collect();
    given.sort_unstable();
    for rec in INFUSION_RECIPES {
        if rec.center != center || rec.pedestals.len() != given.len() {
            continue;
        }
        let mut expected: Vec<&str> = rec.pedestals.to_vec();
        expected.sort_unstable();
        if expected == given {
            return Some(rec);
        }
    }
    None
}

/// Match an Awakening Altar recipe (center item + unordered 4 pedestal items + 4 elemental essences).
pub fn find_awakening_recipe(
    center: &str,
    pedestals: &[&str],
    available_essences: &[(&str, u32)],
) -> Option<&'static AwakeningRecipe> {
    let mut given: Vec<&str> = pedestals.iter().copied().filter(|s| !s.is_empty()).collect();
    given.sort_unstable();
    for rec in AWAKENING_RECIPES {
        if rec.center != center || rec.pedestals.len() != given.len() {
            continue;
        }
        let mut expected: Vec<&str> = rec.pedestals.to_vec();
        expected.sort_unstable();
        if expected != given {
            continue;
        }
        let ess_ok = rec.essences.iter().all(|(req_id, req_cnt)| {
            let total: u32 = available_essences
                .iter()
                .filter(|(id, _)| id == req_id)
                .map(|(_, c)| *c)
                .sum();
            total >= *req_cnt
        });
        if ess_ok {
            return Some(rec);
        }
    }
    None
}

pub fn find_reprocessor_recipe(seed: &str) -> Option<&'static ReprocessorRecipe> {
    REPROCESSOR_RECIPES.iter().find(|r| r.seed == seed)
}

pub fn find_furnace_recipe(input: &str) -> Option<&'static FurnaceRecipe> {
    FURNACE_RECIPES.iter().find(|r| r.input == input)
}

pub fn find_soul_extraction_recipe(input: &str) -> Option<&'static SoulExtractionRecipe> {
    SOUL_EXTRACTION_RECIPES.iter().find(|r| r.input == input)
}

pub fn find_enchanter_recipe(
    slot_a: (&str, u32),
    slot_b: (&str, u32),
) -> Option<&'static EnchanterRecipe> {
    ENCHANTER_RECIPES.iter().find(|r| {
        (r.mat_a == slot_a.0 && slot_a.1 >= r.count_a && r.mat_b == slot_b.0 && slot_b.1 >= r.count_b)
            || (r.mat_a == slot_b.0 && slot_b.1 >= r.count_a && r.mat_b == slot_a.0 && slot_a.1 >= r.count_b)
    })
}

pub fn find_soulium_spawner_recipe(essence: &str, count: u32) -> Option<&'static SouliumSpawnerRecipe> {
    SOULIUM_SPAWNER_RECIPES
        .iter()
        .find(|r| r.essence == essence && count >= r.count)
}

/// Primary vanilla mob drop produced when the Soulium Spawner harvests a mob essence.
pub fn spawner_loot_for_entity(entity_id: &str) -> (&'static str, u32) {
    match entity_id {
        "minecraft:armadillo" => ("minecraft:armadillo_scute", 2),
        "minecraft:blaze" => ("minecraft:blaze_rod", 2),
        "minecraft:breeze" => ("minecraft:breeze_rod", 2),
        "minecraft:chicken" => ("minecraft:feather", 3),
        "minecraft:cow" => ("minecraft:leather", 2),
        "minecraft:creeper" => ("minecraft:gunpowder", 3),
        "minecraft:enderman" => ("minecraft:ender_pearl", 2),
        "minecraft:ghast" => ("minecraft:ghast_tear", 1),
        "minecraft:pig" => ("minecraft:porkchop", 3),
        "minecraft:phantom" => ("minecraft:phantom_membrane", 2),
        "minecraft:rabbit" => ("minecraft:rabbit_hide", 2),
        "minecraft:sheep" => ("minecraft:white_wool", 3),
        "minecraft:skeleton" => ("minecraft:bone", 3),
        "minecraft:slime" => ("minecraft:slime_ball", 3),
        "minecraft:spider" => ("minecraft:string", 3),
        "minecraft:squid" => ("minecraft:ink_sac", 3),
        "minecraft:turtle" => ("minecraft:turtle_scute", 2),
        "minecraft:wither_skeleton" => ("minecraft:wither_skeleton_skull", 1),
        "minecraft:zombie" => ("minecraft:rotten_flesh", 4),
        "minecraft:cod" | "minecraft:salmon" => ("minecraft:cod", 3),
        _ => ("mysticalagriculture:soul_dust", 2),
    }
}

/// 3D hitbox `[min_x, min_y, min_z, max_x, max_y, max_z]` in 0..=1 block coordinates.
pub fn block_hitbox(block_id: &str) -> Option<[f64; 6]> {
    let bare = bare_id(block_id);
    if bare.ends_with("_crop") {
        return Some([0.0, 0.0, 0.0, 1.0, 0.5, 1.0]);
    }
    match bare {
        "infusion_altar" | "awakening_altar" => Some([0.0625, 0.0, 0.0625, 0.9375, 0.875, 0.9375]),
        "infusion_pedestal" | "awakening_pedestal" => {
            Some([0.1875, 0.0, 0.1875, 0.8125, 0.875, 0.8125])
        }
        "essence_vessel" => Some([0.125, 0.0, 0.125, 0.875, 0.875, 0.875]),
        "tinkering_table" => Some([0.0, 0.0, 0.0, 1.0, 0.875, 1.0]),
        _ if bare.ends_with("_farmland") => Some([0.0, 0.0, 0.0, 1.0, 15.0 / 16.0, 1.0]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_counts_match_jar() {
        assert_eq!(STATIC_BLOCKS.len(), 72);
        assert_eq!(CROPS.len(), 136);
        assert_eq!(AUGMENTS.len(), 55);
        assert_eq!(CONTAINERS.len(), 9);
        assert!(INFUSION_RECIPES.len() >= 190);
        assert_eq!(AWAKENING_RECIPES.len(), 18);
        assert_eq!(REPROCESSOR_RECIPES.len(), 136);
        assert!(ENCHANTER_RECIPES.len() >= 41);
        assert!(SOUL_EXTRACTION_RECIPES.len() >= 39);
        assert_eq!(SOULIUM_SPAWNER_RECIPES.len(), 22);
    }

    #[test]
    fn modded_crops_and_recipes_registered() {
        let steel = crop_by_id("steel").expect("steel crop must exist");
        assert_eq!(steel.tier, 4);
        assert!(!steel.is_mob);
        assert_eq!(steel.seeds, "mysticalagriculture:steel_seeds");

        let uranium = crop_by_id("uranium").expect("uranium crop must exist");
        assert_eq!(uranium.tier, 4);
        assert!(!uranium.is_mob);
        assert_eq!(uranium.essence, "mysticalagriculture:uranium_essence");

        let repro = find_reprocessor_recipe("mysticalagriculture:steel_seeds")
            .expect("steel_seeds reprocessor recipe must exist");
        assert_eq!(repro.output, "mysticalagriculture:steel_essence");
        assert_eq!(repro.count, 2);
    }

    #[test]
    fn diamond_seed_infusion_and_reprocessing() {
        let ped = [
            "minecraft:diamond",
            "mysticalagriculture:supremium_essence",
            "minecraft:diamond",
            "mysticalagriculture:supremium_essence",
            "minecraft:diamond",
            "mysticalagriculture:supremium_essence",
            "minecraft:diamond",
            "mysticalagriculture:supremium_essence",
        ];
        let rec = find_infusion_recipe("mysticalagriculture:prosperity_seed_base", &ped)
            .expect("diamond_seeds infusion recipe must exist");
        assert_eq!(rec.output, "mysticalagriculture:diamond_seeds");
        assert_eq!(rec.count, 1);

        let repro = find_reprocessor_recipe("mysticalagriculture:diamond_seeds")
            .expect("diamond_seeds reprocessor recipe must exist");
        assert_eq!(repro.output, "mysticalagriculture:diamond_essence");
        assert_eq!(repro.count, 2);
    }

    #[test]
    fn awakened_supremium_awakening_recipe() {
        let ped = [
            "mysticalagriculture:cognizant_dust",
            "mysticalagriculture:cognizant_dust",
            "mysticalagriculture:cognizant_dust",
            "mysticalagriculture:cognizant_dust",
        ];
        let ess = [
            ("mysticalagriculture:air_essence", 10),
            ("mysticalagriculture:earth_essence", 10),
            ("mysticalagriculture:water_essence", 10),
            ("mysticalagriculture:fire_essence", 10),
        ];
        let rec = find_awakening_recipe("mysticalagriculture:supremium_block", &ped, &ess)
            .expect("awakened_supremium_block awakening recipe must exist");
        assert_eq!(rec.output, "mysticalagriculture:awakened_supremium_block");
    }

    #[test]
    fn progression_constants_parity() {
        assert_eq!(growth_accelerator_range("inferium_growth_accelerator"), Some(12));
        assert_eq!(growth_accelerator_range("supremium_growth_accelerator"), Some(60));
        assert_eq!(farmland_tier("supremium_farmland"), Some((5, 35)));
        assert_eq!(watering_can_radius("awakened_supremium_watering_can"), Some(7));
        assert_eq!(
            essence_to_farmland("mysticalagriculture:tertium_essence"),
            Some("mysticalagriculture:tertium_farmland")
        );
    }
}
