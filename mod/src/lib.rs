//! Horizon WASM implementation of Mystical Agriculture 8.0.30 (`mysticalagriculture`).
//!
//! Full parity with `MysticalAgriculture-1.21.1-8.0.30.jar`:
//! - All 72 static blocks + 136 mystical crop blocks (`<crop>_crop`, age 0..7, including AE2, Create & modded crops)
//! - All 172 static items + 135 crop essences + 136 crop seeds + 55 augments
//! - All 15 enriched language files (including `en_us` and `pt_br`)
//! - 703 Horizon 26.3 crafting, smelting & stonecutting recipes
//! - Functional Infusion Altar (190 recipes, GUI + physical multiblock with 3D pedestal displays), Awakening Altar (18 recipes, GUI + physical multiblock),
//!   Seed Reprocessor (136 recipes), Essence Furnace, Soul Extractor (39 recipes),
//!   Enchanter (41 recipes with real `minecraft:stored_enchantments` books), Harvester (9x9 auto-harvest),
//!   Soulium Spawner (22 recipes), and Tinkering Table (functional augment slotting + player effects + Mining/Tilling/Pathing/Attack AoE)
//! - Interactive mystical farming: planting seeds, Essence Farmland conversion, Growth Accelerators,
//!   Watering Cans (3x3 to 15x15 AoE growth), Fertilized Essence / Mystical Fertilizer,
//!   custom ore & crop drops, Soulium Dagger + Soul Jar, Experience Droplets/Capsules,
//!   and right-click mature crop harvesting with farmland tier bonuses.

mod altar_multiblock;
mod augments;
mod enchanter_souls;
mod farming;
mod pedestal_display;

use mod_api::{
    AttackEntityEvent, BlockDropsEvent, BlockEntityPart, BlockEntityTickEvent,
    BlockEntityTickReply, BlockEntityTicksEvent, BlockPart, BlockShapes, BlockUpdateFlags,
    BlocksEvent, ClientHost, Command, Flow, Hooks, Host, HostSide, Identifier, InteractionResult,
    ItemPart, ItemStack, ItemsEvent, LevelHost, LevelRef, LevelWriteHost, MenuContainer, MenuPart,
    MenuSlotRulesEvent, MobKilledEvent, ModContainer, PlayerDestroyedBlockEvent, RandomTickEvent,
    RegisterCommandsEvent, Registrar, RegistrationContext, RenderShape, RunModCommandEvent, Screen,
    ScreenDrawEvent, ScreenEvent, ServerHost, ServerStoppingEvent, ServerTickEvent,
    ServerTickPhase, Tag, Text, UseItemEvent, UseItemOnBlockEvent, UseItemOnEvent, UseOnEvent,
    UsePhase, UseWithoutItemEvent, WorldLifecycleEvent, WorldPhase,
};
use mysticalagriculture_core::{
    AUGMENTS, AWAKENING_RECIPES, CONTAINERS, CROPS, ContainerDef, ENCHANTER_RECIPES,
    INFUSION_RECIPES, MOD_ID, MOD_VERSION, PURE_ITEMS, REPROCESSOR_RECIPES,
    SOULIUM_SPAWNER_RECIPES, SOUL_EXTRACTION_RECIPES, STATIC_BLOCKS, block_hitbox,
    container_for_block, crop_by_block, crop_by_seed, essence_to_farmland, farmland_tier,
    find_awakening_recipe, find_enchanter_recipe, find_furnace_recipe, find_infusion_recipe,
    find_reprocessor_recipe, find_soul_extraction_recipe, find_soulium_spawner_recipe, is_augment,
    is_machine_fuel, spawner_loot_for_entity, watering_can_radius,
};
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

static DROP_KEYS: OnceLock<farming::DropKeys> = OnceLock::new();

#[derive(Default)]
struct Mod;

struct MysticalStation;
struct MysticalMenu;
struct MysticalCropBlock;
struct MysticalFarmTool;
struct MysticalPedestalBlock;
struct MysticalXpItem;
struct MysticalWandItem;

#[derive(Debug, Clone)]
enum DeferredAction {
    /// Player right-clicked a block with a seed, essence, watering can, or fertilizer.
    UseFarmItem {
        player: u128,
        pos: [i32; 3],
        item_id: String,
    },
    /// Player right-clicked a mystical crop block to harvest.
    HarvestCrop { player: u128, pos: [i32; 3] },
    /// Player used an Experience Droplet or Experience Capsule.
    UseXpItem { player: u128, item_id: String },
    /// Player right-clicked an Infusion Pedestal, Awakening Pedestal, or Essence Vessel.
    InteractPedestal { player: u128, pos: [i32; 3] },
    /// Player right-clicked an Infusion Altar or Awakening Altar with a Wand.
    TriggerAltar { player: u128, pos: [i32; 3] },
}

#[derive(Default)]
struct MaRuntime {
    pending: Vec<DeferredAction>,
    tick_counter: u64,
}

static RUNTIME: Mutex<Option<MaRuntime>> = Mutex::new(None);

fn with_runtime<R>(f: impl FnOnce(&mut MaRuntime) -> R) -> R {
    let mut guard = RUNTIME.lock().unwrap_or_else(|e| e.into_inner());
    let rt = guard.get_or_insert_with(MaRuntime::default);
    f(rt)
}

fn block_id_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<String> {
    let key = level.block(host, pos)?;
    Some(key.id(host))
}

fn lookup_item_key(host: &dyn ServerHost, item_id: &str) -> Option<mod_api::ItemKey> {
    let ident = Identifier::parse(item_id).ok()?;
    host.item_key(&ident)
}

fn lookup_block_state(host: &dyn ServerHost, block_id: &str) -> Option<mod_api::BlockState> {
    host.block_state_id(block_id)
}

fn is_farmland_block(block_id: &str) -> bool {
    block_id == "minecraft:farmland" || farmland_tier(block_id).is_some()
}

