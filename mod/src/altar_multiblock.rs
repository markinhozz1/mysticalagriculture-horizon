//! Physical multiblock support for the Mystical Agriculture Infusion Altar and Awakening Altar.
//!
//! Provides:
//! - Per-world persistent storage (`host.world_data_files()`) mapping pedestal/vessel `[i32; 3]`
//!   positions to `(item_id, count)`, lazy-loaded on the first running `server_tick`, flushed on
//!   `server_stopping`, and flushed + cleared on `WorldCloseFinal | WorldCloseFailed`.
//! - [`interact_pedestal_or_vessel`]: right-clicking `infusion_pedestal`, `awakening_pedestal`,
//!   or `essence_vessel` inserts 1 item (or up to 40 elemental essence for `essence_vessel`) from
//!   the player's main hand, or extracts the stored item when clicking with an empty hand.
//! - [`trigger_physical_altar`]: right-clicking `infusion_altar` or `awakening_altar` with
//!   `mysticalagriculture:wand` scans the authentic 3-block radius ring of pedestals/vessels,
//!   matches against `mysticalagriculture_core::{find_infusion_recipe, find_awakening_recipe}`
//!   using the center item from the altar's slot 0 (or player's offhand), consumes inputs,
//!   persists state, and awards the crafted output.

use mod_api::{
    ConfigPath, HostTransaction, Identifier, ItemKey, ItemPlace, ItemResource, ItemStack, LevelRef,
    PlayerRef, ServerHost, Text, WorldPhase,
};
use mysticalagriculture_core::{find_awakening_recipe, find_infusion_recipe};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// World-scoped persistence file under `<save>/horizon-mod-data/mysticalagriculture/`.
const STORE_FILE: &str = "altar_pedestals.tsv";

/// Maximum elemental essence stored in a single `mysticalagriculture:essence_vessel`.
pub const ESSENCE_VESSEL_CAPACITY: u32 = 40;

/// Authentic Mystical Agriculture 8-pedestal ring offsets around an Infusion Altar (radius 3).
pub const INFUSION_PEDESTAL_OFFSETS: [[i32; 3]; 8] = [
    [0, 0, -3],  // N
    [2, 0, -2],  // NE
    [3, 0, 0],   // E
    [2, 0, 2],   // SE
    [0, 0, 3],   // S
    [-2, 0, 2],  // SW
    [-3, 0, 0],  // W
    [-2, 0, -2], // NW
];

/// Authentic Mystical Agriculture diagonal offsets for the 4 Awakening Pedestals.
pub const AWAKENING_PEDESTAL_OFFSETS: [[i32; 3]; 4] = [
    [2, 0, -2],  // NE
    [2, 0, 2],   // SE
    [-2, 0, 2],  // SW
    [-2, 0, -2], // NW
];

/// Authentic Mystical Agriculture cardinal offsets for the 4 Essence Vessels.
pub const ESSENCE_VESSEL_OFFSETS: [[i32; 3]; 4] = [
    [0, 0, -3], // N
    [3, 0, 0],  // E
    [0, 0, 3],  // S
    [-3, 0, 0], // W
];

/// Player inventory slot index for the offhand in Horizon (`0..8` hotbar, `9..35` main, `36..39` armor, `40` offhand).
const OFFHAND_SLOT: u32 = 40;

#[derive(Default)]
struct AltarStore {
    loaded: bool,
    dirty: bool,
    entries: BTreeMap<[i32; 3], (String, u32)>,
}

static STORE: Mutex<Option<AltarStore>> = Mutex::new(None);

fn with_store<R>(f: impl FnOnce(&mut AltarStore) -> R) -> R {
    let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let store = guard.get_or_insert_with(AltarStore::default);
    f(store)
}

fn serialize_store(entries: &BTreeMap<[i32; 3], (String, u32)>) -> Vec<u8> {
    let mut out = String::new();
    for (&[x, y, z], (item_id, count)) in entries {
        if *count > 0 && !item_id.is_empty() {
            out.push_str(&format!("{x}\t{y}\t{z}\t{count}\t{item_id}\n"));
        }
    }
    out.into_bytes()
}

