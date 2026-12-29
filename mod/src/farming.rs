//! Mystical Agriculture farming mechanics for Horizon (`api = "0.2"`):
//! - Real `age` `0..=7` crop state reads & transitions (`crop_age_state`, `read_crop_age`, `advance_crop_age`)
//! - Growth Accelerator vertical scan (up to 60 blocks below) & Essence Farmland boost in `random_tick`
//! - Mature-only right-click crop harvesting with farmland tier bonuses & visual reset to `age = 0`
//! - Custom `block_drops` for Inferium / Prosperity / Soulium ores and all 53 mystical crops with Fortune & Silk Touch

use mod_api::{
    BlockDropsEvent, BlockKey, BlockState, BlockUpdateFlags, Compound, Flow, Host,
    HostBlockStates, Identifier, ItemDrop, ItemKey, ItemStack, LevelHost, LevelRef,
    LevelWriteHost, RandomSource, RandomTickEvent, Registrar, ServerHost, Tag,
};
use mysticalagriculture_core::{
    CROPS, crop_by_block, farmland_tier, growth_accelerator_range,
};

/// Maximum crop maturity age (`minecraft:wheat` template uses `age` in `0..=7`).
pub const MAX_CROP_AGE: u8 = 7;

/// Maximum vertical scan depth below a mystical crop for Growth Accelerators.
pub const MAX_ACCELERATOR_SCAN_DEPTH: i32 = 60;

/// Pre-resolved block and item keys for a single mystical crop, used inside `block_drops`.
#[derive(Clone, Debug)]
pub struct CropDropKeys {
    pub crop_block_id: &'static str,
    pub crop_block: BlockKey,
    pub seed: ItemKey,
    pub essence: ItemKey,
    pub tier: u8,
}

/// Pre-resolved registry keys populated once in `Hooks::register` for `Hooks::block_drops`
/// (which only receives `&dyn LevelHost` and cannot resolve item keys dynamically).
#[derive(Clone, Debug)]
pub struct DropKeys {
    pub inferium_ore: BlockKey,
    pub deepslate_inferium_ore: BlockKey,
    pub prosperity_ore: BlockKey,
    pub deepslate_prosperity_ore: BlockKey,
    pub soulium_ore: BlockKey,
    pub inferium_essence: ItemKey,
    pub prosperity_shard: ItemKey,
    pub soulium_dust: ItemKey,
    pub fertilized_essence: ItemKey,
    pub crops: Vec<CropDropKeys>,
}

impl DropKeys {
    /// Resolve all ore and crop drop keys during `Hooks::register`.
    pub fn resolve(registrar: &mut dyn Registrar) -> Self {
        let inferium_ore = registrar.block_key("mysticalagriculture:inferium_ore");
        let deepslate_inferium_ore =
            registrar.block_key("mysticalagriculture:deepslate_inferium_ore");
        let prosperity_ore = registrar.block_key("mysticalagriculture:prosperity_ore");
        let deepslate_prosperity_ore =
            registrar.block_key("mysticalagriculture:deepslate_prosperity_ore");
        let soulium_ore = registrar.block_key("mysticalagriculture:soulium_ore");

        let inferium_essence = registrar.item_key("mysticalagriculture:inferium_essence");
        let prosperity_shard = registrar.item_key("mysticalagriculture:prosperity_shard");
        let soulium_dust = registrar.item_key("mysticalagriculture:soulium_dust");
        let fertilized_essence = registrar.item_key("mysticalagriculture:fertilized_essence");

        let crops = CROPS
            .iter()
            .map(|crop| CropDropKeys {
                crop_block_id: crop.crop_block,
                crop_block: registrar.block_key(crop.crop_block),
                seed: registrar.item_key(crop.seeds),
                essence: registrar.item_key(crop.essence),
                tier: crop.tier,
            })
            .collect();

        Self {
            inferium_ore,
            deepslate_inferium_ore,
            prosperity_ore,
            deepslate_prosperity_ore,
            soulium_ore,
            inferium_essence,
            prosperity_shard,
            soulium_dust,
            fertilized_essence,
            crops,
        }
    }
}

/// Build the [`BlockState`] for `crop_block_id` at `age` (clamped to `0..=7`).
pub fn crop_age_state<H: Host + ?Sized>(
    host: &H,
    crop_block_id: &str,
    age: u8,
) -> Option<BlockState> {
    let clamped = age.min(MAX_CROP_AGE);
    if let Some(state) = host.block_state_id(&format!("{crop_block_id}[age={clamped}]")) {
        return Some(state);
    }
    let base = host.block_state_id(crop_block_id)?;
    let meta = host.block_states();
    base.with(&meta, "age", &clamped.to_string()).ok()
}

