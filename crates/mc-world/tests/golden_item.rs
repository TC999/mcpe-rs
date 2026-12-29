//! 物品注册表 golden 对拍（PORT-WORLD-025，L1）。
//!
//! 与 golden_tile.rs 同一模式：tests/golden/item/cases.json 与 crates/mc-world/src/item_table.rs
//! 由 tools/golden/extract_items.py **同源生成**。
//!
//! **局限（重要）**：两侧都来自同一份文本提取，不是「Rust 独立实现 vs C++ 参考实现」。
//! 提取器的可靠性由三类证据支撑：
//! 1. 锚点断言（extract_items.py 内的 assert）
//! 2. 家族行为语义的显式建模（Digger/Weapon/Shears 规则，Item.h/Item.cpp 逐条对照）
//! 3. 变异测试：注入 8 个典型缺陷并确认全部被本文件捕获

use mc_world::item_table::{
    item, item_category, ItemKind, ITEMS, TIER_GOLD, TIER_IRON, TIER_STONE, TIER_WOOD,
};
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_golden(relative: &str) -> String {
    let path = workspace_root().join("tests/golden").join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()))
}

/// 行格式 JSON 的极简字段读取（键字典序，与生成器输出契约一致）。
fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": ");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {line}"))
        + pat.len();
    let rest = &line[start..];
    let end = rest
        .find([',', '}'])
        .unwrap_or_else(|| panic!("字段 {key} 无终止符: {line}"));
    rest[..end].trim().trim_matches('"')
}

fn field_i32(line: &str, key: &str) -> i32 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

fn field_bool(line: &str, key: &str) -> bool {
    match field(line, key) {
        "true" => true,
        "false" => false,
        v => panic!("字段 {key} 不是布尔: {v}"),
    }
}

/// 嵌套 kind 对象的内层名（内层键按字典序，kind 不一定紧跟左花括号）。
fn kind_name_field(line: &str) -> &str {
    let outer_marker = "\u{22}kind\u{22}: {";
    let outer = line.find(outer_marker).expect("kind object") + outer_marker.len();
    let inner_marker = "\u{22}kind\u{22}: \u{22}";
    let rel = line[outer..].find(inner_marker).expect("inner kind") + inner_marker.len();
    let rest = &line[outer + rel..];
    let end = rest.find(char::from(34)).expect("kind name end");
    &rest[..end]
}

/// golden 的 Tier 名 -> 源 Tier 常量（Item.cpp:11-15）。
fn tier_from_name(name: &str) -> mc_world::item_table::Tier {
    use mc_world::item_table::{TIER_EMERALD, TIER_GOLD, TIER_IRON, TIER_STONE, TIER_WOOD};
    match name {
        "WOOD" => TIER_WOOD,
        "STONE" => TIER_STONE,
        "IRON" => TIER_IRON,
        "EMERALD" => TIER_EMERALD,
        "GOLD" => TIER_GOLD,
        other => panic!("未知 Tier 名 {other}"),
    }
}

/// golden entries 的解析快照。
struct Entry {
    id: i32,
    icon: i32,
    category: i32,
    max_stack: i32,
    max_damage: i32,
    stacked_by_data: bool,
    hand_equipped: bool,
    desc: String,
}

fn parse_entries(json: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    for line in json.lines() {
        let t = line.trim();
        if !t.starts_with("{\"category\":") {
            continue;
        }
        out.push(Entry {
            id: field_i32(t, "id"),
            icon: field_i32(t, "icon"),
            category: field_i32(t, "category"),
            max_stack: field_i32(t, "maxStack"),
            max_damage: field_i32(t, "maxDamage"),
            stacked_by_data: field_bool(t, "stackedByData"),
            hand_equipped: field_bool(t, "handEquipped"),
            desc: field(t, "desc").to_string(),
        });
    }
    out
}