/// Try inserting `count` of `item_id` into `items[start_slot..end_slot]` (stacking first, then empty).
fn try_insert_range(
    host: &dyn ServerHost,
    items: &mut [Option<ItemStack>],
    start_slot: usize,
    end_slot: usize,
    item_id: &str,
    count: u32,
) -> bool {
    let Some(key) = lookup_item_key(host, item_id) else {
        return false;
    };
    let Some(template) = ItemStack::new(key, 1) else {
        return false;
    };
    let end = end_slot.min(items.len());
    if start_slot >= end {
        return false;
    }

    let mut remaining = count;
    for slot in &items[start_slot..end] {
        if remaining == 0 {
            break;
        }
        match slot {
            None => remaining = remaining.saturating_sub(64),
            Some(existing) if existing.is_stackable_with(&template) && existing.count() < 64 => {
                remaining = remaining.saturating_sub(64 - existing.count());
            }
            _ => {}
        }
    }
    if remaining > 0 {
        return false;
    }

    let mut left = count;
    for slot in &mut items[start_slot..end] {
        if left == 0 {
            break;
        }
        if let Some(existing) = slot.as_mut() {
            if existing.is_stackable_with(&template) && existing.count() < 64 {
                let add = left.min(64 - existing.count());
                let _ = existing.grow(add);
                left -= add;
            }
        }
    }
    for slot in &mut items[start_slot..end] {
        if left == 0 {
            break;
        }
        if slot.is_none() {
            let add = left.min(64);
            if let Some(stack) = ItemStack::new(key, add) {
                *slot = Some(stack);
                left -= add;
            }
        }
    }
    true
}

fn consume_fuel_slot(host: &dyn ServerHost, items: &mut [Option<ItemStack>], slot: usize) -> bool {
    let Some(stack) = items.get(slot).and_then(|s| s.as_ref()) else {
        return false;
    };
    if stack.count() == 0 {
        return false;
    }
    let id = stack.item().id(host);
    if !is_machine_fuel(&id) {
        return false;
    }
    items[slot] = items[slot].take().and_then(|s| s.shrink(1));
    true
}