/// Read the `age` property (`0..=7`) from a crop [`BlockState`] via [`Host`].
pub fn read_crop_age<H: Host + ?Sized>(host: &H, state: BlockState) -> Option<u8> {
    let meta = host.block_states();
    if let Ok(Some(val)) = state.property(&meta, "age") {
        if let Ok(parsed) = val.parse::<u8>() {
            return Some(parsed);
        }
    }
    let serialized = host.block_state_string(state)?;
    parse_age_from_state_string(&serialized)
}

/// Read the `age` property (`0..=7`) from a crop [`BlockState`] via [`LevelHost`].
pub fn read_crop_age_level(level: &dyn LevelHost, state: BlockState) -> Option<u8> {
    if let Some(val) = level.state_property(state, "age") {
        if let Ok(parsed) = val.parse::<u8>() {
            return Some(parsed);
        }
    }
    let serialized = level.state_string(state)?;
    parse_age_from_state_string(&serialized)
}

/// Return `true` when `state` is a crop at full maturity (`age >= 7`).
pub fn is_crop_mature<H: Host + ?Sized>(host: &H, state: BlockState) -> bool {
    read_crop_age(host, state).is_some_and(|age| age >= MAX_CROP_AGE)
}

fn parse_age_from_state_string(serialized: &str) -> Option<u8> {
    let start = serialized.find('[')?;
    let end = serialized.rfind(']')?;
    let props = serialized.get(start + 1..end)?;
    for pair in props.split(',') {
        if let Some(val) = pair.trim().strip_prefix("age=") {
            if let Ok(parsed) = val.trim().parse::<u8>() {
                return Some(parsed);
            }
        }
    }
    None
}

fn lookup_item_key<H: Host + ?Sized>(host: &H, item_id: &str) -> Option<ItemKey> {
    let ident = Identifier::parse(item_id).ok()?;
    host.item_key(&ident)
}

/// Handle `BlockPart::random_tick` for mystical crop blocks.
///
/// Checks up to 60 blocks directly below the crop for `*_growth_accelerator` blocks (respecting
/// each tier's `growth_accelerator_range`) and checks the farmland directly underneath.
/// Accelerated or Essence Farmland crops grow faster (`1..=2` stages per random tick).
/// Returns [`Flow::Cancel`] when handled so the vanilla `minecraft:wheat` template tick does not double-run.
pub fn handle_crop_random_tick(
    level: &mut dyn LevelWriteHost,
    event: &mut RandomTickEvent,
) -> Flow {
    let is_mystical_crop = level
        .state_block(event.state)
        .and_then(crop_by_block)
        .is_some();
    if !is_mystical_crop {
        return Flow::Continue;
    }

    let current_age = read_crop_age_level(level, event.state).unwrap_or(0);
    if current_age >= MAX_CROP_AGE {
        return Flow::Cancel;
    }

    let pos = [event.pos.x, event.pos.y, event.pos.z];
    // Vanilla crops require raw brightness >= 9 to grow naturally.
    if level.raw_brightness(pos, 0) < 9 {
        return Flow::Cancel;
    }

    // Check farmland tier directly below the crop.
    let farmland_bonus_tier = level
        .block_state([pos[0], pos[1] - 1, pos[2]])
        .and_then(|st| level.state_block(st))
        .and_then(farmland_tier)
        .map(|(tier, _)| tier)
        .unwrap_or(0);

    // Scan up to 60 blocks below for active Growth Accelerators whose range reaches this crop.
    let min_y = level.min_y();
    let mut active_accelerators: u32 = 0;
    for dy in 1..=MAX_ACCELERATOR_SCAN_DEPTH {
        let y = pos[1] - dy;
        if y < min_y {
            break;
        }
        if let Some(st) = level.block_state([pos[0], y, pos[2]]) {
            if let Some(bid) = level.state_block(st) {
                if let Some(range) = growth_accelerator_range(bid) {
                    if dy <= range {
                        active_accelerators += 1;
                    }
                }
            }
        }
    }

    // Draw a uniform roll in 0..100 from the level's random stream when available.
    let roll: u32 = if let Some(mut rng) = level.random() {
        let v = rng.next_int_bound(100).unwrap_or(0).max(0) as u32;
        let _ = level.set_random(rng);
        v
    } else {
        (pos_hash(pos, current_age as u64) % 100) as u32
    };

    let delta: u8 = if active_accelerators > 0 {
        // Growth Accelerators guarantee at least 1 stage; multiple accelerators or
        // accelerator + Essence Farmland can jump 2 stages in a single random tick.
        let double_chance = (active_accelerators.saturating_mul(15)
            + (farmland_bonus_tier as u32).saturating_mul(8))
        .min(75);
        if roll < double_chance {
            2
        } else {
            1
        }
    } else if farmland_bonus_tier > 0 {
        // Essence Farmland speeds up growth proportionally to tier (1..=5).
        let grow_chance = 45 + (farmland_bonus_tier as u32) * 10;
        let double_chance = (farmland_bonus_tier as u32) * 4;
        if roll < double_chance {
            2
        } else if roll < grow_chance {
            1
        } else {
            0
        }
    } else {
        // Standard vanilla-like growth chance on regular farmland.
        if roll < 35 {
            1
        } else {
            0
        }
    };

    if delta > 0 {
        let next_age = current_age.saturating_add(delta).min(MAX_CROP_AGE);
        if next_age > current_age {
            let age_str = next_age.to_string();
            if let Some(next_state) = level.state_with_property(event.state, "age", &age_str) {
                let _ = level.set_block(pos, next_state, BlockUpdateFlags::CLIENTS);
            } else {
                // Fallback: flag 2 = UPDATE_CLIENTS.
                let _ = level.set_block_property(pos, "age", &age_str, 2);
            }
        }
    }

    Flow::Cancel
}

