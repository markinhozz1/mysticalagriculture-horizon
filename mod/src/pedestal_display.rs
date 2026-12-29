//! Floating 3D `minecraft:item_display` rendering for Mystical Agriculture pedestals and vessels.
//!
//! Renders stored items above `infusion_pedestal`, `awakening_pedestal`, and `essence_vessel`
//! blocks using Horizon's `minecraft:item_display` entities, tagged with [`DISPLAY_TAG`] and kept
//! unsaved (`entity.set_saved(host, false)`) so save reloads never leave ghost entities behind.
//!
//! Any lingering or duplicate tagged `minecraft:item_display` entities near a pedestal/vessel
//! position are cleaned up via `level.entities_in` whenever a display is synchronized or removed.

use mod_api::{
    Billboard, Compound, DisplayRef, EntityRef, Identifier, ItemDisplayContext, ItemStack,
    LevelRef, ServerHost, Transformation,
};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Entity tag applied to every `minecraft:item_display` managed by this module.
pub const DISPLAY_TAG: &str = "ma_pedestal_display";

const ITEM_DISPLAY_KIND: &str = "minecraft:item_display";
const MAINTENANCE_INTERVAL_TICKS: u64 = 20;
const DEFAULT_VIEW_RANGE: f32 = 1.0;

#[derive(Default)]
struct DisplayState {
    /// Cached `[x, y, z]` -> live `minecraft:item_display` entity id.
    entities: BTreeMap<[i32; 3], u32>,
    tick_counter: u64,
}

static DISPLAY_STATE: Mutex<Option<DisplayState>> = Mutex::new(None);

fn with_display_state<R>(f: impl FnOnce(&mut DisplayState) -> R) -> R {
    let mut guard = DISPLAY_STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(DisplayState::default);
    f(state)
}

/// Clear all cached display entity mappings on world close (`WorldCloseFinal | WorldCloseFailed`).
pub fn clear_runtime_state() {
    let mut guard = DISPLAY_STATE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = None;
}

fn is_pedestal_or_vessel_id(block_id: &str) -> bool {
    matches!(
        block_id
            .strip_prefix("mysticalagriculture:")
            .unwrap_or(block_id),
        "infusion_pedestal" | "awakening_pedestal" | "essence_vessel"
    )
}

fn display_y_offset(block_id: &str) -> f64 {
    match block_id
        .strip_prefix("mysticalagriculture:")
        .unwrap_or(block_id)
    {
        "essence_vessel" => 1.18,
        _ => 1.15,
    }
}

fn display_search_bounds(pos: [i32; 3]) -> ([f64; 3], [f64; 3]) {
    let min = [
        pos[0] as f64 + 0.1,
        pos[1] as f64 + 0.5,
        pos[2] as f64 + 0.1,
    ];
    let max = [
        pos[0] as f64 + 0.9,
        pos[1] as f64 + 1.9,
        pos[2] as f64 + 0.9,
    ];
    (min, max)
}

fn display_transformation() -> Transformation {
    Transformation {
        translation: [0.0, 0.0, 0.0],
        left_rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [0.9, 0.9, 0.9],
        right_rotation: [0.0, 0.0, 0.0, 1.0],
    }
}

fn make_display_stack(host: &dyn ServerHost, item_id: &str) -> Option<ItemStack> {
    let ident = Identifier::parse(item_id).ok()?;
    let key = host.item_key(&ident)?;
    ItemStack::new(key, 1)
}

fn is_managed_item_display(host: &dyn ServerHost, entity: EntityRef) -> bool {
    let is_item_display =
        entity.kind(host).map(|k| k.id(host)).as_deref() == Some(ITEM_DISPLAY_KIND);
    if !is_item_display {
        return false;
    }
    entity
        .tags(host)
        .map(|tags| tags.iter().any(|t| t == DISPLAY_TAG))
        .unwrap_or(false)
}

fn find_managed_displays_at(
    host: &dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
) -> Option<Vec<EntityRef>> {
    let (min, max) = display_search_bounds(pos);
    let entities = level.entities_in(host, min, max)?;
    Some(
        entities
            .into_iter()
            .filter(|e| is_managed_item_display(host, *e))
            .collect(),
    )
}

fn configure_display(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    display: DisplayRef,
    stack: ItemStack,
) {
    let _ = entity.add_tag(host, DISPLAY_TAG);
    // Keep display entities out of chunk saves so restarts/crashes never orphan them;
    // `sync_loaded_displays` recreates displays from `altar_pedestals.tsv` on world/chunk load.
    let _ = entity.set_saved(host, false);
    let _ = display.set_item(host, Some(stack));
    let _ = display.set_item_context(host, ItemDisplayContext::Ground);
    let _ = display.set_billboard(host, Billboard::Vertical);
    let _ = display.set_transformation(host, display_transformation());
    let _ = display.set_view_range(host, DEFAULT_VIEW_RANGE);
    let _ = display.set_shadow_radius(host, 0.0);
    let _ = display.set_shadow_strength(host, 0.0);
    let _ = display.set_width(host, 1.0);
    let _ = display.set_height(host, 1.0);
}

fn discard_cached_entity(host: &mut dyn ServerHost, pos: [i32; 3]) {
    let cached_id = with_display_state(|s| s.entities.remove(&pos));
    if let Some(id) = cached_id {
        if let Some(entity) = host.entity(id) {
            let _ = entity.discard(host);
        }
    }
}

/// Remove any managed `minecraft:item_display` for `pos` inside `level`, cleaning up orphans.
pub fn remove_pedestal_display_in_level(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    discard_cached_entity(host, pos);
    if let Some(found) = find_managed_displays_at(host, level, pos) {
        for entity in found {
            let _ = entity.discard(host);
        }
    }
}

