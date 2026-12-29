//! Furnace golden 测试（PORT-WORLD-030）：烧炼表 + tick 状态机 + NBT round-trip + 变异。

use mc_core::nbt::Tag;
use mc_world::item_instance::ItemInstance;
use mc_world::tile_entity::{
    tile_entity_type, FurnaceLevel, FurnaceRecipes, FurnaceTileEntity, NoLevel, SLOT_FUEL,
    SLOT_INGREDIENT, SLOT_RESULT,
};

/// 记录型 Level（setLit 调用记录）。
struct RecLevel {
    lit_calls: Vec<bool>,
    changed_calls: usize,
}
impl RecLevel {
    fn new() -> Self {
        RecLevel {
            lit_calls: Vec::new(),
            changed_calls: 0,
        }
    }
}
impl FurnaceLevel for RecLevel {
    fn is_client_side(&self) -> bool {
        false
    }
    fn set_lit(&mut self, lit: bool, _x: i32, _y: i32, _z: i32) {
        self.lit_calls.push(lit);
    }
    fn on_changed(&mut self) {
        self.changed_calls += 1;
    }
}

#[test]
fn furnace_recipes_table() {
    let r = FurnaceRecipes::init();
    // 13 条烧炼表（FurnaceRecipes.cpp:38-51）
    assert_eq!(r.recipes().len(), 13);
    // 锚点抽查
    assert_eq!(r.get_result(15).unwrap(), (265, 1, 0)); // ironOre→ironIngot
    assert_eq!(r.get_result(14).unwrap(), (266, 1, 0)); // goldOre→goldIngot
    assert_eq!(r.get_result(12).unwrap(), (20, 1, 0)); // sand→glass
    assert_eq!(r.get_result(319).unwrap(), (320, 1, 0)); // porkChop
    assert_eq!(r.get_result(17).unwrap(), (263, 1, 1)); // treeTrunk→charcoal
    assert_eq!(r.get_result(81).unwrap(), (351, 1, 2)); // cactus→GREEN dye
    assert_eq!(r.get_result(40).unwrap(), (351, 1, 1)); // mushroom2→RED dye
    assert_eq!(r.get_result(87).unwrap(), (405, 1, 0)); // netherrack→netherbrick
    assert!(r.is_furnace_item(4)); // stoneBrick→rock
    assert!(r.is_furnace_item(337)); // clay→brick
    assert!(!r.is_furnace_item(260)); // apple 不在表中
    assert!(r.get_result(260).is_none());
    // insert 不覆盖语义：重复 add 不替换（entry or_insert）
    let mut r2 = FurnaceRecipes::default();
    r2.add_furnace_recipe(15, (265, 1, 0));
    r2.add_furnace_recipe(15, (1, 1, 0));
    assert_eq!(r2.get_result(15).unwrap(), (265, 1, 0));
}

#[test]
fn furnace_burn_duration() {
    let f = FurnaceTileEntity::new();
    // wood 材质 tile（treeTrunk 17）→ 300
    assert_eq!(f.get_burn_duration(&ItemInstance::new(17, 1, 0)), 300);
    // stick(280) → 100
    assert_eq!(f.get_burn_duration(&ItemInstance::new(280, 1, 0)), 100);
    // coal(263) → 1600
    assert_eq!(f.get_burn_duration(&ItemInstance::new(263, 1, 0)), 1600);
    // 空 → 0
    assert_eq!(f.get_burn_duration(&ItemInstance::null()), 0);
    // apple(260) → 0
    assert_eq!(f.get_burn_duration(&ItemInstance::new(260, 1, 0)), 0);
    // stone(1) 石质非 wood → 0
    assert_eq!(f.get_burn_duration(&ItemInstance::new(1, 1, 0)), 0);
    // isFuel
    assert!(f.is_fuel(&ItemInstance::new(17, 1, 0)));
    assert!(!f.is_fuel(&ItemInstance::new(260, 1, 0)));
}

#[test]
fn furnace_tick_ignite_and_smelt() {
    let recipes = FurnaceRecipes::init();
    let mut f = FurnaceTileEntity::new();
    let mut level = RecLevel::new();
    // 放入 ironOre(15) 与 coal 燃料
    f.items[SLOT_INGREDIENT] = ItemInstance::new(15, 2, 0);
    f.items[SLOT_FUEL] = ItemInstance::new(263, 1, 0);
    // tick 1：点火（litTime==0 && canBurn）→ litTime=litDuration=1600、燃料 -1
    f.tick(&mut level, &recipes);
    assert_eq!(f.lit_time, 1600); // -- 在点火前已执行
    assert_eq!(f.lit_duration, 1600);
    assert_eq!(f.items[SLOT_FUEL].count, 0); // coal 用尽→setNull
    assert!(f.items[SLOT_FUEL].is_null());
    assert_eq!(level.lit_calls, vec![true], "setLit(true)");
    // 烧炼需要 200 tick
    for _ in 1..199 {
        f.tick(&mut level, &recipes);
    }
    assert_eq!(f.tick_count, 199);
    assert!(f.items[SLOT_RESULT].is_null(), "199 tick 未产出");
    // 第 200 tick：burn()
    f.tick(&mut level, &recipes);
    assert_eq!(f.tick_count, 0);
    assert_eq!(f.items[SLOT_RESULT].id, 265);
    assert_eq!(f.items[SLOT_RESULT].count, 1);
    assert_eq!(f.items[SLOT_INGREDIENT].count, 1); // ironOre -1
}