/// Advance a mystical crop at `pos` by `delta` age stages (clamped to `0..=7`).
///
/// Used by Watering Cans (AoE 3x3..15x15 with `delta = 1`) and Fertilized Essence /
/// Mystical Fertilizer (instant maturity with `delta = MAX_CROP_AGE`).
/// Returns `true` if the crop's visual `age` state actually advanced.
pub fn advance_crop_age(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    delta: u8,
) -> bool {
    if delta == 0 {
        return false;
    }
    let Some(state) = level.block_state(host, pos) else {
        return false;
    };
    let block_id = state.block().id(host);
    if crop_by_block(&block_id).is_none() {
        return false;
    }
    let current_age = read_crop_age(host, state).unwrap_or(0);
    if current_age >= MAX_CROP_AGE {
        return false;
    }
    let next_age = current_age.saturating_add(delta).min(MAX_CROP_AGE);
    let Some(next_state) = crop_age_state(host, &block_id, next_age) else {
        return false;
    };
    level
        .set_block(
            host,
            pos,
            next_state,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        )
        .unwrap_or(false)
}

/// Reset a mystical crop at `pos` back to `age = 0`.
/// Returns `true` if the block was a mystical crop and was updated.
pub fn reset_crop_age(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(state) = level.block_state(host, pos) else {
        return false;
    };
    let block_id = state.block().id(host);
    if crop_by_block(&block_id).is_none() {
        return false;
    }
    let Some(reset_state) = crop_age_state(host, &block_id, 0) else {
        return false;
    };
    level
        .set_block(
            host,
            pos,
            reset_state,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        )
        .unwrap_or(false)
}

