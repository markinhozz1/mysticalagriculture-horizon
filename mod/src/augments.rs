//! Functional Augments engine for Mystical Agriculture (Horizon SDK `api = "0.2"`).
//!
//! Provides:
//! 1. [`tick_tinkering_table`] — equips/reads back augments between Tinkering Table slots `1..=2`
//!    and the tool/armor in slot `0` via `minecraft:custom_data` (`{"ma_augments": [...]}`).
//! 2. [`tick_player_augments`] — runs every 20 server ticks to apply passive, flight, step-assist,
//!    no-fall-damage, and negative-effect-resistance augments from worn armor (`36..=39`) and
//!    held tools (selected hotbar slot + offhand `40`).
//! 3. [`handle_mining_aoe`] — breaks matching neighboring blocks in a 3x3 / 5x5 / 7x7 / 9x9 plane
//!    when a Mystical Agriculture mining tool carries `mining_aoe_i_augment..=mining_aoe_iv_augment`.
//! 4. [`handle_tilling_aoe`] — tills tillable blocks in a 3x3 / 5x5 / 7x7 / 9x9 XZ plane when a
//!    Mystical Agriculture tilling tool carries `tilling_aoe_i_augment..=tilling_aoe_iv_augment`.
//! 5. [`handle_pathing_aoe`] — converts dirt/grass blocks to `minecraft:dirt_path` in a
//!    3x3 / 5x5 / 7x7 / 9x9 XZ plane when a Mystical Agriculture shovel/staff carries
//!    `pathing_aoe_i_augment..=pathing_aoe_iv_augment`.
//! 6. [`handle_attack_aoe`] — deals AoE melee damage around the struck target when a Mystical
//!    Agriculture weapon/tool carries `attack_aoe_i_augment..=attack_aoe_iii_augment`.

use mod_api::{
    ActiveEffect, AttributeModifier, AttributeOperation, BlockEntityTickEvent, BlockUpdateFlags,
    Compound, GameMode, Host, Identifier, ItemStack, LevelRef, ModifierLifetime, ServerHost, Tag,
    Text,
};
use mysticalagriculture_core::{MOD_ID, bare_id, is_augment};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const CUSTOM_DATA_KEY: &str = "minecraft:custom_data";
const AUGMENTS_NBT_KEY: &str = "ma_augments";
const STEP_ASSIST_MODIFIER_ID: &str = "mysticalagriculture:step_assist_augment";

/// Tracks players who currently have creative-style flight granted by `flight_augment`,
/// so we only revoke flight when they unequip the augment (never overriding other mods or creative mode).
static FLIGHT_GRANTED: Mutex<BTreeSet<u128>> = Mutex::new(BTreeSet::new());

/// Tracks players who currently have the transient `step_height` attribute modifier applied.
static STEP_ASSIST_GRANTED: Mutex<BTreeSet<u128>> = Mutex::new(BTreeSet::new());

/// Re-entrancy guard for [`handle_mining_aoe`] so AoE breaks can never recurse.
static IN_AOE_BREAK: AtomicBool = AtomicBool::new(false);

/// Re-entrancy guard for [`handle_tilling_aoe`] so AoE tilling can never recurse.
static IN_AOE_TILL: AtomicBool = AtomicBool::new(false);

/// Re-entrancy guard for [`handle_pathing_aoe`] so AoE pathing can never recurse.
static IN_AOE_PATH: AtomicBool = AtomicBool::new(false);

/// Re-entrancy guard for [`handle_attack_aoe`] so AoE melee hits can never recurse.
static IN_AOE_ATTACK: AtomicBool = AtomicBool::new(false);

struct ReentrancyGuard(&'static AtomicBool);

impl ReentrancyGuard {
    fn enter(flag: &'static AtomicBool) -> Option<Self> {
        if flag.swap(true, Ordering::SeqCst) {
            None
        } else {
            Some(Self(flag))
        }
    }
}

impl Drop for ReentrancyGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Clear per-world runtime augment tracking (call on world close / server stop if desired).
pub fn clear_runtime_state() {
    if let Ok(mut guard) = FLIGHT_GRANTED.lock() {
        guard.clear();
    }
    if let Ok(mut guard) = STEP_ASSIST_GRANTED.lock() {
        guard.clear();
    }
    IN_AOE_BREAK.store(false, Ordering::SeqCst);
    IN_AOE_TILL.store(false, Ordering::SeqCst);
    IN_AOE_PATH.store(false, Ordering::SeqCst);
    IN_AOE_ATTACK.store(false, Ordering::SeqCst);
}

/// Returns `true` if `item_id` is a Mystical Agriculture augmentable tool or armor piece
/// (`inferium_*` through `awakened_supremium_*`).
pub fn is_augmentable_gear(item_id: &str) -> bool {
    let bare = bare_id(item_id);
    let has_tier_prefix = bare.starts_with("inferium_")
        || bare.starts_with("prudentium_")
        || bare.starts_with("tertium_")
        || bare.starts_with("imperium_")
        || bare.starts_with("supremium_")
        || bare.starts_with("awakened_supremium_");
    if !has_tier_prefix {
        return false;
    }
    bare.ends_with("_helmet")
        || bare.ends_with("_chestplate")
        || bare.ends_with("_leggings")
        || bare.ends_with("_boots")
        || bare.ends_with("_sword")
        || bare.ends_with("_pickaxe")
        || bare.ends_with("_shovel")
        || bare.ends_with("_axe")
        || bare.ends_with("_hoe")
        || bare.ends_with("_bow")
        || bare.ends_with("_crossbow")
        || bare.ends_with("_shears")
        || bare.ends_with("_fishing_rod")
        || bare.ends_with("_sickle")
        || bare.ends_with("_scythe")
        || bare.ends_with("_staff")
}

fn has_augmentable_suffix(item_id: &str, suffixes: &[&str]) -> bool {
    let bare = bare_id(item_id);
    is_augmentable_gear(bare) && suffixes.iter().any(|suffix| bare.ends_with(suffix))
}

/// Returns `true` if `item_id` is a Mystical Agriculture mining tool eligible for Mining AoE.
pub fn is_mining_tool(item_id: &str) -> bool {
    has_augmentable_suffix(
        item_id,
        &["_pickaxe", "_shovel", "_axe", "_sickle", "_scythe", "_staff"],
    )
}

/// Returns `true` if `item_id` is a Mystical Agriculture tool eligible for Tilling AoE.
pub fn is_tilling_tool(item_id: &str) -> bool {
    has_augmentable_suffix(item_id, &["_hoe", "_sickle", "_scythe", "_staff"])
}

/// Returns `true` if `item_id` is a Mystical Agriculture tool eligible for Pathing AoE.
pub fn is_pathing_tool(item_id: &str) -> bool {
    has_augmentable_suffix(item_id, &["_shovel", "_staff"])
}

/// Returns `true` if `item_id` is a Mystical Agriculture weapon/tool eligible for Attack AoE.
pub fn is_attack_tool(item_id: &str) -> bool {
    has_augmentable_suffix(item_id, &["_sword", "_axe", "_scythe", "_staff"])
}

/// Read the list of bare augment IDs (e.g. `"flight_augment"`) stored on `stack` under
/// `minecraft:custom_data.ma_augments`.
pub fn read_augments(stack: &ItemStack) -> Vec<String> {
    let Some(components) = stack.components() else {
        return Vec::new();
    };
    let Some(Tag::Compound(custom_data)) = compound_get(components.as_nbt(), CUSTOM_DATA_KEY)
    else {
        return Vec::new();
    };
    let Some(Tag::List(entries)) = compound_get(custom_data, AUGMENTS_NBT_KEY) else {
        return Vec::new();
    };

    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        if let Tag::String(raw) = entry {
            let s = raw.to_string_lossy();
            let bare = bare_id(&s);
            if is_augment(bare) {
                out.push(bare.to_string());
            }
        }
    }
    out
}

