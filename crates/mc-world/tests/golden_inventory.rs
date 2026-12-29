//! Inventory golden 测试（PORT-WORLD-028）：源锚点抽查 + 变异测试。
//!
//! 内容清单（setupDefault）是平台编译数据（L3），按 04 §2 采用单元/锚点测试而非 golden JSON。

use mc_world::inventory::{Inventory, MAX_SELECTION_SIZE};
use mc_world::item_instance::ItemInstance;

#[test]
fn inventory_source_anchors() {
    // 构造（Inventory.cpp:11-21）：45 槽 = 36 + 9；selected=0。
    // setupDefault 的创造清单 63 项 > 36 空槽 → addItem（:507-513）creative 扩容
    // numTotalSlots 至 72（与 C++ 一致：items.size() 从 45 增到 72）。
    let inv = Inventory::new(true);
    assert_eq!(inv.base.container_size(), 72);
    assert_eq!(inv.base.num_linked_slots as usize, MAX_SELECTION_SIZE);
    assert_eq!(inv.selected, 0);
    // setupDefault 后：前 9 槽全空（:275-281）
    for i in 0..MAX_SELECTION_SIZE {
        assert!(inv.base.items[i].is_none(), "选择区槽 {i} 应为空");
    }
    // creative：其余槽 count=5（:283-285）
    let filled = inv.base.items[9..].iter().flatten().count();
    assert!(filled > 40, "创造清单应填充大量物品: {filled}");
    for it in inv.base.items[9..].iter().flatten() {
        assert_eq!(it.count, 5, "creative count=5");
    }
    // linked = Sel 映射 + 构造末行 compress(0)（:20）：
    // Sel 缺省 0（空）的链接被移除，非空链接紧凑化（源 compressLinkedSlotList 语义）。
    // 有效 Sel 依序：Sel[0]=rock(1)、Sel[2]=redBrick(45)、Sel[3]=torch(50)、Sel[4]=dirt(3)、
    // Sel[5]=wood(5)、Sel[6]=stairs_brick(108)、Sel[7]=treeTrunk(17)。
    let expect_ids: [i32; 7] = [1, 45, 50, 3, 5, 108, 17];
    for (idx, expect) in expect_ids.iter().enumerate() {
        let linked = inv.base.linked_slots[idx];
        assert_eq!(
            inv.base.items[linked as usize].unwrap().id,
            *expect,
            "压缩后链接 {idx}"
        );
    }
    for idx in 7..MAX_SELECTION_SIZE {
        assert_eq!(inv.base.linked_slots[idx], -1, "尾部空链接 {idx}");
    }
    // 生存分支：count 不改（:283 条件 _isCreative）
    let surv = Inventory::new(false);
    let first = surv.base.items[9..].iter().flatten().next().unwrap().count;
    assert_ne!(first, 5, "生存清单不改 count");
    // 生存清单首项 ironIngot 64（:258）
    assert_eq!(surv.base.items[9].unwrap().id, 265);
    assert_eq!(surv.base.items[9].unwrap().count, 64);
}

#[test]
fn inventory_selection_chain() {
    let mut inv = Inventory::new(true);
    // selectSlot 越界忽略（:30-33）
    inv.select_slot(9);
    assert_eq!(inv.selected, 0);
    inv.select_slot(-1);
    assert_eq!(inv.selected, 0);
    inv.select_slot(3);
    assert_eq!(inv.selected, 3);
    // compress 后链接表紧凑化：[0]=rock [1]=redBrick [2]=torch [3]=dirt ...
    inv.select_slot(2);
    assert_eq!(inv.get_selected().unwrap().id, 50); // torch
                                                    // move_to_selection_slot = linkSlot（链接 torch 槽到背包槽 10）
    assert!(inv.move_to_selection_slot(2, 10, false));
    // moveToSelectedSlot 用当前 selected
    inv.select_slot(0);
    assert!(inv.move_to_selected_slot(11, false));
    assert_eq!(inv.base.linked_slots[0], 11);
}

