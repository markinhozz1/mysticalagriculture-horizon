"""
Extracts and adapts authentic assets, 3D models, textures, 16 language files,
recipes, menu JSONs, worldgen, square icon.png, and Rust core tables for the
Mystical Agriculture 8.0.30 Horizon port directly from the read-only reference JAR
(`MysticalAgriculture-1.21.1-8.0.30.jar`).
"""

import json
import math
import os
import re
import shutil
import struct
import zipfile
import zlib
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
JAR_PATH = Path(
    os.environ.get(
        "MYSTICALAGRICULTURE_JAR",
        str(ROOT.parent / "MysticalAgriculture-1.21.1-8.0.30.jar"),
    )
)
MOD_DIR = ROOT / "mod"
ASSETS = MOD_DIR / "assets" / "mysticalagriculture"
DATA = MOD_DIR / "data" / "mysticalagriculture"
CORE_SRC = ROOT / "crates" / "mysticalagriculture-core" / "src"

MOD_ID = "mysticalagriculture"
MOD_VERSION = "8.0.30"

# The 58 authentic Vanilla + Mystical Agriculture + AE2 + Create crops.
# (id, tier, is_mob, material_item, color_hex)
VANILLA_CROPS = [
    # Elemental (Tier 1 equivalent, elemental)
    ("air", 0, False, "mysticalagriculture:air_agglomeratio", 0xDAD64D),
    ("earth", 0, False, "mysticalagriculture:earth_agglomeratio", 0x54DA4D),
    ("water", 0, False, "mysticalagriculture:water_agglomeratio", 0x4D7EDA),
    ("fire", 0, False, "mysticalagriculture:fire_agglomeratio", 0xDA4D4D),
    # Tier 1
    ("inferium", 1, False, "mysticalagriculture:inferium_essence", 0x748E00),
    ("stone", 1, False, "minecraft:stone", 0x8F8F8F),
    ("dirt", 1, False, "minecraft:dirt", 0x866043),
    ("wood", 1, False, "minecraft:oak_log", 0x6B5130),
    ("ice", 1, False, "minecraft:ice", 0x8EB9FF),
    ("deepslate", 1, False, "minecraft:deepslate", 0x4D4D52),
    # Tier 2
    ("nature", 2, False, "mysticalagriculture:nature_agglomeratio", 0x4EA832),
    ("dye", 2, False, "mysticalagriculture:dye_agglomeratio", 0xD946EF),
    ("nether", 2, False, "mysticalagriculture:nether_agglomeratio", 0x8A2B2B),
    ("coal", 2, False, "minecraft:coal", 0x2F2F2F),
    ("coral", 2, False, "mysticalagriculture:coral_agglomeratio", 0xE8639A),
    ("honey", 2, False, "mysticalagriculture:honey_agglomeratio", 0xF5B935),
    ("amethyst", 2, False, "minecraft:amethyst_shard", 0x9B6CE8),
    ("pig", 2, True, "minecraft:porkchop", 0xF0A5A2),
    ("chicken", 2, True, "minecraft:chicken", 0xE8E2D8),
    ("cow", 2, True, "minecraft:beef", 0x6B4C3B),
    ("sheep", 2, True, "minecraft:white_wool", 0xDCDCDC),
    ("squid", 2, True, "minecraft:ink_sac", 0x354B6B),
    ("fish", 2, True, "minecraft:cod", 0x7BA4B8),
    ("slime", 2, True, "minecraft:slime_ball", 0x79C865),
    ("turtle", 2, True, "minecraft:turtle_scute", 0x3A9C5B),
    ("armadillo", 2, True, "minecraft:armadillo_scute", 0x9E7B6B),
    # Tier 3
    ("iron", 3, False, "minecraft:iron_ingot", 0xD8D8D8),
    ("copper", 3, False, "minecraft:copper_ingot", 0xD97B48),
    ("nether_quartz", 3, False, "minecraft:quartz", 0xEAE4DA),
    ("glowstone", 3, False, "minecraft:glowstone_dust", 0xF5D76E),
    ("redstone", 3, False, "minecraft:redstone", 0xD12222),
    ("obsidian", 3, False, "minecraft:obsidian", 0x3B2754),
    ("prismarine", 3, False, "mysticalagriculture:prismarine_agglomeratio", 0x5FB5A4),
    ("sculk", 3, False, "minecraft:sculk", 0x0E4A52),
    ("zombie", 3, True, "minecraft:rotten_flesh", 0x4E7A40),
    ("skeleton", 3, True, "minecraft:bone", 0xD4D4C8),
    ("creeper", 3, True, "minecraft:gunpowder", 0x34B334),
    ("spider", 3, True, "minecraft:string", 0x4D3D3D),
    ("phantom", 3, True, "minecraft:phantom_membrane", 0x5A6FA8),
    ("rabbit", 3, True, "minecraft:rabbit", 0xB89474),
    # Tier 3 (AE2 + Create integration)
    ("certus_quartz", 3, False, "ae2:certus_quartz_crystal", 0xA6D8F5),
    ("sky_stone", 3, False, "ae2:sky_stone_block", 0x3D434A),
    ("brass", 3, False, "create:brass_ingot", 0xE5C158),
    ("zinc", 3, False, "create:zinc_ingot", 0xA8C4B8),
    # Tier 4
    ("gold", 4, False, "minecraft:gold_ingot", 0xFCEE4B),
    ("fluix", 4, False, "ae2:fluix_crystal", 0x8C52D9),
    ("lapis_lazuli", 4, False, "minecraft:lapis_lazuli", 0x2658C4),
    ("end", 4, False, "mysticalagriculture:end_agglomeratio", 0xD9DF9E),
    ("experience", 4, False, "mysticalagriculture:experience_capsule", 0xA8F542),
    ("soulium", 4, False, "mysticalagriculture:soulium_dust", 0x8C563C),
    ("breeze", 4, True, "minecraft:breeze_rod", 0xA2C4E8),
    ("blaze", 4, True, "minecraft:blaze_rod", 0xF59A23),
    ("ghast", 4, True, "minecraft:ghast_tear", 0xE6ECEF),
    ("enderman", 4, True, "minecraft:ender_pearl", 0x22685B),
    # Tier 5
    ("diamond", 5, False, "minecraft:diamond", 0x4AEDD9),
    ("emerald", 5, False, "minecraft:emerald", 0x17DD62),
    ("netherite", 5, False, "minecraft:netherite_ingot", 0x594E54),
    ("wither_skeleton", 5, True, "minecraft:wither_skeleton_skull", 0x363636),
]