/// Write `augments` (bare IDs such as `"flight_augment"`) into `stack`'s
/// `minecraft:custom_data.ma_augments` while preserving all other custom_data fields,
/// and update the stack's lore so equipped augments are visible on hover.
pub fn write_augments(host: &dyn Host, stack: &mut ItemStack, augments: &[String]) {
    let mut custom_data = stack
        .components()
        .and_then(|c| compound_get(c.as_nbt(), CUSTOM_DATA_KEY))
        .and_then(|tag| match tag {
            Tag::Compound(map) => Some(map.clone()),
            _ => None,
        })
        .unwrap_or_default();

    let clean: Vec<String> = augments
        .iter()
        .map(|a| bare_id(a).to_string())
        .filter(|a| is_augment(a))
        .collect();

    if clean.is_empty() {
        compound_remove(&mut custom_data, AUGMENTS_NBT_KEY);
    } else {
        let list = clean
            .iter()
            .map(|id| Tag::String(id.as_str().into()))
            .collect();
        custom_data.insert(AUGMENTS_NBT_KEY.into(), Tag::List(list));
    }

    let mut patch = Compound::new();
    if custom_data.is_empty() {
        patch.insert(format!("!{CUSTOM_DATA_KEY}").as_str().into(), Tag::End);
    } else {
        patch.insert(CUSTOM_DATA_KEY.into(), Tag::Compound(custom_data));
    }
    let _ = stack.apply_components(&patch);

    // Refresh item lore to show installed augments while preserving any custom anvil name.
    let existing_name = stack.display_name(host);
    let lore: Vec<Text> = clean
        .iter()
        .map(|aug| Text::literal(format!("Augment: {}", format_augment_label(aug))))
        .collect();
    let _ = stack.set_display(host, existing_name.as_ref(), &lore);
}

fn max_tier_from_augments(augments: &[String], prefix: &str) -> Option<i32> {
    augments
        .iter()
        .filter_map(|aug| match aug.strip_prefix(prefix)? {
            "_i_augment" => Some(1),
            "_ii_augment" => Some(2),
            "_iii_augment" => Some(3),
            "_iv_augment" => Some(4),
            _ => None,
        })
        .max()
}

fn attack_aoe_radius_from_augments(augments: &[String]) -> Option<f64> {
    max_tier_from_augments(augments, "attack_aoe")
        .filter(|&tier| tier <= 3)
        .map(|tier| (tier + 1) as f64)
}

/// Returns the Mining AoE radius (`1` = 3x3, `2` = 5x5, `3` = 7x7, `4` = 9x9) installed on `stack`.
pub fn mining_aoe_radius(stack: &ItemStack) -> Option<i32> {
    max_tier_from_augments(&read_augments(stack), "mining_aoe")
}

/// Returns the Tilling AoE radius (`1` = 3x3, `2` = 5x5, `3` = 7x7, `4` = 9x9) installed on `stack`.
pub fn tilling_aoe_radius(stack: &ItemStack) -> Option<i32> {
    max_tier_from_augments(&read_augments(stack), "tilling_aoe")
}

/// Returns the Pathing AoE radius (`1` = 3x3, `2` = 5x5, `3` = 7x7, `4` = 9x9) installed on `stack`.
pub fn pathing_aoe_radius(stack: &ItemStack) -> Option<i32> {
    max_tier_from_augments(&read_augments(stack), "pathing_aoe")
}

/// Returns the spherical Attack AoE radius in blocks (`2.0` = I, `3.0` = II, `4.0` = III) installed on `stack`.
pub fn attack_aoe_radius(stack: &ItemStack) -> Option<f64> {
    attack_aoe_radius_from_augments(&read_augments(stack))
}

