//! ItemInstance golden 对拍（PORT-WORLD-026，L1）+ NBT L0 round-trip。
//!
//! 用例与参考实现同源（tools/golden/extract_items.py 的 instance 用例段）。
//! 变异测试验证测试能捕获注入缺陷。

use mc_core::nbt::{decode, encode, Tag};
use mc_world::item_instance::ItemInstance;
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
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

fn field_bool(seg: &str, key: &str) -> bool {
    match field(seg, key) {
        "true" => true,
        "false" => false,
        v => panic!("字段 {key} 不是布尔: {v}"),
    }
}

/// 单个用例的操作对象（行内 JSON 对象片段）的参数读取；缺省返回 None。
fn opt_i32(seg: &str, key: &str) -> Option<i32> {
    let pat = format!("\"{key}\": ");
    let pos = seg.find(&pat)? + pat.len();
    let rest = &seg[pos..];
    let end = rest.find([',', '}'])?;
    rest[..end].trim().parse().ok()
}

#[test]
fn item_instance_matches_golden() {
    let json = read_golden("item/instance_cases.json");
    let mut cases = 0;
    for line in json.lines() {
        let t = line.trim();
        if !t.starts_with("{\"final\":") {
            continue;
        }
        let cid = field(t, "id");
        // final 嵌套对象：{"final": {"aux": .., "count": .., "null": ..}
        let final_seg = {
            let m = concat!("\"final\": {");
            let s = t.find(m).expect("final 对象") + m.len();
            // final 对象可能含嵌套 nbt 对象；结束锚取下一个顶层键 ,"id":
            let e = t[s..].find(",\"id\": \"").expect("final 结束") + s;
            &t[s..e]
        };
        let mut inst = ItemInstance::null();
        let mut removed: Option<ItemInstance> = None;
        // ops 数组：["ops": [ ... ],"id" 之间逐对象执行
        let ops_start = t.find("\"ops\": [").expect("ops 数组") + 8;
        let ops_end = if t[ops_start..].starts_with("]") {
            ops_start + 1
        } else {
            t[ops_start..].find("}]").expect("ops 结束") + ops_start + 1
        };
        let mut seg = &t[ops_start..ops_end];
        while let Some(b) = seg.find("{") {
            let e_rel = seg[b..].find("}").expect("op 对象结束") + b + 1;
            let obj = &seg[b..e_rel];
            let op = field(obj, "op");
            match op {
                "new" => {
                    inst = ItemInstance::new(
                        opt_i32(obj, "id").unwrap_or(0),
                        opt_i32(obj, "count").unwrap_or(0),
                        opt_i32(obj, "aux").unwrap_or(0),
                    );
                }
                "hurt" => inst.hurt(opt_i32(obj, "i").unwrap_or(0)),
                "hurt_enemy" => inst.hurt_enemy(),
                "mine_block" => inst.mine_block(opt_i32(obj, "tile").unwrap_or(0) as u8),
                "remove" => {
                    removed = Some(inst.remove(opt_i32(obj, "n").unwrap_or(0)));
                }
                "save" => {
                    // save → encode → decode → load 回读（round-trip，见下方 NBT 断言）
                    let tag = inst.save();
                    let bytes = encode("", &tag);
                    let (root_name, decoded) = decode(&bytes).expect("decode");
                    assert_eq!(root_name, "");
                    assert_eq!(decoded, tag, "NBT round-trip @ {cid}");
                }
                "load" => {
                    let mut map = std::collections::BTreeMap::new();
                    map.insert(
                        "id".to_string(),
                        Tag::Short(opt_i32(obj, "id").unwrap_or(0) as i16),
                    );
                    map.insert(
                        "Count".to_string(),
                        Tag::Byte(opt_i32(obj, "Count").unwrap_or(0) as i8),
                    );
                    map.insert(
                        "Damage".to_string(),
                        Tag::Short(opt_i32(obj, "Damage").unwrap_or(0) as i16),
                    );
                    inst.load(&Tag::Compound(map));
                }
                other => panic!("未知 op {other}"),
            }
            seg = &seg[e_rel..];
        }
        // 终态断言
        assert_eq!(inst.aux_value, field_i32(final_seg, "aux"), "aux @ {cid}");
        assert_eq!(inst.count, field_i32(final_seg, "count"), "count @ {cid}");
        assert_eq!(
            inst.is_null(),
            field_bool(final_seg, "null"),
            "null @ {cid}"
        );
        // NBT 字段三元组断言（golden 记录 save 时的原始值）
        if let Some(nbt_seg) = t.find("\"nbt\": {").map(|p| &t[p..]) {
            let tag = inst.save();
            let Tag::Compound(map) = &tag else {
                panic!("save 应产生 Compound");
            };
            let expect_id = field_i32(nbt_seg, "id");
            let expect_count = field_i32(nbt_seg, "Count");
            let expect_damage = field_i32(nbt_seg, "Damage");
            let Tag::Short(saved_id) = map.get("id").unwrap() else {
                panic!("id 应为 Short");
            };
            let Tag::Byte(saved_count) = map.get("Count").unwrap() else {
                panic!("Count 应为 Byte");
            };
            let Tag::Short(saved_damage) = map.get("Damage").unwrap() else {
                panic!("Damage 应为 Short");
            };
            assert_eq!(*saved_id as i32, expect_id, "nbt id @ {cid}");
            assert_eq!(
                (*saved_count as u8) as i32,
                expect_count,
                "nbt Count @ {cid}"
            );
            assert_eq!(*saved_damage as i32, expect_damage, "nbt Damage @ {cid}");
        }
        // remove 返回值断言
        if let Some(rpos) = t.find("\"removed\": {") {
            let seg2 = &t[rpos..];
            let r = removed.expect("remove 应有返回值");
            assert_eq!(r.id, field_i32(seg2, "id"), "removed id @ {cid}");
            assert_eq!(r.count, field_i32(seg2, "count"), "removed count @ {cid}");
            assert_eq!(r.aux_value, field_i32(seg2, "aux"), "removed aux @ {cid}");
        }
        cases += 1;
    }
    assert!(cases >= 29, "instance 用例数异常: {cases}");
}

