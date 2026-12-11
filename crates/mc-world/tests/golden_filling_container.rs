//! FillingContainer golden 对拍（PORT-WORLD-027，L1）。
//!
//! 用例与参考实现同源（tools/golden/extract_container.py）。变异测试验证捕获能力。

use mc_world::filling_container::FillingContainer;
use mc_world::item_instance::ItemInstance;
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn field<'a>(seg: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": ");
    let start = seg
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {seg}"))
        + pat.len();
    let rest = &seg[start..];
    let end = rest
        .find([',', '}'])
        .unwrap_or_else(|| panic!("字段 {key} 无终止符: {seg}"));
    rest[..end].trim().trim_matches('"')
}

fn field_i32(seg: &str, key: &str) -> i32 {
    field(seg, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key}: {e}"))
}

fn read_golden(relative: &str) -> String {
    let path = workspace_root().join("tests/golden").join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()))
}

/// 从行解析初始槽位表并构建容器（golden init: [{slot, count, item, aux}...]）。
fn build_container(line: &str) -> FillingContainer {
    let total = field_i32(line, "numTotal");
    let linked = field_i32(line, "numLinked");
    let mut c = FillingContainer::new(
        total,
        linked,
        mc_world::filling_container::container_type::INVENTORY,
        false,
    );
    // init 段逐对象
    let init_start = line.find("\"init\": [").expect("init 数组") + 8;
    let init_end = line[init_start..].find("]").expect("init 结束") + init_start;
    let mut seg = &line[init_start..init_end];
    while let Some(b) = seg.find("{") {
        let e = seg[b..].find("}").expect("init 对象结束") + b + 1;
        let obj = &seg[b..e];
        let slot = field_i32(obj, "slot");
        let count = field_i32(obj, "count");
        let item = field_i32(obj, "item");
        let aux = field_i32(obj, "aux");
        c.items[slot as usize] = Some(ItemInstance::new(item, count, aux));
        seg = &seg[e..];
    }
    c
}

/// golden 槽位表断言（final.items: [null|{"aux","count","id"}...]，null 用 None）。
fn assert_items_match(line: &str, c: &FillingContainer, cid: &str) {
    let start = line.find("\"items\": [").expect("items 数组") + 9;
    let end = line[start..].find("],").expect("items 结束") + start + 1;
    let seg = &line[start..end];
    let mut idx = 0usize;
    let mut rest = seg;
    while let Some(b) = rest.find("{") {
        let e = rest[b..].find("}").expect("item 对象结束") + b + 1;
        let obj = &rest[b..e];
        // 对象前的 null 槽位
        while idx < c.items.len() && c.items[idx].is_none() {
            idx += 1;
        }
        let it = c
            .items
            .get(idx)
            .unwrap_or_else(|| panic!("槽位越界 @ {cid}"));
        let it = it
            .as_ref()
            .unwrap_or_else(|| panic!("期望槽 {idx} 有物品 @ {cid}"));
        assert_eq!(it.id, field_i32(obj, "id"), "id @ {cid} slot {idx}");
        assert_eq!(
            it.count,
            field_i32(obj, "count"),
            "count @ {cid} slot {idx}"
        );
        assert_eq!(
            it.aux_value,
            field_i32(obj, "aux"),
            "aux @ {cid} slot {idx}"
        );
        idx += 1;
        rest = &rest[e..];
    }
    // 剩余槽位全空
    while idx < c.items.len() {
        assert!(c.items[idx].is_none(), "槽 {idx} 应为空 @ {cid}");
        idx += 1;
    }
}

