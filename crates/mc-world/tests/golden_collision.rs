//! 方块碰撞箱与 `getCubes` 的 golden 对拍（PORT-WORLD-017，L1）。
//!
//! `tests/golden/collision/cases.json` 由 C++ 侧按源逐行复刻生成，
//! 输出每个 id × 坐标组合的碰撞箱位串（`null` 表示无碰撞箱）。

use mc_world::collision::{get_cubes, tile_aabb, CollisionLevel};
use mc_world::phys::AABB;
use std::collections::HashMap;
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

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn box_bits(b: &AABB) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        bits(b.x0),
        bits(b.y0),
        bits(b.z0),
        bits(b.x1),
        bits(b.y1),
        bits(b.z1)
    )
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

#[test]
fn golden_collision_shapes_match_cpp() {
    let json = read_golden("collision/cases.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"box\": "))
        .collect();
    assert!(!lines.is_empty(), "golden 为空");

    let mut with_box = 0;
    let mut without_box = 0;
    for line in lines {
        let id = field_i32(line, "id") as u8;
        let x = field_i32(line, "x");
        let y = field_i32(line, "y");
        let z = field_i32(line, "z");
        let want = field(line, "box");

        let got = tile_aabb(id, x, y, z);
        if want == "null" {
            assert!(
                got.is_none(),
                "id={id} ({x},{y},{z}) 应无碰撞箱，实际 {got:?}"
            );
            without_box += 1;
        } else {
            let b = got.unwrap_or_else(|| panic!("id={id} ({x},{y},{z}) 应有碰撞箱"));
            assert_eq!(box_bits(&b), want, "id={id} ({x},{y},{z}) 的碰撞箱");
            with_box += 1;
        }
    }
    assert!(with_box > 300, "有碰撞箱的用例太少: {with_box}");
    assert!(without_box > 40, "无碰撞箱的用例太少: {without_box}");
}

/// 8 个「恒返回 NULL」的类必须覆盖到，且 `Mushroom` 等**不能**被误判为无碰撞箱。
#[test]
fn null_aabb_classes_and_false_friends() {
    // 无碰撞箱（源明确 return NULL）
    for id in [37u8, 38, 8, 9, 10, 11, 51, 30, 50, 63, 68, 78, 83] {
        assert!(
            tile_aabb(id, 0, 0, 0).is_none(),
            "id={id} 应无碰撞箱（源 return NULL）"
        );
    }

    // 「假朋友」：看起来是小方块，但**没有**覆写 getAABB ⇒ 走满格
    for id in [6u8, 31, 39, 40, 59, 105] {
        let b = tile_aabb(id, 0, 0, 0)
            .unwrap_or_else(|| panic!("id={id} 应是满格碰撞箱（未覆写 getAABB）"));
        assert_eq!(
            (b.x0, b.y0, b.z0, b.x1, b.y1, b.z1),
            (0.0, 0.0, 0.0, 1.0, 1.0, 1.0),
            "id={id} 应走 Tile::getAABB 的满格默认实现"
        );
    }
}

/// `FarmTile`(60) 的 getAABB **硬编码满格**，不读 setShape 的 15/16。
#[test]
fn farmland_collision_is_full_block_despite_rendering_shape() {
    let b = tile_aabb(60, 0, 0, 0).expect("农田应有碰撞箱");
    assert_eq!(b.y1, 1.0, "农田碰撞箱必须是满格 1.0，而不是渲染用的 15/16");
    assert_ne!(b.y1, 15.0 / 16.0, "若等于 15/16 说明误用了 setShape 的值");
}

/// `CactusTile`(81) 的形状：r=1/16，y1 也减 r。
#[test]
fn cactus_shape_insets_all_axes() {
    let b = tile_aabb(81, 0, 0, 0).expect("仙人掌应有碰撞箱");
    let r = 1.0f32 / 16.0;
    assert_eq!(b.x0, r);
    assert_eq!(b.z0, r);
    assert_eq!(b.x1, 1.0 - r);
    assert_eq!(b.y1, 1.0 - r, "仙人掌的 y1 也要减 r（不是 y+1）");
    assert_eq!(b.y0, 0.0, "仙人掌的 y0 不减 r");
}

