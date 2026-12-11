//! Recipes golden 对拍（PORT-WORLD-029）：注册表 123 条 + 匹配/修复合并用例 + 变异。

use mc_world::item_instance::ItemInstance;
use mc_world::recipes::{get_item_for, get_recipe_for, Grid, ItemPack, Recipe};
use mc_world::recipes_table::{RecipeKind, RECIPES};
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// golden registry → 与 RECIPES 表同构的比较结构。
/// golden 单条解析结果（kind + 9 格 + 结果三元组）。
type RegistryEntry = (RecipeKind, [Option<(i32, i32, i32)>; 9], (i32, i32, i32));

fn parse_registry(json: &str) -> Vec<RegistryEntry> {
    let mut out = Vec::new();
    for line in json.lines() {
        let t = line.trim();
        if !t.starts_with("{\"cells\":") && !t.starts_with("{\"ingredients\":") {
            continue;
        }
        // cells 数组：9 个元素逐个解析（shapeless 行键名是 ingredients）
        let cells_marker = if t.starts_with("{\"ingredients\":") {
            "\"ingredients\": ["
        } else {
            "\"cells\": ["
        };
        let start = t.find(cells_marker).expect("cells") + cells_marker.len();
        let end = t[start..].find("],").expect("cells 结束") + start + 1;
        let cells_seg = &t[start..end];
        let mut cells: [Option<(i32, i32, i32)>; 9] = [None; 9];
        let mut idx = 0usize;
        let mut seg = cells_seg;
        // 按顺序扫描：null 与 {...} 对象各占一格（位置信息不能丢）
        while idx < 9 {
            let obj_rel = seg.find("{");
            match obj_rel {
                Some(b) => {
                    // 对象之前若先出现 null（"null"），先填 None
                    let null_rel = seg.find("null");
                    if let Some(n) = null_rel {
                        if n < b {
                            cells[idx] = None;
                            idx += 1;
                            seg = &seg[n + 4..];
                            continue;
                        }
                    }
                    let e = seg[b..].find("}").expect("cell 结束") + b + 1;
                    let obj = &seg[b..e];
                    let id: i32 = grab(obj, "id").parse().unwrap();
                    let count: i32 = grab(obj, "count").parse().unwrap();
                    let aux: i32 = grab(obj, "aux").parse().unwrap();
                    cells[idx] = Some((id, count, aux));
                    idx += 1;
                    seg = &seg[e..];
                }
                None => break,
            }
        }
        let kind = if t.contains("\"kind\": \"shaped\"") {
            RecipeKind::Shaped
        } else {
            RecipeKind::Shapeless
        };
        // result 对象
        let rpos = t.find("\"result\": {").expect("result") + 11;
        let rend = t[rpos..].find("}").expect("result 结束") + rpos;
        let robj = &t[rpos..rend];
        let rid: i32 = grab(robj, "id").parse().unwrap();
        let rcount: i32 = grab(robj, "count").parse().unwrap();
        let raux: i32 = grab(robj, "aux").parse().unwrap();
        out.push((kind, cells, (rid, rcount, raux)));
    }
    out
}

fn grab<'a>(seg: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": ");
    let s = seg.find(&pat).expect("字段") + pat.len();
    let rest = &seg[s..];
    let e = rest.find([',', '}']).expect("终止");
    rest[..e].trim().trim_matches('"')
}

#[test]
fn recipes_registry_matches_golden() {
    let json = read_golden("item/recipes_cases.json");
    let golden = parse_registry(&json);
    assert_eq!(golden.len(), RECIPES.len(), "配方数量不一致");
    for (g, r) in golden.iter().zip(RECIPES.iter()) {
        assert_eq!(g.0, r.kind, "kind @ {:?}", r.result);
        assert_eq!(g.1, r.cells, "cells @ {:?}", r.result);
        assert_eq!(g.2, r.result, "result");
    }
}

fn read_golden(relative: &str) -> String {
    let path = workspace_root().join("tests/golden").join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()))
}