/// 1. Tinkering Table station tick (`tinkering_table`).
///
/// Slot layout:
/// - Slot `0`: Mystical Agriculture tool or armor (`inferium_*`..`awakened_supremium_*`).
/// - Slots `1..=2`: Augment slots (`*_augment`, max stack 1).
///
/// State stored in `event.entity.data`:
/// - `data[1]`: `0` = no augmentable item tracked in slot 0, `1` = augmentable item active in slot 0.
/// - `data[2]`: 32-bit FNV-1a hash of the active slot 0 item ID (detects direct item swaps).
///
/// Behavior (dupe-safe and lossless):
/// - Inserting an already-augmented tool/armor into slot 0 while slots `1..=2` are empty reads back
///   its `ma_augments` and populates slots `1..=2` so augments can be inspected or removed.
/// - Placing/removing valid `*_augment` items in slots `1..=2` while a tool/armor is in slot 0
///   immediately writes the updated `ma_augments` list into slot 0's `minecraft:custom_data`.
/// - Taking the tool/armor out of slot 0 clears slots `1..=2` so the embedded augments cannot be
///   duplicated.
pub fn tick_tinkering_table(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    if event.entity.items.len() < 3 {
        return;
    }
    if event.entity.data.len() < 3 {
        event.entity.data.resize(3, 0);
    }

    let was_loaded = event.entity.data[1] != 0;
    let prev_hash = event.entity.data[2];

    let slot0_info = event.entity.items[0]
        .as_ref()
        .filter(|s| s.count() > 0)
        .map(|s| s.item().id(host))
        .filter(|id| is_augmentable_gear(id));

    let Some(slot0_id) = slot0_info else {
        // Player removed the gear from slot 0: clear the virtualized augment slots so they
        // remain embedded on the removed item without duplicating.
        if was_loaded {
            event.entity.items[1] = None;
            event.entity.items[2] = None;
            event.entity.data[1] = 0;
            event.entity.data[2] = 0;
        }
        return;
    };

    let current_hash = fnv1a_32(&slot0_id);

    // If the player swapped slot 0 directly for a different item type, clear old virtualized
    // augment slots and treat the new item as freshly inserted.
    let freshly_inserted = if !was_loaded {
        true
    } else if prev_hash != current_hash {
        event.entity.items[1] = None;
        event.entity.items[2] = None;
        true
    } else {
        false
    };

    if freshly_inserted {
        let existing_augments = event.entity.items[0]
            .as_ref()
            .map(read_augments)
            .unwrap_or_default();
        let slots_empty = event.entity.items[1].is_none() && event.entity.items[2].is_none();

        if !existing_augments.is_empty() && slots_empty {
            // Read-back: materialize stored augments into slots 1..=2.
            for (idx, aug) in existing_augments.iter().take(2).enumerate() {
                let full_id = format!("{MOD_ID}:{aug}");
                if let Ok(ident) = Identifier::parse(&full_id) {
                    if let Some(key) = host.item_key(&ident) {
                        event.entity.items[1 + idx] = ItemStack::new(key, 1);
                    }
                }
            }
        } else {
            // Sync any augments already placed in slots 1..=2 onto the newly inserted item.
            let slotted = collect_table_augments(host, &event.entity.items);
            if slotted != existing_augments {
                if let Some(gear) = event.entity.items[0].as_mut() {
                    write_augments(host, gear, &slotted);
                }
            }
        }

        event.entity.data[1] = 1;
        event.entity.data[2] = current_hash;
        return;
    }

    // Active item in slot 0: keep its custom_data in sync with slots 1..=2.
    let slotted = collect_table_augments(host, &event.entity.items);
    let current = event.entity.items[0]
        .as_ref()
        .map(read_augments)
        .unwrap_or_default();

    if slotted != current {
        if let Some(gear) = event.entity.items[0].as_mut() {
            write_augments(host, gear, &slotted);
        }
    }
}

