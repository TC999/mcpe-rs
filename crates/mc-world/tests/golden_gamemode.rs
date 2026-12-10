//! GameMode 判定链对拍（PORT-WORLD-024，L0）。

use mc_world::game_mode::{GameMode, GameModeLevel, ItemRef};
use std::collections::HashMap;
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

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

/// 与 C++ GmLevel 一致：tile id 表 + 钩子记录。
struct GmLevel {
    tiles: HashMap<(i32, i32, i32), i32>,
    datas: HashMap<(i32, i32, i32), i32>,
    use_result: bool,
    use_called: bool,
    use_on_called: bool,
    use_on_result: bool,
    destroy_calls: Vec<(i32, i32, i32, i32)>, // (tile, x, y, z)
}

impl GmLevel {
    fn new() -> Self {
        GmLevel {
            tiles: HashMap::new(),
            datas: HashMap::new(),
            use_result: false,
            use_called: false,
            use_on_called: false,
            use_on_result: false,
            destroy_calls: Vec::new(),
        }
    }
}

impl GameModeLevel for GmLevel {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        *self.tiles.get(&(x, y, z)).unwrap_or(&0)
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        *self.datas.get(&(x, y, z)).unwrap_or(&0)
    }

    fn set_tile(&mut self, x: i32, y: i32, z: i32, tile: i32) -> bool {
        let old = self.get_tile(x, y, z);
        if old == tile {
            return false;
        }
        if tile == 0 {
            self.tiles.remove(&(x, y, z));
        } else {
            self.tiles.insert((x, y, z), tile);
        }
        true
    }

    fn tile_use(&mut self, _tile_id: i32, _x: i32, _y: i32, _z: i32) -> bool {
        self.use_called = true;
        self.use_result
    }

    fn tile_destroy(&mut self, tile_id: i32, x: i32, y: i32, z: i32, _data: i32) {
        self.destroy_calls.push((tile_id, x, y, z));
    }

    fn tile_is_invisible_bedrock(&self, tile_id: i32) -> bool {
        tile_id == 95
    }

    fn tile_material_is_plant(&self, tile_id: i32) -> bool {
        tile_id == 6
    }

    fn tile_is_leaves(&self, tile_id: i32) -> bool {
        tile_id == 18
    }

    fn tile_item_use_on(
        &mut self,
        _tile_id: i32,
        item: &mut ItemRef,
        _x: i32,
        _y: i32,
        _z: i32,
        _face: i32,
        _cx: f32,
        _cy: f32,
        _cz: f32,
    ) -> bool {
        self.use_on_called = true;
        // 模拟源 ItemInstance::useOn 的消耗语义（供 creative 恢复可观测）
        item.count -= 1;
        self.use_on_result
    }
}