/// RECIPES 表 → 运行期 Recipe（matches 需要 width/height 与成分分离）。
fn to_recipe(r: &mc_world::recipes_table::RecipeData) -> Recipe {
    match r.kind {
        RecipeKind::Shaped => Recipe::Shaped {
            width: r.width,
            height: r.height,
            recipe_items: r.cells[..(r.width * r.height) as usize].to_vec(),
            result: r.result,
        },
        RecipeKind::Shapeless => Recipe::Shapeless {
            ingredients: r.cells.iter().flatten().copied().collect(),
            result: r.result,
        },
    }
}

/// 3×3 格构造辅助（行优先）。
fn grid(items: &[(usize, i32, i32, i32)]) -> Grid {
    let mut g: Grid = [None; 9];
    for (slot, id, count, aux) in items {
        g[*slot] = Some(ItemInstance::new(*id, *count, *aux));
    }
    g
}

#[test]
fn recipes_shaped_matches_golden_behaviour() {
    let recipes: Vec<Recipe> = RECIPES.iter().map(to_recipe).collect();
    // wood(23)：treeTrunk(17) 单格 → wood×4，任意位置 + 翻转无关
    let g = grid(&[(4, 17, 1, 0)]);
    let matched = recipes.iter().any(|r| r.matches(&g));
    assert!(matched, "treeTrunk 合成 wood 应匹配");
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.id, 5);
    assert_eq!(item.count, 4);
    // 非镜像：pickaxe_iron 材质顶行 3 格 + stick (1,1),(1,2)
    let g = grid(&[
        (0, 265, 1, 0),
        (1, 265, 1, 0),
        (2, 265, 1, 0),
        (4, 280, 1, 0),
        (7, 280, 1, 0),
    ]);
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.id, 257, "pickaxe_iron 非镜像");
    // 翻转：hatchet_wood(271) 形状 "XX"/"X#"/" #"——非翻转需要
    // (0)=wood,(1)=wood,(3)=wood,(4)=stick,(7)=空? 源行 3 是 " #"：(0,2) 空 (1,2)=stick。
    // 非翻转 grid（recipeItems 行优先）：行 0 "XX"=slot0/1 wood、行 1 "X#"=slot2 wood slot3 stick、
    // 行 2 " #"=slot4 空 slot5 stick → grid=[w,w,None,w,None,s,...]
    let g2 = grid(&[
        (0, 5, 1, 0),
        (1, 5, 1, 0),
        (3, 5, 1, 0),
        (4, 280, 1, 0),
        (7, 280, 1, 0),
    ]);
    let item2 = get_item_for(&recipes, &g2).unwrap();
    assert_eq!(item2.id, 271, "hatchet_wood 非翻转");
    // 翻转：flip idx=(2-xs-1)+ys*2 → grid=[w,w,w,s,None,s,...]
    // （行 1 翻转 #X：stick idx3/wood idx2；行 2 翻转 stick idx5）
    let g3 = grid(&[
        (0, 5, 1, 0),
        (1, 5, 1, 0),
        (3, 280, 1, 0),
        (4, 5, 1, 0),
        (6, 280, 1, 0),
    ]);
    let item3 = get_item_for(&recipes, &g3).unwrap();
    assert_eq!(item3.id, 271, "hatchet_wood 翻转镜像");
    // torch：coal(263) 上 + stick(280) 下（源两条：普通煤与木炭 aux=1）
    let g = grid(&[(1, 263, 1, 0), (4, 280, 1, 0)]);
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.id, 50);
    let g = grid(&[(1, 263, 1, 1), (4, 280, 1, 0)]); // charcoal
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.id, 50);
}

#[test]
fn recipes_shapeless_and_repair() {
    let recipes: Vec<Recipe> = RECIPES.iter().map(to_recipe).collect();
    // mushroomStew：mushroom1(39) + mushroom2(40) + bowl(281)（shapeless 任意位置）
    let g = grid(&[(0, 39, 1, 0), (4, 40, 1, 0), (8, 281, 1, 0)]);
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.id, 282); // mushroomStew
                              // 修复合并：两把受损 pickaxe_iron（maxDamage=250）
                              // aux 100 + aux 150 → remaining 150+100+25=275 → resultDamage = max(0, 250-275)=0
    let g = grid(&[(0, 257, 1, 100), (1, 257, 1, 150)]);
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.id, 257);
    assert_eq!(item.aux_value, 0);
    assert_eq!(item.count, 1);
    // 轻度损伤：aux 240/245 → r1=10, r2=5, remaining=10+5+25(10%)=40 → damage=210
    let g = grid(&[(0, 257, 1, 240), (1, 257, 1, 245)]);
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.aux_value, 210);
}

