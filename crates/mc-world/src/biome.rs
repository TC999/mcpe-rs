//! 生物群系分类（源 `world/level/biome/Biome.cpp`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-003.md`。
//!
//! 本模块只移植**分类与材质**；各 biome 子类的特征生成（树/草）属特征层，另立卡。

/// 11 种生物群系（源 `Biome.h:17-27` 的静态字段顺序）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BiomeKind {
    RainForest,
    Swampland,
    SeasonalForest,
    Forest,
    Savanna,
    Shrubland,
    Taiga,
    Desert,
    Plains,
    IceDesert,
    Tundra,
}

/// 生物群系的静态属性（源 `Biome` 的字段）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Biome {
    pub kind: BiomeKind,
    /// 源 `name`。
    pub name: &'static str,
    /// 源 `color`（`setColor`）。
    pub color: i32,
    /// 源 `topMaterial`（`char`，方块 ID）。
    pub top_material: u8,
    /// 源 `material`（`char`，方块 ID）。
    pub material: u8,
    /// 源 `leafColor`。
    pub leaf_color: i32,
}

/// 方块 ID（本卡只用到这几个；完整方块表在 `tile` 模块，另立卡）。
mod tile {
    pub const GRASS: u8 = 2;
    pub const DIRT: u8 = 3;
    pub const SAND: u8 = 12;
}

impl Biome {
    /// 源 `Biome::Biome()` 默认值：`topMaterial = grass`、`material = dirt`、`leafColor = 0x4EE031`。
    const fn new(kind: BiomeKind, name: &'static str, color: i32) -> Biome {
        Biome {
            kind,
            name,
            color,
            top_material: tile::GRASS,
            material: tile::DIRT,
            leaf_color: 0x4EE031,
        }
    }

    /// 源 `setLeafColor`。
    const fn with_leaf_color(mut self, leaf_color: i32) -> Biome {
        self.leaf_color = leaf_color;
        self
    }

    /// 源 `recalc()`（`Biome.cpp:105-106`）：desert / iceDesert 的材质被改成 sand。
    const fn with_sand(mut self) -> Biome {
        self.top_material = tile::SAND;
        self.material = tile::SAND;
        self
    }
}

/// 11 种 biome 的静态表（源 `Biome::initBiomes`，`Biome.cpp:110-124`）。
///
/// 注意 `desert` / `iceDesert` 的 `topMaterial`/`material` 在 `recalc()` 里被改成 sand（`Biome.cpp:105-106`），
/// 此处直接给出最终值。
pub const BIOMES: [Biome; 11] = [
    Biome::new(BiomeKind::RainForest, "Rainforest", 0x08FA36).with_leaf_color(0x1FF458),
    Biome::new(BiomeKind::Swampland, "Swampland", 0x07F9B2).with_leaf_color(0x8BAF48),
    Biome::new(BiomeKind::SeasonalForest, "Seasonal Forest", 0x9BE023),
    Biome::new(BiomeKind::Forest, "Forest", 0x056621).with_leaf_color(0x4EBA31),
    Biome::new(BiomeKind::Savanna, "Savanna", 0xD9E023),
    Biome::new(BiomeKind::Shrubland, "Shrubland", 0xA1AD20),
    Biome::new(BiomeKind::Taiga, "Taiga", 0x2EB153).with_leaf_color(0x7BB731),
    Biome::new(BiomeKind::Desert, "Desert", 0xFA9418)
        .with_sand()
        .with_leaf_color(0xC4D339),
    Biome::new(BiomeKind::Plains, "Plains", 0xFFD910),
    Biome::new(BiomeKind::IceDesert, "Ice Desert", 0xFFED93)
        .with_sand()
        .with_leaf_color(0xC4D339),
    Biome::new(BiomeKind::Tundra, "Tundra", 0x57EBF9).with_leaf_color(0xC4D339),
];

/// 取 `BiomeKind` 对应的静态属性。
pub fn biome(kind: BiomeKind) -> &'static Biome {
    &BIOMES[kind as usize]
}