/// 2. Server-tick player augment processor.
///
/// Intended to be called from `Hooks::server_tick` on `ServerTickPhase::ServerTickEnd`.
/// Self-throttles to run every 20 ticks (once per second).
///
/// Scans each online player's armor slots (`36..=39`), selected main-hand slot, and offhand (`40`)
/// for `ma_augments` in `minecraft:custom_data`, then applies:
/// - Creative-style flight (`flight_augment`) via `PlayerRef::abilities` / `set_abilities`
/// - Step assist (`step_assist_augment`) via transient `minecraft:step_height` attribute modifier
/// - No fall damage (`no_fall_damage_augment`) via `EntityRef::reset_fall_distance`
/// - Positive potion effects (`speed_*`, `haste_*`, `strength_*`, `jump_boost_*`, `night_vision`,
///   `fire_resistance`, `water_breathing`, `health_boost_*`, `absorption_*`, `slow_falling`, `luck_*`)
/// - Negative-effect cleansing (`blindness_resistance`, `hunger_resistance`,
///   `mining_fatigue_resistance`, `nausea_resistance`, `poison_resistance`,
///   `slowness_resistance`, `weakness_resistance`, `wither_resistance`)
pub fn tick_player_augments(host: &mut dyn ServerHost, tick_num: u64) {
    if tick_num % 20 != 0 {
        return;
    }

    let levels = host.levels().list_levels();
    let mut players = Vec::new();
    for level in levels {
        if let Some(online) = level.online_players(host) {
            players.extend(online);
        }
    }

    for player in players {
        let uuid = player.uuid();
        let selected_slot = player.selected_slot(host).map(|s| s as u32);
        let Some(inv) = player.inventory_slots(host) else {
            continue;
        };

        // Gather all equipped augments from armor (36..=39), main-hand, and offhand (40).
        let mut active_augments: BTreeSet<String> = BTreeSet::new();
        for (slot, stack) in &inv {
            let is_armor = (36..=39).contains(slot);
            let is_main_hand = selected_slot == Some(*slot);
            let is_off_hand = *slot == 40;
            if !(is_armor || is_main_hand || is_off_hand) {
                continue;
            }
            for aug in read_augments(stack) {
                active_augments.insert(aug);
            }
        }

        // --- Flight augment ---
        let has_flight = active_augments.contains("flight_augment");
        apply_flight_augment(host, player, uuid, has_flight);

        // --- No fall damage augment ---
        if active_augments.contains("no_fall_damage_augment") {
            let _ = player.entity().reset_fall_distance(host);
        }

        let Some(living) = host.living(player.entity()) else {
            continue;
        };

        // --- Step assist augment ---
        let has_step_assist = active_augments.contains("step_assist_augment");
        apply_step_assist_augment(host, living, uuid, has_step_assist);

        // --- Positive mob effects (keep highest amplifier per effect) ---
        let mut desired_effects: BTreeMap<&'static str, (i32, i32)> = BTreeMap::new();
        let mut clear_effects: Vec<&'static str> = Vec::new();

        for aug in &active_augments {
            match aug.as_str() {
                // Positive passive effects: (minecraft_effect_id, amplifier, duration_ticks)
                "absorption_i_augment" => merge_effect(&mut desired_effects, "minecraft:absorption", 0, 100),
                "absorption_ii_augment" => merge_effect(&mut desired_effects, "minecraft:absorption", 1, 100),
                "absorption_iii_augment" => merge_effect(&mut desired_effects, "minecraft:absorption", 2, 100),
                "absorption_iv_augment" => merge_effect(&mut desired_effects, "minecraft:absorption", 3, 100),
                "absorption_v_augment" => merge_effect(&mut desired_effects, "minecraft:absorption", 4, 100),
                "fire_resistance_augment" => merge_effect(&mut desired_effects, "minecraft:fire_resistance", 0, 60),
                "haste_i_augment" => merge_effect(&mut desired_effects, "minecraft:haste", 0, 60),
                "haste_ii_augment" => merge_effect(&mut desired_effects, "minecraft:haste", 1, 60),
                "haste_iii_augment" => merge_effect(&mut desired_effects, "minecraft:haste", 2, 60),
                "health_boost_i_augment" => merge_effect(&mut desired_effects, "minecraft:health_boost", 0, 100),
                "health_boost_ii_augment" => merge_effect(&mut desired_effects, "minecraft:health_boost", 1, 100),
                "health_boost_iii_augment" => merge_effect(&mut desired_effects, "minecraft:health_boost", 2, 100),
                "health_boost_iv_augment" => merge_effect(&mut desired_effects, "minecraft:health_boost", 3, 100),
                "health_boost_v_augment" => merge_effect(&mut desired_effects, "minecraft:health_boost", 4, 100),
                "jump_boost_i_augment" => merge_effect(&mut desired_effects, "minecraft:jump_boost", 0, 60),
                "jump_boost_ii_augment" => merge_effect(&mut desired_effects, "minecraft:jump_boost", 1, 60),
                "jump_boost_iii_augment" => merge_effect(&mut desired_effects, "minecraft:jump_boost", 2, 60),
                "luck_i_augment" => merge_effect(&mut desired_effects, "minecraft:luck", 0, 60),
                "luck_ii_augment" => merge_effect(&mut desired_effects, "minecraft:luck", 1, 60),
                "luck_iii_augment" => merge_effect(&mut desired_effects, "minecraft:luck", 2, 60),
                // Night vision flickers below 200 ticks, so refresh at 300 ticks.
                "night_vision_augment" => merge_effect(&mut desired_effects, "minecraft:night_vision", 0, 300),
                "slow_falling_augment" => merge_effect(&mut desired_effects, "minecraft:slow_falling", 0, 60),
                "speed_i_augment" => merge_effect(&mut desired_effects, "minecraft:speed", 0, 60),
                "speed_ii_augment" => merge_effect(&mut desired_effects, "minecraft:speed", 1, 60),
                "speed_iii_augment" => merge_effect(&mut desired_effects, "minecraft:speed", 2, 60),
                "strength_i_augment" => merge_effect(&mut desired_effects, "minecraft:strength", 0, 60),
                "strength_ii_augment" => merge_effect(&mut desired_effects, "minecraft:strength", 1, 60),
                "strength_iii_augment" => merge_effect(&mut desired_effects, "minecraft:strength", 2, 60),
                "water_breathing_augment" => merge_effect(&mut desired_effects, "minecraft:water_breathing", 0, 60),

                // Resistance augments (clear negative status effects)
                "blindness_resistance_augment" => {
                    clear_effects.push("minecraft:blindness");
                    clear_effects.push("minecraft:darkness");
                }
                "hunger_resistance_augment" => clear_effects.push("minecraft:hunger"),
                "mining_fatigue_resistance_augment" => clear_effects.push("minecraft:mining_fatigue"),
                "nausea_resistance_augment" => clear_effects.push("minecraft:nausea"),
                "poison_resistance_augment" => clear_effects.push("minecraft:poison"),
                "slowness_resistance_augment" => clear_effects.push("minecraft:slowness"),
                "weakness_resistance_augment" => clear_effects.push("minecraft:weakness"),
                "wither_resistance_augment" => clear_effects.push("minecraft:wither"),
                _ => {}
            }
        }

        for (effect_id, (amplifier, duration)) in desired_effects {
            let Some(key) = host.effect_key(effect_id) else {
                continue;
            };
            // Avoid constantly refilling absorption hearts every second; only refresh when absent
            // or when a higher-tier augment is equipped.
            if effect_id == "minecraft:absorption" {
                if let Some(existing) = living.effect(host, key) {
                    if existing.amplifier >= amplifier && existing.duration > 25 {
                        continue;
                    }
                }
            }
            let effect = ActiveEffect::new(key, duration, amplifier, true, false, true);
            let _ = living.add_effect(host, &effect);
        }

        for neg_id in clear_effects {
            if let Some(key) = host.effect_key(neg_id) {
                let _ = living.remove_effect(host, key);
            }
        }
    }
}