/// Right-click harvest of a mature (`age == 7`) mystical crop.
///
/// Verifies `age == 7`, awards primary essence (with Supremium Farmland bonus when farmland
/// tier >= 5 and >= crop tier) + secondary seed / fertilized essence roll, and resets the
/// crop's block state visually to `age = 0`.
/// Returns `true` if a mature crop was harvested, `false` if not a crop or still immature.
pub fn harvest_mature_crop(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player_uuid: u128,
    pos: [i32; 3],
    tick_num: u64,
) -> bool {
    let Some(player) = host.player(player_uuid) else {
        return false;
    };
    let Some(state) = level.block_state(host, pos) else {
        return false;
    };
    let bid = state.block().id(host);
    let Some(crop) = crop_by_block(&bid) else {
        return false;
    };

    // Only mature crops (age == 7) can be harvested.
    let current_age = read_crop_age(host, state).unwrap_or(0);
    if current_age < MAX_CROP_AGE {
        return false;
    }

    // Check farmland below for tier bonus (higher tier = higher secondary seed chance).
    let below = [pos[0], pos[1] - 1, pos[2]];
    let (tier_bonus, seed_chance_pct) = level
        .block(host, below)
        .map(|k| k.id(host))
        .and_then(|b| farmland_tier(&b))
        .unwrap_or((0, 5));

    // Primary essence: 1 normally, 2 on Supremium Farmland matching/exceeding crop tier.
    let essence_qty = if tier_bonus >= 5 && tier_bonus >= crop.tier {
        2
    } else {
        1
    };
    if let Some(key) = lookup_item_key(host, crop.essence) {
        if let Some(stack) = ItemStack::new(key, essence_qty) {
            let _ = player.give_stack(host, stack);
        }
    }

    // Secondary seed / fertilized essence roll.
    let roll = ((pos[0] as u64).wrapping_mul(73) ^ (pos[2] as u64).wrapping_mul(41) ^ tick_num)
        % 100;
    if roll < seed_chance_pct as u64 {
        if let Some(skey) = lookup_item_key(host, crop.seeds) {
            if let Some(sstack) = ItemStack::new(skey, 1) {
                let _ = player.give_stack(host, sstack);
            }
        }
    } else if roll < (seed_chance_pct as u64 + 10) {
        if let Some(fkey) = lookup_item_key(host, "mysticalagriculture:fertilized_essence") {
            if let Some(fstack) = ItemStack::new(fkey, 1) {
                let _ = player.give_stack(host, fstack);
            }
        }
    }

    // Visually reset the crop block to age = 0.
    if let Some(reset_state) = crop_age_state(host, crop.crop_block, 0) {
        let _ = level.set_block(
            host,
            pos,
            reset_state,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        );
    }

    true
}

/// Custom `Hooks::block_drops` handler for Mystical Agriculture ores and crops.
///
/// - Ores (`inferium_ore`, `deepslate_inferium_ore`, `prosperity_ore`, `deepslate_prosperity_ore`,
///   `soulium_ore`): drops 1..=2 of the matching essence/shard/dust scaled by Fortune, or leaves
///   the vanilla block drop intact when mined with Silk Touch.
/// - Crops (`<crop>_crop`): replaces vanilla wheat drops with 1 `<crop>_seeds`, plus essence
///   (with Supremium Farmland & Fortune scaling), secondary seed chance, and fertilized essence
///   chance when broken at maturity (`age == 7`).
pub fn handle_block_drops(
    level: &dyn LevelHost,
    event: &mut BlockDropsEvent<'_>,
    keys: &DropKeys,
) -> Flow {
    let broken_block = event.state.block();
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    let drop_at = [
        event.pos.x as f64 + 0.5,
        event.pos.y as f64 + 0.5,
        event.pos.z as f64 + 0.5,
    ];

    let silk_touch = enchantment_level(event.tool, "minecraft:silk_touch") > 0;
    let fortune = enchantment_level(event.tool, "minecraft:fortune");

    // 1. Custom Mystical Agriculture ores
    let ore_drop_item = if broken_block == keys.inferium_ore
        || broken_block == keys.deepslate_inferium_ore
    {
        Some(keys.inferium_essence)
    } else if broken_block == keys.prosperity_ore || broken_block == keys.deepslate_prosperity_ore
    {
        Some(keys.prosperity_shard)
    } else if broken_block == keys.soulium_ore {
        Some(keys.soulium_dust)
    } else {
        None
    };

    if let Some(item_key) = ore_drop_item {
        // Respect Silk Touch: let the ore block itself drop untouched.
        if silk_touch {
            return Flow::Continue;
        }

        let h = pos_hash(pos, event.experience as u64 ^ (fortune as u64).wrapping_mul(31));
        let base_count = 1 + (h % 2) as u32; // 1..=2
        let fortune_bonus = if fortune > 0 {
            ((h >> 8) % (fortune as u64 + 1)) as u32
        } else {
            0
        };
        let total = base_count.saturating_add(fortune_bonus);

        // Replace default ore block drop with raw essence / shard / dust.
        event.drops.clear();
        if let Some(stack) = ItemStack::new(item_key, total) {
            event
                .drops
                .push(ItemDrop::new(stack, drop_at, [0.0, 0.0, 0.0], 10));
        }
        event.experience = event.experience.max(2 + (h % 3) as u32);
        return Flow::Continue;
    }

    // 2. Custom Mystical Agriculture crops (`<crop>_crop`)
    if let Some(crop) = keys.crops.iter().find(|c| c.crop_block == broken_block) {
        // Strip inherited `minecraft:wheat` template drops so only mystical drops spawn.
        event.drops.clear();

        // Always drop at least 1 seed.
        if let Some(seed_stack) = ItemStack::new(crop.seed, 1) {
            event
                .drops
                .push(ItemDrop::new(seed_stack, drop_at, [0.0, 0.0, 0.0], 10));
        }

        let age = read_crop_age_level(level, event.state).unwrap_or(0);
        if age >= MAX_CROP_AGE {
            let below = [pos[0], pos[1] - 1, pos[2]];
            let (tier_bonus, seed_chance_pct) = level
                .block_state(below)
                .and_then(|st| level.state_block(st))
                .and_then(farmland_tier)
                .unwrap_or((0, 5));

            let h = pos_hash(pos, (fortune as u64).wrapping_mul(53) ^ (age as u64));
            let base_essence = if tier_bonus >= 5 && tier_bonus >= crop.tier {
                2
            } else {
                1
            };
            let fortune_bonus = if fortune > 0 {
                ((h >> 4) % (fortune as u64 + 1)) as u32
            } else {
                0
            };
            let essence_qty = base_essence + fortune_bonus;

            if let Some(ess_stack) = ItemStack::new(crop.essence, essence_qty) {
                event
                    .drops
                    .push(ItemDrop::new(ess_stack, drop_at, [0.0, 0.0, 0.0], 10));
            }

            // Secondary seed or fertilized essence roll.
            let roll = (h >> 12) % 100;
            let effective_seed_chance = (seed_chance_pct as u64).saturating_add((fortune as u64) * 5);
            if roll < effective_seed_chance {
                if let Some(extra_seed) = ItemStack::new(crop.seed, 1) {
                    event
                        .drops
                        .push(ItemDrop::new(extra_seed, drop_at, [0.0, 0.0, 0.0], 10));
                }
            } else if roll < effective_seed_chance.saturating_add(10) {
                if let Some(fert) = ItemStack::new(keys.fertilized_essence, 1) {
                    event
                        .drops
                        .push(ItemDrop::new(fert, drop_at, [0.0, 0.0, 0.0], 10));
                }
            }
        }
    }

    Flow::Continue
}

