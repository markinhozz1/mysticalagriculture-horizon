//! Passo 4 — Real Enchanter NBT enchantments, Experience Droplet/Capsule,
//! Soulium Dagger + Soul Jar soul collection, and Infusion Crystal durability.
//!
//! Self-contained module ready to be wired into `mod/src/lib.rs` against
//! Horizon SDK `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (Minecraft 26.3).

use mod_api::{Compound, Identifier, ItemStack, ServerHost, Tag, Text};

/// XP points granted by consuming one `mysticalagriculture:experience_droplet`.
pub const EXPERIENCE_DROPLET_XP: u32 = 10;

/// Maximum XP points stored in a single `mysticalagriculture:experience_capsule`.
pub const EXPERIENCE_CAPSULE_CAPACITY: i32 = 1200;

/// Maximum durability of a standard `mysticalagriculture:infusion_crystal`.
/// `mysticalagriculture:master_infusion_crystal` has infinite uses.
pub const INFUSION_CRYSTAL_MAX_DAMAGE: u32 = 1000;

/// Default maximum souls a `mysticalagriculture:soul_jar` can hold for a mob type.
pub const DEFAULT_SOUL_JAR_CAPACITY: i32 = 10;

const EXPERIENCE_DROPLET_ID: &str = "mysticalagriculture:experience_droplet";
const EXPERIENCE_CAPSULE_ID: &str = "mysticalagriculture:experience_capsule";
const SOULIUM_DAGGER_ID: &str = "mysticalagriculture:soulium_dagger";
const SOUL_JAR_ID: &str = "mysticalagriculture:soul_jar";
const INFUSION_CRYSTAL_ID: &str = "mysticalagriculture:infusion_crystal";
const MASTER_INFUSION_CRYSTAL_ID: &str = "mysticalagriculture:master_infusion_crystal";
const OFFHAND_SLOT: u32 = 40;

// ---------------------------------------------------------------------------
// Internal NBT helpers (avoid naming unexported `JavaString` directly)
// ---------------------------------------------------------------------------

fn nbt_get<'a>(compound: &'a Compound, key: &str) -> Option<&'a Tag> {
    compound
        .iter()
        .find(|(k, _)| k.to_string_lossy() == key)
        .map(|(_, v)| v)
}

fn read_custom_data(stack: &ItemStack) -> Compound {
    let Some(components) = stack.components() else {
        return Compound::new();
    };
    match nbt_get(components.as_nbt(), "minecraft:custom_data") {
        Some(Tag::Compound(data)) => data.clone(),
        _ => Compound::new(),
    }
}

fn write_custom_data(stack: &mut ItemStack, data: Compound) -> bool {
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(data));
    stack.apply_components(&patch).is_ok()
}

fn read_nbt_i32(compound: &Compound, key: &str) -> Option<i32> {
    match nbt_get(compound, key)? {
        Tag::Int(v) => Some(*v),
        Tag::Short(v) => Some(i32::from(*v)),
        Tag::Byte(v) => Some(i32::from(*v)),
        Tag::Long(v) => i32::try_from(*v).ok(),
        Tag::Float(bits) => Some(f32::from_bits(*bits) as i32),
        Tag::Double(bits) => Some(f64::from_bits(*bits) as i32),
        _ => None,
    }
}

fn read_nbt_string(compound: &Compound, key: &str) -> Option<String> {
    match nbt_get(compound, key)? {
        Tag::String(s) => Some(s.to_string_lossy()),
        _ => None,
    }
}

fn bare_ma_id(item_id: &str) -> &str {
    item_id
        .strip_prefix("mysticalagriculture:")
        .unwrap_or(item_id)
}