/// 3. Mining AoE handler (`mining_aoe_i_augment..=mining_aoe_iv_augment`).
///
/// Intended to be called from `Hooks::player_destroyed_block` (or deferred from it) with the
/// player's held `tool_stack`.
///
/// If `tool_stack` is a Mystical Agriculture mining tool with a Mining AoE augment:
/// - `mining_aoe_i_augment`: 3x3 (radius 1)
/// - `mining_aoe_ii_augment`: 5x5 (radius 2)
/// - `mining_aoe_iii_augment`: 7x7 (radius 3)
/// - `mining_aoe_iv_augment`: 9x9 (radius 4)
///
/// Breaks neighboring blocks in the plane perpendicular to the player's look direction, skipping
/// air, fluids, unbreakable blocks (bedrock, barriers, portals, spawners, etc.), and blocks that
/// the held tool is not effective against (`block_break_speed <= 1.5`).
pub fn handle_mining_aoe(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player_uuid: u128,
    pos: [i32; 3],
    tool_stack: &ItemStack,
) {
    let Some(_guard) = ReentrancyGuard::enter(&IN_AOE_BREAK) else {
        return;
    };

    let tool_id = tool_stack.item().id(host);
    if !is_mining_tool(&tool_id) {
        return;
    }

    let Some(radius) = mining_aoe_radius(tool_stack) else {
        return;
    };

    let Some(player) = host.player(player_uuid) else {
        return;
    };

    let drop_items = !player.has_infinite_materials(host).unwrap_or(false);
    let [yaw, pitch] = player.entity().rotation(host).unwrap_or([0.0, 0.0]);

    // Choose the 2D mining plane perpendicular to the player's facing direction.
    let plane = if pitch.abs() > 45.0 {
        AoePlane::HorizontalXz
    } else {
        let norm_yaw = yaw.rem_euclid(360.0);
        if norm_yaw < 45.0 || norm_yaw >= 315.0 || (135.0..225.0).contains(&norm_yaw) {
            AoePlane::VerticalXy
        } else {
            AoePlane::VerticalZy
        }
    };

    for a in -radius..=radius {
        for b in -radius..=radius {
            if a == 0 && b == 0 {
                continue;
            }
            let npos = match plane {
                AoePlane::HorizontalXz => [pos[0] + a, pos[1], pos[2] + b],
                AoePlane::VerticalXy => [pos[0] + a, pos[1] + b, pos[2]],
                AoePlane::VerticalZy => [pos[0], pos[1] + b, pos[2] + a],
            };

            let Some(block_key) = level.block(host, npos) else {
                continue;
            };
            let block_id = block_key.id(host);
            if is_unbreakable_or_protected(&block_id) {
                continue;
            }

            // Only break neighboring blocks that the held tool is actually effective against
            // (vanilla returns 1.0 for non-matching blocks and >= 2.0 for matching tools).
            let speed = level
                .block_break_speed(host, npos, Some(tool_stack))
                .unwrap_or(0.0);
            if speed <= 1.5 {
                continue;
            }

            let _ = level.destroy_block(host, npos, drop_items, Some(tool_stack), false);
        }
    }
}

/// 4. Tilling AoE handler (`tilling_aoe_i_augment..=tilling_aoe_iv_augment`).
///
/// Intended to be called from `Hooks::use_item_on_block` on the server (`UsePhase::ItemAfterBlock`)
/// with the player's held `tool_stack`.
///
/// Converts tillable blocks in the `(2*radius + 1) x (2*radius + 1)` horizontal XZ plane around `pos`
/// when the block directly above (`y + 1`) is air (`minecraft:air` / `minecraft:cave_air`):
/// - `minecraft:grass_block`, `minecraft:dirt`, `minecraft:dirt_path` -> `minecraft:farmland`
/// - `minecraft:coarse_dirt`, `minecraft:rooted_dirt` -> `minecraft:dirt`
///
/// Radii: I = `1` (3x3), II = `2` (5x5), III = `3` (7x7), IV = `4` (9x9).
/// Returns `true` if at least one block was converted.
pub fn handle_tilling_aoe(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player_uuid: u128,
    pos: [i32; 3],
    tool_stack: &ItemStack,
) -> bool {
    apply_xz_aoe_conversion(
        host,
        level,
        player_uuid,
        pos,
        tool_stack,
        &IN_AOE_TILL,
        is_tilling_tool,
        tilling_aoe_radius,
        till_target_block,
    )
}

/// 5. Pathing AoE handler (`pathing_aoe_i_augment..=pathing_aoe_iv_augment`).
///
/// Intended to be called from `Hooks::use_item_on_block` on the server (`UsePhase::ItemAfterBlock`)
/// with the player's held `tool_stack`.
///
/// Converts `minecraft:grass_block`, `minecraft:dirt`, `minecraft:podzol`, `minecraft:mycelium`,
/// `minecraft:coarse_dirt`, and `minecraft:rooted_dirt` in the `(2*radius + 1) x (2*radius + 1)`
/// horizontal XZ plane around `pos` into `minecraft:dirt_path` when the block directly above
/// (`y + 1`) is air (`minecraft:air` / `minecraft:cave_air`).
///
/// Radii: I = `1` (3x3), II = `2` (5x5), III = `3` (7x7), IV = `4` (9x9).
/// Returns `true` if at least one block was converted.
pub fn handle_pathing_aoe(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player_uuid: u128,
    pos: [i32; 3],
    tool_stack: &ItemStack,
) -> bool {
    apply_xz_aoe_conversion(
        host,
        level,
        player_uuid,
        pos,
        tool_stack,
        &IN_AOE_PATH,
        is_pathing_tool,
        pathing_aoe_radius,
        path_target_block,
    )
}