/// Read an enchantment's level from `tool`'s `minecraft:enchantments` component, handling
/// both `{levels: {"minecraft:fortune": 3}}` and direct `{"minecraft:fortune": 3}` NBT shapes.
fn enchantment_level(tool: Option<&ItemStack>, enchant_id: &str) -> u32 {
    let Some(components) = tool.and_then(ItemStack::components) else {
        return 0;
    };
    let nbt = components.as_nbt();
    let short_id = enchant_id.strip_prefix("minecraft:").unwrap_or(enchant_id);
    for (k, v) in nbt {
        let key = k.to_string_lossy();
        if key == "minecraft:enchantments" || key == "enchantments" {
            return find_enchantment_in_tag(v, enchant_id, short_id);
        }
    }
    0
}

fn find_enchantment_in_tag(tag: &Tag, full_id: &str, short_id: &str) -> u32 {
    match tag {
        Tag::Compound(map) => find_enchantment_in_compound(map, full_id, short_id),
        Tag::List(items) => {
            let mut best = 0u32;
            for item in items {
                best = best.max(find_enchantment_in_tag(item, full_id, short_id));
            }
            best
        }
        _ => 0,
    }
}

fn find_enchantment_in_compound(map: &Compound, full_id: &str, short_id: &str) -> u32 {
    let mut best = 0u32;
    for (k, v) in map {
        let key = k.to_string_lossy();
        if key == full_id || key == short_id {
            match v {
                Tag::Int(lvl) if *lvl > 0 => best = best.max(*lvl as u32),
                Tag::Short(lvl) if *lvl > 0 => best = best.max(*lvl as u32),
                Tag::Byte(lvl) if *lvl > 0 => best = best.max(*lvl as u32),
                _ => {}
            }
        } else if matches!(v, Tag::Compound(_) | Tag::List(_)) {
            best = best.max(find_enchantment_in_tag(v, full_id, short_id));
        }
    }
    best
}

fn pos_hash(pos: [i32; 3], salt: u64) -> u64 {
    let mut h = (pos[0] as i64 as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (pos[1] as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (pos[2] as i64 as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ salt;
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}