# The 78 modded-compatibility crops from ModCrops.class (8.0.30), with
# authentic tiers, mob flags, flower-derived colors, and thematic vanilla/MA
# fallback materials (collision-free across (is_mob, tier, material)).
# (id, tier, is_mob, material_item, color_hex)
MODDED_CROPS = [
    # Tier 2
    ("rubber", 2, False, "minecraft:slime_ball", 0x3A3A3A),
    ("silicon", 2, False, "minecraft:sand", 0x838786),
    ("sulfur", 2, False, "minecraft:gunpowder", 0xDECF61),
    ("aluminum", 2, False, "minecraft:iron_nugget", 0xADB4B7),
    ("saltpeter", 2, False, "minecraft:bone_meal", 0xBDB2B3),
    ("apatite", 2, False, "minecraft:lapis_lazuli", 0x5FDAE0),
    ("grains_of_infinity", 2, False, "minecraft:flint", 0x474747),
    ("mystical_flower", 2, False, "minecraft:poppy", 0xF2814E),
    ("marble", 2, False, "minecraft:calcite", 0xD6DCDD),
    ("limestone", 2, False, "minecraft:dripstone_block", 0xD6D3B4),
    ("basalt", 2, False, "minecraft:basalt", 0x3A3A3A),
    ("menril", 2, False, "minecraft:glow_berries", 0x69C2D6),
    # Tier 3
    ("blizz", 3, True, "minecraft:snowball", 0x25A1F8),
    ("blitz", 3, True, "minecraft:wind_charge", 0xBDE6EC),
    ("basalz", 3, True, "minecraft:magma_cream", 0x302D34),
    ("tin", 3, False, "minecraft:raw_iron", 0x9BB8BC),
    ("bronze", 3, False, "minecraft:raw_copper", 0xE6BB68),
    ("silver", 3, False, "minecraft:iron_nugget", 0xADB7BF),
    ("lead", 3, False, "minecraft:chain", 0x4E5779),
    ("graphite", 3, False, "minecraft:charcoal", 0x919193),
    ("amethyst_bronze", 3, False, "minecraft:amethyst_shard", 0xD29CC9),
    ("slimesteel", 3, False, "minecraft:slime_ball", 0x8CDAD7),
    ("pig_iron", 3, False, "minecraft:porkchop", 0xDC9C9D),
    ("copper_alloy", 3, False, "minecraft:cut_copper", 0xBF9136),
    ("redstone_alloy", 3, False, "minecraft:redstone_torch", 0xE97C7C),
    ("conductive_alloy", 3, False, "minecraft:lightning_rod", 0xE0B8B4),
    ("manasteel", 3, False, "minecraft:lapis_lazuli", 0x2579ED),
    ("steeleaf", 3, False, "minecraft:oak_leaves", 0xA5C783),
    ("ironwood", 3, False, "minecraft:raw_gold", 0x888A73),
    ("aquamarine", 3, False, "minecraft:prismarine_crystals", 0x00CAE7),
    ("quartz_enriched_iron", 3, False, "minecraft:smooth_quartz", 0xD3D2CF),
    # Tier 4
    ("steel", 4, False, "minecraft:iron_block", 0xA8A8A8),
    ("nickel", 4, False, "minecraft:raw_iron", 0xC9BC86),
    ("constantan", 4, False, "minecraft:copper_block", 0xE5BB6B),
    ("electrum", 4, False, "minecraft:gold_nugget", 0xEBE081),
    ("invar", 4, False, "minecraft:iron_ingot", 0xBBC5BE),
    ("uranium", 4, False, "minecraft:slime_block", 0x6C7B60),
    ("ruby", 4, False, "minecraft:redstone_block", 0xEA5358),
    ("sapphire", 4, False, "minecraft:lapis_block", 0x57A4FB),
    ("peridot", 4, False, "minecraft:emerald", 0xE2EB4A),
    ("signalum", 4, False, "minecraft:redstone", 0xEF3D0B),
    ("lumium", 4, False, "minecraft:glowstone", 0xCE7A25),
    ("flux_infused_ingot", 4, False, "minecraft:redstone_lamp", 0xEEBC4D),
    ("hop_graphite", 4, False, "minecraft:coal_block", 0x2D2D2D),
    ("cobalt", 4, False, "minecraft:diamond", 0x2774CF),
    ("rose_gold", 4, False, "minecraft:copper_ingot", 0xEBBEAD),
    ("soularium", 4, False, "minecraft:soul_sand", 0x746146),
    ("dark_steel", 4, False, "minecraft:obsidian", 0x898989),
    ("pulsating_alloy", 4, False, "minecraft:ender_pearl", 0x8CD69D),
    ("energetic_alloy", 4, False, "minecraft:glowstone_dust", 0xE4AD2E),
    ("elementium", 4, False, "minecraft:amethyst_shard", 0xDA1E86),
    ("osmium", 4, False, "minecraft:netherite_scrap", 0xB7C6D3),
    ("fluorite", 4, False, "minecraft:prismarine_crystals", 0xD8F4F1),
    ("refined_glowstone", 4, False, "minecraft:shroomlight", 0xF2D24E),
    ("refined_obsidian", 4, False, "minecraft:crying_obsidian", 0x89779F),
    ("knightmetal", 4, False, "minecraft:chain", 0xCAD7B5),
    ("fiery_ingot", 4, False, "minecraft:blaze_powder", 0xFFC321),
    ("starmetal", 4, False, "minecraft:amethyst_block", 0x0B48B9),
    ("compressed_iron", 4, False, "minecraft:raw_iron_block", 0x828282),
    ("energized_steel", 4, False, "minecraft:raw_gold", 0xC3AB7E),
    ("blazing_crystal", 4, False, "minecraft:magma_cream", 0xF2C80A),
    # Tier 5
    ("platinum", 5, False, "minecraft:diamond_block", 0x4BB5E1),
    ("iridium", 5, False, "minecraft:netherite_scrap", 0xC4E4EE),
    ("enderium", 5, False, "minecraft:ender_eye", 0x48C3C3),
    ("flux_infused_gem", 5, False, "minecraft:redstone_block", 0xE95768),
    ("manyullyn", 5, False, "minecraft:crying_obsidian", 0x9062C7),
    ("queens_slime", 5, False, "minecraft:slime_block", 0x459471),
    ("hepatizon", 5, False, "minecraft:amethyst_block", 0x563F61),
    ("vibrant_alloy", 5, False, "minecraft:ender_pearl", 0xE5EF87),
    ("end_steel", 5, False, "minecraft:end_stone", 0xE0D784),
    ("terrasteel", 5, False, "minecraft:emerald_block", 0x5AD61C),
    ("rock_crystal", 5, False, "minecraft:quartz_block", 0xF9F9F9),
    ("draconium", 5, False, "minecraft:dragon_breath", 0xB787DB),
    ("yellorium", 5, False, "minecraft:gold_block", 0xDDD46C),
    ("cyanite", 5, False, "minecraft:prismarine_crystals", 0xA9D8F4),
    ("niotic_crystal", 5, False, "minecraft:lapis_block", 0x42E4E3),
    ("spirited_crystal", 5, False, "minecraft:verdant_froglight", 0xA3DE54),
    ("uraninite", 5, False, "minecraft:slime_ball", 0x00E615),
]

ALL_CROPS = VANILLA_CROPS + MODDED_CROPS
CROP_BY_ID = {c[0]: c for c in ALL_CROPS}

TIER_ESSENCE = {
    0: "mysticalagriculture:inferium_essence",
    1: "mysticalagriculture:inferium_essence",
    2: "mysticalagriculture:prudentium_essence",
    3: "mysticalagriculture:tertium_essence",
    4: "mysticalagriculture:imperium_essence",
    5: "mysticalagriculture:supremium_essence",
}

# Authentic Mystical Agriculture container/workstation blocks:
# block_id -> (total_slots, io_slots, kind)
CONTAINER_BLOCKS = {
    "infusion_altar": (10, 10, "infusion_altar"),
    "awakening_altar": (10, 10, "awakening_altar"),
    "seed_reprocessor": (3, 3, "seed_reprocessor"),
    "furnace": (3, 3, "furnace"),
    "soul_extractor": (3, 3, "soul_extractor"),
    "enchanter": (4, 4, "enchanter"),
    "harvester": (10, 10, "harvester"),
    "soulium_spawner": (3, 3, "soulium_spawner"),
    "tinkering_table": (5, 5, "tinkering_table"),
}