/// 6. Attack AoE handler (`attack_aoe_i_augment..=attack_aoe_iii_augment`).
///
/// Intended to be called from `Hooks::attack_entity` on the server when a player strikes an
/// entity with an eligible Mystical Agriculture weapon (`_sword`, `_axe`, `_scythe`, `_staff`).
///
/// Radii around `target_pos`:
/// - `attack_aoe_i_augment`: `2.0` blocks
/// - `attack_aoe_ii_augment`: `3.0` blocks
/// - `attack_aoe_iii_augment`: `4.0` blocks
///
/// Safety guards:
/// - Protected by `IN_AOE_ATTACK` so `EntityRef::hurt` can never trigger recursive AoE damage.
/// - Skips the attacker (`player.entity()`) and the primary `target_entity_id` to prevent
///   self-damage or double-hitting the primary target.
/// - Skips invalid/removed entities (`!host.entity_is_valid(ent)`), non-living entities
///   (`host.living(ent).is_none()`), and dead entities (`!living.alive(host)`).
/// - Skips `minecraft:armor_stand` and other `minecraft:player` entities by default to avoid
///   accidental AoE PvP/friendly-fire griefing, and respects `entities_team_damage_allowed` for
///   allied/tamed entities.
/// - Applies `minecraft:player_attack` damage scaled by the player's current attack strength
///   charge (`0.2 + charge^2 * 0.8`) with `direct`/`causing` set to the attacker so Horizon
///   applies directional knockback away from the attacker.
pub fn handle_attack_aoe(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player_uuid: u128,
    target_entity_id: u32,
    target_pos: [f64; 3],
    tool_stack: &ItemStack,
) {
    let Some(_guard) = ReentrancyGuard::enter(&IN_AOE_ATTACK) else {
        return;
    };

    let tool_id = tool_stack.item().id(host);
    if !is_attack_tool(&tool_id) {
        return;
    }

    let Some(radius) = attack_aoe_radius(tool_stack) else {
        return;
    };

    let Some(player) = host.player(player_uuid) else {
        return;
    };
    if player.game_mode(host) == Some(GameMode::Spectator) {
        return;
    }

    let attacker_entity = player.entity();
    let attacker_id = attacker_entity.id();

    let charge = player
        .attack_strength_scale(host, 0.5)
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    let base_damage = host
        .living(attacker_entity)
        .and_then(|living| living.attribute_value(host, "minecraft:attack_damage"))
        .unwrap_or(4.0) as f32;
    let bare_tool = bare_id(&tool_id);
    let effective_base =
        if (bare_tool.ends_with("_staff") || bare_tool.ends_with("_scythe")) && base_damage <= 1.5 {
            // Staffs and scythes use non-sword vanilla templates without base attack_damage modifiers.
            6.0
        } else {
            base_damage.max(1.0)
        };
    let aoe_damage = (effective_base * (0.2 + charge * charge * 0.8)).max(1.0);

    let min = [
        target_pos[0] - radius,
        target_pos[1] - radius,
        target_pos[2] - radius,
    ];
    let max = [
        target_pos[0] + radius,
        target_pos[1] + radius,
        target_pos[2] + radius,
    ];
    let Some(candidates) = level.entities_in(host, min, max) else {
        return;
    };

    let radius_sq = radius * radius;
    for ent in candidates {
        if ent.id() == attacker_id || ent.id() == target_entity_id {
            continue;
        }
        if !host.entity_is_valid(ent) {
            continue;
        }
        let Some(living) = host.living(ent) else {
            continue;
        };
        if !living.alive(host).unwrap_or(false) {
            continue;
        }
        if let Some(kind) = ent.kind(host) {
            let kind_id = kind.id(host);
            if kind_id == "minecraft:player" || kind_id == "minecraft:armor_stand" {
                continue;
            }
        }
        if ent.entities_team_damage_allowed(host, attacker_entity) == Some(false) {
            continue;
        }

        let Some(epos) = ent.position(host) else {
            continue;
        };
        let dx = epos[0] - target_pos[0];
        let dy = epos[1] - target_pos[1];
        let dz = epos[2] - target_pos[2];
        if dx * dx + dy * dy + dz * dz > radius_sq {
            continue;
        }

        let _ = ent.hurt(
            host,
            "minecraft:player_attack",
            aoe_damage,
            Some(attacker_entity),
            Some(attacker_entity),
        );
    }
}

fn till_target_block(block_id: &str) -> Option<&'static str> {
    match block_id {
        "minecraft:grass_block" | "minecraft:dirt" | "minecraft:dirt_path" => {
            Some("minecraft:farmland")
        }
        "minecraft:coarse_dirt" | "minecraft:rooted_dirt" => Some("minecraft:dirt"),
        _ => None,
    }
}