#[test]
fn filling_container_matches_golden() {
    let json = read_golden("item/container_cases.json");
    let mut cases = 0;
    for line in json.lines() {
        let t = line.trim();
        if !t.starts_with("{\"case\":") {
            continue;
        }
        let cid = field(t, "case");
        let mut c = build_container(t);
        let op_seg_start = t.find("\"op\": {").expect("op 对象") + 7;
        let op_seg_end = t[op_seg_start..].find("}").expect("op 结束") + op_seg_start + 1;
        let op = &t[op_seg_start..op_seg_end];
        let kind = field(t, "kind");
        let mut left: Option<i32> = None;
        match kind {
            "add_resource" => {
                let item = ItemInstance::new(
                    field_i32(op, "id"),
                    field_i32(op, "count"),
                    field_i32(op, "aux"),
                );
                left = Some(c.add_resource(&item));
            }
            "remove_any" => {
                let item = ItemInstance::new(
                    field_i32(op, "id"),
                    field_i32(op, "count"),
                    field_i32(op, "aux"),
                );
                left = Some(c.remove_resource(&item, false));
            }
            "remove_exact" => {
                let item = ItemInstance::new(
                    field_i32(op, "id"),
                    field_i32(op, "count"),
                    field_i32(op, "aux"),
                );
                left = Some(c.remove_resource(&item, true));
            }
            "link_clear" => {
                let sel = field_i32(op, "sel");
                let inv = field_i32(op, "inv");
                assert!(c.link_slot(sel, inv, false), "linkSlot 应成功 @ {cid}");
                c.compress_linked_slot_list(field_i32(op, "after"));
                // linkedAfter 是数组 [a, b, ...]：整体对比
                let arr_start = t.find("\"linkedAfter\": [").expect("linkedAfter 数组") + 15;
                let arr_end = t[arr_start..].find("]").expect("linkedAfter 结束") + arr_start + 1;
                let mut seg2 = &t[arr_start..arr_end];
                let mut idx = 0usize;
                while let Some(b) = seg2.find(|ch: char| ch.is_ascii_digit() || ch == '-') {
                    let e_rel = seg2[b..].find([',', ']']).unwrap() + b;
                    let v: i32 = seg2[b..e_rel].trim().parse().unwrap();
                    assert_eq!(c.linked_slots[idx], v, "linkedAfter[{idx}] @ {cid}");
                    idx += 1;
                    seg2 = &seg2[e_rel..];
                }
            }
            other => panic!("未知 kind {other}"),
        }
        if let Some(pos) = t.find("\"left\": ") {
            let expect_left_str = t[pos + 7..].split(',').next().unwrap().trim();
            let expect_left = expect_left_str
                .parse::<i32>()
                .unwrap_or_else(|_| panic!("left parse fail @ {cid}"));
            assert_eq!(left.expect("left 应有值"), expect_left, "left @ {cid}");
        }
        assert_items_match(t, &c, cid);
        cases += 1;
    }
    assert!(cases >= 12, "container 用例数异常: {cases}");
}

/// 源事实抽查（对照 FillingContainer.cpp / Recipe.cpp 行号）。
#[test]
fn filling_container_source_anchors() {
    use mc_world::filling_container::{recipe_is_any_aux_value, MAX_INVENTORY_STACK_SIZE};
    // MAX_INVENTORY_STACK_SIZE=254（FillingContainer.h:18）
    assert_eq!(MAX_INVENTORY_STACK_SIZE, 254);
    // isAnyAuxValue（Recipe.cpp:100-109）：<256 且非 35/44/24
    assert!(!recipe_is_any_aux_value(260)); // apple 物品 id>=256 → false
    assert!(recipe_is_any_aux_value(17)); // treeTrunk tile 物品（<256，非白名单）
    assert!(!recipe_is_any_aux_value(35)); // cloth
    assert!(!recipe_is_any_aux_value(44)); // stoneSlabHalf
    assert!(!recipe_is_any_aux_value(24)); // sandStone
    assert!(!recipe_is_any_aux_value(256)); // >=256
}

// ---------------- 变异测试 ----------------