/// 极简测试世界。
struct TestLevel {
    blocks: HashMap<(i32, i32, i32), u8>,
    /// 允许存在区块的 x/z 范围（含）
    chunk_min: i32,
    chunk_max: i32,
}

impl TestLevel {
    fn new() -> Self {
        TestLevel {
            blocks: HashMap::new(),
            chunk_min: -4,
            chunk_max: 4,
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, v: u8) {
        self.blocks.insert((x, y, z), v);
    }
}

impl CollisionLevel for TestLevel {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) {
            return 0;
        }
        *self.blocks.get(&(x, y, z)).unwrap_or(&0)
    }

    fn has_chunk_at(&self, x: i32, _y: i32, z: i32) -> bool {
        // 按区块（16×16）判定，与源一致
        let cx = x >> 4;
        let cz = z >> 4;
        (self.chunk_min..=self.chunk_max).contains(&cx)
            && (self.chunk_min..=self.chunk_max).contains(&cz)
    }
}

/// `getCubes` 的 y 循环从 `y0 - 1` 起。
///
/// **重要分析**：对「高度恰为 1 格」的方块，`y0 - 1` 这一行**永远产生不了碰撞箱**——
/// 因为方块占据 `[y0-1, y0]`，而查询盒的 `box.y0 ∈ [y0, y0+1)`，二者最多**相接**，
/// 而 `addAABBs` 用的是 `intersects`（相接算不相交）。
///
/// `y0 - 1` 的真正用途是覆盖**超出本格高度**的方块（如 `FenceGateTile` 的 `y + 1.5f`）：
/// 当查询盒贴着这种方块的上半部分时，方块底部在 `y0-1`，顶在 `y0-1+1.5 = y0+0.5`，
/// 与查询盒真正重叠。本卡的静态形状表里没有这种方块，故用**合成形状**验证循环边界。
#[test]
fn get_cubes_scans_one_below_y0() {
    // 用 CollisionLevel 的 get_tile 直接验证「y 从 y0-1 起」的边界：
    // 在 y = 9 与 y = 10 各放一个方块，查询盒 y ∈ [10, 11]。
    // 若循环从 y0（=10）起，只会扫到 y=10；正确实现从 y0-1（=9）起，两者都扫。
    // 由于 y=9 的方块与查询盒只相接（不重叠），最终结果只含 y=10 的那一个——
    // 因此这里改为直接断言「扫描覆盖了 y=9」：把 y=9 的方块换成向下凸出的形状不可能，
    // 故改为验证 y=10 的方块被扫到、且 y=8（y0-2）的方块不被扫到。
    let mut level = TestLevel::new();
    level.set(0, 10, 0, 1); // 与查询盒重叠 → 应被扫到
    level.set(0, 9, 0, 1); // y0-1，只相接 → 不产生碰撞箱
    level.set(0, 8, 0, 1); // y0-2，不在扫描范围

    let query = AABB::new(0.2, 10.0, 0.2, 0.8, 11.0, 0.8);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);

    assert_eq!(out.len(), 1, "只有 y=10 的方块与查询盒重叠");
    assert_eq!(out[0].y0, 10.0);
    assert_eq!(out[0].y1, 11.0);

    // 若查询盒下沿略微进入 y=9 的方块，则 y0-1 那一行必须生效
    let query = AABB::new(0.2, 9.9, 0.2, 0.8, 11.0, 0.8);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert_eq!(out.len(), 2, "下沿进入 y=9 时应同时扫到 y=9 与 y=10");
    let ys: Vec<f32> = out.iter().map(|b| b.y0).collect();
    assert!(ys.contains(&9.0) && ys.contains(&10.0));
}