#[test]
fn furnace_tick_extinguish() {
    let recipes = FurnaceRecipes::init();
    let mut f = FurnaceTileEntity::new();
    let mut level = RecLevel::new();
    // 点火后燃料耗尽且无原料 → 熄灭
    f.lit_time = 1;
    f.tick(&mut level, &recipes);
    assert_eq!(f.lit_time, 0);
    // litTime==0 且 canBurn=false（无原料）→ tickCount=0、不点火
    f.tick(&mut level, &recipes);
    assert_eq!(f.lit_time, 0);
    assert_eq!(f.tick_count, 0);
    assert_eq!(level.lit_calls, vec![false], "setLit(false) 熄灭");
    // 无产出 → 内部 finished=true，但 _canBeFinished 恒 false（源 startOpen/stopOpen 被注释）
    assert!(!f.is_finished());
}

#[test]
fn furnace_can_burn_branches() {
    let recipes = FurnaceRecipes::init();
    let mut f = FurnaceTileEntity::new();
    // 原料空 → false
    assert!(!f.can_burn(&recipes));
    // 不可烧原料 → false
    f.items[SLOT_INGREDIENT] = ItemInstance::new(260, 1, 0);
    assert!(!f.can_burn(&recipes));
    // 可烧 + 结果槽空 → true
    f.items[SLOT_INGREDIENT] = ItemInstance::new(15, 1, 0);
    assert!(f.can_burn(&recipes));
    // 同 id 结果 → true（count<64）
    f.items[SLOT_RESULT] = ItemInstance::new(265, 5, 0);
    assert!(f.can_burn(&recipes));
    // 不同 id 结果 → false
    f.items[SLOT_RESULT] = ItemInstance::new(264, 5, 0);
    assert!(!f.can_burn(&recipes));
    // 结果 64 个 → false
    f.items[SLOT_RESULT] = ItemInstance::new(265, 64, 0);
    assert!(!f.can_burn(&recipes));
}

#[test]
fn furnace_burn_output() {
    let recipes = FurnaceRecipes::init();
    let mut f = FurnaceTileEntity::new();
    f.items[SLOT_INGREDIENT] = ItemInstance::new(15, 3, 0);
    f.burn(&recipes);
    assert_eq!(f.items[SLOT_RESULT].id, 265);
    assert_eq!(f.items[SLOT_RESULT].count, 1);
    assert_eq!(f.items[SLOT_INGREDIENT].count, 2);
    f.burn(&recipes);
    assert_eq!(f.items[SLOT_RESULT].count, 2);
    f.burn(&recipes);
    assert!(f.items[SLOT_INGREDIENT].is_null());
    assert_eq!(f.items[SLOT_RESULT].count, 3);
    // 空原料 burn → 无操作
    f.burn(&recipes);
    assert_eq!(f.items[SLOT_RESULT].count, 3);
}

#[test]
fn furnace_progress() {
    let mut f = FurnaceTileEntity::new();
    f.tick_count = 100;
    assert_eq!(f.burn_progress(200), 100); // 100*200/200
    f.lit_time = 800;
    f.lit_duration = 1600;
    assert_eq!(f.lit_progress(200), 100); // 800*200/1600
                                          // litDuration==0 兜底 200
    f.lit_duration = 0;
    f.lit_time = 100;
    assert_eq!(f.lit_progress(200), 100);
}

#[test]
fn furnace_nbt_roundtrip() {
    let mut f = FurnaceTileEntity::new();
    f.base.x = 3;
    f.base.y = 64;
    f.base.z = -7;
    f.lit_time = 500;
    f.tick_count = 120;
    f.items[SLOT_INGREDIENT] = ItemInstance::new(15, 5, 0);
    f.items[SLOT_FUEL] = ItemInstance::new(263, 3, 0);
    f.items[SLOT_RESULT] = ItemInstance::new(265, 2, 0);
    // save → encode → decode → load
    let mut map = std::collections::BTreeMap::new();
    assert!(f.save(&mut map));
    let root = Tag::Compound(map);
    let bytes = mc_core::nbt::encode("", &root);
    let (_, decoded) = mc_core::nbt::decode(&bytes).expect("decode");
    let Tag::Compound(decoded_map) = &decoded else {
        panic!("compound");
    };
    let mut f2 = FurnaceTileEntity::new();
    f2.load(decoded_map);
    assert_eq!(f2.base.x, 3);
    assert_eq!(f2.base.y, 64);
    assert_eq!(f2.base.z, -7);
    assert_eq!(f2.lit_time, 500);
    assert_eq!(f2.tick_count, 120);
    assert_eq!(f2.items[SLOT_INGREDIENT].id, 15);
    assert_eq!(f2.items[SLOT_INGREDIENT].count, 5);
    assert_eq!(f2.items[SLOT_FUEL].id, 263);
    assert_eq!(f2.items[SLOT_FUEL].count, 3);
    assert_eq!(f2.items[SLOT_RESULT].id, 265);
    assert_eq!(f2.items[SLOT_RESULT].count, 2);
    // load 后 litDuration 重算：fuel coal → 1600
    assert_eq!(f2.lit_duration, 1600);
}