#[test]
fn mutation_second_clamp_uses_container_max() {
    // 缺陷：两个钳制顺序写反（先容器级 254 再物品级），或 remaining 条件漏 count<maxStack。
    // 源行为（golden add_254_clamp）：253 的苹果堆（count>64）不满足 remaining 条件，
    // 新苹果走新槽放 5 个，left=0——若 remaining 条件漏掉 count<maxStack，
    // 会往 253 堆上钳到 254，left=4（错误行为）。
    let mut c = FillingContainer::new(9, 0, 0, false);
    c.items[0] = Some(ItemInstance::new(260, 253, 0));
    let left = c.add_resource(&ItemInstance::new(260, 5, 0));
    assert_eq!(left, 0);
    assert_eq!(c.items[0].unwrap().count, 253); // 原堆不动
    assert_eq!(c.items[1].unwrap().count, 5); // 新槽放满
}

#[test]
fn mutation_get_slot_scan_from_zero() {
    // 缺陷：getSlot 从 0（含 linked 区）扫描。源从 numLinkedSlots 起。
    // 9 槽 2 linked：linked_slots=[3,4]；把 items[0] 放 apple——get_slot(260) 不应返回 0。
    let mut c = FillingContainer::new(9, 2, 0, false);
    c.items[0] = Some(ItemInstance::new(260, 1, 0));
    c.items[5] = Some(ItemInstance::new(260, 1, 0));
    assert_eq!(c.get_slot(260), 5);
}

#[test]
fn mutation_remaining_space_from_linked_zone() {
    // 缺陷：getSlotWithRemainingSpace 从 numLinkedSlots 起扫描。源从 0（含 linked 槽位）。
    // 9 槽 2 linked：items[0]（linked 区内的普通槽）有 1 个苹果 → 应命中 0。
    let mut c = FillingContainer::new(9, 2, 0, false);
    c.items[0] = Some(ItemInstance::new(260, 1, 0));
    assert_eq!(
        c.slot_with_remaining_space(&ItemInstance::new(260, 10, 0)),
        0
    );
}

#[test]
fn mutation_any_aux_whitelist_missing() {
    // 缺陷：isAnyAuxValue 漏掉 cloth(35)/slabHalf(44)/sandStone(24) 白名单。
    use mc_world::filling_container::recipe_is_any_aux_value;
    assert!(!recipe_is_any_aux_value(35));
    assert!(!recipe_is_any_aux_value(44));
    assert!(!recipe_is_any_aux_value(24));
    assert!(recipe_is_any_aux_value(17)); // 其他 tile 物品为 true
}

#[test]
fn mutation_remove_exact_inverted() {
    // 缺陷：removeResource 的 requireExactAux 语义反转（exact 时走 ANY 分支）。
    // exact + aux 不匹配 → 不移除，返回原 count。
    let mut c = FillingContainer::new(9, 0, 0, false);
    c.items[1] = Some(ItemInstance::new(351, 2, 1));
    let left = c.remove_resource(&ItemInstance::new(351, 4, 5), true);
    assert_eq!(left, 4);
    assert_eq!(c.items[1].unwrap().count, 2);
}

#[test]
fn mutation_compress_offset() {
    // 缺陷：compressLinkedSlotList 的 j 偏移错（链接槽位不前移）。
    // 源（:598-609）：linked[i-j]=linked[i]；getLinked(i)==None 时 ++j；j 只计「目标无效」的链接。
    // 场景：linked=[5,-1,6]，items[5] 有效、items[6] 有效 → compress(0) 后 [5,6,-1]。
    // 注意 getLinked(1)（-1）与目标越界/空均计为空链接。
    let mut c2 = FillingContainer::new(9, 3, 0, false);
    c2.items[5] = Some(ItemInstance::new(260, 1, 0));
    c2.items[6] = Some(ItemInstance::new(260, 1, 0));
    c2.linked_slots[0] = 5;
    c2.linked_slots[1] = -1;
    c2.linked_slots[2] = 6;
    c2.compress_linked_slot_list(0);
    assert_eq!(c2.linked_slots[0], 5);
    assert_eq!(c2.linked_slots[1], 6);
    assert_eq!(c2.linked_slots[2], -1);
}