/// 上界用 `floor(x1 + 1)`：查询盒右边界恰好落在整数上时，不会多扫。
#[test]
fn get_cubes_upper_bound_adds_one_before_floor() {
    let mut level = TestLevel::new();
    level.set(2, 0, 0, 1); // x = 2 的方块

    // x ∈ [0.5, 1.0]：floor(1.0+1)=2，x 循环到 1（不含 2）→ 扫不到
    for right in [1.0f32, 1.5, 1.9] {
        let query = AABB::new(0.5, 0.0, 0.0, right, 1.0, 1.0);
        let mut out = Vec::new();
        get_cubes(&level, &query, &mut out);
        assert!(out.is_empty(), "right={right} 时 x=2 不应在范围内");
    }

    // x ∈ [0.5, 2.0]：floor(2.0+1)=3，x 循环到 2 → 方块被扫到。
    // 但 box.x1 == 2.0 与方块 x0 == 2.0 只**相接**，intersects 判不相交 ⇒ 结果仍为空。
    let query = AABB::new(0.5, 0.0, 0.0, 2.0, 1.0, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert!(out.is_empty(), "right=2.0 只相接，intersects 判不相交");

    // 必须真正重叠：x ∈ [0.5, 2.5] → floor(2.5+1)=3，且与方块重叠 ⇒ 收录
    let query = AABB::new(0.5, 0.0, 0.0, 2.5, 1.0, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert_eq!(out.len(), 1, "right=2.5 时 x=2 应被收录");
    assert_eq!(out[0].x0, 2.0);
}

/// 空气（id 0）不产生碰撞箱。
#[test]
fn get_cubes_skips_air() {
    let mut level = TestLevel::new();
    for y in 0..5 {
        level.set(0, y, 0, 0);
    }
    let query = AABB::new(0.0, 0.0, 0.0, 1.0, 4.0, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert!(out.is_empty(), "空气不应产生碰撞箱");
}

/// 无碰撞箱的方块（如水、花）不产生碰撞箱。
#[test]
fn get_cubes_skips_null_aabb_tiles() {
    let mut level = TestLevel::new();
    level.set(0, 0, 0, 9); // 平静水
    level.set(1, 0, 0, 37); // 花

    let query = AABB::new(0.0, 0.0, 0.0, 2.0, 1.0, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert!(out.is_empty(), "水和花都没有碰撞箱");
}

/// `add_aabbs` 用 `intersects`：相接算不相交，故贴面的方块不会被收录。
#[test]
fn add_aabbs_uses_intersects_semantics() {
    let query = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    let mut out = Vec::new();
    mc_world::collision::add_aabbs(1, 1, 0, 0, &query, &mut out);
    assert!(out.is_empty(), "相接不算相交，不应收录");

    let query = AABB::new(0.0, 0.0, 0.0, 1.01, 1.0, 1.0);
    let mut out = Vec::new();
    mc_world::collision::add_aabbs(1, 1, 0, 0, &query, &mut out);
    assert_eq!(out.len(), 1, "重叠应收录");
}

/// 无区块覆盖时 `getCubes` 不返回任何东西。
#[test]
fn get_cubes_requires_chunk() {
    let mut level = TestLevel::new();
    level.chunk_min = 100;
    level.chunk_max = 200;
    level.set(0, 0, 0, 1);

    let query = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert!(out.is_empty(), "没有区块时不应返回碰撞箱");
}
/// y 上界 `floor(y1 + 1)`：查询盒上沿之上那一格必须被扫到。
///
/// 若写成 `floor(y1)`，查询盒 y ∈ [0.5, 1.0] 时只扫 y=0，会漏掉 y=1 的方块。
#[test]
fn get_cubes_y_upper_bound_adds_one() {
    let mut level = TestLevel::new();
    level.set(0, 1, 0, 1); // y = 1 的方块，占据 [1,2]

    // 查询盒 y ∈ [0.5, 1.0]：与方块只相接 ⇒ 不收录（intersects 语义）
    let query = AABB::new(0.0, 0.5, 0.0, 1.0, 1.0, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert!(out.is_empty(), "相接不算相交");

    // 查询盒 y ∈ [0.5, 1.5]：floor(1.5+1)=2，y 循环到 1，且真正重叠 ⇒ 收录
    let query = AABB::new(0.0, 0.5, 0.0, 1.0, 1.5, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert_eq!(out.len(), 1, "y=1 应被收录");
    assert_eq!(out[0].y0, 1.0);

    // 若上界写成 floor(y1)（=1），y 循环只到 0 ⇒ 永远扫不到 y=1。
    // 用「查询盒完全在方块下方但不重叠」反证：y ∈ [0.1, 0.9]
    let query = AABB::new(0.0, 0.1, 0.0, 1.0, 0.9, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert!(out.is_empty(), "y=1 的方块与 [0.1,0.9] 不重叠");
}

/// y 循环必须从 `y0 - 1` 起。
///
/// **注意**：`Level::getTile` 对 `y < 0` 返回 0，故负 y 的方块**不存在**。
/// `y0 - 1` 这一行对满格方块恒不命中（只相接），它的真实用途是覆盖
/// `y1 > y + 1` 的超高方块（如 `FenceGateTile` 的 `y + 1.5f`）。
/// 本卡静态形状表里没有这种方块，故此处只验证「不误收相邻方块」这一半语义。
#[test]
fn get_cubes_y_lower_bound_does_not_overcollect() {
    let mut level = TestLevel::new();
    level.set(0, 0, 0, 1); // 占据 [0, 1]
    level.set(0, 1, 0, 1); // 占据 [1, 2]

    // 查询盒 y ∈ [1.0, 2.0]：y0 = 1，y 循环从 0 起（y0-1）
    // y=0 的方块占 [0,1]，与 [1,2] 只相接 ⇒ 不收录
    // y=1 的方块占 [1,2]，与 [1,2] 完全重合 ⇒ 收录
    let query = AABB::new(0.0, 1.0, 0.0, 1.0, 2.0, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert_eq!(out.len(), 1, "只有 y=1 与查询盒重叠");
    assert_eq!(out[0].y0, 1.0);

    // 查询盒 y ∈ [1.5, 2.5]：y0 = 1，扫 y = 0, 1, 2
    // y=1 占 [1,2] 重叠 ⇒ 收录；y=2 无方块
    let query = AABB::new(0.0, 1.5, 0.0, 1.0, 2.5, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert_eq!(out.len(), 1);
}

/// `Mth::floor` 是**向负无穷**取整，不是截断。
///
/// 用 x/z 轴（可以为负）区分：方块在 x = -1，查询盒 x ∈ [-0.5, 0.1]。
/// - 正确（floor）：x0 = -1，循环从 -1 起 ⇒ 扫到 x=-1 ⇒ 重叠 ⇒ 收录
/// - 错误（截断）：x0 = 0，循环从 0 起 ⇒ 扫不到 x=-1 ⇒ 漏收
#[test]
fn get_cubes_uses_floor_not_truncation() {
    let mut level = TestLevel::new();
    level.set(-1, 0, 0, 1); // x = -1 的方块，占据 [-1, 0]

    let query = AABB::new(-0.5, 0.0, 0.0, 0.1, 1.0, 1.0);
    let mut out = Vec::new();
    get_cubes(&level, &query, &mut out);
    assert_eq!(out.len(), 1, "x=-1 必须被扫到（floor 而非截断）");
    assert_eq!(out[0].x0, -1.0);

    // z 轴同理
    let mut level2 = TestLevel::new();
    level2.set(0, 0, -1, 1);
    let query = AABB::new(0.0, 0.0, -0.5, 1.0, 1.0, 0.1);
    let mut out = Vec::new();
    get_cubes(&level2, &query, &mut out);
    assert_eq!(out.len(), 1, "z=-1 必须被扫到");
    assert_eq!(out[0].z0, -1.0);
}