#[test]
fn golden_gamemode_matches_cpp() {
    let path = workspace_root().join("tests/golden/gamemode/cases.json");
    let json = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()));
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"changed\": "))
        .collect();
    assert!(!lines.is_empty(), "gamemode golden 为空");

    // 场景表（与 C++ cases 一致，行序对应）
    struct SC {
        name: &'static str,
        op: &'static str,
        creative: bool,
        immutable: bool,
        bow: bool,
        tile_at: i32,
        item_aux: i32,
        item_count: i32,
        item_present: bool,
        tile_use_result: bool,
        use_on_result: bool,
    }
    let cases = [
        SC {
            name: "destroy_plain",
            op: "destroy",
            creative: false,
            immutable: false,
            bow: false,
            tile_at: 1,
            item_aux: 0,
            item_count: 0,
            item_present: false,
            tile_use_result: false,
            use_on_result: false,
        },
        SC {
            name: "destroy_immutable",
            op: "destroy",
            creative: false,
            immutable: true,
            bow: false,
            tile_at: 1,
            item_aux: 0,
            item_count: 0,
            item_present: false,
            tile_use_result: false,
            use_on_result: false,
        },
        SC {
            name: "destroy_leaves",
            op: "destroy",
            creative: false,
            immutable: true,
            bow: false,
            tile_at: 18,
            item_aux: 0,
            item_count: 0,
            item_present: false,
            tile_use_result: false,
            use_on_result: false,
        },
        SC {
            name: "destroy_plant",
            op: "destroy",
            creative: false,
            immutable: true,
            bow: false,
            tile_at: 6,
            item_aux: 0,
            item_count: 0,
            item_present: false,
            tile_use_result: false,
            use_on_result: false,
        },
        SC {
            name: "destroy_bow",
            op: "destroy",
            creative: false,
            immutable: false,
            bow: true,
            tile_at: 1,
            item_aux: 0,
            item_count: 0,
            item_present: false,
            tile_use_result: false,
            use_on_result: false,
        },
        SC {
            name: "destroy_air",
            op: "destroy",
            creative: false,
            immutable: false,
            bow: false,
            tile_at: 0,
            item_aux: 0,
            item_count: 0,
            item_present: false,
            tile_use_result: false,
            use_on_result: false,
        },
        SC {
            name: "use_bedrock",
            op: "use",
            creative: false,
            immutable: false,
            bow: false,
            tile_at: 95,
            item_aux: 1,
            item_count: 64,
            item_present: true,
            tile_use_result: false,
            use_on_result: false,
        },
        SC {
            name: "use_tile_use",
            op: "use",
            creative: false,
            immutable: false,
            bow: false,
            tile_at: 23,
            item_aux: 0,
            item_count: 0,
            item_present: false,
            tile_use_result: true,
            use_on_result: false,
        },
        SC {
            name: "use_creative",
            op: "use",
            creative: true,
            immutable: false,
            bow: false,
            tile_at: 0,
            item_aux: 3,
            item_count: 17,
            item_present: true,
            tile_use_result: false,
            use_on_result: true,
        },
        SC {
            name: "use_survival",
            op: "use",
            creative: false,
            immutable: false,
            bow: false,
            tile_at: 0,
            item_aux: 3,
            item_count: 17,
            item_present: true,
            tile_use_result: false,
            use_on_result: true,
        },
        SC {
            name: "use_null_item",
            op: "use",
            creative: false,
            immutable: false,
            bow: false,
            tile_at: 0,
            item_aux: 0,
            item_count: 0,
            item_present: false,
            tile_use_result: false,
            use_on_result: false,
        },
    ];

    assert_eq!(lines.len(), cases.len(), "用例数不匹配");

    for (line, sc) in lines.iter().zip(cases.iter()) {
        assert_eq!(field(line, "kind"), "gamemode");
        assert_eq!(field(line, "name"), sc.name, "场景序错位");

        let mut lv = GmLevel::new();
        if sc.tile_at != 0 {
            lv.tiles.insert((8, 4, 8), sc.tile_at);
        }
        lv.use_result = sc.tile_use_result;
        lv.use_on_result = sc.use_on_result;

        let gm = GameMode {
            creative: sc.creative,
            immutable_world: sc.immutable,
        };

        let want_changed = field_i32(line, "changed") == 1;

        if sc.op == "destroy" {
            let r = gm.start_destroy_block(&mut lv, sc.bow, 8, 4, 8, 1);
            assert_eq!(r, want_changed, "[{}] 返回值不匹配", sc.name);

            // destroy 调用点对拍
            let want_destroyed = field_i32(line, "destroyed_tile");
            match want_destroyed {
                -1 => assert!(lv.destroy_calls.is_empty(), "[{}] 不应有 destroy", sc.name),
                t => {
                    assert_eq!(lv.destroy_calls.len(), 1, "[{}] 应有一次 destroy", sc.name);
                    assert_eq!(
                        lv.destroy_calls[0].0, t,
                        "[{}] destroy tile 不匹配",
                        sc.name
                    );
                }
            }
        } else {
            let item = if sc.item_present {
                Some(ItemRef {
                    id: 1,
                    aux: sc.item_aux,
                    count: sc.item_count,
                })
            } else {
                None
            };

            // 用可变 ItemRef 传递（creative 恢复需要写回）
            let mut item_mut = item;
            let r = gm.use_item_on(&mut lv, item_mut.as_mut(), 8, 4, 8, 1, (8.5, 5.5, 8.5));
            assert_eq!(r, want_changed, "[{}] 返回值不匹配", sc.name);

            // tile_use 优先级：golden 的 tile_use_called 对拍
            assert_eq!(
                field_i32(line, "tile_use_called") == 1,
                lv.use_called,
                "[{}] tile_use 调用不匹配",
                sc.name,
            );

            if sc.item_present {
                let it = item_mut.unwrap();
                assert_eq!(
                    field_i32(line, "post_aux"),
                    it.aux,
                    "[{}] post_aux 不匹配（creative 恢复）",
                    sc.name,
                );
                assert_eq!(
                    field_i32(line, "post_count"),
                    it.count,
                    "[{}] post_count 不匹配（creative 恢复）",
                    sc.name,
                );
            }

            // useOn 调用对拍（creative/survival 都调用；bedrock/tile_use 短路则不调用）
            let want_use_on = field_i32(line, "use_on_called") == 1;
            assert_eq!(
                lv.use_on_called, want_use_on,
                "[{}] useOn 调用不匹配",
                sc.name
            );
        }
    }
}

/// pick_range 常量。
#[test]
fn pick_range_is_5() {
    assert_eq!(GameMode::pick_range(), 5.0);
}