fn kind_name(k: &ItemKind) -> String {
    match k {
        ItemKind::Base => "Base".into(),
        ItemKind::Shovel { tier, attack_base } => format!("Shovel:{tier:?}/{attack_base}"),
        ItemKind::Pickaxe { tier, attack_base } => format!("Pickaxe:{tier:?}/{attack_base}"),
        ItemKind::Hatchet { tier, attack_base } => format!("Hatchet:{tier:?}/{attack_base}"),
        ItemKind::Weapon { tier } => format!("Weapon:{tier:?}"),
        ItemKind::Hoe { tier } => format!("Hoe:{tier:?}"),
        ItemKind::Shears => "Shears".into(),
        ItemKind::Food { nutrition, is_meat } => format!("Food:{nutrition}/{is_meat}"),
        ItemKind::BowlFood { nutrition } => format!("BowlFood:{nutrition}"),
        ItemKind::Armor {
            material,
            slot,
            model_index,
        } => {
            format!("Armor:{material:?}/{slot}/{model_index}")
        }
        ItemKind::Seed {
            result_id,
            target_land,
        } => format!("Seed:{result_id}/{target_land}"),
        ItemKind::TilePlanter { tile_id } => format!("TilePlanter:{tile_id}"),
        ItemKind::Door { wood } => format!("Door:{wood}"),
        ItemKind::FlintAndSteel => "FlintAndSteel".into(),
        ItemKind::Sign => "Sign".into(),
        ItemKind::Snowball => "Snowball".into(),
        ItemKind::Egg => "Egg".into(),
        ItemKind::Camera => "Camera".into(),
        ItemKind::HangingEntity { entity_type } => format!("HangingEntity:{entity_type}"),
        ItemKind::DyePowder => "DyePowder".into(),
        ItemKind::Coal => "Coal".into(),
        ItemKind::Bed => "Bed".into(),
        ItemKind::Tile { parent } => format!("Tile:{parent}"),
        ItemKind::AuxTile { parent } => format!("AuxTile:{parent}"),
        ItemKind::ClothTile => "ClothTile".into(),
        ItemKind::SlabTile => "SlabTile".into(),
        ItemKind::SaplingTile => "SaplingTile".into(),
        ItemKind::LeafTile => "LeafTile".into(),
        ItemKind::Bow => "Bow".into(),
    }
}

#[test]
fn item_registry_matches_golden() {
    let entries = parse_entries(&read_golden("item/cases.json"));
    assert_eq!(entries.len(), ITEMS.len(), "物品数量不一致");
    for (e, d) in entries.iter().zip(ITEMS.iter()) {
        assert_eq!(e.id, d.id, "id 顺序错位 @ {}", d.id);
        assert_eq!(e.icon, d.icon, "icon @ {}", d.id);
        assert_eq!(e.category, d.category, "category @ {}", d.id);
        assert_eq!(e.max_stack, d.max_stack, "max_stack @ {}", d.id);
        assert_eq!(e.max_damage, d.max_damage, "max_damage @ {}", d.id);
        assert_eq!(
            e.stacked_by_data, d.stacked_by_data,
            "stacked_by_data @ {}",
            d.id
        );
        assert_eq!(e.hand_equipped, d.hand_equipped, "hand_equipped @ {}", d.id);
        assert_eq!(e.desc, d.desc_id, "desc @ {}", d.id);
    }
}

/// kind 形态逐项对拍（golden kind 参数 vs Rust ItemKind 字段）。
#[test]
fn item_kinds_match_golden() {
    let json = read_golden("item/cases.json");
    let mut checked = 0;
    for line in json.lines() {
        let t = line.trim();
        if !t.starts_with("{\"category\":") {
            continue;
        }
        let id = field_i32(t, "id");
        let kind = kind_name_field(t);
        let d = item(id).unwrap_or_else(|| panic!("golden 有但注册表没有: {id}"));
        // kind 名 + 参数键交叉验证
        let rust_kind = kind_name(&d.kind);
        assert_eq!(
            kind.split(':').next().unwrap(),
            rust_kind.split(':').next().unwrap(),
            "kind 名不符 @ {id}: golden={kind} rust={rust_kind}"
        );
        // 参数键验证：golden 端有 kind 专属键时，Rust 端必须能对上
        match &d.kind {
            ItemKind::Shovel { tier, attack_base }
            | ItemKind::Pickaxe { tier, attack_base }
            | ItemKind::Hatchet { tier, attack_base } => {
                assert_eq!(field_i32(t, "attack_base"), *attack_base);
                assert_eq!(**tier, tier_from_name(field(t, "tier")));
            }
            ItemKind::Weapon { tier } | ItemKind::Hoe { tier } => {
                assert_eq!(**tier, tier_from_name(field(t, "tier")));
            }
            ItemKind::Food { nutrition, is_meat } => {
                assert_eq!(field_i32(t, "nutrition"), *nutrition);
                assert_eq!(field_bool(t, "is_meat"), *is_meat);
            }
            ItemKind::BowlFood { nutrition } => {
                assert_eq!(field_i32(t, "nutrition"), *nutrition);
            }
            ItemKind::Armor {
                slot, model_index, ..
            } => {
                assert_eq!(field_i32(t, "slot"), *slot as i32);
                assert_eq!(field_i32(t, "model_index"), *model_index);
                if let mc_world::item_table::ItemKind::Armor { material, slot, .. } = &d.kind {
                    assert_eq!(field_i32(t, "defense"), material.defense_for_slot(*slot));
                }
            }
            ItemKind::Seed {
                result_id,
                target_land,
            } => {
                assert_eq!(field_i32(t, "result_id"), *result_id);
                assert_eq!(field_i32(t, "target_land"), *target_land);
            }
            ItemKind::TilePlanter { tile_id } => {
                assert_eq!(field_i32(t, "tile_id"), *tile_id);
            }
            ItemKind::Door { wood } => {
                assert_eq!(field_bool(t, "wood"), *wood);
            }
            ItemKind::HangingEntity { entity_type } => {
                assert_eq!(field_i32(t, "entity_type"), *entity_type);
            }
            ItemKind::Tile { parent } | ItemKind::AuxTile { parent } => {
                assert_eq!(field_i32(t, "parent"), *parent);
            }
            _ => {}
        }
        checked += 1;
    }
    assert_eq!(checked, ITEMS.len());
}