fn path_target_block(block_id: &str) -> Option<&'static str> {
    match block_id {
        "minecraft:grass_block"
        | "minecraft:dirt"
        | "minecraft:podzol"
        | "minecraft:mycelium"
        | "minecraft:coarse_dirt"
        | "minecraft:rooted_dirt" => Some("minecraft:dirt_path"),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_xz_aoe_conversion(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player_uuid: u128,
    pos: [i32; 3],
    tool_stack: &ItemStack,
    guard_flag: &'static AtomicBool,
    is_eligible: fn(&str) -> bool,
    get_radius: fn(&ItemStack) -> Option<i32>,
    map_block: fn(&str) -> Option<&'static str>,
) -> bool {
    let Some(_guard) = ReentrancyGuard::enter(guard_flag) else {
        return false;
    };

    let tool_id = tool_stack.item().id(host);
    if !is_eligible(&tool_id) {
        return false;
    }

    let Some(radius) = get_radius(tool_stack) else {
        return false;
    };

    let Some(player) = host.player(player_uuid) else {
        return false;
    };
    if matches!(
        player.game_mode(host),
        Some(GameMode::Spectator | GameMode::Adventure)
    ) {
        return false;
    }

    let mut converted_any = false;
    for dx in -radius..=radius {
        for dz in -radius..=radius {
            let npos = [pos[0] + dx, pos[1], pos[2] + dz];
            if player.may_interact(host, npos) == Some(false) {
                continue;
            }

            let Some(block_key) = level.block(host, npos) else {
                continue;
            };
            let block_id = block_key.id(host);
            if is_unbreakable_or_protected(&block_id) {
                continue;
            }

            let Some(target_block_id) = map_block(&block_id) else {
                continue;
            };

            let above = [npos[0], npos[1] + 1, npos[2]];
            let above_is_air = level
                .block(host, above)
                .map(|k| matches!(k.id(host).as_str(), "minecraft:air" | "minecraft:cave_air"))
                .unwrap_or(false);
            if !above_is_air {
                continue;
            }

            let Some(target_state) = host.block_state_id(target_block_id) else {
                continue;
            };
            if level
                .set_block(
                    host,
                    npos,
                    target_state,
                    BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
                )
                .unwrap_or(false)
            {
                converted_any = true;
            }
        }
    }

    converted_any
}

#[derive(Clone, Copy)]
enum AoePlane {
    HorizontalXz,
    VerticalXy,
    VerticalZy,
}

fn apply_flight_augment(
    host: &mut dyn ServerHost,
    player: mod_api::PlayerRef,
    uuid: u128,
    has_flight: bool,
) {
    let game_mode = player.game_mode(host);
    let is_creative_or_spectator =
        matches!(game_mode, Some(GameMode::Creative | GameMode::Spectator));

    if has_flight {
        if let Some(mut abilities) = player.abilities(host) {
            if !abilities.may_fly {
                abilities.may_fly = true;
                let _ = player.set_abilities(host, abilities);
            }
        }
        if let Ok(mut guard) = FLIGHT_GRANTED.lock() {
            guard.insert(uuid);
        }
    } else {
        let was_granted = FLIGHT_GRANTED
            .lock()
            .map(|mut g| g.remove(&uuid))
            .unwrap_or(false);
        if was_granted && !is_creative_or_spectator {
            if let Some(mut abilities) = player.abilities(host) {
                if abilities.may_fly || abilities.flying {
                    abilities.may_fly = false;
                    abilities.flying = false;
                    let _ = player.set_abilities(host, abilities);
                }
            }
        }
    }
}

fn apply_step_assist_augment(
    host: &mut dyn ServerHost,
    living: mod_api::LivingRef,
    uuid: u128,
    has_step_assist: bool,
) {
    let Ok(mod_id) = Identifier::parse(STEP_ASSIST_MODIFIER_ID) else {
        return;
    };
    if has_step_assist {
        let modifier = AttributeModifier::new(mod_id, 0.5, AttributeOperation::AddValue);
        let _ = living.replace_attribute_modifier(
            host,
            "minecraft:step_height",
            modifier,
            ModifierLifetime::Transient,
        );
        if let Ok(mut guard) = STEP_ASSIST_GRANTED.lock() {
            guard.insert(uuid);
        }
    } else {
        let was_granted = STEP_ASSIST_GRANTED
            .lock()
            .map(|mut g| g.remove(&uuid))
            .unwrap_or(false);
        if was_granted {
            let _ = living.remove_attribute_modifier(host, "minecraft:step_height", &mod_id);
        }
    }
}

fn collect_table_augments(host: &dyn Host, items: &[Option<ItemStack>]) -> Vec<String> {
    let mut out = Vec::with_capacity(2);
    for slot_idx in 1..=2 {
        if let Some(stack) = items.get(slot_idx).and_then(|s| s.as_ref()) {
            if stack.count() > 0 {
                let id = stack.item().id(host);
                let bare = bare_id(&id);
                if is_augment(bare) {
                    out.push(bare.to_string());
                }
            }
        }
    }
    out
}

fn merge_effect(
    map: &mut BTreeMap<&'static str, (i32, i32)>,
    effect_id: &'static str,
    amplifier: i32,
    duration: i32,
) {
    map.entry(effect_id)
        .and_modify(|(amp, dur)| {
            if amplifier > *amp {
                *amp = amplifier;
            }
            if duration > *dur {
                *dur = duration;
            }
        })
        .or_insert((amplifier, duration));
}

fn is_unbreakable_or_protected(block_id: &str) -> bool {
    matches!(
        block_id,
        "minecraft:air"
            | "minecraft:cave_air"
            | "minecraft:void_air"
            | "minecraft:water"
            | "minecraft:lava"
            | "minecraft:bedrock"
            | "minecraft:barrier"
            | "minecraft:command_block"
            | "minecraft:chain_command_block"
            | "minecraft:repeating_command_block"
            | "minecraft:structure_block"
            | "minecraft:jigsaw"
            | "minecraft:end_portal"
            | "minecraft:end_portal_frame"
            | "minecraft:end_gateway"
            | "minecraft:nether_portal"
            | "minecraft:reinforced_deepslate"
            | "minecraft:spawner"
            | "minecraft:trial_spawner"
            | "minecraft:vault"
            | "minecraft:light"
    )
}

fn compound_get<'a>(map: &'a Compound, key: &str) -> Option<&'a Tag> {
    map.iter()
        .find_map(|(k, v)| (k.to_string_lossy() == key).then_some(v))
}

fn compound_remove(map: &mut Compound, key: &str) {
    let found = map
        .keys()
        .find(|k| k.to_string_lossy() == key)
        .cloned();
    if let Some(k) = found {
        map.remove(&k);
    }
}