#[test]
fn recipes_get_recipe_for() {
    let recipes: Vec<Recipe> = RECIPES.iter().map(to_recipe).collect();
    // count==0 宽松匹配（:578-580）
    let probe = ItemInstance::new(50, 0, 0); // torch aux=0
    let found = get_recipe_for(&recipes, &probe);
    assert!(found.is_some());
    // 全等匹配
    let probe = ItemInstance::new(44, 6, 3); // cobble slab ×6
    let found = get_recipe_for(&recipes, &probe);
    assert!(found.is_some());
    // aux 不同且 count 非 0 → 不匹配：pickaxe_iron 只有 1 条 result=(257,1,0)；
    // probe count=1 aux=5 → 全等比较 aux 不等 → None（count==0 分支不适用）。
    let probe = ItemInstance::new(257, 1, 5);
    assert!(get_recipe_for(&recipes, &probe).is_none());
}

/// ItemPack 行为抽查（Recipe.cpp:5-54）。
#[test]
fn item_pack_max_multiplies() {
    let mut have = ItemPack::default();
    have.add(260, 32);
    let mut need = ItemPack::default();
    need.add(260, 9);
    assert_eq!(have.max_multiplies_of(&need), 3);
    let empty = ItemPack::default();
    assert_eq!(empty.max_multiplies_of(&need), 0);
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_shaped_flip_missing() {
    // 缺陷：matches 漏 xFlip=true 分支。hatchet（"XX"/"X#"/" #"）为非对称形状：
    // 翻转布局（材质 row0 两格 + wood (1,1) + stick (0,1)/(0,2)）只在 flip 下匹配；
    // 非 flip 时该布局不匹配任何配方（get_item_for → None）。
    let recipes: Vec<Recipe> = RECIPES.iter().map(to_recipe).collect();
    let g = grid(&[
        (0, 5, 1, 0),
        (1, 5, 1, 0),
        (3, 280, 1, 0),
        (4, 5, 1, 0),
        (6, 280, 1, 0),
    ]);
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.id, 271, "hatchet_wood 翻转镜像");
    // 且非 flip 布局（源正排）也匹配同一配方
    let g2 = grid(&[
        (0, 5, 1, 0),
        (1, 5, 1, 0),
        (3, 5, 1, 0),
        (4, 280, 1, 0),
        (7, 280, 1, 0),
    ]);
    let item2 = get_item_for(&recipes, &g2).unwrap();
    assert_eq!(item2.id, 271);
}

#[test]
fn mutation_any_aux_inverted() {
    // 缺陷：expected.aux != ANY 判断写反。tile 成分（aux=-1）必须匹配任意 aux 的放置物。
    // fence(85)←stick(280)：stick 是 item 型 aux=0；改用 bookshelf（wood tile aux=-1 成分）。
    // bookshelf 行 "###/XXX/###"：wood=-1 与 book=340。放置 wood aux 任意值均匹配。
    let recipes: Vec<Recipe> = RECIPES.iter().map(to_recipe).collect();
    let g = grid(&[
        (0, 5, 1, 3),
        (1, 5, 1, 7),
        (2, 5, 1, 0),
        (3, 340, 1, 0),
        (4, 340, 1, 0),
        (5, 340, 1, 0),
        (6, 5, 1, 0),
        (7, 5, 1, 0),
        (8, 5, 1, 0),
    ]);
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.id, 47); // bookshelf
}

#[test]
fn mutation_repair_ten_percent() {
    // 缺陷：修复合并的 10% 加成丢失（remaining = r1+r2 而非 r1+r2+max*10/100）。
    // aux 240/245：r1=10, r2=5, +25（250*10/100）→ remaining=40 → damage=210。
    let recipes: Vec<Recipe> = RECIPES.iter().map(to_recipe).collect();
    let g = grid(&[(0, 257, 1, 240), (1, 257, 1, 245)]);
    let item = get_item_for(&recipes, &g).unwrap();
    assert_eq!(item.aux_value, 210);
}