/// 源 `Biome::_getBiome(temperature, downfall)`（`Biome.cpp:161-193`）。
///
/// **注意**：函数开头先 `downfall *= temperature`，这是源的行为，不是笔误。
pub const fn classify(temperature: f32, downfall: f32) -> BiomeKind {
    let downfall = downfall * temperature;
    if temperature < 0.10 {
        BiomeKind::Tundra
    } else if downfall < 0.20 {
        if temperature < 0.50 {
            BiomeKind::Tundra
        } else if temperature < 0.95 {
            BiomeKind::Savanna
        } else {
            BiomeKind::Desert
        }
    } else if downfall > 0.5 && temperature < 0.7 {
        BiomeKind::Swampland
    } else if temperature < 0.50 {
        BiomeKind::Taiga
    } else if temperature < 0.97 {
        if downfall < 0.35 {
            BiomeKind::Shrubland
        } else {
            BiomeKind::Forest
        }
    } else if downfall < 0.45 {
        BiomeKind::Plains
    } else if downfall < 0.90 {
        BiomeKind::SeasonalForest
    } else {
        BiomeKind::RainForest
    }
}

/// 查找表边长（源 `map[64*64]`）。
pub const MAP_SIZE: usize = 64;

/// 生成 64×64 查找表（源 `Biome::recalc`，`Biome.cpp:97-107`）。
///
/// `map[a + b*64] = _getBiome(a/63.0, b/63.0)`。
pub const fn build_map() -> [BiomeKind; MAP_SIZE * MAP_SIZE] {
    let mut map = [BiomeKind::Tundra; MAP_SIZE * MAP_SIZE];
    let mut a = 0;
    while a < MAP_SIZE {
        let mut b = 0;
        while b < MAP_SIZE {
            map[a + b * MAP_SIZE] = classify(a as f32 / 63.0, b as f32 / 63.0);
            b += 1;
        }
        a += 1;
    }
    map
}

/// 编译期生成的查找表。
pub static BIOME_MAP: [BiomeKind; MAP_SIZE * MAP_SIZE] = build_map();

