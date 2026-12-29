# Essence Crops (Horizon WASM)

An unofficial Rust/WASM port of **Mystical Agriculture (8.0.30)** by BlakeBr0 for the **Horizon** engine (API `0.2`, Minecraft `26.3`).

## Features
- **136 essence crops** (58 Vanilla/MA/AE2/Create + 78 modded crops with safe fallbacks), real `age = 0..7` progression, pre-tinted textures, and right-click harvest.
- **72 static blocks**: ores (`Inferium`, `Prosperity`, `Soulium` + deepslate), `Soulstone` variants, `Witherproof` blocks, 5 tiers of `Essence Farmland`, 6 tiers of `Growth Accelerator` (up to 60 blocks vertical range), and 9 functional stations.
- **Infusion & Awakening Altars**: 190 Infusion recipes and 18 Awakening recipes, usable via GUI or physical multiblock activated with the `Wand`, with floating 3D `item_display` renders on pedestals and Essence Vessels.
- **55 active Augments** installed via the `Tinkering Table` (`minecraft:custom_data.ma_augments`): passive effects, flight, step assist, no fall damage, Mining AoE, Tilling AoE, Pathing AoE, and Attack AoE.
- **Enchanter** (41 real `minecraft:stored_enchantments` books), **Seed Reprocessor** (136 recipes), **Soul Extractor** (39 recipes), **Soulium Spawner** (22 recipes), **Harvester** (9×9), **Soulium Dagger + Soul Jar**, **Experience Droplets/Capsules**, and **Infusion Crystal** (1,000 uses) / **Master Infusion Crystal** (infinite).

## Commands
- `/essence_crops info`
- `/essence_crops recipes`
- `/essence_crops crops`

## Build & Verify
```powershell
cargo test --workspace
cargo-horizon-mod build --wasm
cargo-horizon-mod check target\horizon-mod\essence_crops.hmod --json
```

## License & Credits
- Original mod: [BlakeBr0/MysticalAgriculture](https://github.com/BlakeBr0/MysticalAgriculture) (MIT License)
- Horizon port (`essence_crops`): MIT License — see [LICENSE](./LICENSE) and [NOTICE](./NOTICE).