#[test]
fn item_behavior_matches_golden() {
    let json = read_golden("item/cases.json");
    let mut cases = 0;
    for line in json.lines() {
        let t = line.trim();
        if !t.starts_with("{\"case\":") {
            continue;
        }
        let case = field(t, "case");
        let id = field_i32(t, "item");
        let tile_id = field_i32(t, "tile") as u8;
        let out_f = field(t, "out");
        let d = item(id).unwrap_or_else(|| panic!("behavior 引用未知物品 {id}"));
        match case {
            "destroy_speed" => {
                let expect: f32 = out_f.parse().expect("destroy_speed out");
                let got = d.get_destroy_speed(tile_id);
                assert_eq!(got, expect, "destroy_speed @ item {id} tile {tile_id}");
            }
            "can_destroy_special" => {
                let expect = out_f == "true";
                let got = d.can_destroy_special(tile_id);
                assert_eq!(
                    got, expect,
                    "can_destroy_special @ item {id} tile {tile_id}"
                );
            }
            "attack_damage" => {
                let expect: i32 = out_f.parse().expect("attack_damage out");
                let got = d.attack_damage();
                assert_eq!(got, expect, "attack_damage @ item {id}");
            }
            other => panic!("未知 behavior 用例 {other}"),
        }
        cases += 1;
    }
    assert!(cases >= 650, "behavior 用例数异常: {cases}");
}