# Exact mapping of NeoForge `c:` / `minecraft:` / `mysticalagriculture:` tags to concrete items
TAG_MAP = {
    "c:ingots/iron": "minecraft:iron_ingot",
    "c:ingots/gold": "minecraft:gold_ingot",
    "c:ingots/copper": "minecraft:copper_ingot",
    "c:ingots/netherite": "minecraft:netherite_ingot",
    "c:ingots/brass": "create:brass_ingot",
    "c:ingots/zinc": "create:zinc_ingot",
    "c:gems/certus_quartz": "ae2:certus_quartz_crystal",
    "c:gems/fluix": "ae2:fluix_crystal",
    "c:gems/diamond": "minecraft:diamond",
    "c:gems/emerald": "minecraft:emerald",
    "c:gems/lapis": "minecraft:lapis_lazuli",
    "c:gems/quartz": "minecraft:quartz",
    "c:gems/amethyst": "minecraft:amethyst_shard",
    "c:gems/prismarine": "minecraft:prismarine_crystals",
    "c:dusts/redstone": "minecraft:redstone",
    "c:dusts/glowstone": "minecraft:glowstone_dust",
    "c:dusts/prismarine": "minecraft:prismarine_shard",
    "c:rods/wooden": "minecraft:stick",
    "c:rods/blaze": "minecraft:blaze_rod",
    "c:ender_pearls": "minecraft:ender_pearl",
    "c:bones": "minecraft:bone",
    "c:feathers": "minecraft:feather",
    "c:leathers": "minecraft:leather",
    "c:strings": "minecraft:string",
    "c:slime_balls": "minecraft:slime_ball",
    "c:gunpowders": "minecraft:gunpowder",
    "c:cobblestones": "minecraft:cobblestone",
    "c:stones": "minecraft:stone",
    "c:gravels": "minecraft:gravel",
    "c:sands": "minecraft:sand",
    "c:sandstone/blocks": "minecraft:sandstone",
    "c:glass_blocks": "minecraft:glass",
    "c:glass_blocks/colorless": "minecraft:glass",
    "c:obsidians": "minecraft:obsidian",
    "c:netherracks": "minecraft:netherrack",
    "c:end_stones": "minecraft:end_stone",
    "c:storage_blocks/iron": "minecraft:iron_block",
    "c:storage_blocks/gold": "minecraft:gold_block",
    "c:storage_blocks/diamond": "minecraft:diamond_block",
    "c:storage_blocks/emerald": "minecraft:emerald_block",
    "c:storage_blocks/coal": "minecraft:coal_block",
    "c:storage_blocks/redstone": "minecraft:redstone_block",
    "c:storage_blocks/lapis": "minecraft:lapis_block",
    "c:storage_blocks/quartz": "minecraft:quartz_block",
    "c:storage_blocks/copper": "minecraft:copper_block",
    "c:buckets/water": "minecraft:water_bucket",
    "c:buckets/lava": "minecraft:lava_bucket",
    "c:buckets/milk": "minecraft:milk_bucket",
    "c:crops/wheat": "minecraft:wheat",
    "c:crops/carrot": "minecraft:carrot",
    "c:crops/potato": "minecraft:potato",
    "c:crops/beetroot": "minecraft:beetroot",
    "c:crops/nether_wart": "minecraft:nether_wart",
    "c:seeds/wheat": "minecraft:wheat_seeds",
    "c:eggs": "minecraft:egg",
    "c:mushrooms": "minecraft:red_mushroom",
    "c:dyes/white": "minecraft:white_dye",
    "c:dyes/orange": "minecraft:orange_dye",
    "c:dyes/magenta": "minecraft:magenta_dye",
    "c:dyes/light_blue": "minecraft:light_blue_dye",
    "c:dyes/yellow": "minecraft:yellow_dye",
    "c:dyes/lime": "minecraft:lime_dye",
    "c:dyes/pink": "minecraft:pink_dye",
    "c:dyes/gray": "minecraft:gray_dye",
    "c:dyes/light_gray": "minecraft:light_gray_dye",
    "c:dyes/cyan": "minecraft:cyan_dye",
    "c:dyes/purple": "minecraft:purple_dye",
    "c:dyes/blue": "minecraft:blue_dye",
    "c:dyes/brown": "minecraft:brown_dye",
    "c:dyes/green": "minecraft:green_dye",
    "c:dyes/red": "minecraft:red_dye",
    "c:dyes/black": "minecraft:black_dye",
    "minecraft:logs": "minecraft:oak_log",
    "minecraft:planks": "minecraft:oak_planks",
    "minecraft:coals": "minecraft:coal",
    "minecraft:wool": "minecraft:white_wool",
    "minecraft:saplings": "minecraft:oak_sapling",
    "minecraft:leaves": "minecraft:oak_leaves",
    "minecraft:fishes": "minecraft:cod",
    "minecraft:sand": "minecraft:sand",
    "minecraft:dirt": "minecraft:dirt",
    "minecraft:stone_crafting_materials": "minecraft:cobblestone",
    "minecraft:stone_tool_materials": "minecraft:cobblestone",
    "minecraft:soul_fire_base_blocks": "minecraft:soul_sand",
    "mysticalagriculture:infusion_crystals": [
        "mysticalagriculture:infusion_crystal",
        "mysticalagriculture:master_infusion_crystal",
    ],
    "mysticalagriculture:essences": "mysticalagriculture:inferium_essence",
    "mysticalagriculture:seeds": "mysticalagriculture:inferium_seeds",
    "mysticalagriculture:diamond_scythes": "mysticalagriculture:diamond_scythe",
    "mysticalagriculture:diamond_sickles": "mysticalagriculture:diamond_sickle",
    "mysticalagriculture:watering_cans": "mysticalagriculture:watering_can",
    "minecraft:stairs": "minecraft:oak_stairs",
    "c:ores/inferium": [
        "mysticalagriculture:inferium_ore",
        "mysticalagriculture:deepslate_inferium_ore",
    ],
    "c:ores/prosperity": [
        "mysticalagriculture:prosperity_ore",
        "mysticalagriculture:deepslate_prosperity_ore",
    ],
    "c:ores/soulium": "mysticalagriculture:soulium_ore",
    # Modded-compatibility tag fallbacks for essence crafting recipes
    "c:rubbers": "minecraft:slime_ball",
    "c:silicon": "minecraft:sand",
    "c:dusts/sulfur": "minecraft:gunpowder",
    "c:dusts/saltpeter": "minecraft:bone_meal",
    "c:dusts/niter": "minecraft:bone_meal",
    "c:gems/apatite": "minecraft:lapis_lazuli",
    "c:gems/ruby": "minecraft:redstone_block",
    "c:gems/sapphire": "minecraft:lapis_block",
    "c:gems/peridot": "minecraft:emerald",
    "c:ingots/aluminum": "minecraft:iron_nugget",
    "c:ingots/tin": "minecraft:raw_iron",
    "c:ingots/bronze": "minecraft:raw_copper",
    "c:ingots/silver": "minecraft:iron_nugget",
    "c:ingots/lead": "minecraft:chain",
    "c:ingots/graphite": "minecraft:charcoal",
    "c:ingots/steel": "minecraft:iron_block",
    "c:ingots/nickel": "minecraft:raw_iron",
    "c:ingots/constantan": "minecraft:copper_block",
    "c:ingots/electrum": "minecraft:gold_nugget",
    "c:ingots/invar": "minecraft:iron_ingot",
    "c:ingots/uranium": "minecraft:slime_block",
    "c:ingots/platinum": "minecraft:diamond_block",
    "c:ingots/iridium": "minecraft:netherite_scrap",
    "c:ingots/signalum": "minecraft:redstone",
    "c:ingots/lumium": "minecraft:glowstone",
    "c:ingots/enderium": "minecraft:ender_eye",
}

AUGMENT_COLORS = {
    "absorption": (0xF5D742, 0xE89B25),
    "attack_aoe": (0xD93B3B, 0x7A1C1C),
    "blindness_resistance": (0x555566, 0xAAAACC),
    "fire_resistance": (0xFF6A1A, 0xFFD23F),
    "flight": (0xE8F6FF, 0x5CC8FF),
    "haste": (0xF2C94C, 0xFFE680),
    "health_boost": (0xE63946, 0xFF8FA3),
    "hunger_resistance": (0xA47148, 0xE3B261),
    "jump_boost": (0x6FCF97, 0xB8F2C9),
    "luck": (0x27AE60, 0x80ED99),
    "mining_aoe": (0x56CCF2, 0x2F80ED),
    "mining_fatigue_resistance": (0x828282, 0xC4C4C4),
    "nausea_resistance": (0x9B51E0, 0xD2A8FF),
    "night_vision": (0x2D46B9, 0x6F8FFF),
    "no_fall_damage": (0xF2F2F2, 0x9AD1D4),
    "pathing_aoe": (0xC9A25B, 0x8C6B32),
    "poison_resistance": (0x4D9E36, 0xA3E635),
    "slow_falling": (0xE0F2FE, 0xBAE6FD),
    "slowness_resistance": (0x64748B, 0xCBD5E1),
    "speed": (0x38BDF8, 0xBAE6FD),
    "step_assist": (0xA78BFA, 0xDDD6FE),
    "strength": (0xB91C1C, 0xF87171),
    "tilling_aoe": (0x8B5A2B, 0xC68B59),
    "water_breathing": (0x0EA5E9, 0x7DD3FC),
    "weakness_resistance": (0x6B7280, 0xE5E7EB),
    "wither_resistance": (0x262626, 0x737373),
}


# ---- Minimal pure-Python PNG read/write + tinting (no Pillow dependency) ----