/// 源 `Biome::getBiome(temperature, downfall)`（`Biome.cpp:151-159`）。
pub fn get_biome(temperature: f32, downfall: f32) -> BiomeKind {
    let a = (temperature * 63.0) as i32;
    let b = (downfall * 63.0) as i32;
    BIOME_MAP[(a + b * MAP_SIZE as i32) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eleven_biomes_have_distinct_kinds() {
        assert_eq!(BIOMES.len(), 11);
        for (i, b) in BIOMES.iter().enumerate() {
            assert_eq!(b.kind as usize, i, "BIOMES 顺序必须与 BiomeKind 一致");
        }
    }

    #[test]
    fn biome_names_match_source() {
        assert_eq!(biome(BiomeKind::RainForest).name, "Rainforest");
        assert_eq!(biome(BiomeKind::Swampland).name, "Swampland");
        assert_eq!(biome(BiomeKind::SeasonalForest).name, "Seasonal Forest");
        assert_eq!(biome(BiomeKind::Forest).name, "Forest");
        assert_eq!(biome(BiomeKind::Savanna).name, "Savanna");
        assert_eq!(biome(BiomeKind::Shrubland).name, "Shrubland");
        assert_eq!(biome(BiomeKind::Taiga).name, "Taiga");
        assert_eq!(biome(BiomeKind::Desert).name, "Desert");
        assert_eq!(biome(BiomeKind::Plains).name, "Plains");
        assert_eq!(biome(BiomeKind::IceDesert).name, "Ice Desert");
        assert_eq!(biome(BiomeKind::Tundra).name, "Tundra");
    }

    #[test]
    fn classify_covers_each_branch() {
        // 逐个分支验证（源 Biome.cpp:161-193）
        assert_eq!(classify(0.05, 0.5), BiomeKind::Tundra, "temp < 0.10");
        assert_eq!(
            classify(0.30, 0.10),
            BiomeKind::Tundra,
            "downfall<0.20 && temp<0.50"
        );
        assert_eq!(
            classify(0.70, 0.10),
            BiomeKind::Savanna,
            "downfall<0.20 && temp<0.95"
        );
        assert_eq!(
            classify(0.98, 0.10),
            BiomeKind::Desert,
            "downfall<0.20 && temp>=0.95"
        );
        assert_eq!(
            classify(0.60, 0.90),
            BiomeKind::Swampland,
            "downfall>0.5 && temp<0.7"
        );
        assert_eq!(classify(0.30, 0.90), BiomeKind::Taiga, "temp<0.50");
        // 注意 downfall 会先乘以 temperature：0.60*0.30=0.18 < 0.20 → 走 Savanna 分支
        assert_eq!(classify(0.60, 0.30), BiomeKind::Savanna, "乘后 0.18 < 0.20");
        // Shrubland 需乘后 ∈ [0.20, 0.35)：0.80*0.30=0.24
        assert_eq!(
            classify(0.80, 0.30),
            BiomeKind::Shrubland,
            "temp<0.97 && downfall<0.35"
        );
        assert_eq!(
            classify(0.60, 0.80),
            BiomeKind::Forest,
            "temp<0.97 && downfall>=0.35"
        );
        assert_eq!(classify(0.98, 0.30), BiomeKind::Plains, "downfall<0.45");
        assert_eq!(
            classify(0.98, 0.60),
            BiomeKind::SeasonalForest,
            "downfall<0.90"
        );
        assert_eq!(
            classify(0.98, 0.95),
            BiomeKind::RainForest,
            "downfall>=0.90"
        );
    }

    #[test]
    fn downfall_is_multiplied_by_temperature_first() {
        // 源：downfall *= temperature —— 影响分支判定
        // temp=0.6, downfall=0.9 → 0.54 > 0.5 且 temp<0.7 → Swampland
        assert_eq!(classify(0.6, 0.9), BiomeKind::Swampland);
        // 若忘记相乘：downfall=0.9>0.5 且 temp<0.7，结果同样是 Swampland
        // 换一组能区分的：temp=0.9, downfall=0.6
        //   相乘后 = 0.54；不乘 = 0.6
        //   两者都走 temp<0.97 → downfall>=0.35 → Forest
        // 用 temp=0.3, downfall=0.9：相乘后 0.27（>=0.20）；不乘 0.9
        //   相乘：downfall=0.27 不满足 >0.5 → temp<0.50 → Taiga
        //   不乘：downfall=0.9>0.5 但 temp<0.7 → Swampland
        assert_eq!(
            classify(0.3, 0.9),
            BiomeKind::Taiga,
            "必须先把 downfall 乘以 temperature"
        );
    }

    #[test]
    fn map_is_fully_populated() {
        // 每个格子都必须被赋值（不能残留 Tundra 初值而实际应为其他）
        let mut counts = [0usize; 11];
        for k in BIOME_MAP.iter() {
            counts[*k as usize] += 1;
        }
        let total: usize = counts.iter().sum();
        assert_eq!(total, MAP_SIZE * MAP_SIZE);
        // 至少出现 3 种不同 biome（合理性检查）
        assert!(counts.iter().filter(|c| **c > 0).count() >= 3);
    }

    #[test]
    fn get_biome_matches_map_lookup() {
        for i in 0..=63 {
            let t = i as f32 / 63.0;
            let d = (63 - i) as f32 / 63.0;
            let a = (t * 63.0) as i32;
            let b = (d * 63.0) as i32;
            assert_eq!(get_biome(t, d), BIOME_MAP[(a + b * 64) as usize]);
        }
    }

    #[test]
    fn desert_and_ice_desert_use_sand() {
        // 源 Biome::recalc() 把 desert/iceDesert 的 topMaterial/material 改成 sand
        // 本实现直接给出最终值（见 BIOMES 注释）
        assert_eq!(biome(BiomeKind::Desert).top_material, tile::SAND);
        assert_eq!(biome(BiomeKind::Desert).material, tile::SAND);
        assert_eq!(biome(BiomeKind::IceDesert).top_material, tile::SAND);
        assert_eq!(biome(BiomeKind::IceDesert).material, tile::SAND);
    }
}

/// 源 各 Biome::getTreeFeature 覆写（Biome.cpp:140 / ForestBiome.h / RainforestBiome.h / TaigaBiome.h）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeKind {
    Tree,
    Birch,
    Pine,
    Spruce,
}

/// 选择树特征并消耗与源一致的随机数。
pub fn choose_tree(kind: BiomeKind, random: &mut mc_core::random::Random) -> TreeKind {
    match kind {
        BiomeKind::Forest => {
            if random.next_int_bounded(5) == 0 {
                return TreeKind::Birch;
            }
            // 源 :17 的 nextInt(3)==0 分支体为空（BasicTree 已注释），但随机数照常消耗
            let _ = random.next_int_bounded(3);
            TreeKind::Tree
        }
        BiomeKind::RainForest => {
            let _ = random.next_int_bounded(3);
            TreeKind::Tree
        }
        BiomeKind::Taiga => {
            if random.next_int_bounded(3) == 0 {
                TreeKind::Pine
            } else {
                TreeKind::Spruce
            }
        }
        _ => {
            let _ = random.next_int_bounded(10);
            TreeKind::Tree
        }
    }
}