/// Remove any managed `minecraft:item_display` for `pos` across active levels.
pub fn remove_pedestal_display(host: &mut dyn ServerHost, pos: [i32; 3]) {
    discard_cached_entity(host, pos);
    for level in host.levels().list_levels() {
        if let Some(found) = find_managed_displays_at(host, level, pos) {
            for entity in found {
                let _ = entity.discard(host);
            }
        }
    }
}

/// Synchronize the floating 3D item display above a pedestal or vessel at `pos`.
///
/// Passing `None` (or count `0`) removes any existing display and orphan duplicates.
pub fn sync_pedestal_display(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    item: Option<(&str, u32)>,
) {
    let Some((item_id, _count)) = item.filter(|(id, cnt)| *cnt > 0 && !id.is_empty()) else {
        remove_pedestal_display_in_level(host, level, pos);
        return;
    };

    let Some(block_key) = level.block(host, pos) else {
        return;
    };
    let block_id = block_key.id(host);
    if !is_pedestal_or_vessel_id(&block_id) {
        remove_pedestal_display_in_level(host, level, pos);
        return;
    }

    let Some(stack) = make_display_stack(host, item_id) else {
        remove_pedestal_display_in_level(host, level, pos);
        return;
    };

    let cached_id = with_display_state(|s| s.entities.get(&pos).copied());

    // Scan the block space to adopt an existing tagged display and discard any duplicates.
    let Some(found) = find_managed_displays_at(host, level, pos) else {
        // Level is parked (not in place); leave uncached so maintenance retries when active.
        return;
    };

    let mut keeper: Option<(EntityRef, DisplayRef)> = None;
    for entity in found {
        let is_preferred = cached_id == Some(entity.id());
        if keeper.is_none() || is_preferred {
            if let Some(display) = host.display(entity) {
                if let Some((prev_entity, _)) = keeper.replace((entity, display)) {
                    let _ = prev_entity.discard(host);
                }
                continue;
            }
        }
        let _ = entity.discard(host);
    }

    if let Some((entity, display)) = keeper {
        configure_display(host, entity, display, stack);
        with_display_state(|s| {
            s.entities.insert(pos, entity.id());
        });
        return;
    }

    // Also discard stale cached id if it somehow existed outside the search box.
    if let Some(old_id) = cached_id {
        if let Some(old_entity) = host.entity(old_id) {
            let _ = old_entity.discard(host);
        }
        with_display_state(|s| {
            s.entities.remove(&pos);
        });
    }

    let Some(dimension) = level.dimension().id(host) else {
        return;
    };
    let display_pos = [
        pos[0] as f64 + 0.5,
        pos[1] as f64 + display_y_offset(&block_id),
        pos[2] as f64 + 0.5,
    ];
    let Some(entity_id) = host.summon(&dimension, ITEM_DISPLAY_KIND, display_pos, Compound::new())
    else {
        return;
    };
    let Some(entity) = host.entity(entity_id) else {
        return;
    };
    let Some(display) = host.display(entity) else {
        let _ = entity.discard(host);
        return;
    };

    configure_display(host, entity, display, stack);
    with_display_state(|s| {
        s.entities.insert(pos, entity_id);
    });
}

/// Synchronize displays for all stored pedestals/vessels currently loaded in `level`.
pub fn sync_loaded_displays(
    host: &mut dyn ServerHost,
    level: LevelRef,
    entries: &BTreeMap<[i32; 3], (String, u32)>,
) {
    for (&pos, (item_id, count)) in entries {
        if *count > 0 && level.block(host, pos).is_some() {
            sync_pedestal_display(host, level, pos, Some((item_id.as_str(), *count)));
        }
    }
}

/// Returns `true` when the periodic maintenance interval has elapsed.
pub fn advance_maintenance_tick() -> bool {
    with_display_state(|s| {
        s.tick_counter = s.tick_counter.wrapping_add(1);
        s.tick_counter % MAINTENANCE_INTERVAL_TICKS == 0
    })
}

/// Ensure stored pedestals/vessels in loaded chunks across active levels have live displays.
///
/// When `force_immediate` is `false`, entries that already map to a valid entity handle are
/// skipped in O(1) without scanning level entities.
pub fn maintain_loaded_displays(
    host: &mut dyn ServerHost,
    entries: &BTreeMap<[i32; 3], (String, u32)>,
    force_immediate: bool,
) {
    if entries.is_empty() {
        return;
    }

    let pending: Vec<([i32; 3], String, u32)> = entries
        .iter()
        .filter_map(|(&pos, (item_id, count))| {
            if *count == 0 || item_id.is_empty() {
                return None;
            }
            if !force_immediate {
                let cached = with_display_state(|s| s.entities.get(&pos).copied());
                if let Some(id) = cached {
                    if host
                        .entity(id)
                        .map(|e| host.entity_is_valid(e) && e.added_to_level(host))
                        .unwrap_or(false)
                    {
                        return None;
                    }
                }
            }
            Some((pos, item_id.clone(), *count))
        })
        .collect();

    if pending.is_empty() {
        return;
    }

    let levels = host.levels().list_levels();
    for (pos, item_id, count) in pending {
        for &level in &levels {
            let Some(block_key) = level.block(host, pos) else {
                continue;
            };
            if !is_pedestal_or_vessel_id(&block_key.id(host)) {
                continue;
            }
            sync_pedestal_display(host, level, pos, Some((item_id.as_str(), count)));
            break;
        }
    }
}