/// Custom Mystical Agriculture GUI layouts for all 9 stations.
fn screen_for_container(def: &ContainerDef) -> Screen {
    match def.block_id {
        // Infusion Altar: 3x3 altar ring (slot 0 = center, slots 1..=8 = 8 pedestals) -> slot 9 = output
        "infusion_altar" => {
            let slots = vec![
                Some([48.0, 35.0]),  // 0: center (seed base / unattuned augment)
                Some([48.0, 13.0]),  // 1: N pedestal
                Some([70.0, 13.0]),  // 2: NE pedestal
                Some([70.0, 35.0]),  // 3: E pedestal
                Some([70.0, 57.0]),  // 4: SE pedestal
                Some([48.0, 57.0]),  // 5: S pedestal
                Some([26.0, 57.0]),  // 6: SW pedestal
                Some([26.0, 35.0]),  // 7: W pedestal
                Some([26.0, 13.0]),  // 8: NW pedestal
                Some([132.0, 35.0]), // 9: infused output
            ];
            Screen {
                width: 176.0,
                height: 170.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 88.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
        // Awakening Altar: slot 0 = center, slots 1..=4 = 4 pedestals, slots 5..=8 = 4 elemental vessels -> slot 9 = output
        "awakening_altar" => {
            let slots = vec![
                Some([48.0, 35.0]),  // 0: center
                Some([48.0, 13.0]),  // 1: N pedestal
                Some([70.0, 35.0]),  // 2: E pedestal
                Some([48.0, 57.0]),  // 3: S pedestal
                Some([26.0, 35.0]),  // 4: W pedestal
                Some([26.0, 13.0]),  // 5: Air vessel
                Some([70.0, 13.0]),  // 6: Earth vessel
                Some([70.0, 57.0]),  // 7: Water vessel
                Some([26.0, 57.0]),  // 8: Fire vessel
                Some([132.0, 35.0]), // 9: awakened output
            ];
            Screen {
                width: 176.0,
                height: 170.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 88.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
        // 3-slot machines: Input (0) + Fuel (1) -> Output (2)
        "seed_reprocessor" | "furnace" | "soul_extractor" | "soulium_spawner" => {
            let slots = vec![
                Some([56.0, 17.0]),  // 0: input
                Some([56.0, 53.0]),  // 1: fuel
                Some([116.0, 35.0]), // 2: output
            ];
            Screen {
                width: 176.0,
                height: 166.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 84.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
        // Enchanter: Mat A (0) + Experience Essence (1) + Book (2) -> Enchanted Book (3)
        "enchanter" => {
            let slots = vec![
                Some([28.0, 35.0]),  // 0: material A
                Some([52.0, 35.0]),  // 1: material B (experience essence)
                Some([76.0, 35.0]),  // 2: book
                Some([132.0, 35.0]), // 3: enchanted book output
            ];
            Screen {
                width: 176.0,
                height: 166.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 84.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
        // Harvester: Fuel (0) + 3x3 harvested crop storage (1..=9)
        "harvester" => {
            let mut slots = Vec::with_capacity(10);
            slots.push(Some([26.0, 35.0])); // 0: fuel
            for row in 0..3 {
                for col in 0..3 {
                    slots.push(Some([
                        80.0 + (col as f32) * 18.0,
                        17.0 + (row as f32) * 18.0,
                    ]));
                }
            }
            Screen {
                width: 176.0,
                height: 166.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 84.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
        // Tinkering Table: Tool/Armor (0) + Augment Slot 1 (1) + Augment Slot 2 (2) + Aux (3, 4)
        _ => {
            let slots = vec![
                Some([44.0, 35.0]),  // 0: tinkerable tool / armor
                Some([88.0, 24.0]),  // 1: augment slot 1
                Some([88.0, 46.0]),  // 2: augment slot 2
                Some([124.0, 24.0]), // 3: extra slot
                Some([124.0, 46.0]), // 4: extra slot
            ];
            Screen {
                width: 176.0,
                height: 166.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 84.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        // 1. Register all 72 static Mystical Agriculture blocks
        for def in STATIC_BLOCKS {
            let mut block = mod_api::Block::new(def.id, def.template);
            block.properties.render_shape = Some(RenderShape::Model);
            if def.id.ends_with("_glass")
                || matches!(
                    def.id,
                    "infusion_altar"
                        | "infusion_pedestal"
                        | "awakening_altar"
                        | "awakening_pedestal"
                        | "essence_vessel"
                        | "tinkering_table"
                )
            {
                block.properties.occludes = Some(false);
            }
            if let Some(hb) = block_hitbox(def.id) {
                let shape = BlockShapes {
                    properties: Vec::new(),
                    values: BTreeMap::new(),
                    default: Some(vec![hb]),
                };
                block.shapes = Some(shape.clone());
                block.collision_shapes = Some(shape);
            }
            event.blocks.push(block);
        }

        // 2. Register all 136 mystical crop blocks (`<crop>_crop`, age=0..7)
        // Crops have no block item of their own (players plant and pick `<crop>_seeds`).
        for crop in CROPS {
            let crop_id = format!("{}_crop", crop.id);
            let mut block = mod_api::Block::new(&crop_id, "minecraft:wheat");
            block.item = false;
            block.pick_item = Some(crop.seeds.to_string());
            block.properties.render_shape = Some(RenderShape::Model);
            block.properties.occludes = Some(false);
            event.blocks.push(block);
        }
    }

    fn items(&self, _: &RegistrationContext, event: &mut ItemsEvent<'_>) {
        for (id, template) in PURE_ITEMS {
            let mut item = mod_api::Item::new(*id, *template);
            if id.ends_with("_watering_can")
                || *id == "watering_can"
                || *id == "wand"
                || *id == "soul_jar"
                || *id == "experience_capsule"
                || *id == "infusion_crystal"
                || *id == "master_infusion_crystal"
                || id.ends_with("_augment")
                || id.ends_with("_staff")
            {
                item.max_stack_size = Some(1);
            }
            if *id == "infusion_crystal" {
                item.components.push((
                    "minecraft:max_damage".to_string(),
                    Some(Tag::Int(
                        enchanter_souls::infusion_crystal_max_damage() as i32,
                    )),
                ));
                item.crafting_remainder = Some("mysticalagriculture:infusion_crystal".to_string());
            } else if *id == "master_infusion_crystal" {
                item.crafting_remainder =
                    Some("mysticalagriculture:master_infusion_crystal".to_string());
            }
            event.items.push(item);
        }
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        // 0. Pre-resolve block/item keys for custom block_drops (LevelHost-only hook).
        let _ = DROP_KEYS.set(farming::DropKeys::resolve(registrar));

        // 1. Register a single BlockEntityType for all 9 functional Mystical Agriculture stations.
        // Never call registrar.block_part on these blocks (block_entity_part auto-attaches BlockPart).
        let container_ids: Vec<&'static str> = CONTAINERS.iter().map(|c| c.block_id).collect();
        let kind = registrar
            .block_entity_type("mystical_station")
            .blocks(&container_ids)
            .build();
        registrar
            .block_entity_part(&kind, MysticalStation)
            .expect("register Mystical Agriculture station block entity part");

        for def in CONTAINERS {
            let full_id = format!("{MOD_ID}:{}", def.block_id);
            let io_slots: Vec<usize> = (0..def.io_slots).collect();
            let block_key = registrar.block_key(&full_id);
            registrar.block_container(
                &block_key,
                ModContainer {
                    slots: def.total_slots,
                    faces: std::array::from_fn(|_| io_slots.clone()),
                    inputs: io_slots.clone(),
                    outputs: io_slots,
                    menu: Some(full_id.clone()),
                },
            );
            registrar.menu_part(&full_id, MysticalMenu);
        }

        // 2. Register MysticalCropBlock BlockPart on all 136 mystical crop blocks
        // for Growth Accelerator random_tick + right-click mature crop harvest.
        for crop in CROPS {
            let key = registrar.block_key(crop.crop_block);
            registrar.block_part(key, MysticalCropBlock);
        }

        // 3. Register MysticalPedestalBlock on physical multiblock pedestals & essence vessel
        // (none of these are in CONTAINERS).
        for pedestal_id in [
            "mysticalagriculture:infusion_pedestal",
            "mysticalagriculture:awakening_pedestal",
            "mysticalagriculture:essence_vessel",
        ] {
            let key = registrar.block_key(pedestal_id);
            registrar.block_part(key, MysticalPedestalBlock);
        }

        // 4. Register MysticalFarmTool ItemPart on all 136 seeds, 5 tier essences,
        // 7 watering cans, and 2 fertilizers.
        for crop in CROPS {
            let key = registrar.item_key(crop.seeds);
            registrar.item_part(key, MysticalFarmTool);
        }
        for farm_item in [
            "mysticalagriculture:inferium_essence",
            "mysticalagriculture:prudentium_essence",
            "mysticalagriculture:tertium_essence",
            "mysticalagriculture:imperium_essence",
            "mysticalagriculture:supremium_essence",
            "mysticalagriculture:fertilized_essence",
            "mysticalagriculture:mystical_fertilizer",
            "mysticalagriculture:watering_can",
            "mysticalagriculture:inferium_watering_can",
            "mysticalagriculture:prudentium_watering_can",
            "mysticalagriculture:tertium_watering_can",
            "mysticalagriculture:imperium_watering_can",
            "mysticalagriculture:supremium_watering_can",
            "mysticalagriculture:awakened_supremium_watering_can",
        ] {
            let key = registrar.item_key(farm_item);
            registrar.item_part(key, MysticalFarmTool);
        }

        // 5. Register Wand ItemPart (physical Infusion & Awakening Altar trigger).
        let wand_key = registrar.item_key("mysticalagriculture:wand");
        registrar.item_part(wand_key, MysticalWandItem);

        // 6. Register Experience Droplet & Experience Capsule ItemPart.
        for xp_item in [
            "mysticalagriculture:experience_droplet",
            "mysticalagriculture:experience_capsule",
        ] {
            let key = registrar.item_key(xp_item);
            registrar.item_part(key, MysticalXpItem);
        }
    }

    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        if let Some(keys) = DROP_KEYS.get() {
            farming::handle_block_drops(level, event, keys)
        } else {
            Flow::Continue
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(
            event.phase,
            ServerTickPhase::ServerTickEnd {
                world_running: true
            }
        ) {
            return;
        }
        altar_multiblock::ensure_loaded(host);

        let (actions, tick_num) = with_runtime(|rt| {
            rt.tick_counter = rt.tick_counter.wrapping_add(1);
            (std::mem::take(&mut rt.pending), rt.tick_counter)
        });

        // Tick passive/flight/step-assist/resistance player augments (self-throttled every 20 ticks).
        augments::tick_player_augments(host, tick_num);

        if actions.is_empty() {
            return;
        }
        let Some(level) = host.levels().list_levels().into_iter().next() else {
            return;
        };

        for action in actions {
            match action {
                DeferredAction::UseFarmItem {
                    player: player_uuid,
                    pos,
                    item_id,
                } => {
                    handle_farm_item(host, level, player_uuid, pos, &item_id);
                }
                DeferredAction::HarvestCrop {
                    player: player_uuid,
                    pos,
                } => {
                    farming::harvest_mature_crop(host, level, player_uuid, pos, tick_num);
                }
                DeferredAction::UseXpItem {
                    player: player_uuid,
                    item_id,
                } => {
                    let _ = enchanter_souls::handle_use_xp_item(host, player_uuid, &item_id);
                }
                DeferredAction::InteractPedestal {
                    player: player_uuid,
                    pos,
                } => {
                    altar_multiblock::interact_pedestal_or_vessel(host, level, player_uuid, pos);
                }
                DeferredAction::TriggerAltar {
                    player: player_uuid,
                    pos,
                } => {
                    altar_multiblock::trigger_physical_altar(host, level, player_uuid, pos);
                }
            }
        }
    }

    fn server_stopping(&self, host: &mut dyn ServerHost, _event: &mut ServerStoppingEvent) {
        altar_multiblock::on_server_stopping(host);
    }

    fn world_lifecycle(&self, host: &mut dyn ServerHost, event: &mut WorldLifecycleEvent<'_>) {
        altar_multiblock::on_world_lifecycle(host, event.phase);
        if matches!(
            event.phase,
            WorldPhase::WorldCloseFinal | WorldPhase::WorldCloseFailed
        ) {
            augments::clear_runtime_state();
            with_runtime(|rt| {
                rt.pending.clear();
                rt.tick_counter = 0;
            });
        }
    }

    fn mob_killed(&self, host: &mut dyn ServerHost, event: &mut MobKilledEvent<'_>) {
        let _ = enchanter_souls::handle_soulium_kill(host, event.player, event.kind);
    }

    fn player_destroyed_block(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerDestroyedBlockEvent,
    ) {
        // Clean up stored physical pedestal/vessel item if broken.
        let _ = altar_multiblock::remove_pedestal_at(host, event.pos);

        // Apply Mining AoE augment if the player broke a block with an augmented MA mining tool.
        let Some(player) = host.players().acting_player() else {
            return;
        };
        let player_uuid = player.uuid();
        let Some(level) = host.levels().list_levels().into_iter().next() else {
            return;
        };
        let Some(sel) = player.selected_slot(host) else {
            return;
        };
        let Some(inv) = player.inventory_slots(host) else {
            return;
        };
        if let Some((_, tool_stack)) = inv.into_iter().find(|(s, _)| *s == sel as u32) {
            augments::handle_mining_aoe(host, level, player_uuid, event.pos, &tool_stack);
        }
    }

    fn use_item_on_block(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemOnBlockEvent<'_>,
    ) -> Flow {
        let HostSide::Server(server_host) = host else {
            return Flow::Continue;
        };
        if event.phase != UsePhase::ItemAfterBlock {
            return Flow::Continue;
        }
        let Some(tool_stack) = event.click.stack else {
            return Flow::Continue;
        };
        let Some(level) = server_host.level(event.click.dimension.key().id()) else {
            return Flow::Continue;
        };

        if augments::handle_tilling_aoe(
            server_host,
            level,
            event.click.player,
            event.click.pos,
            tool_stack,
        ) || augments::handle_pathing_aoe(
            server_host,
            level,
            event.click.player,
            event.click.pos,
            tool_stack,
        ) {
            *event.cancellation_result = InteractionResult::SuccessServer;
            return Flow::Cancel;
        }

        Flow::Continue
    }

    fn attack_entity(
        &self,
        host: &mut dyn ServerHost,
        event: &mut AttackEntityEvent<'_>,
    ) -> Flow {
        if event.entity < 0 {
            return Flow::Continue;
        }
        let Some(player) = host.players().acting_player() else {
            return Flow::Continue;
        };
        let player_uuid = player.uuid();
        let Some(level) = host.level(event.dimension) else {
            return Flow::Continue;
        };
        let Some(sel) = player.selected_slot(host) else {
            return Flow::Continue;
        };
        let Some(inv) = player.inventory_slots(host) else {
            return Flow::Continue;
        };
        if let Some((_, tool_stack)) = inv.into_iter().find(|(s, _)| *s == sel as u32) {
            augments::handle_attack_aoe(
                host,
                level,
                player_uuid,
                event.entity as u32,
                event.pos,
                &tool_stack,
            );
        }
        Flow::Continue
    }

    fn register_commands(
        &self,
        _: &mut dyn ServerHost,
        event: &mut RegisterCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("mysticalagriculture info"));
        event
            .commands
            .push(Command::new("mysticalagriculture recipes"));
        event
            .commands
            .push(Command::new("mysticalagriculture crops"));
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let path = event.command.literals.as_slice();
        if path.first().map(String::as_str) != Some("mysticalagriculture") {
            return Flow::Continue;
        }
        match path.get(1).map(String::as_str) {
            Some("recipes") => {
                let _ = host.commands().feedback(Text::literal(format!(
                    "Mystical Agriculture {MOD_VERSION}: {} Infusion, {} Awakening, {} Reprocessor, {} Enchanter, {} Soul Extraction, {} Soulium Spawner, and 703 crafting/smelting/stonecutting recipes.",
                    INFUSION_RECIPES.len(),
                    AWAKENING_RECIPES.len(),
                    REPROCESSOR_RECIPES.len(),
                    ENCHANTER_RECIPES.len(),
                    SOUL_EXTRACTION_RECIPES.len(),
                    SOULIUM_SPAWNER_RECIPES.len(),
                )));
            }
            Some("crops") => {
                let sample: Vec<&str> = CROPS.iter().take(12).map(|c| c.id).collect();
                let _ = host.commands().feedback(Text::literal(format!(
                    "Mystical Agriculture {MOD_VERSION}: {} mystical crops ({}, ...). Plant seeds on Farmland or Essence Farmland and right-click when mature!",
                    CROPS.len(),
                    sample.join(", "),
                )));
            }
            _ => {
                let _ = host.commands().feedback(Text::literal(format!(
                    "Mystical Agriculture {MOD_VERSION} (Horizon WASM): {} static blocks, {} crop blocks, {} items, {} augments, {} functional stations.",
                    STATIC_BLOCKS.len(),
                    CROPS.len(),
                    PURE_ITEMS.len(),
                    AUGMENTS.len(),
                    CONTAINERS.len(),
                )));
            }
        }
        Flow::Cancel
    }
}

fn consume_held_item(host: &mut dyn ServerHost, player_uuid: u128, expected_id: &str) -> bool {
    let Some(player) = host.player(player_uuid) else {
        return false;
    };
    let Some(sel) = player.selected_slot(host) else {
        return false;
    };
    let Some(inv) = player.inventory_slots(host) else {
        return false;
    };
    for (slot, stack) in inv {
        if slot == sel as u32 && stack.item().id(host) == expected_id && stack.count() > 0 {
            let _ = player.set_inventory_slot(host, slot, stack.shrink(1));
            return true;
        }
    }
    false
}

fn handle_farm_item(
    host: &mut dyn ServerHost,
    level: LevelRef,
    player_uuid: u128,
    pos: [i32; 3],
    item_id: &str,
) {
    let Some(clicked_block) = block_id_at(host, level, pos) else {
        return;
    };

    // 1. Planting a mystical seed on farmland -> place `<crop>_crop` at pos.y + 1
    if let Some(crop) = crop_by_seed(item_id) {
        if is_farmland_block(&clicked_block) {
            let above = [pos[0], pos[1] + 1, pos[2]];
            let above_is_air = block_id_at(host, level, above)
                .map(|b| b == "minecraft:air" || b == "minecraft:cave_air")
                .unwrap_or(true);
            if above_is_air {
                if let Some(crop_state) = lookup_block_state(host, crop.crop_block) {
                    if consume_held_item(host, player_uuid, item_id) {
                        let _ = level.set_block(
                            host,
                            above,
                            crop_state,
                            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
                        );
                    }
                }
            }
        }
        return;
    }

    // 2. Converting farmland with Inferium..Supremium Essence -> tier Essence Farmland
    if let Some(target_farmland) = essence_to_farmland(item_id) {
        if is_farmland_block(&clicked_block) && clicked_block != target_farmland {
            if let Some(farm_state) = lookup_block_state(host, target_farmland) {
                if consume_held_item(host, player_uuid, item_id) {
                    let _ = level.set_block(
                        host,
                        pos,
                        farm_state,
                        BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
                    );
                }
            }
        }
        return;
    }

    // 3. Fertilized Essence / Mystical Fertilizer -> instant growth to age = 7 on mystical crops
    if matches!(
        item_id,
        "mysticalagriculture:fertilized_essence" | "mysticalagriculture:mystical_fertilizer"
    ) {
        if crop_by_block(&clicked_block).is_some()
            && farming::advance_crop_age(host, level, pos, farming::MAX_CROP_AGE)
        {
            let _ = consume_held_item(host, player_uuid, item_id);
        }
        return;
    }

    // 4. Watering Can AoE (3x3 up to 15x15) -> advances mystical crops' real age in area
    if let Some(radius) = watering_can_radius(item_id) {
        let mut watered = 0u32;
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                for dy in 0..=1 {
                    let check = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
                    if farming::advance_crop_age(host, level, check, 1) {
                        watered += 1;
                    }
                }
            }
        }
        if watered > 0 {
            if let Some(player) = host.player(player_uuid) {
                let _ = player.tell(
                    host,
                    Text::literal(format!(
                        "[Mystical Agriculture] Watered {watered} mystical crop(s) in {}x{} area.",
                        radius * 2 + 1,
                        radius * 2 + 1
                    )),
                );
            }
        }
    }
}

#[mod_api::horizon_part]
impl MenuPart for MysticalMenu {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container != MenuContainer::Main {
            return;
        }
        // On Tinkering Table, restrict slots 1..=2 to valid Augments
        if event.menu == "mysticalagriculture:tinkering_table" && (event.slot == 1 || event.slot == 2)
        {
            let id = event.stack.item().id(host);
            if is_augment(&id) {
                event.max_stack = event.max_stack.min(1);
            } else {
                event.may_place = false;
            }
        }
    }
}

#[mod_api::horizon_part]
impl ItemPart for MysticalFarmTool {
    fn use_on(
        &self,
        side: HostSide<'_>,
        event: &mut UseOnEvent<'_>,
    ) -> Option<InteractionResult> {
        if let HostSide::Server(host) = side {
            if let Some(player) = host.player(event.player) {
                if let Some(sel) = player.selected_slot(host) {
                    if let Some(inv) = player.inventory_slots(host) {
                        if let Some((_, stack)) = inv.into_iter().find(|(s, _)| *s == sel as u32) {
                            let item_id = stack.item().id(host);
                            with_runtime(|rt| {
                                rt.pending.push(DeferredAction::UseFarmItem {
                                    player: event.player,
                                    pos: event.pos,
                                    item_id,
                                });
                            });
                        }
                    }
                }
            }
        }
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl ItemPart for MysticalXpItem {
    fn use_item(
        &self,
        side: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        if let HostSide::Server(host) = side {
            let item_id = event.stack.item().id(host);
            with_runtime(|rt| {
                rt.pending.push(DeferredAction::UseXpItem {
                    player: event.player,
                    item_id,
                });
            });
        }
        Some(InteractionResult::SuccessServer)
    }

    fn use_on(
        &self,
        side: HostSide<'_>,
        event: &mut UseOnEvent<'_>,
    ) -> Option<InteractionResult> {
        if let HostSide::Server(host) = side {
            let item_id = event.stack.item().id(host);
            with_runtime(|rt| {
                rt.pending.push(DeferredAction::UseXpItem {
                    player: event.player,
                    item_id,
                });
            });
        }
        Some(InteractionResult::SuccessServer)
    }
}

#[mod_api::horizon_part]
impl ItemPart for MysticalWandItem {
    fn use_on(
        &self,
        side: HostSide<'_>,
        event: &mut UseOnEvent<'_>,
    ) -> Option<InteractionResult> {
        if let HostSide::Server(_host) = side {
            with_runtime(|rt| {
                rt.pending.push(DeferredAction::TriggerAltar {
                    player: event.player,
                    pos: event.pos,
                });
            });
        }
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockPart for MysticalPedestalBlock {
    fn use_without_item(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        with_runtime(|rt| {
            rt.pending.push(DeferredAction::InteractPedestal {
                player: event.click.player,
                pos: event.click.pos,
            });
        });
        Some(InteractionResult::Success)
    }

    fn use_item_on(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        with_runtime(|rt| {
            rt.pending.push(DeferredAction::InteractPedestal {
                player: event.click.player,
                pos: event.click.pos,
            });
        });
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockPart for MysticalCropBlock {
    fn random_tick(&self, level: &mut dyn LevelWriteHost, event: &mut RandomTickEvent) -> Flow {
        farming::handle_crop_random_tick(level, event)
    }

    fn use_without_item(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        with_runtime(|rt| {
            rt.pending.push(DeferredAction::HarvestCrop {
                player: event.click.player,
                pos: event.click.pos,
            });
        });
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockPart for MysticalStation {}

#[mod_api::horizon_part]
impl BlockEntityPart for MysticalStation {
    fn screen(&self, _: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        let def = container_for_block(event.block)?;
        Some(screen_for_container(def))
    }

    fn screen_draw(&self, _: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        let Some(def) = container_for_block(event.block) else {
            return;
        };
        let [ox, oy] = event.origin;

        // Tier-themed top accent bar for each Mystical Agriculture station
        let accent = match def.block_id {
            "infusion_altar" => 0xFF748E00,   // Inferium / Prosperity Green
            "awakening_altar" => 0xFFDC2626,  // Awakened Supremium Crimson
            "seed_reprocessor" => 0xFF22C55E, // Prudentium Green
            "furnace" => 0xFFF97316,          // Furnace Ember Orange
            "soul_extractor" => 0xFF8C563C,   // Soulium Earth
            "enchanter" => 0xFF8B5CF6,        // Enchantment Violet
            "harvester" => 0xFF06B6D4,        // Imperium Cyan
            "soulium_spawner" => 0xFFA855F7,  // Spawner Amethyst
            _ => 0xFFEAB308,                  // Tinkering Gold
        };
        event.draw.fill([ox + 6.0, oy + 4.0, 164.0, 2.0], accent);

        // Station-specific progress arrows & ritual ring indicators
        match def.block_id {
            "infusion_altar" | "awakening_altar" => {
                // Arrow from altar ring (x=90) to output slot (x=132)
                event.draw.fill([ox + 94.0, oy + 41.0, 26.0, 4.0], accent);
                event.draw.fill([ox + 118.0, oy + 38.0, 4.0, 10.0], accent);
            }
            "seed_reprocessor" | "furnace" | "soul_extractor" | "soulium_spawner" => {
                // Arrow from input (x=56) to output (x=116)
                event.draw.fill([ox + 80.0, oy + 41.0, 24.0, 4.0], accent);
                event.draw.fill([ox + 102.0, oy + 38.0, 4.0, 10.0], accent);
                // Flame indicator between input and fuel
                event.draw.fill([ox + 58.0, oy + 37.0, 12.0, 10.0], 0xFFF97316);
            }
            "enchanter" => {
                event.draw.fill([ox + 98.0, oy + 41.0, 24.0, 4.0], accent);
                event.draw.fill([ox + 120.0, oy + 38.0, 4.0, 10.0], accent);
            }
            "harvester" => {
                // Arrow from fuel (x=26) to 3x3 harvest grid (x=80)
                event.draw.fill([ox + 48.0, oy + 41.0, 22.0, 4.0], accent);
            }
            _ => {}
        }
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = container_for_block(event.block).is_some();
    }

    fn block_entity_tick(
        &self,
        host: &mut dyn ServerHost,
        event: &mut BlockEntityTickEvent<'_>,
    ) {
        if event.entity.data.len() < 2 {
            event.entity.data.resize(2, 0);
        }
        let sub = event.entity.data[0].wrapping_add(1);
        if sub < 10 {
            event.entity.data[0] = sub;
            return;
        }
        event.entity.data[0] = 0;

        let Some(level) = host.levels().list_levels().into_iter().next() else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        let Some(block_id) = block_id_at(host, level, event.pos) else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        let bare = block_id
            .strip_prefix("mysticalagriculture:")
            .unwrap_or(&block_id);

        match bare {
            "infusion_altar" => tick_infusion_altar(host, event),
            "awakening_altar" => tick_awakening_altar(host, event),
            "seed_reprocessor" => tick_seed_reprocessor(host, event),
            "furnace" => tick_essence_furnace(host, event),
            "soul_extractor" => tick_soul_extractor(host, event),
            "enchanter" => tick_enchanter(host, event),
            "harvester" => tick_harvester(host, level, event),
            "soulium_spawner" => tick_soulium_spawner(host, event),
            "tinkering_table" => augments::tick_tinkering_table(host, event),
            _ => {
                *event.reply = BlockEntityTickReply::Unchanged;
            }
        }
    }
}

fn tick_infusion_altar(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    if event.entity.items.len() < 10 {
        return;
    }
    let Some(center_id) = event.entity.items[0]
        .as_ref()
        .filter(|s| s.count() > 0)
        .map(|s| s.item().id(host))
    else {
        event.entity.data[1] = 0;
        return;
    };

    let mut ped_owned: Vec<String> = Vec::with_capacity(8);
    let mut ped_slots: Vec<usize> = Vec::with_capacity(8);
    for i in 1..=8 {
        if let Some(s) = event.entity.items[i].as_ref() {
            if s.count() > 0 {
                ped_owned.push(s.item().id(host));
                ped_slots.push(i);
            }
        }
    }
    let ped_refs: Vec<&str> = ped_owned.iter().map(String::as_str).collect();
    let Some(recipe) = find_infusion_recipe(&center_id, &ped_refs) else {
        event.entity.data[1] = 0;
        return;
    };

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 40 {
        event.entity.data[1] = progress;
        return;
    }

    if !try_insert_range(host, &mut event.entity.items, 9, 10, recipe.output, recipe.count) {
        event.entity.data[1] = 40;
        return;
    }

    event.entity.items[0] = event.entity.items[0].take().and_then(|s| s.shrink(1));
    for idx in ped_slots {
        event.entity.items[idx] = event.entity.items[idx].take().and_then(|s| s.shrink(1));
    }
    event.entity.data[1] = 0;
}

fn tick_awakening_altar(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    if event.entity.items.len() < 10 {
        return;
    }
    let Some(center_id) = event.entity.items[0]
        .as_ref()
        .filter(|s| s.count() > 0)
        .map(|s| s.item().id(host))
    else {
        event.entity.data[1] = 0;
        return;
    };

    let mut ped_owned: Vec<String> = Vec::with_capacity(4);
    let mut ped_slots: Vec<usize> = Vec::with_capacity(4);
    for i in 1..=4 {
        if let Some(s) = event.entity.items[i].as_ref() {
            if s.count() > 0 {
                ped_owned.push(s.item().id(host));
                ped_slots.push(i);
            }
        }
    }

    let mut ess_owned: Vec<(String, u32, usize)> = Vec::with_capacity(4);
    for i in 5..=8 {
        if let Some(s) = event.entity.items[i].as_ref() {
            if s.count() > 0 {
                ess_owned.push((s.item().id(host), s.count(), i));
            }
        }
    }

    let ped_refs: Vec<&str> = ped_owned.iter().map(String::as_str).collect();
    let ess_refs: Vec<(&str, u32)> = ess_owned
        .iter()
        .map(|(id, c, _)| (id.as_str(), *c))
        .collect();

    let Some(recipe) = find_awakening_recipe(&center_id, &ped_refs, &ess_refs) else {
        event.entity.data[1] = 0;
        return;
    };

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 60 {
        event.entity.data[1] = progress;
        return;
    }

    if !try_insert_range(host, &mut event.entity.items, 9, 10, recipe.output, recipe.count) {
        event.entity.data[1] = 60;
        return;
    }

    event.entity.items[0] = event.entity.items[0].take().and_then(|s| s.shrink(1));
    for idx in ped_slots {
        event.entity.items[idx] = event.entity.items[idx].take().and_then(|s| s.shrink(1));
    }
    for (req_id, req_cnt) in recipe.essences {
        let mut left = *req_cnt;
        for (id, _, slot_idx) in &ess_owned {
            if left == 0 {
                break;
            }
            if id == req_id {
                if let Some(s) = event.entity.items[*slot_idx].take() {
                    let take = left.min(s.count());
                    left -= take;
                    event.entity.items[*slot_idx] = s.shrink(take);
                }
            }
        }
    }
    event.entity.data[1] = 0;
}

fn tick_seed_reprocessor(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    if event.entity.items.len() < 3 {
        return;
    }
    let Some(seed_id) = event.entity.items[0]
        .as_ref()
        .filter(|s| s.count() > 0)
        .map(|s| s.item().id(host))
    else {
        event.entity.data[1] = 0;
        return;
    };
    let Some(recipe) = find_reprocessor_recipe(&seed_id) else {
        event.entity.data[1] = 0;
        return;
    };
    let has_fuel = event.entity.items[1]
        .as_ref()
        .map(|s| s.count() > 0 && is_machine_fuel(&s.item().id(host)))
        .unwrap_or(false);
    if !has_fuel {
        return;
    }

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 40 {
        event.entity.data[1] = progress;
        return;
    }

    if !try_insert_range(host, &mut event.entity.items, 2, 3, recipe.output, recipe.count) {
        event.entity.data[1] = 40;
        return;
    }
    event.entity.items[0] = event.entity.items[0].take().and_then(|s| s.shrink(1));
    let _ = consume_fuel_slot(host, &mut event.entity.items, 1);
    event.entity.data[1] = 0;
}

fn tick_essence_furnace(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    if event.entity.items.len() < 3 {
        return;
    }
    let Some(in_id) = event.entity.items[0]
        .as_ref()
        .filter(|s| s.count() > 0)
        .map(|s| s.item().id(host))
    else {
        event.entity.data[1] = 0;
        return;
    };
    let Some(recipe) = find_furnace_recipe(&in_id) else {
        event.entity.data[1] = 0;
        return;
    };
    let has_fuel = event.entity.items[1]
        .as_ref()
        .map(|s| s.count() > 0 && is_machine_fuel(&s.item().id(host)))
        .unwrap_or(false);
    if !has_fuel {
        return;
    }

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 30 {
        event.entity.data[1] = progress;
        return;
    }

    if !try_insert_range(host, &mut event.entity.items, 2, 3, recipe.output, recipe.count) {
        event.entity.data[1] = 30;
        return;
    }
    event.entity.items[0] = event.entity.items[0].take().and_then(|s| s.shrink(1));
    let _ = consume_fuel_slot(host, &mut event.entity.items, 1);
    event.entity.data[1] = 0;
}

fn tick_soul_extractor(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    if event.entity.items.len() < 3 {
        return;
    }
    let Some(in_id) = event.entity.items[0]
        .as_ref()
        .filter(|s| s.count() > 0)
        .map(|s| s.item().id(host))
    else {
        event.entity.data[1] = 0;
        return;
    };
    let Some(recipe) = find_soul_extraction_recipe(&in_id) else {
        event.entity.data[1] = 0;
        return;
    };
    let has_fuel = event.entity.items[1]
        .as_ref()
        .map(|s| s.count() > 0 && is_machine_fuel(&s.item().id(host)))
        .unwrap_or(false);
    if !has_fuel {
        return;
    }

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 40 {
        event.entity.data[1] = progress;
        return;
    }

    if !try_insert_range(host, &mut event.entity.items, 2, 3, recipe.output, 1) {
        event.entity.data[1] = 40;
        return;
    }
    event.entity.items[0] = event.entity.items[0].take().and_then(|s| s.shrink(1));
    let _ = consume_fuel_slot(host, &mut event.entity.items, 1);
    event.entity.data[1] = 0;
}

fn tick_enchanter(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    if event.entity.items.len() < 4 {
        return;
    }
    let Some((a_id, a_cnt)) = event.entity.items[0]
        .as_ref()
        .filter(|s| s.count() > 0)
        .map(|s| (s.item().id(host), s.count()))
    else {
        event.entity.data[1] = 0;
        return;
    };
    let Some((b_id, b_cnt)) = event.entity.items[1]
        .as_ref()
        .filter(|s| s.count() > 0)
        .map(|s| (s.item().id(host), s.count()))
    else {
        event.entity.data[1] = 0;
        return;
    };
    let has_book = event.entity.items[2]
        .as_ref()
        .map(|s| s.count() > 0 && s.item().id(host) == "minecraft:book")
        .unwrap_or(false);
    if !has_book {
        event.entity.data[1] = 0;
        return;
    }

    let Some(recipe) = find_enchanter_recipe((&a_id, a_cnt), (&b_id, b_cnt)) else {
        event.entity.data[1] = 0;
        return;
    };

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 50 {
        event.entity.data[1] = progress;
        return;
    }

    let Some(book) = enchanter_souls::create_enchanted_book(host, recipe.enchantment) else {
        event.entity.data[1] = 50;
        return;
    };
    if !enchanter_souls::try_insert_stack_into_slot(&mut event.entity.items, 3, book) {
        event.entity.data[1] = 50;
        return;
    }

    let (dec_a, dec_b) = if a_id == recipe.mat_a {
        (recipe.count_a, recipe.count_b)
    } else {
        (recipe.count_b, recipe.count_a)
    };
    event.entity.items[0] = event.entity.items[0].take().and_then(|s| s.shrink(dec_a));
    event.entity.items[1] = event.entity.items[1].take().and_then(|s| s.shrink(dec_b));
    event.entity.items[2] = event.entity.items[2].take().and_then(|s| s.shrink(1));
    event.entity.data[1] = 0;
}

fn tick_harvester(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
) {
    if event.entity.items.len() < 10 {
        return;
    }
    let has_fuel = event.entity.items[0]
        .as_ref()
        .map(|s| s.count() > 0 && is_machine_fuel(&s.item().id(host)))
        .unwrap_or(false);
    if !has_fuel {
        return;
    }

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 60 {
        event.entity.data[1] = progress;
        return;
    }
    event.entity.data[1] = 0;

    // Scan 9x9 area around the Harvester at the same Y level for mystical crops
    let mut harvested = 0u32;
    for dx in -4..=4 {
        for dz in -4..=4 {
            if dx == 0 && dz == 0 {
                continue;
            }
            let pos = [event.pos[0] + dx, event.pos[1], event.pos[2] + dz];
            if let Some(bid) = block_id_at(host, level, pos) {
                if let Some(crop) = crop_by_block(&bid) {
                    let is_mature = level
                        .block_state(host, pos)
                        .is_some_and(|st| farming::is_crop_mature(host, st));
                    if is_mature
                        && try_insert_range(host, &mut event.entity.items, 1, 10, crop.essence, 1)
                    {
                        let _ = farming::reset_crop_age(host, level, pos);
                        harvested += 1;
                    }
                }
            }
        }
    }
    if harvested > 0 {
        let _ = consume_fuel_slot(host, &mut event.entity.items, 0);
    }
}

fn tick_soulium_spawner(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    if event.entity.items.len() < 3 {
        return;
    }
    let Some((ess_id, ess_cnt)) = event.entity.items[0]
        .as_ref()
        .filter(|s| s.count() > 0)
        .map(|s| (s.item().id(host), s.count()))
    else {
        event.entity.data[1] = 0;
        return;
    };
    let Some(recipe) = find_soulium_spawner_recipe(&ess_id, ess_cnt) else {
        event.entity.data[1] = 0;
        return;
    };
    let has_fuel = event.entity.items[1]
        .as_ref()
        .map(|s| s.count() > 0 && is_machine_fuel(&s.item().id(host)))
        .unwrap_or(false);
    if !has_fuel {
        return;
    }

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 60 {
        event.entity.data[1] = progress;
        return;
    }

    let (loot_item, loot_qty) = spawner_loot_for_entity(recipe.entity);
    if !try_insert_range(host, &mut event.entity.items, 2, 3, loot_item, loot_qty) {
        event.entity.data[1] = 60;
        return;
    }
    event.entity.items[0] = event.entity.items[0]
        .take()
        .and_then(|s| s.shrink(recipe.count));
    let _ = consume_fuel_slot(host, &mut event.entity.items, 1);
    event.entity.data[1] = 0;
}