def read_png_rgba(data: bytes):
    try:
        from PIL import Image
        import io
        im = Image.open(io.BytesIO(data)).convert("RGBA")
        return im.width, im.height, bytearray(im.tobytes())
    except ImportError:
        pass
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    pos = 8
    w = h = bit_depth = color_type = 0
    palette = None
    trns = None
    idat = bytearray()
    while pos < len(data):
        length = struct.unpack(">I", data[pos:pos+4])[0]
        ctype = data[pos+4:pos+8]
        chunk = data[pos+8:pos+8+length]
        pos += 12 + length
        if ctype == b"IHDR":
            w, h, bit_depth, color_type = struct.unpack(">IIBB", chunk[:10])
        elif ctype == b"PLTE":
            palette = [chunk[i:i+3] for i in range(0, len(chunk), 3)]
        elif ctype == b"tRNS":
            trns = chunk
        elif ctype == b"IDAT":
            idat.extend(chunk)
        elif ctype == b"IEND":
            break
    raw = zlib.decompress(bytes(idat))
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color_type]
    bits_per_pixel = channels * bit_depth
    stride = (w * bits_per_pixel + 7) // 8
    bpp = max(1, bits_per_pixel // 8)
    recon = bytearray(h * stride)
    src_pos = 0
    for y in range(h):
        ftype = raw[src_pos]
        src_pos += 1
        row_start = y * stride
        for x in range(stride):
            val = raw[src_pos]
            src_pos += 1
            a = recon[row_start + x - bpp] if x >= bpp else 0
            b = recon[row_start - stride + x] if y > 0 else 0
            c = recon[row_start - stride + x - bpp] if (x >= bpp and y > 0) else 0
            if ftype == 0:
                r = val
            elif ftype == 1:
                r = (val + a) & 0xFF
            elif ftype == 2:
                r = (val + b) & 0xFF
            elif ftype == 3:
                r = (val + ((a + b) >> 1)) & 0xFF
            elif ftype == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                r = (val + pr) & 0xFF
            else:
                r = val
            recon[row_start + x] = r

    pixels = bytearray(w * h * 4)
    for y in range(h):
        row_start = y * stride
        for x in range(w):
            di = (y * w + x) * 4
            if bit_depth < 8 and color_type == 3:
                per_byte = 8 // bit_depth
                byte = recon[row_start + (x // per_byte)]
                shift = 8 - bit_depth * ((x % per_byte) + 1)
                idx = (byte >> shift) & ((1 << bit_depth) - 1)
                rgb = palette[idx]
                alpha = trns[idx] if (trns and idx < len(trns)) else 255
                pixels[di:di+3] = rgb
                pixels[di+3] = alpha
            elif bit_depth < 8 and color_type == 0:
                per_byte = 8 // bit_depth
                byte = recon[row_start + (x // per_byte)]
                shift = 8 - bit_depth * ((x % per_byte) + 1)
                idx = (byte >> shift) & ((1 << bit_depth) - 1)
                g = (idx * 255) // ((1 << bit_depth) - 1)
                pixels[di:di+3] = bytes([g, g, g])
                pixels[di+3] = 255
            else:
                si = row_start + x * bpp
                if color_type == 6:
                    pixels[di:di+4] = recon[si:si+4]
                elif color_type == 2:
                    pixels[di:di+3] = recon[si:si+3]
                    pixels[di+3] = 255
                elif color_type == 3:
                    idx = recon[si]
                    rgb = palette[idx]
                    alpha = trns[idx] if (trns and idx < len(trns)) else 255
                    pixels[di:di+3] = rgb
                    pixels[di+3] = alpha
                elif color_type == 4:
                    g = recon[si]
                    pixels[di:di+3] = bytes([g, g, g])
                    pixels[di+3] = recon[si+1]
                elif color_type == 0:
                    g = recon[si]
                    pixels[di:di+3] = bytes([g, g, g])
                    pixels[di+3] = 255
    return w, h, pixels


def write_png_rgba(w: int, h: int, pixels: bytearray) -> bytes:
    def chunk(ctype: bytes, body: bytes) -> bytes:
        return (
            struct.pack(">I", len(body))
            + ctype
            + body
            + struct.pack(">I", zlib.crc32(ctype + body) & 0xFFFFFFFF)
        )

    raw = bytearray()
    for y in range(h):
        raw.append(0)
        row = y * w * 4
        raw.extend(pixels[row : row + w * 4])
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def tint_png(data: bytes, rgb: int) -> bytes:
    w, h, px = read_png_rgba(data)
    tr = (rgb >> 16) & 0xFF
    tg = (rgb >> 8) & 0xFF
    tb = rgb & 0xFF
    out = bytearray(len(px))
    for i in range(0, len(px), 4):
        a = px[i + 3]
        if a > 0:
            out[i] = (px[i] * tr) // 255
            out[i + 1] = (px[i + 1] * tg) // 255
            out[i + 2] = (px[i + 2] * tb) // 255
            out[i + 3] = a
    return write_png_rgba(w, h, out)


def composite_two_layers(base_data: bytes, base_rgb: int, over_data: bytes, over_rgb: int) -> bytes:
    w, h, bpx = read_png_rgba(base_data)
    w2, h2, opx = read_png_rgba(over_data)
    assert (w, h) == (w2, h2)
    br, bg, bb = (base_rgb >> 16) & 0xFF, (base_rgb >> 8) & 0xFF, base_rgb & 0xFF
    or_, og, ob = (over_rgb >> 16) & 0xFF, (over_rgb >> 8) & 0xFF, over_rgb & 0xFF
    out = bytearray(len(bpx))
    for i in range(0, len(bpx), 4):
        ba = bpx[i + 3]
        oa = opx[i + 3]
        r1 = (bpx[i] * br) // 255
        g1 = (bpx[i + 1] * bg) // 255
        b1 = (bpx[i + 2] * bb) // 255
        r2 = (opx[i] * or_) // 255
        g2 = (opx[i + 1] * og) // 255
        b2 = (opx[i + 2] * ob) // 255
        if oa == 255:
            out[i], out[i+1], out[i+2], out[i+3] = r2, g2, b2, 255
        elif oa == 0:
            out[i], out[i+1], out[i+2], out[i+3] = r1, g1, b1, ba
        else:
            af = oa / 255.0
            bf = ba / 255.0
            out_a = af + bf * (1.0 - af)
            if out_a > 0:
                out[i] = int((r2 * af + r1 * bf * (1.0 - af)) / out_a)
                out[i+1] = int((g2 * af + g1 * bf * (1.0 - af)) / out_a)
                out[i+2] = int((b2 * af + b1 * bf * (1.0 - af)) / out_a)
                out[i+3] = int(out_a * 255)
    return write_png_rgba(w, h, out)


def make_launcher_icon(supremium_png: bytes, out_path: Path):
    """Create a crisp 256x256 rounded-square launcher icon from supremium_essence.png."""
    sw, sh, spx = read_png_rgba(supremium_png)
    size = 256
    radius = 36
    out = bytearray(size * size * 4)
    for y in range(size):
        for x in range(size):
            # Rounded-square SDF for anti-aliased alpha mask
            dx = max(radius - x, 0, x - (size - 1 - radius))
            dy = max(radius - y, 0, y - (size - 1 - radius))
            dist = math.hypot(dx, dy) - radius
            if dist > 1.0:
                continue
            alpha_mask = max(0.0, min(1.0, 0.5 - dist))
            # Rich dark-crimson/indigo gradient backdrop
            t = y / (size - 1)
            bg_r = int(28 + 26 * (1.0 - t))
            bg_g = int(14 + 10 * (1.0 - t))
            bg_b = int(38 + 20 * t)
            # Subtle golden-crimson border glow
            border = 1.0 if dist > -6.0 else 0.0
            if border > 0:
                bg_r = min(255, bg_r + 120)
                bg_g = min(255, bg_g + 35)
                bg_b = min(255, bg_b + 35)
            # Center 192x192 pixel-art supremium essence (12x scale)
            margin = 32
            r, g, b = bg_r, bg_g, bg_b
            if margin <= x < size - margin and margin <= y < size - margin:
                sx = int((x - margin) * sw / (size - 2 * margin))
                sy = int((y - margin) * sh / (size - 2 * margin))
                si = (sy * sw + sx) * 4
                sa = spx[si + 3] / 255.0
                if sa > 0:
                    r = int(spx[si] * sa + r * (1.0 - sa))
                    g = int(spx[si + 1] * sa + g * (1.0 - sa))
                    b = int(spx[si + 2] * sa + b * (1.0 - sa))
            di = (y * size + x) * 4
            out[di] = r
            out[di + 1] = g
            out[di + 2] = b
            out[di + 3] = int(255 * alpha_mask)
    out_path.write_bytes(write_png_rgba(size, size, out))


def write_json(path: Path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def _hash_noise(x: int, y: int, seed: int) -> float:
    """Deterministic 0..1 pixel noise for procedural 16x16 soil textures."""
    n = (x * 374761393 + y * 668265263 + seed * 1442695041) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def _make_farmland_textures(rgb: int, seed: int) -> tuple[bytes, bytes, bytes]:
    """Generate 100% original 16x16 RGBA (side, dry_top, moist_top) farmland textures pre-tinted to `rgb`."""
    tr, tg, tb = (rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF
    # Subtle warm earth undertone mixed with the tier essence color
    def shade(base_luma: float, tint_strength: float, moist: bool) -> tuple[int, int, int]:
        er, eg, eb = 132.0 * base_luma, 96.0 * base_luma, 68.0 * base_luma
        if moist:
            base_luma *= 0.62
            er *= 0.58
            eg *= 0.58
            eb *= 0.58
        cr = tr * (0.45 + 0.55 * base_luma)
        cg = tg * (0.45 + 0.55 * base_luma)
        cb = tb * (0.45 + 0.55 * base_luma)
        r = int(max(0, min(255, er * (1.0 - tint_strength) + cr * tint_strength)))
        g = int(max(0, min(255, eg * (1.0 - tint_strength) + cg * tint_strength)))
        b = int(max(0, min(255, eb * (1.0 - tint_strength) + cb * tint_strength)))
        return r, g, b

    side_px = bytearray(16 * 16 * 4)
    dry_px = bytearray(16 * 16 * 4)
    moist_px = bytearray(16 * 16 * 4)

    for y in range(16):
        # Furrow profile: 4 tilled ridges running horizontally across the 16x16 face
        furrow_phase = y % 4
        if furrow_phase == 0:
            furrow_luma = 0.72
        elif furrow_phase == 1:
            furrow_luma = 1.06
        elif furrow_phase == 2:
            furrow_luma = 0.94
        else:
            furrow_luma = 0.64

        for x in range(16):
            idx = (y * 16 + x) * 4
            n = _hash_noise(x, y, seed)
            speck = _hash_noise(x, y, seed + 97)
            # Side (dirt-like earth with subtle tier pebbles/veins)
            s_luma = 0.78 + n * 0.36
            s_tint = 0.72 if speck > 0.72 else 0.56
            if speck < 0.08:
                s_luma *= 0.72
            sr, sg, sb = shade(s_luma, s_tint, False)
            side_px[idx : idx + 4] = bytes([sr, sg, sb, 255])

            # Top furrowed farmland (dry & moist)
            t_luma = furrow_luma * (0.86 + n * 0.24)
            t_tint = 0.78 if speck > 0.78 else 0.62
            dr, dg, db = shade(t_luma, t_tint, False)
            mr, mg, mb = shade(t_luma, min(0.88, t_tint + 0.08), True)
            dry_px[idx : idx + 4] = bytes([dr, dg, db, 255])
            moist_px[idx : idx + 4] = bytes([mr, mg, mb, 255])

    return (
        write_png_rgba(16, 16, side_px),
        write_png_rgba(16, 16, dry_px),
        write_png_rgba(16, 16, moist_px),
    )


FARMLAND_TIERS = [
    ("inferium", 0x748E00, 11),
    ("prudentium", 0x008C23, 23),
    ("tertium", 0xB74900, 37),
    ("imperium", 0x007FDB, 53),
    ("supremium", 0xC40000, 71),
]


def write_item_def(item_id: str, model_ref: str):
    write_json(
        ASSETS / "items" / f"{item_id}.json",
        {"model": {"type": "minecraft:model", "model": model_ref}},
    )


ALLOWED_EXTERNAL_PREFIXES = ("minecraft:", "ae2:", "create:")


def is_allowed_item(item_id: str, valid_items: set) -> bool:
    return item_id.startswith(ALLOWED_EXTERNAL_PREFIXES) or item_id in valid_items


def resolve_ingredient(ing, valid_items: set):
    """Resolve a NeoForge/Cucumber ingredient JSON into a concrete Horizon 26.3 item or list."""
    if ing is None:
        return None
    if isinstance(ing, list):
        resolved = []
        for sub in ing:
            r = resolve_ingredient(sub, valid_items)
            if isinstance(r, list):
                resolved.extend(r)
            elif r:
                resolved.append(r)
        return resolved[0] if len(resolved) == 1 else (resolved if resolved else None)
    if isinstance(ing, str):
        return ing if is_allowed_item(ing, valid_items) else None
    if not isinstance(ing, dict):
        return None
    if "item" in ing:
        it = ing["item"]
        if is_allowed_item(it, valid_items):
            return it
        return None
    if "tag" in ing:
        tag = ing["tag"]
        mapped = TAG_MAP.get(tag)
        if mapped:
            return mapped
        return None
    if ing.get("type") == "mysticalagriculture:crop_component":
        crop = ing.get("crop", "").split(":")[-1]
        comp = ing.get("component")
        if crop not in CROP_BY_ID:
            return None
        c = CROP_BY_ID[crop]
        if comp == "material":
            return c[3]
        if comp == "essence":
            return TIER_ESSENCE[c[1]]
        if comp == "seed":
            return "mysticalagriculture:soulium_seed_base" if c[2] else "mysticalagriculture:prosperity_seed_base"
    if ing.get("type") == "neoforge:components":
        items = ing.get("items")
        if isinstance(items, str):
            return items if is_allowed_item(items, valid_items) else None
    return None


def main():
    assert JAR_PATH.exists(), f"JAR not found: {JAR_PATH}"
    print(f"Reading JAR: {JAR_PATH}")

    # Clean generated directories
    for d in [ASSETS, DATA]:
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True, exist_ok=True)
    CORE_SRC.mkdir(parents=True, exist_ok=True)

    with zipfile.ZipFile(JAR_PATH) as z:
        en_us = json.loads(z.read("assets/mysticalagriculture/lang/en_us.json"))
        namelist = set(z.namelist())

        # 1. Discover static blocks, static items, and augments
        static_blocks = sorted(
            k.split(".")[-1]
            for k in en_us
            if k.startswith("block.mysticalagriculture.")
            and k.split(".")[-1] != "mystical_crop"
        )
        static_items = sorted(
            k.split(".")[-1]
            for k in en_us
            if k.startswith("item.mysticalagriculture.")
            and k.split(".")[-1] not in ("mystical_essence", "mystical_seeds", "augment")
        )
        augments = sorted(
            k.split(".")[-1]
            for k in en_us
            if k.startswith("augment.mysticalagriculture.")
            and k.count(".") == 2
        )

        print(
            f"Static blocks: {len(static_blocks)}, Static items: {len(static_items)}, "
            f"Crops: {len(ALL_CROPS)}, Augments: {len(augments)}"
        )

        # 2. Extract all textures from JAR
        tex_count = 0
        for name in namelist:
            if name.startswith("assets/mysticalagriculture/textures/") and not name.endswith("/"):
                rel = name[len("assets/mysticalagriculture/"):]
                out = ASSETS / rel
                out.parent.mkdir(parents=True, exist_ok=True)
                out.write_bytes(z.read(name))
                tex_count += 1
        print(f"Extracted {tex_count} base textures")

        # 3. Generate launcher icon.png from supremium_essence.png
        make_launcher_icon(
            z.read("assets/mysticalagriculture/textures/item/supremium_essence.png"),
            MOD_DIR / "icon.png",
        )
        print("Generated mod/icon.png (256x256 rounded square)")

        # 4. Copy blockstates & models for static blocks & items
        for name in namelist:
            if name.startswith("assets/mysticalagriculture/blockstates/") and name.endswith(".json"):
                bid = Path(name).stem
                if bid in static_blocks:
                    data = json.loads(z.read(name))
                    write_json(ASSETS / "blockstates" / f"{bid}.json", data)
            elif name.startswith("assets/mysticalagriculture/models/") and name.endswith(".json"):
                rel = name[len("assets/mysticalagriculture/"):]
                data = json.loads(z.read(name))
                # Strip custom NeoForge loaders if any
                data.pop("loader", None)
                # Point unused *_growth_accelerator_static models at existing base textures
                if "textures" in data and isinstance(data["textures"], dict):
                    for tk, tv in list(data["textures"].items()):
                        if isinstance(tv, str) and tv.endswith("_growth_accelerator_static"):
                            data["textures"][tk] = tv.removesuffix("_static")
                write_json(ASSETS / rel, data)

        # Ensure every static block has a valid blockstate, model, and items/<id>.json
        for bid in static_blocks:
            bs_path = ASSETS / "blockstates" / f"{bid}.json"
            if not bs_path.exists():
                write_json(bs_path, {"variants": {"": {"model": f"{MOD_ID}:block/{bid}"}}})
            item_model = ASSETS / "models" / "item" / f"{bid}.json"
            if not item_model.exists():
                write_json(item_model, {"parent": f"{MOD_ID}:block/{bid}"})
            write_item_def(bid, f"{MOD_ID}:item/{bid}")

        # Ensure every static item has models/item/<id>.json and items/<id>.json
        for iid in static_items:
            item_model = ASSETS / "models" / "item" / f"{iid}.json"
            if not item_model.exists():
                write_json(
                    item_model,
                    {
                        "parent": "minecraft:item/generated",
                        "textures": {"layer0": f"{MOD_ID}:item/{iid}"},
                    },
                )
            write_item_def(iid, f"{MOD_ID}:item/{iid}")

        # 4b. Pre-tinted procedural textures & untinted models for the 5 Essence Farmlands
        # (Horizon does not run Java BlockColor/ItemColor tint callbacks on `tintindex: 0`.)
        tex_block_dir = ASSETS / "textures" / "block"
        tex_block_dir.mkdir(parents=True, exist_ok=True)
        for tier, rgb, seed in FARMLAND_TIERS:
            fid = f"{tier}_farmland"
            side_png, dry_png, moist_png = _make_farmland_textures(rgb, seed)
            (tex_block_dir / f"{fid}_side.png").write_bytes(side_png)
            (tex_block_dir / f"{fid}_top.png").write_bytes(dry_png)
            (tex_block_dir / f"{fid}_top_moist.png").write_bytes(moist_png)

            write_json(
                ASSETS / "models" / "block" / f"{fid}.json",
                {
                    "parent": "minecraft:block/block",
                    "textures": {
                        "particle": f"{MOD_ID}:block/{fid}_side",
                        "dirt": f"{MOD_ID}:block/{fid}_side",
                        "top": f"{MOD_ID}:block/{fid}_top",
                    },
                    "elements": [
                        {
                            "from": [0, 0, 0],
                            "to": [16, 15, 16],
                            "faces": {
                                "down": {"uv": [0, 0, 16, 16], "texture": "#dirt", "cullface": "down"},
                                "up": {"uv": [0, 0, 16, 16], "texture": "#top"},
                                "north": {"uv": [0, 1, 16, 16], "texture": "#dirt", "cullface": "north"},
                                "south": {"uv": [0, 1, 16, 16], "texture": "#dirt", "cullface": "south"},
                                "west": {"uv": [0, 1, 16, 16], "texture": "#dirt", "cullface": "west"},
                                "east": {"uv": [0, 1, 16, 16], "texture": "#dirt", "cullface": "east"},
                            },
                        }
                    ],
                },
            )
            write_json(
                ASSETS / "models" / "block" / f"{fid}_moist.json",
                {
                    "parent": f"{MOD_ID}:block/{fid}",
                    "textures": {
                        "particle": f"{MOD_ID}:block/{fid}_side",
                        "dirt": f"{MOD_ID}:block/{fid}_side",
                        "top": f"{MOD_ID}:block/{fid}_top_moist",
                    },
                },
            )
            write_json(
                ASSETS / "blockstates" / f"{fid}.json",
                {
                    "variants": {
                        **{f"moisture={m}": {"model": f"{MOD_ID}:block/{fid}"} for m in range(7)},
                        "moisture=7": {"model": f"{MOD_ID}:block/{fid}_moist"},
                    }
                },
            )
            write_json(
                ASSETS / "models" / "item" / f"{fid}.json",
                {"parent": f"{MOD_ID}:block/{fid}"},
            )
            write_item_def(fid, f"{MOD_ID}:item/{fid}")

        # 5. Generate pre-tinted textures, blockstates, models & item defs for all 136 crops
        res_crop_7 = z.read("assets/mysticalagriculture/textures/block/mystical_resource_crop_7.png")
        mob_crop_7 = z.read("assets/mysticalagriculture/textures/block/mystical_mob_crop_7.png")
        base_essence_tex = z.read("assets/mysticalagriculture/textures/item/inferium_essence.png")
        base_seed_tex = z.read("assets/mysticalagriculture/textures/item/prosperity_seed_base.png")

        # Shared crop stages 0..6 models for resource and mob crops
        for kind in ("resource", "mob"):
            for age in range(7):
                write_json(
                    ASSETS / "models" / "block" / f"mystical_{kind}_crop_{age}.json",
                    {
                        "parent": "minecraft:block/crop",
                        "render_type": "cutout",
                        "textures": {"crop": f"{MOD_ID}:block/mystical_{kind}_crop_{age}"},
                    },
                )

        for cid, tier, is_mob, mat, rgb in ALL_CROPS:
            crop_block_id = f"{cid}_crop"
            essence_id = f"{cid}_essence"
            seed_id = f"{cid}_seeds"
            kind = "mob" if is_mob else "resource"

            # Pre-tinted mature crop stage 7 texture
            tinted_7 = tint_png(mob_crop_7 if is_mob else res_crop_7, rgb)
            c7_path = ASSETS / "textures" / "block" / "crop" / f"{cid}_crop_7.png"
            c7_path.parent.mkdir(parents=True, exist_ok=True)
            c7_path.write_bytes(tinted_7)

            write_json(
                ASSETS / "models" / "block" / f"{crop_block_id}_7.json",
                {
                    "parent": "minecraft:block/crop",
                    "render_type": "cutout",
                    "textures": {"crop": f"{MOD_ID}:block/crop/{cid}_crop_7"},
                },
            )

            # Blockstate for age=0..7 (compatible with minecraft:wheat / nether_wart age property)
            variants = {}
            for age in range(8):
                model = (
                    f"{MOD_ID}:block/{crop_block_id}_7"
                    if age == 7
                    else f"{MOD_ID}:block/mystical_{kind}_crop_{age}"
                )
                variants[f"age={age}"] = {"model": model}
            write_json(ASSETS / "blockstates" / f"{crop_block_id}.json", {"variants": variants})

            # Essence item texture & model (skip inferium_essence which is already a static item!)
            if essence_id not in static_items:
                ess_tex_rel = f"textures/item/essence/{essence_id}.png"
                if not (ASSETS / ess_tex_rel).exists():
                    (ASSETS / ess_tex_rel).parent.mkdir(parents=True, exist_ok=True)
                    (ASSETS / ess_tex_rel).write_bytes(tint_png(base_essence_tex, rgb))
                write_json(
                    ASSETS / "models" / "item" / f"{essence_id}.json",
                    {
                        "parent": "minecraft:item/generated",
                        "textures": {"layer0": f"{MOD_ID}:item/essence/{essence_id}"},
                    },
                )
                write_item_def(essence_id, f"{MOD_ID}:item/{essence_id}")

            # Seed item texture & model
            seed_tex_rel = f"textures/item/seeds/{seed_id}.png"
            if not (ASSETS / seed_tex_rel).exists():
                (ASSETS / seed_tex_rel).parent.mkdir(parents=True, exist_ok=True)
                (ASSETS / seed_tex_rel).write_bytes(tint_png(base_seed_tex, rgb))
            write_json(
                ASSETS / "models" / "item" / f"{seed_id}.json",
                {
                    "parent": "minecraft:item/generated",
                    "textures": {"layer0": f"{MOD_ID}:item/seeds/{seed_id}"},
                },
            )
            write_item_def(seed_id, f"{MOD_ID}:item/{seed_id}")

        # 6. Generate pre-tinted textures, models & item defs for all 55 Augments
        aug0 = z.read("assets/mysticalagriculture/textures/item/augment_0.png")
        aug1 = z.read("assets/mysticalagriculture/textures/item/augment_1.png")
        for aug in augments:
            aug_item_id = f"{aug}_augment"
            base_name = re.sub(r"_(i|ii|iii|iv|v)$", "", aug)
            c0, c1 = AUGMENT_COLORS.get(base_name, (0x8B5CF6, 0xF59E0B))
            png = composite_two_layers(aug0, c0, aug1, c1)
            out_png = ASSETS / "textures" / "item" / "augment" / f"{aug_item_id}.png"
            out_png.parent.mkdir(parents=True, exist_ok=True)
            out_png.write_bytes(png)
            write_json(
                ASSETS / "models" / "item" / f"{aug_item_id}.json",
                {
                    "parent": "minecraft:item/generated",
                    "textures": {"layer0": f"{MOD_ID}:item/augment/{aug_item_id}"},
                },
            )
            write_item_def(aug_item_id, f"{MOD_ID}:item/{aug_item_id}")

        # 7. Extract & enrich all 16 language files
        lang_count = 0
        for name in namelist:
            if name.startswith("assets/mysticalagriculture/lang/") and name.endswith(".json"):
                lang = json.loads(z.read(name))
                crop_fmt = lang.get("block.mysticalagriculture.mystical_crop", "%s Crop")
                ess_fmt = lang.get("item.mysticalagriculture.mystical_essence", "%s Essence")
                seed_fmt = lang.get("item.mysticalagriculture.mystical_seeds", "%s Seeds")
                aug_fmt = lang.get("item.mysticalagriculture.augment", "Augment: %s")
                for cid, _, _, _, _ in ALL_CROPS:
                    cname = lang.get(
                        f"crop.mysticalagriculture.{cid}",
                        en_us.get(f"crop.mysticalagriculture.{cid}", cid.replace("_", " ").title()),
                    )
                    lang[f"block.mysticalagriculture.{cid}_crop"] = crop_fmt.replace("%s", cname)
                    if cid != "inferium":
                        lang[f"item.mysticalagriculture.{cid}_essence"] = ess_fmt.replace("%s", cname)
                    lang[f"item.mysticalagriculture.{cid}_seeds"] = seed_fmt.replace("%s", cname)
                for aug in augments:
                    aname = lang.get(
                        f"augment.mysticalagriculture.{aug}",
                        en_us.get(f"augment.mysticalagriculture.{aug}", aug.replace("_", " ").title()),
                    )
                    lang[f"item.mysticalagriculture.{aug}_augment"] = aug_fmt.replace("%s", aname)
                write_json(ASSETS / "lang" / Path(name).name, lang)
                lang_count += 1
        print(f"Generated {lang_count} enriched language files")

        # 8. Build valid item set for recipe conversion
        all_crop_essences = [f"{c[0]}_essence" for c in ALL_CROPS if c[0] != "inferium"]
        all_crop_seeds = [f"{c[0]}_seeds" for c in ALL_CROPS]
        all_aug_items = [f"{a}_augment" for a in augments]
        all_pure_items = sorted(set(static_items + all_crop_essences + all_crop_seeds + all_aug_items))
        all_block_ids = sorted(set(static_blocks + [f"{c[0]}_crop" for c in ALL_CROPS]))

        valid_items = {f"{MOD_ID}:{x}" for x in all_pure_items} | {f"{MOD_ID}:{x}" for x in static_blocks}

        # 9. Convert vanilla crafting/smelting/stonecutting recipes & collect machine recipes
        converted_recipes = 0
        infusion_recipes = []
        awakening_recipes = []
        reprocessor_recipes = []
        enchanter_recipes = []
        soul_extraction_recipes = []
        soulium_spawner_recipes = []
        furnace_recipes = []

        for name in sorted(namelist):
            if not (name.startswith("data/mysticalagriculture/recipe/") and name.endswith(".json")):
                continue
            try:
                rec = json.loads(z.read(name))
            except Exception:
                continue
            rtype = rec.get("type", "")
            rel = name[len("data/mysticalagriculture/recipe/"):]

            # Normalize unprefixed types
            if rtype in ("crafting_shaped", "cucumber:shaped_tag", "cucumber:shaped_transfer_damage", "cucumber:shaped_transfer_components"):
                res = rec.get("result", {})
                res_id = res.get("id", "")
                if not res_id and "tag" in res:
                    mapped = TAG_MAP.get(res["tag"])
                    if isinstance(mapped, str):
                        res_id = mapped
                    elif isinstance(mapped, list) and mapped:
                        res_id = mapped[0]
                if not is_allowed_item(res_id, valid_items):
                    continue
                new_key = {}
                ok = True
                for k, v in rec.get("key", {}).items():
                    rv = resolve_ingredient(v, valid_items)
                    if not rv:
                        ok = False
                        break
                    new_key[k] = rv
                if not ok:
                    continue
                out_rec = {
                    "type": "minecraft:crafting_shaped",
                    "pattern": rec["pattern"],
                    "key": new_key,
                    "result": {"id": res_id, "count": res.get("count", 1)},
                }
                write_json(DATA / "recipe" / rel, out_rec)
                converted_recipes += 1

            elif rtype in ("minecraft:crafting_shaped",):
                res = rec.get("result", {})
                res_id = res.get("id", "")
                if not is_allowed_item(res_id, valid_items):
                    continue
                new_key = {}
                ok = True
                for k, v in rec.get("key", {}).items():
                    rv = resolve_ingredient(v, valid_items)
                    if not rv:
                        ok = False
                        break
                    new_key[k] = rv
                if not ok:
                    continue
                out_rec = {
                    "type": "minecraft:crafting_shaped",
                    "pattern": rec["pattern"],
                    "key": new_key,
                    "result": {"id": res_id, "count": res.get("count", 1)},
                }
                write_json(DATA / "recipe" / rel, out_rec)
                converted_recipes += 1

            elif rtype in ("crafting_shapeless", "minecraft:crafting_shapeless"):
                res = rec.get("result", {})
                res_id = res.get("id", "")
                if not is_allowed_item(res_id, valid_items):
                    continue
                ings = []
                ok = True
                for v in rec.get("ingredients", []):
                    rv = resolve_ingredient(v, valid_items)
                    if not rv:
                        ok = False
                        break
                    ings.append(rv)
                if not ok or not ings:
                    continue
                out_rec = {
                    "type": "minecraft:crafting_shapeless",
                    "ingredients": ings,
                    "result": {"id": res_id, "count": res.get("count", 1)},
                }
                write_json(DATA / "recipe" / rel, out_rec)
                converted_recipes += 1

            elif rtype in ("smelting", "minecraft:smelting"):
                res = rec.get("result", {})
                res_id = res.get("id", "")
                ing = resolve_ingredient(rec.get("ingredient"), valid_items)
                if not ing or not is_allowed_item(res_id, valid_items):
                    continue
                out_rec = {
                    "type": "minecraft:smelting",
                    "ingredient": ing,
                    "result": {"id": res_id},
                    "experience": rec.get("experience", 0.1),
                    "cookingtime": rec.get("cookingtime", 200),
                }
                write_json(DATA / "recipe" / rel, out_rec)
                converted_recipes += 1
                if isinstance(ing, str):
                    furnace_recipes.append((ing, res_id, 1))

            elif rtype == "minecraft:stonecutting":
                res = rec.get("result", {})
                res_id = res.get("id", "")
                ing = resolve_ingredient(rec.get("ingredient"), valid_items)
                if not ing or not is_allowed_item(res_id, valid_items):
                    continue
                out_rec = {
                    "type": "minecraft:stonecutting",
                    "ingredient": ing,
                    "result": {"id": res_id, "count": res.get("count", 1)},
                }
                write_json(DATA / "recipe" / rel, out_rec)
                converted_recipes += 1

            elif rtype == "mysticalagriculture:infusion":
                res = rec.get("result", {})
                res_id = res.get("id", "")
                if not is_allowed_item(res_id, valid_items):
                    continue
                center = resolve_ingredient(rec.get("input"), valid_items)
                pedestals = []
                ok = center is not None
                for v in rec.get("ingredients", []):
                    rv = resolve_ingredient(v, valid_items)
                    if not rv:
                        ok = False
                        break
                    pedestals.append(rv[0] if isinstance(rv, list) else rv)
                if ok and isinstance(center, str):
                    infusion_recipes.append((center, pedestals, res_id, res.get("count", 1)))

            elif rtype == "mysticalagriculture:awakening":
                res = rec.get("result", {})
                res_id = res.get("id", "")
                if not is_allowed_item(res_id, valid_items):
                    continue
                center = resolve_ingredient(rec.get("input"), valid_items)
                pedestals = []
                ok = center is not None
                for v in rec.get("ingredients", []):
                    rv = resolve_ingredient(v, valid_items)
                    if not rv:
                        ok = False
                        break
                    pedestals.append(rv[0] if isinstance(rv, list) else rv)
                essences = [(e["id"], e.get("count", 10)) for e in rec.get("essences", [])]
                if ok and isinstance(center, str):
                    awakening_recipes.append((center, pedestals, essences, res_id, res.get("count", 1)))

            elif rtype == "mysticalagriculture:reprocessor":
                res = rec.get("result", {})
                res_id = res.get("id", "")
                inp = resolve_ingredient(rec.get("input"), valid_items)
                if inp and isinstance(inp, str) and res_id in valid_items:
                    reprocessor_recipes.append((inp, res_id, res.get("count", 2)))

            elif rtype == "mysticalagriculture:enchanter":
                ench = rec.get("enchantment", "")
                ings = []
                ok = True
                for v in rec.get("ingredients", []):
                    it = v.get("item")
                    cnt = v.get("count", 1)
                    if it and (it.startswith("minecraft:") or it in valid_items):
                        ings.append((it, cnt))
                    else:
                        ok = False
                        break
                if ok and len(ings) == 2 and ench:
                    enchanter_recipes.append((ings[0][0], ings[0][1], ings[1][0], ings[1][1], ench))

            elif rtype == "mysticalagriculture:soul_extraction":
                inp = resolve_ingredient(rec.get("input"), valid_items)
                res = rec.get("result", {})
                mob_type = res.get("type", "").split(":")[-1]
                souls = float(res.get("souls", 0.5))
                if inp and isinstance(inp, str) and mob_type in CROP_BY_ID:
                    soul_extraction_recipes.append((inp, f"{MOD_ID}:{mob_type}_essence", souls))

            elif rtype == "mysticalagriculture:soulium_spawner":
                inp = rec.get("input", {})
                inp_id = inp.get("item", "")
                cnt = inp.get("count", 12)
                ents = rec.get("entities", [])
                if inp_id in valid_items and ents:
                    soulium_spawner_recipes.append((inp_id, cnt, ents[0].get("entity", "minecraft:pig")))

        # Add fallback essence crafting recipes for modded crops whose JAR essence recipes target absent mods
        essence_covered = set()
        for p in (DATA / "recipe" / "essence").rglob("*.json"):
            essence_covered.add(p.read_text(encoding="utf-8"))
        for cid, tier, is_mob, mat, _ in MODDED_CROPS:
            ess_item = f"{MOD_ID}:{cid}_essence"
            if any(ess_item in txt for txt in essence_covered):
                continue
            out_count = 2 if tier >= 5 else 4
            write_json(
                DATA / "recipe" / "essence" / "fallback" / f"{cid}.json",
                {
                    "type": "minecraft:crafting_shaped",
                    "pattern": ["EEE", "E E", "EEE"],
                    "key": {"E": ess_item},
                    "result": {"id": mat, "count": out_count},
                },
            )
            converted_recipes += 1

        # Vanilla fallback recipe for mystical_flower_agglomeratio
        write_json(
            DATA / "recipe" / "mystical_flower_agglomeratio.json",
            {
                "type": "minecraft:crafting_shaped",
                "pattern": ["CO", "PR"],
                "key": {
                    "C": "minecraft:cornflower",
                    "O": "minecraft:orange_tulip",
                    "P": "minecraft:pink_tulip",
                    "R": "minecraft:poppy",
                },
                "result": {"id": f"{MOD_ID}:mystical_flower_agglomeratio", "count": 1},
            },
        )
        converted_recipes += 1

        # Fallback soul extraction recipes for modded elemental mobs
        for inp, mob_id, souls in [
            ("minecraft:snowball", "blizz", 0.5),
            ("minecraft:wind_charge", "blitz", 0.5),
            ("minecraft:magma_cream", "basalz", 0.5),
        ]:
            soul_extraction_recipes.append((inp, f"{MOD_ID}:{mob_id}_essence", souls))

        # Add common vanilla smelting recipes for Essence Furnace convenience
        for inp, out in [
            ("minecraft:raw_iron", "minecraft:iron_ingot"),
            ("minecraft:raw_gold", "minecraft:gold_ingot"),
            ("minecraft:raw_copper", "minecraft:copper_ingot"),
            ("minecraft:sand", "minecraft:glass"),
            ("minecraft:cobblestone", "minecraft:stone"),
            ("minecraft:clay_ball", "minecraft:brick"),
            ("minecraft:netherrack", "minecraft:nether_brick"),
            ("minecraft:beef", "minecraft:cooked_beef"),
            ("minecraft:porkchop", "minecraft:cooked_porkchop"),
            ("minecraft:chicken", "minecraft:cooked_chicken"),
            ("minecraft:mutton", "minecraft:cooked_mutton"),
            ("minecraft:cod", "minecraft:cooked_cod"),
            ("minecraft:salmon", "minecraft:cooked_salmon"),
            ("minecraft:potato", "minecraft:baked_potato"),
            ("minecraft:oak_log", "minecraft:charcoal"),
            ("mysticalagriculture:inferium_ore", "mysticalagriculture:inferium_essence"),
            ("mysticalagriculture:deepslate_inferium_ore", "mysticalagriculture:inferium_essence"),
            ("mysticalagriculture:prosperity_ore", "mysticalagriculture:prosperity_shard"),
            ("mysticalagriculture:deepslate_prosperity_ore", "mysticalagriculture:prosperity_shard"),
            ("mysticalagriculture:soulium_ore", "mysticalagriculture:soulium_dust"),
        ]:
            furnace_recipes.append((inp, out, 1))

        print(
            f"Recipes: vanilla/crafting={converted_recipes}, infusion={len(infusion_recipes)}, "
            f"awakening={len(awakening_recipes)}, reprocessor={len(reprocessor_recipes)}, "
            f"enchanter={len(enchanter_recipes)}, soul_ext={len(soul_extraction_recipes)}, "
            f"spawner={len(soulium_spawner_recipes)}"
        )

        # 10. Generate Horizon menu JSONs for all containers
        for bid, (total_slots, _io, _kind) in CONTAINER_BLOCKS.items():
            write_json(DATA / "horizon" / "menu" / f"{bid}.json", {"slots": total_slots})

        # 11. Copy worldgen features
        for name in namelist:
            if name.startswith("data/mysticalagriculture/worldgen/") and name.endswith(".json"):
                rel = name[len("data/mysticalagriculture/"):]
                write_json(DATA / rel, json.loads(z.read(name)))

        # 12. Generate crates/mysticalagriculture-core/src/catalog.rs
        lines = []
        lines.append("// @generated by scripts/build_assets.py from MysticalAgriculture-1.21.1-8.0.30.jar")
        lines.append("// Do not edit manually.")
        lines.append("")
        lines.append("use crate::{")
        lines.append("    AwakeningRecipe, BlockDef, ContainerDef, CropDef, EnchanterRecipe,")
        lines.append("    FurnaceRecipe, InfusionRecipe, ReprocessorRecipe, SoulExtractionRecipe,")
        lines.append("    SouliumSpawnerRecipe,")
        lines.append("};")
        lines.append("")

        # Static blocks
        lines.append("pub const STATIC_BLOCKS: &[BlockDef] = &[")
        for bid in static_blocks:
            template = block_template_for(bid)
            is_container = bid in CONTAINER_BLOCKS
            lines.append(f'    BlockDef {{ id: "{bid}", template: "{template}", is_container: {str(is_container).lower()} }},')
        lines.append("];")
        lines.append("")

        # Pure items
        lines.append("pub const PURE_ITEMS: &[(&str, &str)] = &[")
        for iid in all_pure_items:
            tmpl = item_template_for(iid)
            lines.append(f'    ("{iid}", "{tmpl}"),')
        lines.append("];")
        lines.append("")

        # Crops
        lines.append("pub const CROPS: &[CropDef] = &[")
        for cid, tier, is_mob, mat, rgb in ALL_CROPS:
            lines.append(
                f'    CropDef {{ id: "{cid}", tier: {tier}, is_mob: {str(is_mob).lower()}, '
                f'material: "{mat}", essence: "mysticalagriculture:{cid}_essence", '
                f'seeds: "mysticalagriculture:{cid}_seeds", crop_block: "mysticalagriculture:{cid}_crop", '
                f'color: 0x{rgb:06X} }},'
            )
        lines.append("];")
        lines.append("")

        # Augments
        lines.append("pub const AUGMENTS: &[&str] = &[")
        for aug in augments:
            lines.append(f'    "{aug}_augment",')
        lines.append("];")
        lines.append("")

        # Containers
        lines.append("pub const CONTAINERS: &[ContainerDef] = &[")
        for bid, (total_slots, io_slots, kind) in sorted(CONTAINER_BLOCKS.items()):
            lines.append(
                f'    ContainerDef {{ block_id: "{bid}", total_slots: {total_slots}, io_slots: {io_slots}, kind: "{kind}" }},'
            )
        lines.append("];")
        lines.append("")

        # Infusion recipes
        lines.append("pub const INFUSION_RECIPES: &[InfusionRecipe] = &[")
        for center, pedestals, res_id, count in infusion_recipes:
            ped_str = ", ".join(f'"{p}"' for p in pedestals)
            lines.append(
                f'    InfusionRecipe {{ center: "{center}", pedestals: &[{ped_str}], output: "{res_id}", count: {count} }},'
            )
        lines.append("];")
        lines.append("")

        # Awakening recipes
        lines.append("pub const AWAKENING_RECIPES: &[AwakeningRecipe] = &[")
        for center, pedestals, essences, res_id, count in awakening_recipes:
            ped_str = ", ".join(f'"{p}"' for p in pedestals)
            ess_str = ", ".join(f'("{eid}", {ec})' for eid, ec in essences)
            lines.append(
                f'    AwakeningRecipe {{ center: "{center}", pedestals: &[{ped_str}], essences: &[{ess_str}], output: "{res_id}", count: {count} }},'
            )
        lines.append("];")
        lines.append("")

        # Reprocessor recipes
        lines.append("pub const REPROCESSOR_RECIPES: &[ReprocessorRecipe] = &[")
        for inp, out, cnt in reprocessor_recipes:
            lines.append(f'    ReprocessorRecipe {{ seed: "{inp}", output: "{out}", count: {cnt} }},')
        lines.append("];")
        lines.append("")

        # Enchanter recipes
        lines.append("pub const ENCHANTER_RECIPES: &[EnchanterRecipe] = &[")
        for i1, c1, i2, c2, ench in enchanter_recipes:
            lines.append(
                f'    EnchanterRecipe {{ mat_a: "{i1}", count_a: {c1}, mat_b: "{i2}", count_b: {c2}, enchantment: "{ench}" }},'
            )
        lines.append("];")
        lines.append("")

        # Soul extraction recipes
        lines.append("pub const SOUL_EXTRACTION_RECIPES: &[SoulExtractionRecipe] = &[")
        for inp, out, souls in soul_extraction_recipes:
            lines.append(
                f'    SoulExtractionRecipe {{ input: "{inp}", output: "{out}", souls: {souls:.2f} }},'
            )
        lines.append("];")
        lines.append("")

        # Soulium spawner recipes
        lines.append("pub const SOULIUM_SPAWNER_RECIPES: &[SouliumSpawnerRecipe] = &[")
        for inp, cnt, ent in soulium_spawner_recipes:
            lines.append(
                f'    SouliumSpawnerRecipe {{ essence: "{inp}", count: {cnt}, entity: "{ent}" }},'
            )
        lines.append("];")
        lines.append("")

        # Furnace recipes
        lines.append("pub const FURNACE_RECIPES: &[FurnaceRecipe] = &[")
        seen_furn = set()
        for inp, out, cnt in furnace_recipes:
            if inp not in seen_furn:
                seen_furn.add(inp)
                lines.append(f'    FurnaceRecipe {{ input: "{inp}", output: "{out}", count: {cnt} }},')
        lines.append("];")
        lines.append("")

        (CORE_SRC / "catalog.rs").write_text("\n".join(lines), encoding="utf-8")
        print(f"Wrote {CORE_SRC / 'catalog.rs'}")


def block_template_for(bid: str) -> str:
    if bid.endswith("_farmland"):
        return "minecraft:farmland"
    if bid.endswith("_stairs"):
        return "minecraft:stone_brick_stairs"
    if bid.endswith("_slab"):
        return "minecraft:stone_brick_slab"
    if bid.endswith("_wall"):
        return "minecraft:stone_brick_wall"
    if bid.endswith("_glass"):
        return "minecraft:glass"
    if bid.endswith("_ore"):
        return "minecraft:deepslate_iron_ore" if bid.startswith("deepslate_") else "minecraft:iron_ore"
    if bid.startswith("witherproof_"):
        return "minecraft:obsidian"
    if bid in CONTAINER_BLOCKS:
        return "minecraft:furnace"
    return "minecraft:stone"


def item_template_for(iid: str) -> str:
    if iid.endswith("_sword") or iid == "soulium_dagger":
        return "minecraft:netherite_sword" if "supremium" in iid else "minecraft:diamond_sword"
    if iid.endswith("_pickaxe"):
        return "minecraft:netherite_pickaxe" if "supremium" in iid else "minecraft:diamond_pickaxe"
    if iid.endswith("_axe"):
        return "minecraft:netherite_axe" if "supremium" in iid else "minecraft:diamond_axe"
    if iid.endswith("_shovel"):
        return "minecraft:netherite_shovel" if "supremium" in iid else "minecraft:diamond_shovel"
    if iid.endswith("_hoe") or iid.endswith("_scythe") or iid.endswith("_sickle"):
        return "minecraft:netherite_hoe" if "supremium" in iid else "minecraft:diamond_hoe"
    if iid.endswith("_bow"):
        return "minecraft:bow"
    if iid.endswith("_crossbow"):
        return "minecraft:crossbow"
    if iid.endswith("_shears"):
        return "minecraft:shears"
    if iid.endswith("_fishing_rod"):
        return "minecraft:fishing_rod"
    if iid.endswith("_helmet"):
        return "minecraft:netherite_helmet" if "supremium" in iid else "minecraft:diamond_helmet"
    if iid.endswith("_chestplate"):
        return "minecraft:netherite_chestplate" if "supremium" in iid else "minecraft:diamond_chestplate"
    if iid.endswith("_leggings"):
        return "minecraft:netherite_leggings" if "supremium" in iid else "minecraft:diamond_leggings"
    if iid.endswith("_boots"):
        return "minecraft:netherite_boots" if "supremium" in iid else "minecraft:diamond_boots"
    if iid.endswith("_seeds"):
        return "minecraft:wheat_seeds"
    if iid.endswith("_watering_can") or iid == "watering_can" or iid == "wand" or iid.endswith("_staff"):
        return "minecraft:stick"
    if iid in ("infusion_crystal", "master_infusion_crystal"):
        return "minecraft:diamond"
    return "minecraft:iron_ingot"


if __name__ == "__main__":
    main()