fn format_augment_label(bare_aug: &str) -> String {
    bare_aug
        .strip_suffix("_augment")
        .unwrap_or(bare_aug)
        .split('_')
        .map(|word| match word {
            "i" => "I".to_string(),
            "ii" => "II".to_string(),
            "iii" => "III".to_string(),
            "iv" => "IV".to_string(),
            "v" => "V".to_string(),
            "aoe" => "AoE".to_string(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn fnv1a_32(s: &str) -> i32 {
    let mut hash: u32 = 0x811c_9dc5;
    for b in s.as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_eligibility_matches_ma_tiers_and_suffixes() {
        assert!(is_tilling_tool("mysticalagriculture:inferium_hoe"));
        assert!(is_tilling_tool("mysticalagriculture:supremium_sickle"));
        assert!(is_tilling_tool("mysticalagriculture:imperium_scythe"));
        assert!(is_tilling_tool("mysticalagriculture:awakened_supremium_staff"));
        assert!(!is_tilling_tool("mysticalagriculture:inferium_shovel"));
        assert!(!is_tilling_tool("mysticalagriculture:diamond_sickle"));
        assert!(!is_tilling_tool("minecraft:diamond_hoe"));

        assert!(is_pathing_tool("mysticalagriculture:prudentium_shovel"));
        assert!(is_pathing_tool("mysticalagriculture:tertium_staff"));
        assert!(!is_pathing_tool("mysticalagriculture:tertium_hoe"));
        assert!(!is_pathing_tool("minecraft:netherite_shovel"));

        assert!(is_attack_tool("mysticalagriculture:inferium_sword"));
        assert!(is_attack_tool("mysticalagriculture:prudentium_axe"));
        assert!(is_attack_tool("mysticalagriculture:supremium_scythe"));
        assert!(is_attack_tool("mysticalagriculture:awakened_supremium_staff"));
        assert!(!is_attack_tool("mysticalagriculture:supremium_hoe"));
        assert!(!is_attack_tool("mysticalagriculture:supremium_shovel"));
        assert!(!is_attack_tool("minecraft:diamond_sword"));
    }

    #[test]
    fn aoe_radii_resolve_highest_tier() {
        let till = vec![
            "tilling_aoe_i_augment".to_string(),
            "tilling_aoe_iv_augment".to_string(),
        ];
        assert_eq!(max_tier_from_augments(&till, "tilling_aoe"), Some(4));

        let path = vec!["pathing_aoe_ii_augment".to_string()];
        assert_eq!(max_tier_from_augments(&path, "pathing_aoe"), Some(2));

        let atk_i = vec!["attack_aoe_i_augment".to_string()];
        let atk_ii = vec!["attack_aoe_ii_augment".to_string()];
        let atk_iii = vec!["attack_aoe_iii_augment".to_string()];
        let atk_invalid = vec!["attack_aoe_iv_augment".to_string()];
        assert_eq!(attack_aoe_radius_from_augments(&atk_i), Some(2.0));
        assert_eq!(attack_aoe_radius_from_augments(&atk_ii), Some(3.0));
        assert_eq!(attack_aoe_radius_from_augments(&atk_iii), Some(4.0));
        assert_eq!(attack_aoe_radius_from_augments(&atk_invalid), None);
    }

    #[test]
    fn block_conversion_mappings_match_vanilla_rules() {
        assert_eq!(till_target_block("minecraft:grass_block"), Some("minecraft:farmland"));
        assert_eq!(till_target_block("minecraft:dirt"), Some("minecraft:farmland"));
        assert_eq!(till_target_block("minecraft:dirt_path"), Some("minecraft:farmland"));
        assert_eq!(till_target_block("minecraft:coarse_dirt"), Some("minecraft:dirt"));
        assert_eq!(till_target_block("minecraft:rooted_dirt"), Some("minecraft:dirt"));
        assert_eq!(till_target_block("minecraft:farmland"), None);
        assert_eq!(till_target_block("minecraft:stone"), None);

        assert_eq!(path_target_block("minecraft:grass_block"), Some("minecraft:dirt_path"));
        assert_eq!(path_target_block("minecraft:dirt"), Some("minecraft:dirt_path"));
        assert_eq!(path_target_block("minecraft:podzol"), Some("minecraft:dirt_path"));
        assert_eq!(path_target_block("minecraft:mycelium"), Some("minecraft:dirt_path"));
        assert_eq!(path_target_block("minecraft:coarse_dirt"), Some("minecraft:dirt_path"));
        assert_eq!(path_target_block("minecraft:rooted_dirt"), Some("minecraft:dirt_path"));
        assert_eq!(path_target_block("minecraft:dirt_path"), None);
        assert_eq!(path_target_block("minecraft:bedrock"), None);
    }

    #[test]
    fn reentrancy_guard_and_clear_runtime_state_reset_flags() {
        static TEST_FLAG: AtomicBool = AtomicBool::new(false);
        {
            let guard = ReentrancyGuard::enter(&TEST_FLAG);
            assert!(guard.is_some());
            assert!(ReentrancyGuard::enter(&TEST_FLAG).is_none());
        }
        assert!(ReentrancyGuard::enter(&TEST_FLAG).is_some());

        IN_AOE_BREAK.store(true, Ordering::SeqCst);
        IN_AOE_TILL.store(true, Ordering::SeqCst);
        IN_AOE_PATH.store(true, Ordering::SeqCst);
        IN_AOE_ATTACK.store(true, Ordering::SeqCst);
        clear_runtime_state();
        assert!(!IN_AOE_BREAK.load(Ordering::SeqCst));
        assert!(!IN_AOE_TILL.load(Ordering::SeqCst));
        assert!(!IN_AOE_PATH.load(Ordering::SeqCst));
        assert!(!IN_AOE_ATTACK.load(Ordering::SeqCst));
    }
}