/// 源事实抽查（直接对照 ItemInstance.cpp 行号）。
#[test]
fn item_instance_source_anchors() {
    // isNull 位或语义（:51-53）：三字段全 0 才为 null
    assert!(ItemInstance::new(0, 0, 0).is_null());
    assert!(!ItemInstance::new(1, 0, 0).is_null());
    assert!(!ItemInstance::new(0, 5, 0).is_null());
    assert!(!ItemInstance::new(0, 0, 1).is_null());
    // apple(260) isDamageableItem=true（maxDamage=32>0，:97-99）
    assert!(ItemInstance::new(260, 1, 0).is_damageable_item());
    // coal(263) maxDamage=0 → false
    assert!(!ItemInstance::new(263, 1, 0).is_damageable_item());
    // isStackable（:88-90）：受损伤的剑不可堆叠；fresh 剑 maxStack=1 不可堆叠
    assert!(!ItemInstance::new(267, 1, 5).is_stackable());
    assert!(!ItemInstance::new(267, 1, 0).is_stackable());
    // 静态 isStackable（:92-95）：stackedByData 的 aux 必须一致（coal aux 0 vs 1）
    let a = ItemInstance::new(263, 1, 0);
    let b = ItemInstance::new(263, 1, 1);
    assert!(!ItemInstance::instances_stackable(Some(&a), Some(&b)));
    assert!(ItemInstance::instances_stackable(Some(&a), Some(&a)));
    // sameItem 忽略 count（:192-194）
    assert!(ItemInstance::new(256, 3, 7).same_item(&ItemInstance::new(256, 9, 7)));
    assert!(!ItemInstance::new(256, 3, 7).same_item(&ItemInstance::new(256, 3, 8)));
    // matchesNulls（:177-183）
    assert!(ItemInstance::matches_nulls(None, None));
    assert!(ItemInstance::matches_nulls(
        Some(&ItemInstance::null()),
        Some(&ItemInstance::null()),
    ));
    assert!(!ItemInstance::matches_nulls(
        Some(&ItemInstance::new(256, 1, 0)),
        Some(&ItemInstance::null()),
    ));
    // fromTag 无效 id → None（:250-258）
    let mut map = std::collections::BTreeMap::new();
    map.insert("id".to_string(), Tag::Short(999));
    map.insert("Count".to_string(), Tag::Byte(1));
    map.insert("Damage".to_string(), Tag::Short(0));
    assert!(ItemInstance::from_tag(&Tag::Compound(map)).is_none());
    // 有效 id → Some
    let mut map = std::collections::BTreeMap::new();
    map.insert("id".to_string(), Tag::Short(260));
    map.insert("Count".to_string(), Tag::Byte(2));
    map.insert("Damage".to_string(), Tag::Short(0));
    assert_eq!(
        ItemInstance::from_tag(&Tag::Compound(map)).unwrap(),
        ItemInstance::new(260, 2, 0)
    );
}

// ---------------- 变异测试（≥5 个注入缺陷） ----------------

#[test]
fn mutation_hurt_gt_not_ge() {
    // 缺陷：hurt 上限用 >=（aux==maxDamage 即销毁）。源是 >：apple(260,32) hurt(32) 不销毁。
    let mut inst = ItemInstance::new(260, 1, 0);
    inst.hurt(32);
    assert_eq!(inst.count, 1);
    assert_eq!(inst.aux_value, 32);
}

#[test]
fn mutation_is_damaged_uses_can_be_depleted() {
    // 缺陷：isDamaged 判定混淆。源（:111-113）= isDamageableItem && aux>0。
    assert!(ItemInstance::new(260, 1, 1).is_damaged());
    assert!(!ItemInstance::new(260, 1, 0).is_damaged());
}

#[test]
fn mutation_matches_ignores_count() {
    // 缺陷：成员 matches 漏 count。源（:225-229）要求 count 全等。
    let a = ItemInstance::new(256, 3, 0);
    let b = ItemInstance::new(256, 5, 0);
    assert!(!a.matches(&b));
    assert!(a.same_item(&b)); // sameItem 应为 true（忽略 count）
}

#[test]
fn mutation_same_item_includes_count() {
    // 缺陷：sameItem 带 count。源（:192-194）只有 id/aux。
    assert!(ItemInstance::new(256, 3, 7).same_item(&ItemInstance::new(256, 99, 7)));
}

#[test]
fn mutation_remove_uses_this_count() {
    // 缺陷：remove 返回值用 this.count（移除后的剩余值）。源用参数 n。
    let mut inst = ItemInstance::new(256, 10, 3);
    let removed = inst.remove(5);
    assert_eq!(removed.count, 5); // 参数值
    assert_eq!(inst.count, 5); // this.count -= n
    assert_eq!(removed.aux_value, 3); // this.auxValue
}

#[test]
fn mutation_count_byte_wrap() {
    // 缺陷：load 的 Count 按 i8 读（-56 而非 44）。源按 unsigned char（:240）。
    let mut inst = ItemInstance::null();
    let mut map = std::collections::BTreeMap::new();
    map.insert("id".to_string(), Tag::Short(298));
    map.insert("Count".to_string(), Tag::Byte(44));
    map.insert("Damage".to_string(), Tag::Short(0));
    inst.load(&Tag::Compound(map));
    assert_eq!(inst.count, 44);
}