fn format_mob_display_name(entity_type_id: &str) -> String {
    let bare = entity_type_id
        .split_once(':')
        .map(|(_, name)| name)
        .unwrap_or(entity_type_id);
    bare.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Exact vanilla Minecraft total XP points required to reach `level`.
fn total_xp_for_level(level: i32) -> i32 {
    if level <= 0 {
        0
    } else if level <= 16 {
        level * level + 6 * level
    } else if level <= 31 {
        let l = level as f64;
        (2.5 * l * l - 40.5 * l + 360.0).floor() as i32
    } else {
        let l = level as f64;
        (4.5 * l * l - 162.5 * l + 2220.0).floor() as i32
    }
}

// ---------------------------------------------------------------------------
// 1. Real Enchanter NBT Enchanted Books
// ---------------------------------------------------------------------------

/// Create a `minecraft:enchanted_book` with `minecraft:stored_enchantments`
/// set to `{ levels: { <enchantment_id>: 1 } }` (Horizon 26.3 component format).
pub fn create_enchanted_book(host: &dyn ServerHost, enchantment_id: &str) -> Option<ItemStack> {
    create_enchanted_book_with_level(host, enchantment_id, 1)
}

/// Create a `minecraft:enchanted_book` with `minecraft:stored_enchantments`
/// set to `{ levels: { <enchantment_id>: level } }`.
pub fn create_enchanted_book_with_level(
    host: &dyn ServerHost,
    enchantment_id: &str,
    level: i32,
) -> Option<ItemStack> {
    let ident = Identifier::parse("minecraft:enchanted_book").ok()?;
    let key = host.item_key(&ident)?;
    let mut stack = ItemStack::new(key, 1)?;

    let mut levels = Compound::new();
    levels.insert(enchantment_id.into(), Tag::Int(level.max(1)));

    let mut stored = Compound::new();
    stored.insert("levels".into(), Tag::Compound(levels));

    let mut patch = Compound::new();
    patch.insert("minecraft:stored_enchantments".into(), Tag::Compound(stored));

    stack.apply_components(&patch).ok()?;
    Some(stack)
}

/// Place a pre-built `ItemStack` (such as an enchanted book with NBT components)
/// into an empty container slot, returning `true` if inserted.
pub fn try_insert_stack_into_slot(
    items: &mut [Option<ItemStack>],
    slot: usize,
    stack: ItemStack,
) -> bool {
    let Some(target) = items.get_mut(slot) else {
        return false;
    };
    if target.is_some() {
        return false;
    }
    *target = Some(stack);
    true
}

// ---------------------------------------------------------------------------
// 2. Experience Droplet & Experience Capsule
// ---------------------------------------------------------------------------

/// Returns `true` if `item_id` is an XP consumable/storage item handled by
/// [`handle_use_xp_item`].
pub fn is_xp_item(item_id: &str) -> bool {
    matches!(
        bare_ma_id(item_id),
        "experience_droplet" | "experience_capsule"
    )
}

/// Read the stored XP points from an `experience_capsule` stack's
/// `minecraft:custom_data`.
pub fn capsule_stored_xp(stack: &ItemStack) -> i32 {
    let data = read_custom_data(stack);
    read_nbt_i32(&data, "experience")
        .unwrap_or(0)
        .clamp(0, EXPERIENCE_CAPSULE_CAPACITY)
}

/// Handle right-clicking `mysticalagriculture:experience_droplet` or
/// `mysticalagriculture:experience_capsule`.
///
/// - **Experience Droplet**: consumes 1 droplet (unless player has infinite
///   materials / creative mode) and grants [`EXPERIENCE_DROPLET_XP`] XP points.
/// - **Experience Capsule**: stores/releases XP via `minecraft:custom_data`
///   (`experience: Int`, up to [`EXPERIENCE_CAPSULE_CAPACITY`]).
///   - Sneaking + right-click releases stored XP back to the player.
///   - Normal right-click stores the player's XP into the capsule (or releases
///     stored XP if the capsule is full or the player has 0 XP).
///
/// Returns `true` if the interaction was handled.
pub fn handle_use_xp_item(
    host: &mut dyn ServerHost,
    player_uuid: u128,
    item_id: &str,
) -> bool {
    match bare_ma_id(item_id) {
        "experience_droplet" => handle_use_experience_droplet(host, player_uuid),
        "experience_capsule" => handle_use_experience_capsule(host, player_uuid),
        _ => false,
    }
}

fn find_held_item_slot(
    host: &dyn ServerHost,
    player: mod_api::PlayerRef,
    expected_id: &str,
) -> Option<(u32, ItemStack)> {
    let selected = player.selected_slot(host)? as u32;
    let inv = player.inventory_slots(host)?;

    // Prefer main hand (selected hotbar slot), fall back to offhand.
    if let Some((slot, stack)) = inv
        .iter()
        .find(|(slot, s)| *slot == selected && s.item().id(host) == expected_id && s.count() > 0)
    {
        return Some((*slot, stack.clone()));
    }
    inv.into_iter()
        .find(|(slot, s)| *slot == OFFHAND_SLOT && s.item().id(host) == expected_id && s.count() > 0)
}

fn handle_use_experience_droplet(host: &mut dyn ServerHost, player_uuid: u128) -> bool {
    let Some(player) = host.player(player_uuid) else {
        return false;
    };
    let Some((slot, stack)) = find_held_item_slot(host, player, EXPERIENCE_DROPLET_ID) else {
        return false;
    };

    let creative = player.has_infinite_materials(host) == Some(true);
    if !creative {
        let _ = player.set_inventory_slot(host, slot, stack.shrink(1));
    }
    player.give_experience_points(host, EXPERIENCE_DROPLET_XP)
}

fn handle_use_experience_capsule(host: &mut dyn ServerHost, player_uuid: u128) -> bool {
    let Some(player) = host.player(player_uuid) else {
        return false;
    };
    let Some((slot, mut stack)) = find_held_item_slot(host, player, EXPERIENCE_CAPSULE_ID) else {
        return false;
    };
    let Some(exp) = player.experience(host) else {
        return false;
    };
    let xp_needed = player.xp_needed_for_next_level(host).unwrap_or(7).max(1);
    let current_xp = total_xp_for_level(exp.level)
        .saturating_add((exp.progress.clamp(0.0, 1.0) * xp_needed as f32).round() as i32)
        .max(0);

    let stored = capsule_stored_xp(&stack);
    let sneaking = player.entity().is_shift_key_down(host).unwrap_or(false);
    let free_space = (EXPERIENCE_CAPSULE_CAPACITY - stored).max(0);

    // Sneak-use releases XP; normal use stores XP (or releases if nothing can be stored).
    let should_release = if sneaking {
        stored > 0
    } else {
        (free_space == 0 || current_xp == 0) && stored > 0
    };

    if should_release {
        let mut data = read_custom_data(&stack);
        data.insert("experience".into(), Tag::Int(0));
        if !write_custom_data(&mut stack, data) {
            return false;
        }
        let _ = player.set_inventory_slot(host, slot, Some(stack));
        let _ = player.give_experience_points(host, stored as u32);
        let _ = player.tell(
            host,
            Text::literal(format!(
                "Experience Capsule: released {stored} XP (0/{EXPERIENCE_CAPSULE_CAPACITY})"
            )),
        );
        return true;
    }

    if current_xp > 0 && free_space > 0 {
        let transfer = current_xp.min(free_space);
        let remaining_player_xp = (current_xp - transfer).max(0);
        let new_stored = stored + transfer;

        // Reset player XP cleanly to 0, then restore the exact remaining points.
        let _ = player.give_levels(host, -(exp.level.saturating_add(1)));
        if remaining_player_xp > 0 {
            let _ = player.give_experience_points(host, remaining_player_xp as u32);
        }

        let mut data = read_custom_data(&stack);
        data.insert("experience".into(), Tag::Int(new_stored));
        if !write_custom_data(&mut stack, data) {
            return false;
        }
        let _ = player.set_inventory_slot(host, slot, Some(stack));
        let _ = player.tell(
            host,
            Text::literal(format!(
                "Experience Capsule: stored {transfer} XP ({new_stored}/{EXPERIENCE_CAPSULE_CAPACITY})"
            )),
        );
        return true;
    }

    let _ = player.tell(
        host,
        Text::literal(format!(
            "Experience Capsule: {stored}/{EXPERIENCE_CAPSULE_CAPACITY} XP"
        )),
    );
    true
}

// ---------------------------------------------------------------------------
// 3. Soulium Dagger + Soul Jar
// ---------------------------------------------------------------------------

/// Maximum souls a `mysticalagriculture:soul_jar` can hold for `mob_type`.
pub fn soul_jar_capacity(mob_type: &str) -> i32 {
    match mob_type {
        "minecraft:chicken"
        | "minecraft:cow"
        | "minecraft:pig"
        | "minecraft:sheep"
        | "minecraft:rabbit"
        | "minecraft:squid"
        | "minecraft:cod"
        | "minecraft:salmon"
        | "minecraft:turtle"
        | "minecraft:armadillo"
        | "minecraft:bee" => 6,
        _ => DEFAULT_SOUL_JAR_CAPACITY,
    }
}

/// Read `(mob_type, souls)` from a `mysticalagriculture:soul_jar` stack's
/// `minecraft:custom_data`.
pub fn soul_jar_contents(stack: &ItemStack) -> (Option<String>, i32) {
    let data = read_custom_data(stack);
    let mob_type = read_nbt_string(&data, "mob_type").filter(|s| !s.is_empty());
    let souls = read_nbt_i32(&data, "souls").unwrap_or(0).max(0);
    if mob_type.is_none() || souls == 0 {
        (None, 0)
    } else {
        (mob_type, souls)
    }
}

/// Handle a mob kill by a player: if the killer is holding
/// `mysticalagriculture:soulium_dagger`, finds a compatible (same `mob_type`
/// and not full, or empty) `mysticalagriculture:soul_jar` in their inventory,
/// increments `souls` and sets `mob_type` in `minecraft:custom_data`, and
/// notifies the player via `player.tell`.
///
/// Returns `true` if a soul was captured into a Soul Jar.
pub fn handle_soulium_kill(
    host: &mut dyn ServerHost,
    killer_uuid: u128,
    victim_entity_type_id: &str,
) -> bool {
    if victim_entity_type_id.is_empty() || victim_entity_type_id == "minecraft:player" {
        return false;
    }

    let Some(player) = host.player(killer_uuid) else {
        return false;
    };
    let Some(selected) = player.selected_slot(host) else {
        return false;
    };
    let Some(inv) = player.inventory_slots(host) else {
        return false;
    };

    let holding_dagger = inv.iter().any(|(slot, stack)| {
        (*slot == selected as u32 || *slot == OFFHAND_SLOT)
            && stack.count() > 0
            && stack.item().id(host) == SOULIUM_DAGGER_ID
    });
    if !holding_dagger {
        return false;
    }

    let capacity = soul_jar_capacity(victim_entity_type_id);

    // Pass 1: prefer a non-full Soul Jar already bound to this mob type.
    // Pass 2: fall back to the first empty Soul Jar in inventory.
    let mut empty_candidate: Option<(u32, ItemStack)> = None;
    let mut chosen: Option<(u32, ItemStack, i32)> = None;

    for (slot, stack) in inv {
        if stack.count() == 0 || stack.item().id(host) != SOUL_JAR_ID {
            continue;
        }
        let (mob_type, souls) = soul_jar_contents(&stack);
        match mob_type {
            Some(ref existing) if existing == victim_entity_type_id && souls < capacity => {
                chosen = Some((slot, stack, souls));
                break;
            }
            None if empty_candidate.is_none() => {
                empty_candidate = Some((slot, stack));
            }
            _ => {}
        }
    }

    let (jar_slot, mut jar_stack, current_souls) = match chosen {
        Some(found) => found,
        None => match empty_candidate {
            Some((slot, stack)) => (slot, stack, 0),
            None => return false,
        },
    };

    let new_souls = (current_souls + 1).min(capacity);
    let mut data = read_custom_data(&jar_stack);
    data.insert("mob_type".into(), Tag::String(victim_entity_type_id.into()));
    data.insert("souls".into(), Tag::Int(new_souls));
    if !write_custom_data(&mut jar_stack, data) {
        return false;
    }

    let _ = player.set_inventory_slot(host, jar_slot, Some(jar_stack));
    let mob_name = format_mob_display_name(victim_entity_type_id);
    let _ = player.tell(
        host,
        Text::literal(format!(
            "Soul Jar ({mob_name}): {new_souls}/{capacity} souls"
        )),
    );
    true
}

// ---------------------------------------------------------------------------
// 4. Infusion Crystal Durability
// ---------------------------------------------------------------------------

/// Maximum damage (durability) of `mysticalagriculture:infusion_crystal` (1000).
pub const fn infusion_crystal_max_damage() -> u32 {
    INFUSION_CRYSTAL_MAX_DAMAGE
}

/// Returns `true` if `item_id` is the standard (1000-use) Infusion Crystal.
pub fn is_infusion_crystal(item_id: &str) -> bool {
    bare_ma_id(item_id) == "infusion_crystal"
}

/// Returns `true` if `item_id` is the infinite-use Master Infusion Crystal.
pub fn is_master_infusion_crystal(item_id: &str) -> bool {
    bare_ma_id(item_id) == "master_infusion_crystal"
}

/// Apply `amount` points of durability damage to an Infusion Crystal stack.
///
/// - `mysticalagriculture:master_infusion_crystal` is infinite and returned
///   unchanged as `Some(stack)`.
/// - `mysticalagriculture:infusion_crystal` increments damage up to its max
///   durability ([`INFUSION_CRYSTAL_MAX_DAMAGE`] = 1000), returning `None`
///   when broken.
/// - Any other item is returned unchanged as `Some(stack)`.
pub fn damage_infusion_crystal(
    host: &dyn ServerHost,
    mut stack: ItemStack,
    amount: u32,
) -> Option<ItemStack> {
    let id = stack.item().id(host);
    if is_master_infusion_crystal(&id) {
        return Some(stack);
    }
    if !is_infusion_crystal(&id) {
        return Some(stack);
    }

    let max_damage = host
        .max_damage(stack.item())
        .unwrap_or(INFUSION_CRYSTAL_MAX_DAMAGE);
    let next_damage = stack.damage().saturating_add(amount);
    if next_damage >= max_damage {
        return None;
    }
    stack.set_damage(next_damage);
    Some(stack)
}

/// Remaining uses for an Infusion Crystal, or `None` if it is a
/// `master_infusion_crystal` (infinite) or not an infusion crystal.
pub fn infusion_crystal_remaining_uses(host: &dyn ServerHost, stack: &ItemStack) -> Option<u32> {
    let id = stack.item().id(host);
    if !is_infusion_crystal(&id) {
        return None;
    }
    let max_damage = host
        .max_damage(stack.item())
        .unwrap_or(INFUSION_CRYSTAL_MAX_DAMAGE);
    Some(max_damage.saturating_sub(stack.damage()))
}