fn deserialize_store(bytes: &[u8]) -> BTreeMap<[i32; 3], (String, u32)> {
    let mut map = BTreeMap::new();
    let Ok(text) = std::str::from_utf8(bytes) else {
        return map;
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.splitn(5, '\t');
        let (Some(xs), Some(ys), Some(zs), Some(cs), Some(item_id)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        let (Ok(x), Ok(y), Ok(z), Ok(count)) = (
            xs.parse::<i32>(),
            ys.parse::<i32>(),
            zs.parse::<i32>(),
            cs.parse::<u32>(),
        ) else {
            continue;
        };
        if count > 0 && !item_id.is_empty() {
            map.insert([x, y, z], (item_id.to_owned(), count));
        }
    }
    map
}

/// Lazy-load the per-world pedestal/vessel store on the first running server tick.
///
/// Also synchronizes floating `minecraft:item_display` entities on initial load and performs
/// lightweight periodic maintenance when pedestals enter loaded chunks.
///
/// Call this from `Hooks::server_tick` when
/// `matches!(event.phase, ServerTickPhase::ServerTickEnd { world_running: true })`.
pub fn ensure_loaded(host: &mut dyn ServerHost) {
    let already_loaded = with_store(|s| s.loaded);
    if already_loaded {
        if crate::pedestal_display::advance_maintenance_tick() {
            let snapshot = with_store(|s| {
                if s.entries.is_empty() {
                    None
                } else {
                    Some(s.entries.clone())
                }
            });
            if let Some(entries) = snapshot {
                crate::pedestal_display::maintain_loaded_displays(host, &entries, false);
            }
        }
        return;
    }
    let loaded_entries = ConfigPath::new(STORE_FILE)
        .ok()
        .and_then(|cp| host.world_data_files().read(&cp).ok())
        .map(|bytes| deserialize_store(&bytes))
        .unwrap_or_default();

    let snapshot = with_store(|s| {
        if !s.loaded {
            s.entries = loaded_entries;
            s.loaded = true;
            s.dirty = false;
        }
        if s.entries.is_empty() {
            None
        } else {
            Some(s.entries.clone())
        }
    });
    if let Some(entries) = snapshot {
        crate::pedestal_display::maintain_loaded_displays(host, &entries, true);
    }
}

/// Explicitly synchronize floating item displays for all stored pedestals/vessels in `level`.
pub fn sync_loaded_displays(host: &mut dyn ServerHost, level: LevelRef) {
    ensure_loaded(host);
    let snapshot = with_store(|s| {
        if s.entries.is_empty() {
            None
        } else {
            Some(s.entries.clone())
        }
    });
    if let Some(entries) = snapshot {
        crate::pedestal_display::sync_loaded_displays(host, level, &entries);
    }
}

/// Flush pending pedestal/vessel state to `<save>/horizon-mod-data/mysticalagriculture/altar_pedestals.tsv`.
pub fn flush_dirty(host: &mut dyn ServerHost) {
    let payload = with_store(|s| {
        if !s.dirty {
            return None;
        }
        let bytes = serialize_store(&s.entries);
        s.dirty = false;
        Some(bytes)
    });
    if let (Some(bytes), Ok(cp)) = (payload, ConfigPath::new(STORE_FILE)) {
        if host.world_data_files().write(&cp, &bytes).is_err() {
            with_store(|s| s.dirty = true);
        }
    }
}

/// Flush dirty pedestal/vessel state when the server is stopping (`Hooks::server_stopping`).
pub fn on_server_stopping(host: &mut dyn ServerHost) {
    flush_dirty(host);
}

/// Flush and clear all in-memory pedestal/vessel state when the world closes (`Hooks::world_lifecycle`).
///
/// Prevents cross-world state leaks when switching saves within one client session.
pub fn on_world_lifecycle(host: &mut dyn ServerHost, phase: WorldPhase) {
    if matches!(
        phase,
        WorldPhase::WorldCloseFinal | WorldPhase::WorldCloseFailed
    ) {
        flush_dirty(host);
        let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
        crate::pedestal_display::clear_runtime_state();
    }
}

/// Returns `true` if `block_id` is an `infusion_pedestal`, `awakening_pedestal`, or `essence_vessel`.
pub fn is_pedestal_or_vessel_block(block_id: &str) -> bool {
    matches!(
        block_id.strip_prefix("mysticalagriculture:").unwrap_or(block_id),
        "infusion_pedestal" | "awakening_pedestal" | "essence_vessel"
    )
}

/// Returns `true` if `block_id` is an `infusion_altar` or `awakening_altar`.
pub fn is_physical_altar_block(block_id: &str) -> bool {
    matches!(
        block_id.strip_prefix("mysticalagriculture:").unwrap_or(block_id),
        "infusion_altar" | "awakening_altar"
    )
}

/// Returns `true` if `item_id` is one of the 4 elemental essences accepted by an Essence Vessel.
pub fn is_elemental_essence(item_id: &str) -> bool {
    matches!(
        item_id,
        "mysticalagriculture:air_essence"
            | "mysticalagriculture:earth_essence"
            | "mysticalagriculture:water_essence"
            | "mysticalagriculture:fire_essence"
    )
}

/// Inspect the stored `(item_id, count)` on a pedestal or vessel at `pos`.
pub fn get_pedestal_item(pos: [i32; 3]) -> Option<(String, u32)> {
    with_store(|s| s.entries.get(&pos).cloned())
}

/// Remove and return any stored item at `pos` (e.g. when a pedestal or vessel is broken),
/// persisting the change immediately and discarding its floating item display.
pub fn remove_pedestal_at(host: &mut dyn ServerHost, pos: [i32; 3]) -> Option<(String, u32)> {
    ensure_loaded(host);
    let removed = with_store(|s| {
        let prev = s.entries.remove(&pos);
        if prev.is_some() {
            s.dirty = true;
        }
        prev
    });
    if removed.is_some() {
        flush_dirty(host);
    }
    crate::pedestal_display::remove_pedestal_display(host, pos);
    removed
}

/// Remove and return any stored item at `pos` in a known `level`, persisting the change
/// immediately and discarding its floating item display.
pub fn remove_pedestal_at_in_level(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
) -> Option<(String, u32)> {
    ensure_loaded(host);
    let removed = with_store(|s| {
        let prev = s.entries.remove(&pos);
        if prev.is_some() {
            s.dirty = true;
        }
        prev
    });
    if removed.is_some() {
        flush_dirty(host);
    }
    crate::pedestal_display::remove_pedestal_display_in_level(host, level, pos);
    removed
}

fn block_id_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<String> {
    let key = level.block(host, pos)?;
    Some(key.id(host))
}

fn lookup_item_key(host: &dyn ServerHost, item_id: &str) -> Option<ItemKey> {
    let ident = Identifier::parse(item_id).ok()?;
    host.item_key(&ident)
}

fn short_name(item_id: &str) -> &str {
    item_id
        .split_once(':')
        .map(|(_, path)| path)
        .unwrap_or(item_id)
}

fn give_item_to_player(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    item_id: &str,
    mut count: u32,
) {
    let Some(key) = lookup_item_key(host, item_id) else {
        return;
    };
    while count > 0 {
        let give = count.min(64);
        if let Some(stack) = ItemStack::new(key, give) {
            let _ = player.give_stack(host, stack);
        }
        count -= give;
    }
}

/// Handle a player right-clicking an `infusion_pedestal`, `awakening_pedestal`, or `essence_vessel`.
///
/// - With an empty main hand: extracts the stored item(s) back to the player.
/// - With a held item on a pedestal: inserts 1 item if the pedestal is empty.
/// - With an elemental essence on an `essence_vessel`: inserts up to [`ESSENCE_VESSEL_CAPACITY`] (40).
pub fn interact_pedestal_or_vessel(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player_uuid: u128,
    pos: [i32; 3],
) {
    ensure_loaded(host);

    let Some(block_id) = block_id_at(host, level, pos) else {
        return;
    };
    let bare_block = block_id
        .strip_prefix("mysticalagriculture:")
        .unwrap_or(&block_id);
    let block_label = match bare_block {
        "infusion_pedestal" => "Infusion Pedestal",
        "awakening_pedestal" => "Awakening Pedestal",
        "essence_vessel" => "Essence Vessel",
        _ => return,
    };
    let is_vessel = bare_block == "essence_vessel";

    let Some(player) = host.player(player_uuid) else {
        return;
    };
    let Some(sel) = player.selected_slot(host) else {
        return;
    };
    let sel_slot = sel as u32;
    let held_stack = player
        .inventory_slots(host)
        .and_then(|inv| inv.into_iter().find(|(s, _)| *s == sel_slot).map(|(_, st)| st))
        .filter(|st| st.count() > 0);

    // Empty main hand -> extract stored item(s)
    let Some(held) = held_stack else {
        let extracted = with_store(|s| {
            let prev = s.entries.remove(&pos);
            if prev.is_some() {
                s.dirty = true;
            }
            prev
        });
        if let Some((item_id, count)) = extracted {
            flush_dirty(host);
            crate::pedestal_display::sync_pedestal_display(host, level, pos, None);
            give_item_to_player(host, player, &item_id, count);
            let _ = player.tell(
                host,
                Text::literal(format!(
                    "[Mystical Agriculture] Extracted {count}x {} from {block_label}.",
                    short_name(&item_id)
                )),
            );
        } else {
            crate::pedestal_display::sync_pedestal_display(host, level, pos, None);
            let _ = player.tell(
                host,
                Text::literal(format!("[Mystical Agriculture] {block_label} is empty.")),
            );
        }
        return;
    };

    let held_id = held.item().id(host);
    let held_count = held.count();

    if is_vessel {
        if !is_elemental_essence(&held_id) {
            let _ = player.tell(
                host,
                Text::literal(
                    "[Mystical Agriculture] Essence Vessel only accepts Air, Earth, Water, or Fire Essence (up to 40).",
                ),
            );
            return;
        }

        let existing = with_store(|s| s.entries.get(&pos).cloned());
        let current_count = match existing {
            Some((ref cur_id, cur_cnt)) if cur_id != &held_id => {
                let _ = player.tell(
                    host,
                    Text::literal(format!(
                        "[Mystical Agriculture] Essence Vessel already holds {cur_cnt}x {}. Right-click with an empty hand to extract.",
                        short_name(cur_id)
                    )),
                );
                return;
            }
            Some((_, cur_cnt)) => cur_cnt,
            None => 0,
        };

        let space = ESSENCE_VESSEL_CAPACITY.saturating_sub(current_count);
        if space == 0 {
            let _ = player.tell(
                host,
                Text::literal(format!(
                    "[Mystical Agriculture] Essence Vessel is full ({ESSENCE_VESSEL_CAPACITY}/{ESSENCE_VESSEL_CAPACITY} {}).",
                    short_name(&held_id)
                )),
            );
            return;
        }

        let to_insert = held_count.min(space);
        let _ = player.set_inventory_slot(host, sel_slot, held.shrink(to_insert));
        let new_count = current_count + to_insert;
        with_store(|s| {
            s.entries.insert(pos, (held_id.clone(), new_count));
            s.dirty = true;
        });
        flush_dirty(host);
        crate::pedestal_display::sync_pedestal_display(
            host,
            level,
            pos,
            Some((held_id.as_str(), new_count)),
        );

        let _ = player.tell(
            host,
            Text::literal(format!(
                "[Mystical Agriculture] Inserted {to_insert}x {} into Essence Vessel ({new_count}/{ESSENCE_VESSEL_CAPACITY}).",
                short_name(&held_id)
            )),
        );
    } else {
        if let Some((cur_id, cur_cnt)) = with_store(|s| s.entries.get(&pos).cloned()) {
            let _ = player.tell(
                host,
                Text::literal(format!(
                    "[Mystical Agriculture] {block_label} already holds {cur_cnt}x {}. Right-click with an empty hand to extract.",
                    short_name(&cur_id)
                )),
            );
            return;
        }

        let _ = player.set_inventory_slot(host, sel_slot, held.shrink(1));
        with_store(|s| {
            s.entries.insert(pos, (held_id.clone(), 1));
            s.dirty = true;
        });
        flush_dirty(host);
        crate::pedestal_display::sync_pedestal_display(
            host,
            level,
            pos,
            Some((held_id.as_str(), 1)),
        );

        let _ = player.tell(
            host,
            Text::literal(format!(
                "[Mystical Agriculture] Placed {} on {block_label}.",
                short_name(&held_id)
            )),
        );
    }
}

enum CenterSource {
    AltarSlot0(String),
    PlayerOffhand(String),
}

impl CenterSource {
    fn item_id(&self) -> &str {
        match self {
            Self::AltarSlot0(id) | Self::PlayerOffhand(id) => id.as_str(),
        }
    }
}

fn find_center_item(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player: PlayerRef,
    altar_pos: [i32; 3],
) -> Option<CenterSource> {
    let slot0 = ItemPlace::BlockEntity {
        level,
        pos: altar_pos,
        side: None,
        slot: 0,
    };
    if let Some(stack) = slot0.stack(host) {
        if stack.count() > 0 {
            return Some(CenterSource::AltarSlot0(stack.item().id(host)));
        }
    }

    if let Some(inv) = player.inventory_slots(host) {
        if let Some((_, offhand)) = inv.into_iter().find(|(s, _)| *s == OFFHAND_SLOT) {
            if offhand.count() > 0 {
                return Some(CenterSource::PlayerOffhand(offhand.item().id(host)));
            }
        }
    }

    None
}

fn consume_center_item(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player: PlayerRef,
    altar_pos: [i32; 3],
    source: &CenterSource,
) -> bool {
    match source {
        CenterSource::AltarSlot0(_) => {
            let place = ItemPlace::Strict(Box::new(ItemPlace::BlockEntity {
                level,
                pos: altar_pos,
                side: None,
                slot: 0,
            }));
            host.transaction(|host, tx| {
                let Some(old) = place.stack(host) else {
                    return Err(());
                };
                if old.count() == 0 {
                    return Err(());
                }
                let extracted = place.extract(host, tx, &ItemResource::of(&old), 1);
                if extracted == 1 { Ok(()) } else { Err(()) }
            })
            .is_ok()
        }
        CenterSource::PlayerOffhand(expected_id) => {
            let Some(inv) = player.inventory_slots(host) else {
                return false;
            };
            for (slot, stack) in inv {
                if slot == OFFHAND_SLOT
                    && stack.count() > 0
                    && stack.item().id(host) == *expected_id
                {
                    let _ = player.set_inventory_slot(host, OFFHAND_SLOT, stack.shrink(1));
                    return true;
                }
            }
            false
        }
    }
}

/// Trigger a physical Infusion Altar or Awakening Altar ritual (invoked when clicking an altar
/// with `mysticalagriculture:wand`).
pub fn trigger_physical_altar(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player_uuid: u128,
    altar_pos: [i32; 3],
) {
    ensure_loaded(host);

    let Some(block_id) = block_id_at(host, level, altar_pos) else {
        return;
    };
    let bare_block = block_id
        .strip_prefix("mysticalagriculture:")
        .unwrap_or(&block_id);
    if !matches!(bare_block, "infusion_altar" | "awakening_altar") {
        return;
    }

    let Some(player) = host.player(player_uuid) else {
        return;
    };

    let Some(center) = find_center_item(host, level, player, altar_pos) else {
        let _ = player.tell(
            host,
            Text::literal(
                "[Mystical Agriculture] Place the center item in the Altar's center slot (slot 0) or hold it in your offhand, then activate with the Wand.",
            ),
        );
        return;
    };

    match bare_block {
        "infusion_altar" => trigger_infusion(host, level, player, altar_pos, &center),
        "awakening_altar" => trigger_awakening(host, level, player, altar_pos, &center),
        _ => {}
    }
}

fn trigger_infusion(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player: PlayerRef,
    altar_pos: [i32; 3],
    center: &CenterSource,
) {
    let mut found_pedestals = 0usize;
    let mut filled: Vec<([i32; 3], String)> = Vec::with_capacity(8);

    for [dx, dy, dz] in INFUSION_PEDESTAL_OFFSETS {
        let p = [altar_pos[0] + dx, altar_pos[1] + dy, altar_pos[2] + dz];
        let is_pedestal = block_id_at(host, level, p)
            .map(|b| b == "mysticalagriculture:infusion_pedestal")
            .unwrap_or(false);
        if !is_pedestal {
            continue;
        }
        found_pedestals += 1;
        if let Some((item_id, count)) = with_store(|s| s.entries.get(&p).cloned()) {
            if count > 0 {
                filled.push((p, item_id));
            }
        }
    }

    let ped_refs: Vec<&str> = filled.iter().map(|(_, id)| id.as_str()).collect();
    let Some(recipe) = find_infusion_recipe(center.item_id(), &ped_refs) else {
        let _ = player.tell(
            host,
            Text::literal(format!(
                "[Mystical Agriculture] No matching Infusion recipe (center: {}, {}/{found_pedestals} pedestals filled).",
                short_name(center.item_id()),
                filled.len()
            )),
        );
        return;
    };

    if !consume_center_item(host, level, player, altar_pos, center) {
        let _ = player.tell(
            host,
            Text::literal("[Mystical Agriculture] Failed to consume the center item."),
        );
        return;
    }

    let updated_displays = with_store(|s| {
        let mut updates: Vec<([i32; 3], Option<(String, u32)>)> = Vec::with_capacity(filled.len());
        for (p, _) in &filled {
            if let Some((_, cnt)) = s.entries.get_mut(p) {
                if *cnt <= 1 {
                    s.entries.remove(p);
                    updates.push((*p, None));
                } else {
                    *cnt -= 1;
                    let updated = s.entries.get(p).cloned();
                    updates.push((*p, updated));
                }
                s.dirty = true;
            }
        }
        updates
    });
    flush_dirty(host);
    for (p, updated) in updated_displays {
        crate::pedestal_display::sync_pedestal_display(
            host,
            level,
            p,
            updated.as_ref().map(|(id, cnt)| (id.as_str(), *cnt)),
        );
    }

    give_item_to_player(host, player, recipe.output, recipe.count);
    let _ = player.tell(
        host,
        Text::literal(format!(
            "[Mystical Agriculture] Infusion complete! Crafted {}x {}.",
            recipe.count,
            short_name(recipe.output)
        )),
    );
}

fn trigger_awakening(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player: PlayerRef,
    altar_pos: [i32; 3],
    center: &CenterSource,
) {
    let mut found_pedestals = 0usize;
    let mut found_vessels = 0usize;
    let mut pedestals: Vec<([i32; 3], String)> = Vec::with_capacity(4);
    let mut vessels: Vec<([i32; 3], String, u32)> = Vec::with_capacity(4);

    // Scan the full authentic 8-position radius-3 ring and classify each block by its actual ID
    // (supports both the standard diagonal-pedestal / cardinal-vessel layout and rotated layouts).
    for [dx, dy, dz] in INFUSION_PEDESTAL_OFFSETS {
        let p = [altar_pos[0] + dx, altar_pos[1] + dy, altar_pos[2] + dz];
        let Some(bid) = block_id_at(host, level, p) else {
            continue;
        };
        if bid == "mysticalagriculture:awakening_pedestal" {
            found_pedestals += 1;
            if let Some((item_id, count)) = with_store(|s| s.entries.get(&p).cloned()) {
                if count > 0 {
                    pedestals.push((p, item_id));
                }
            }
        } else if bid == "mysticalagriculture:essence_vessel" {
            found_vessels += 1;
            if let Some((item_id, count)) = with_store(|s| s.entries.get(&p).cloned()) {
                if count > 0 {
                    vessels.push((p, item_id, count));
                }
            }
        }
    }

    let ped_refs: Vec<&str> = pedestals.iter().map(|(_, id)| id.as_str()).collect();
    let ess_refs: Vec<(&str, u32)> = vessels
        .iter()
        .map(|(_, id, cnt)| (id.as_str(), *cnt))
        .collect();

    let Some(recipe) = find_awakening_recipe(center.item_id(), &ped_refs, &ess_refs) else {
        let _ = player.tell(
            host,
            Text::literal(format!(
                "[Mystical Agriculture] No matching Awakening recipe (center: {}, {}/{found_pedestals} pedestals, {}/{found_vessels} vessels filled).",
                short_name(center.item_id()),
                pedestals.len(),
                vessels.len()
            )),
        );
        return;
    };

    if !consume_center_item(host, level, player, altar_pos, center) {
        let _ = player.tell(
            host,
            Text::literal("[Mystical Agriculture] Failed to consume the center item."),
        );
        return;
    }

    let updated_displays = with_store(|s| {
        let mut updates: BTreeMap<[i32; 3], Option<(String, u32)>> = BTreeMap::new();
        for (p, _) in &pedestals {
            if let Some((_, cnt)) = s.entries.get_mut(p) {
                if *cnt <= 1 {
                    s.entries.remove(p);
                    updates.insert(*p, None);
                } else {
                    *cnt -= 1;
                    updates.insert(*p, s.entries.get(p).cloned());
                }
                s.dirty = true;
            }
        }
        for (req_id, req_cnt) in recipe.essences {
            let mut left = *req_cnt;
            for (p, ess_id, _) in &vessels {
                if left == 0 {
                    break;
                }
                if ess_id == req_id {
                    if let Some((_, cur_cnt)) = s.entries.get_mut(p) {
                        let take = left.min(*cur_cnt);
                        left -= take;
                        if *cur_cnt <= take {
                            s.entries.remove(p);
                            updates.insert(*p, None);
                        } else {
                            *cur_cnt -= take;
                            updates.insert(*p, s.entries.get(p).cloned());
                        }
                        s.dirty = true;
                    }
                }
            }
        }
        updates
    });
    flush_dirty(host);
    for (p, updated) in updated_displays {
        crate::pedestal_display::sync_pedestal_display(
            host,
            level,
            p,
            updated.as_ref().map(|(id, cnt)| (id.as_str(), *cnt)),
        );
    }

    give_item_to_player(host, player, recipe.output, recipe.count);
    let _ = player.tell(
        host,
        Text::literal(format!(
            "[Mystical Agriculture] Awakening complete! Crafted {}x {}.",
            recipe.count,
            short_name(recipe.output)
        )),
    );
}