#[test]
fn inventory_summary_queries() {
    let mut inv = Inventory::new(false);
    // 无选中（linked 全空）→ attack=1（:300-305）
    inv.base.clear_inventory();
    assert_eq!(inv.attack_damage(), 1);
    // 选中 sword_iron(267) → 4 + IRON.bonus(2) = 6
    inv.base.items[20] = Some(ItemInstance::new(267, 1, 0));
    inv.base.linked_slots[0] = 20;
    inv.select_slot(0);
    assert_eq!(inv.attack_damage(), 6);
    // destroySpeed：id>=256 工具 → pickaxe_iron 对 dirt(3) 材质 → 1.0（dirt 非 stone/metal，不在表中）
    inv.base.items[20] = Some(ItemInstance::new(257, 1, 0)); // pickaxe_iron
    assert_eq!(inv.destroy_speed(3), 1.0);
    assert_eq!(inv.destroy_speed(1), 6.0); // rock 石质 → tier speed
                                           // 方块物品（id<256）→ 1.0（:319 条件）
    inv.base.items[20] = Some(ItemInstance::new(1, 1, 0));
    assert_eq!(inv.destroy_speed(1), 1.0);
    // canDestroy：always_destroyable 短路（dirt 材质 always_destroyable=true，:307-314）
    assert!(inv.can_destroy(3));
    // obsidian 材质 stone：always_destroyable=false；徒手 → false
    inv.base.clear_inventory();
    assert!(!inv.can_destroy(49));
    // 选中 pickaxe_iron（level 2）→ ironOre(15) 可破坏
    inv.base.items[20] = Some(ItemInstance::new(257, 1, 0));
    inv.base.linked_slots[0] = 20;
    inv.select_slot(0);
    assert!(inv.can_destroy(15));
}

#[test]
fn inventory_add_and_remove() {
    let mut inv = Inventory::new(false);
    inv.base.clear_inventory();
    // add：非 creative 非 fake → 走 FillingContainer::add
    let mut item = ItemInstance::new(260, 3, 0);
    assert!(inv.add(&mut item));
    assert_eq!(item.count, 0);
    // fake_inventory → add 直接 true 且不入
    inv.fake_inventory = true;
    let item = ItemInstance::new(260, 3, 0);
    assert!(inv.add(&mut item.clone()));
    assert_eq!(item.count, 3);
    inv.fake_inventory = false;
    // removeItem 按值全等（:351-359 指针身份的值替代）
    inv.base.clear_inventory();
    inv.base.items[10] = Some(ItemInstance::new(265, 7, 0));
    assert!(inv.remove_instance(&ItemInstance::new(265, 7, 0)));
    assert!(inv.base.items[10].is_none());
    assert!(!inv.remove_instance(&ItemInstance::new(265, 8, 0)));
}

// ---------------- 变异测试（≥5 个注入缺陷） ----------------

#[test]
fn mutation_attack_damage_no_selection() {
    // 缺陷：无选中返回 0 而非 1（源 :304）。
    let mut inv = Inventory::new(false);
    inv.base.clear_inventory();
    assert_eq!(inv.attack_damage(), 1);
}

#[test]
fn mutation_can_destroy_missing_always() {
    // 缺陷：漏 alwaysDestroyable 短路。dirt 材质 always_destroyable=true（Material.cpp）。
    let mut inv = Inventory::new(false);
    inv.base.clear_inventory();
    assert!(inv.can_destroy(3)); // dirt
    assert!(inv.can_destroy(12)); // sand 也 always_destroyable
}

#[test]
fn mutation_destroy_speed_id_gate() {
    // 缺陷：丢 id>=256 条件。方块物品（id<256）恒 1.0（:319）。
    let mut inv = Inventory::new(false);
    inv.base.clear_inventory();
    inv.base.items[20] = Some(ItemInstance::new(1, 1, 0));
    inv.base.linked_slots[0] = 20;
    inv.select_slot(0);
    assert_eq!(inv.destroy_speed(1), 1.0);
}

#[test]
fn mutation_setup_default_order() {
    // 缺陷：setupDefault 顺序颠倒（先设置 Sel 后清空前 9 槽，或先 count=5 后清空）。
    // 正确顺序（:272-289）：清空前 9 → count=5 → linkedSlots=Sel。
    let inv = Inventory::new(true);
    for i in 0..MAX_SELECTION_SIZE {
        assert!(inv.base.items[i].is_none(), "前 9 槽必须为空");
    }
    for it in inv.base.items[9..].iter().flatten() {
        assert_eq!(it.count, 5);
    }
}

#[test]
fn mutation_remove_instance_mismatch() {
    // 缺陷：removeItem 的值匹配漏 count/aux（指针身份的替代必须全字段等）。
    let mut inv = Inventory::new(false);
    inv.base.clear_inventory();
    inv.base.items[10] = Some(ItemInstance::new(265, 7, 0));
    assert!(!inv.remove_instance(&ItemInstance::new(265, 8, 0)));
    assert!(!inv.remove_instance(&ItemInstance::new(266, 7, 0)));
    assert!(inv.base.items[10].is_some());
}