/// 源事实抽查（直接对照 Item.cpp/Tile.cpp 行号）。
#[test]
fn item_source_anchors() {
    // shovel_iron(0) IRON（Item.cpp:168 / :13）
    let shovel = item(256).unwrap();
    assert!(matches!(shovel.kind, ItemKind::Shovel { .. }));
    if let ItemKind::Shovel { tier, .. } = shovel.kind {
        assert_eq!(*tier, TIER_IRON);
    }
    // sword_iron(11) attack = 4 + 2 = 6（WeaponItem.h:24 + Item.cpp:15）
    assert_eq!(item(267).unwrap().attack_damage(), 6);
    // apple(4) nutrition=4（Item.cpp:172）
    assert!(matches!(
        item(260).unwrap().kind,
        ItemKind::Food {
            nutrition: 4,
            is_meat: false
        }
    ));
    // helmet_cloth(42) max_damage = 11*5（ArmorItem.cpp:31-34/:67）
    assert_eq!(item(298).unwrap().max_damage, 55);
    // boots_chain(49) 用裸数字 slot=3（Item.cpp:219）
    assert!(matches!(
        item(305).unwrap().kind,
        ItemKind::Armor { slot: 3, .. }
    ));
    // GOLD tier level=0（Item.cpp:15）：gold pickaxe(29) 对 obsidian 不可破坏
    assert!(matches!(item(285).unwrap().kind, ItemKind::Pickaxe { .. }));
    assert!(!item(285).unwrap().can_destroy_special(49));
    // 默认补全：Tile::rock(1) 有 TileItem（Tile.cpp:289-299）
    assert!(matches!(
        item(1).unwrap().kind,
        ItemKind::Tile { parent: 1 }
    ));
    // 特殊 8 项
    assert_eq!(item(35).unwrap().kind, ItemKind::ClothTile);
    assert_eq!(item(18).unwrap().kind, ItemKind::LeafTile);
    assert_eq!(item(17).unwrap().kind, ItemKind::AuxTile { parent: 17 });
    assert_eq!(item(24).unwrap().kind, ItemKind::AuxTile { parent: 24 });
    assert_eq!(item(155).unwrap().kind, ItemKind::AuxTile { parent: 155 });
    assert_eq!(item(6).unwrap().kind, ItemKind::SaplingTile);
    assert_eq!(item(44).unwrap().kind, ItemKind::SlabTile);
    // Bow（Item.cpp:173）
    assert_eq!(item(261).unwrap().kind, ItemKind::Bow);
    // Tier 常量表（Item.cpp:11-15）
    assert_eq!(TIER_WOOD.uses, 59);
    assert_eq!(TIER_GOLD.speed, 12.0);
    assert_eq!(TIER_IRON.level, 2);
    let _ = TIER_STONE;
    // 类别常量（ItemCategory.h:6-10）
    assert_eq!(item_category::STRUCTURES, 1);
    assert_eq!(item_category::MECHANISMS, 16);
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------
//
// 每个缺陷对应一处「容易写错」的源语义；若实现写错，上方对拍必失败。

#[test]
fn mutation_tier_speed_swapped() {
    // 缺陷：Shovel 用 GOLD speed(12) 而非 IRON(6)。golden 里 shovel_iron 对 dirt(3) 是 6.0。
    let golden_speed = item(256).unwrap().get_destroy_speed(3);
    assert_eq!(golden_speed, 6.0);
    assert_ne!(golden_speed, TIER_GOLD.speed);
}

#[test]
fn mutation_pickaxe_base_2_not_3() {
    // 缺陷：Pickaxe attack_base 写成 3（Hatchet 的）。pickaxe_iron attack=2+2=4。
    let d = item(257).unwrap();
    assert!(matches!(d.kind, ItemKind::Pickaxe { .. }));
    assert_eq!(d.attack_damage(), 4);
}

#[test]
fn mutation_weapon_base_plus4() {
    // 缺陷：Weapon 基数漏 +4。sword_wood = 4 + 0 = 4。
    assert_eq!(item(268).unwrap().attack_damage(), 4);
    assert_eq!(item(267).unwrap().attack_damage(), 6);
}

#[test]
fn mutation_armor_health_slot_swapped() {
    // 缺陷：healthPerSlot 顺序错（如 {16,11,15,13}）。
    assert_eq!(item(298).unwrap().max_damage, 55); // helmet_cloth 11*5
    assert_eq!(item(299).unwrap().max_damage, 80); // chestplate_cloth 16*5
    assert_eq!(item(300).unwrap().max_damage, 75); // leggings_cloth 15*5
}

#[test]
fn mutation_default_tile_items_missing() {
    // 缺陷：漏掉 Tile.cpp:289-299 的默认补全，或把特殊 8 项也覆盖成 Tile。
    let d = item(1).unwrap();
    assert!(matches!(d.kind, ItemKind::Tile { parent: 1 }));
    assert_eq!(d.max_damage, 32); // TileItem 不改默认耐久
    assert_eq!(item(35).unwrap().kind, ItemKind::ClothTile);
}

#[test]
fn mutation_shears_cloth_5_not_15() {
    // 缺陷：Shears 对 cloth 用 15（web/leaves 的值）。golden 是 5.0。
    let got = item(359).unwrap().get_destroy_speed(35);
    assert_eq!(got, 5.0);
    assert_ne!(got, 15.0);
}

#[test]
fn mutation_weapon_destroy_speed_1_5_vs_15() {
    // 缺陷：Weapon 对 web 的 15 与普通 1.5 写反。
    assert_eq!(item(267).unwrap().get_destroy_speed(30), 15.0);
    assert_eq!(item(267).unwrap().get_destroy_speed(1), 1.5);
}

#[test]
fn mutation_pickaxe_level_gate() {
    // 缺陷：obsidian 判定用 >= 而非 ==。GOLD(0)/IRON(2) 都不可破坏 obsidian。
    assert!(!item(285).unwrap().can_destroy_special(49));
    assert!(!item(257).unwrap().can_destroy_special(49));
    // iron (level 2) 可破坏 emeraldOre(56)（>=2）
    assert!(item(257).unwrap().can_destroy_special(56));
}