#[test]
fn furnace_misc() {
    let mut f = FurnaceTileEntity::new();
    // shouldSave：全空 + 未点燃 → false
    assert!(!f.should_save());
    // 有物品 → true
    f.items[SLOT_INGREDIENT] = ItemInstance::new(15, 1, 0);
    assert!(f.should_save());
    // 点燃无物品 → true
    f.items[SLOT_INGREDIENT].set_null();
    f.lit_time = 5;
    assert!(f.should_save());
    // setItem count 钳 64
    f.set_item(SLOT_FUEL, Some(&ItemInstance::new(263, 99, 0)));
    assert_eq!(f.items[SLOT_FUEL].count, 64);
    // removeItem 整体/拆分
    let whole = f.remove_item(SLOT_FUEL, 99);
    assert_eq!(whole.count, 64);
    assert!(f.items[SLOT_FUEL].is_null());
    f.set_item(SLOT_FUEL, Some(&ItemInstance::new(263, 10, 0)));
    let part = f.remove_item(SLOT_FUEL, 3);
    assert_eq!(part.count, 3);
    assert_eq!(f.items[SLOT_FUEL].count, 7);
    // 类型名映射（TileEntity.cpp:35-50）
    assert_eq!(tile_entity_type::FURNACE, 1);
    assert_eq!(tile_entity_type::SIGN, 4);
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_ignite_le_zero() {
    // 缺陷：点火条件用 litTime <= 0（源 == 0）。litTime 为负时源不点火。
    // 源中 litTime 不会为负（--只从正数开始），用 ==0 边界验证：litTime=0 且 canBurn → 点火。
    let recipes = FurnaceRecipes::init();
    let mut f = FurnaceTileEntity::new();
    f.items[SLOT_INGREDIENT] = ItemInstance::new(15, 1, 0);
    f.items[SLOT_FUEL] = ItemInstance::new(263, 1, 0);
    let mut level = NoLevel;
    f.tick(&mut level, &recipes);
    assert!(f.lit_time > 0, "litTime==0 应点火");
}

#[test]
fn mutation_burn_no_decrement() {
    // 缺陷：burn 忘记 --原料。
    let recipes = FurnaceRecipes::init();
    let mut f = FurnaceTileEntity::new();
    f.items[SLOT_INGREDIENT] = ItemInstance::new(15, 3, 0);
    f.burn(&recipes);
    assert_eq!(f.items[SLOT_INGREDIENT].count, 2);
}

#[test]
fn mutation_burn_duration_wood_300() {
    // 缺陷：wood 材质时长写 200（源 300 = BURN_INTERVAL*3/2）。
    let f = FurnaceTileEntity::new();
    assert_eq!(f.get_burn_duration(&ItemInstance::new(17, 1, 0)), 300);
}

#[test]
fn mutation_can_burn_same_item() {
    // 缺陷：canBurn 漏 sameItem 检查（不同 id 结果也返回 true）。
    let recipes = FurnaceRecipes::init();
    let mut f = FurnaceTileEntity::new();
    f.items[SLOT_INGREDIENT] = ItemInstance::new(15, 1, 0);
    f.items[SLOT_RESULT] = ItemInstance::new(264, 1, 0); // emerald ≠ ironIngot
    assert!(!f.can_burn(&recipes));
}

#[test]
fn mutation_lit_progress_fallback() {
    // 缺陷：getLitProgress 漏 litDuration==0 兜底（除零 panic 或错误值）。
    let f = FurnaceTileEntity::new();
    assert_eq!(f.lit_progress(200), 0); // litTime=0, dur 兜底 200
}

#[test]
fn mutation_save_missing_burn_time() {
    // 缺陷：save 漏 BurnTime 字段 → round-trip 后 litTime 丢失。
    let mut f = FurnaceTileEntity::new();
    f.lit_time = 777;
    let mut map = std::collections::BTreeMap::new();
    f.save(&mut map);
    let mut f2 = FurnaceTileEntity::new();
    f2.load(&map);
    assert_eq!(f2.lit_time, 777);
}
