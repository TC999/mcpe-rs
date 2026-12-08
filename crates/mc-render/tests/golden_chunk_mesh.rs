//! ChunkMesh 区块网格 golden 对拍（PORT-RENDER-003，L0）。

use mc_render::chunk_mesh::{rebuild_chunk, ChunkLevel, MeshLayer};
use mc_render::tesselator::{Tesselator, Vertex};
use mc_render::tile_renderer::{tesselate_block_in_world, BlockFace, FaceParams, RenderLevel};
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

fn vertex_bits(v: &Vertex) -> String {
    format!(
        "{}:{}:{}:{}:{}:{:08x}",
        bits(v.x),
        bits(v.y),
        bits(v.z),
        bits(v.u),
        bits(v.v),
        v.color
    )
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": ");
    let start = line.find(&pat).unwrap_or_else(|| panic!("缺少字段 {key}")) + pat.len();
    let rest = &line[start..];
    // 字符串值以引号包裹，内部可能含逗号（如 box="0,0,0,16,16,16"）
    if let Some(stripped) = rest.strip_prefix('"') {
        let end = stripped
            .find('"')
            .unwrap_or_else(|| panic!("字段 {key} 引号未闭合"));
        &stripped[..end]
    } else {
        let end = rest
            .find([',', '}'])
            .unwrap_or_else(|| panic!("字段 {key} 无终止符"));
        rest[..end].trim()
    }
}

fn field_i32(line: &str, key: &str) -> i32 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

/// 亮度恒为 1.0 的测试世界（对应 C++ 复刻的 lv 全 1.0）。
struct FlatBrightness;

impl RenderLevel for FlatBrightness {
    fn get_brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
        1.0
    }

    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> bool {
        true
    }
}

/// 测试用区块世界。
struct TestChunk {
    cells: HashMap<(i32, i32, i32), (u8, u8)>,
}

impl TestChunk {
    fn new() -> Self {
        TestChunk {
            cells: HashMap::new(),
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, id: u8, layer: u8) {
        self.cells.insert((x, y, z), (id, layer));
    }
}

impl ChunkLevel for TestChunk {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        self.cells.get(&(x, y, z)).map(|v| v.0).unwrap_or(0)
    }

    fn get_render_layer(&self, tile_id: u8) -> MeshLayer {
        let layer = self
            .cells
            .values()
            .find(|v| v.0 == tile_id)
            .map(|v| v.1)
            .unwrap_or(0);
        match layer {
            1 => MeshLayer::AlphaTest,
            2 => MeshLayer::Blend,
            _ => MeshLayer::Opaque,
        }
    }

    fn tesselate(&self, t: &mut Tesselator, _tile_id: u8, x: i32, y: i32, z: i32) -> bool {
        // 与 C++ 复刻 trTesselateBlock 一致：
        // 满格形状、亮度全 1.0、颜色全 1.0、六面全渲染、贴图 0
        tesselate_block_in_world(
            t,
            &FlatBrightness,
            &FaceParams::FULL,
            x,
            y,
            z,
            1.0,
            1.0,
            1.0,
            false,
            false,
            false,
            &|_face| 0,
            None,
        )
    }

    fn get_texture(&self, _tile_id: u8, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> i32 {
        0
    }
}

fn build_scene(w: &mut TestChunk, scene: &str, x0: i32, y0: i32, z0: i32) {
    match scene {
        "empty" => {}
        "single" => w.set(x0, y0, z0, 1, 0),
        "cube3" => {
            for dy in 0..3 {
                for dz in 0..3 {
                    for dx in 0..3 {
                        w.set(x0 + dx, y0 + dy, z0 + dz, 1, 0);
                    }
                }
            }
        }
        "alpha" => w.set(x0, y0, z0, 18, 1),
        "blend" => w.set(x0, y0, z0, 9, 2),
        "mixed" => {
            w.set(x0, y0, z0, 1, 0);
            w.set(x0 + 1, y0, z0, 18, 1);
            w.set(x0 + 2, y0, z0, 9, 2);
        }
        "no_opaque" => {
            w.set(x0, y0, z0, 18, 1);
            w.set(x0 + 1, y0, z0, 9, 2);
        }
        "only_blend" => w.set(x0 + 1, y0 + 1, z0 + 1, 9, 2),
        "opaque_alpha" => {
            w.set(x0, y0, z0, 1, 0);
            w.set(x0 + 1, y0, z0, 18, 1);
        }
        other => panic!("未知场景: {other}"),
    }
}

#[test]
fn golden_chunk_mesh_matches_cpp() {
    let json = read_golden("render/chunk_mesh.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"all_empty\": "))
        .collect();
    assert!(!lines.is_empty(), "chunk_mesh golden 为空");

    // golden 按 (scene, box, layer) 顺序输出，每 3 行一组
    assert_eq!(lines.len() % 3, 0, "行数应为 3 的倍数");
    let mut groups: Vec<Vec<&str>> = Vec::new();
    for chunk in lines.chunks(3) {
        groups.push(chunk.to_vec());
    }

    let mut vertex_total = 0usize;
    let mut layer_hits = [0usize; 3];
    for rows in &groups {
        let scene = field(rows[0], "scene");
        let box_str = field(rows[0], "box");
        let parts: Vec<i32> = box_str.split(',').map(|s| s.parse().unwrap()).collect();
        let (x0, y0, z0) = (parts[0], parts[1], parts[2]);
        let (xs, ys, zs) = (parts[3], parts[4], parts[5]);

        let mut world = TestChunk::new();
        build_scene(&mut world, scene, x0, y0, z0);

        let mesh = rebuild_chunk(&world, (x0, y0, z0), (xs, ys, zs));

        // all_empty 每行都相同，校验一次
        let want_all_empty = field_i32(rows[0], "all_empty") == 1;
        assert_eq!(
            mesh.all_empty(),
            want_all_empty,
            "all_empty: {scene} {box_str}"
        );

        for row in rows {
            let l = field_i32(row, "layer") as usize;
            let want_empty = field_i32(row, "empty") == 1;
            assert_eq!(
                mesh.is_empty(MeshLayer::ALL[l]),
                want_empty,
                "layer {l} empty: {scene} {box_str}"
            );

            let got = mesh.layer(MeshLayer::ALL[l]);
            let want_raw = field(row, "verts");
            let want: Vec<&str> = if want_raw.is_empty() {
                Vec::new()
            } else {
                want_raw.split('|').collect()
            };
            assert_eq!(got.len(), want.len(), "layer {l} 顶点数: {scene} {box_str}");
            for (i, (gv, wv)) in got.iter().zip(want.iter()).enumerate() {
                assert_eq!(
                    vertex_bits(gv),
                    *wv,
                    "layer {l} 第 {i} 个顶点: {scene} {box_str}"
                );
            }
            vertex_total += got.len();
            if !got.is_empty() {
                layer_hits[l] += 1;
            }
        }
    }

    assert!(vertex_total > 4000, "顶点总数偏少: {vertex_total}");
    for (l, n) in layer_hits.iter().enumerate() {
        assert!(*n > 0, "layer {l} 从未产出顶点");
    }
}

/// 空区块：三层全空，无顶点。
#[test]
fn empty_chunk_produces_no_vertices() {
    let world = TestChunk::new();
    let mesh = rebuild_chunk(&world, (0, 0, 0), (4, 4, 4));
    assert!(mesh.all_empty());
    for l in MeshLayer::ALL {
        assert!(mesh.is_empty(l), "{l:?} 应为空");
        assert_eq!(mesh.layer(l).len(), 0);
    }
    assert_eq!(mesh.total_vertices(), 0);
}

/// 只有 OPAQUE 层：ALPHATEST / BLEND 保持空，且 `renderNextLayer` 提前退出。
#[test]
fn opaque_only_breaks_early() {
    let mut world = TestChunk::new();
    world.set(0, 0, 0, 1, 0);
    let mesh = rebuild_chunk(&world, (0, 0, 0), (4, 4, 4));
    assert!(!mesh.is_empty(MeshLayer::Opaque));
    assert!(mesh.is_empty(MeshLayer::AlphaTest));
    assert!(mesh.is_empty(MeshLayer::Blend));
}

/// 只有 BLEND 层：OPAQUE 层先 begin 但无面，仍要正确 end。
///
/// 这验证 `started` 与 `rendered` 是两个独立标志——
/// OPAQUE 层会 `begin()`（因遇到方块）但 `rendered == false`，
/// 故 `empty[0]` 保持 true。
#[test]
fn blend_only_keeps_opaque_empty() {
    let mut world = TestChunk::new();
    world.set(0, 0, 0, 9, 2);
    let mesh = rebuild_chunk(&world, (0, 0, 0), (4, 4, 4));
    assert!(
        mesh.is_empty(MeshLayer::Opaque),
        "OPAQUE 层无面渲染，应保持 empty"
    );
    assert!(!mesh.is_empty(MeshLayer::Blend));
    assert!(!mesh.all_empty());
}

/// 三层混合：每层各有一个方块。
#[test]
fn mixed_three_layers() {
    let mut world = TestChunk::new();
    world.set(0, 0, 0, 1, 0);
    world.set(1, 0, 0, 18, 1);
    world.set(2, 0, 0, 9, 2);
    let mesh = rebuild_chunk(&world, (0, 0, 0), (4, 4, 4));
    for l in MeshLayer::ALL {
        assert!(!mesh.is_empty(l), "{l:?} 应有内容");
        assert_eq!(mesh.layer(l).len(), 36, "{l:?} 应为 6 面 × 6 顶点");
    }
    assert_eq!(mesh.total_vertices(), 108);
}

/// 顶点坐标被 `offset(-x0,-y0,-z0)` 归一化到区块局部坐标。
#[test]
fn vertices_are_normalized_to_chunk_local() {
    let mut world = TestChunk::new();
    world.set(10, 20, 30, 1, 0);
    let mesh = rebuild_chunk(&world, (10, 20, 30), (4, 4, 4));
    let verts = mesh.layer(MeshLayer::Opaque);
    assert_eq!(verts.len(), 36);
    // 方块在 (10,20,30)，offset 后应为 (0,0,0)..(1,1,1)
    for v in verts {
        assert!(v.x >= 0.0 && v.x <= 1.0, "x 应在 [0,1]，实际 {}", v.x);
        assert!(v.y >= 0.0 && v.y <= 1.0, "y 应在 [0,1]，实际 {}", v.y);
        assert!(v.z >= 0.0 && v.z <= 1.0, "z 应在 [0,1]，实际 {}", v.z);
    }
}

/// 遍历顺序 y → z → x：方块在缓冲区中的排列由该顺序决定。
#[test]
fn traversal_order_is_y_then_z_then_x() {
    // 两个方块：(0,0,0) 与 (0,0,1)
    // y→z→x 顺序下，z=0 先于 z=1 ⇒ (0,0,0) 的顶点在前
    let mut world = TestChunk::new();
    world.set(0, 0, 0, 1, 0);
    world.set(0, 0, 1, 1, 0);
    let mesh = rebuild_chunk(&world, (0, 0, 0), (4, 4, 4));
    let verts = mesh.layer(MeshLayer::Opaque);
    assert_eq!(verts.len(), 72, "两方块 × 36 顶点");
    // 前 36 个顶点的 z 应 <= 1，且第一个方块的 z 集中在 0..1
    let first_z: Vec<f32> = verts[..36].iter().map(|v| v.z).collect();
    let second_z: Vec<f32> = verts[36..].iter().map(|v| v.z).collect();
    assert!(
        first_z.iter().all(|&z| z <= 1.0),
        "第一方块 z 应 <= 1，实际 {:?}",
        first_z
    );
    assert!(
        second_z.iter().all(|&z| z >= 1.0),
        "第二方块 z 应 >= 1，实际 {:?}",
        second_z
    );
}

/// 区块外的方块不影响网格（`get_tile` 按尺寸边界遍历）。
#[test]
fn blocks_outside_box_are_ignored() {
    let mut world = TestChunk::new();
    world.set(0, 0, 0, 1, 0);
    world.set(100, 100, 100, 1, 0); // 远在区块外
    let mesh = rebuild_chunk(&world, (0, 0, 0), (4, 4, 4));
    assert_eq!(mesh.total_vertices(), 36, "只应渲染区块内的 1 个方块");
}

/// 测试用区块：可让某些方块完全无面渲染（模拟全剔除）。
struct CulledChunk {
    cells: HashMap<(i32, i32, i32), (u8, u8)>,
    /// 该 id 的方块六面全被剔除，tesselate 返回 false。
    culled_id: u8,
}

impl ChunkLevel for CulledChunk {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        self.cells.get(&(x, y, z)).map(|v| v.0).unwrap_or(0)
    }

    fn get_render_layer(&self, tile_id: u8) -> MeshLayer {
        let layer = self
            .cells
            .values()
            .find(|v| v.0 == tile_id)
            .map(|v| v.1)
            .unwrap_or(0);
        match layer {
            1 => MeshLayer::AlphaTest,
            2 => MeshLayer::Blend,
            _ => MeshLayer::Opaque,
        }
    }

    fn tesselate(&self, t: &mut Tesselator, tile_id: u8, x: i32, y: i32, z: i32) -> bool {
        if tile_id == self.culled_id {
            // 六面全剔除：不产出任何顶点
            return false;
        }
        tesselate_block_in_world(
            t,
            &FlatBrightness,
            &FaceParams::FULL,
            x,
            y,
            z,
            1.0,
            1.0,
            1.0,
            false,
            false,
            false,
            &|_face| 0,
            None,
        )
    }

    fn get_texture(&self, _t: u8, _x: i32, _y: i32, _z: i32, _f: BlockFace) -> i32 {
        0
    }
}

/// `rendered` 必须是**累积**（`|=`）而非覆盖（`=`）。
///
/// 场景：同层内先放一个可渲染方块（true），再放一个全剔除方块（false）。
/// 用 `|=` ⇒ rendered 保持 true；用 `=` ⇒ 被 false 覆盖，`empty` 误判为 true。
#[test]
fn rendered_accumulates_not_overwrites() {
    let mut world = CulledChunk {
        cells: HashMap::new(),
        culled_id: 99,
    };
    // 遍历顺序 y→z→x：先遇到 id=1（可渲染），再遇到 id=99（全剔除）
    world.cells.insert((0, 0, 0), (1, 0));
    world.cells.insert((1, 0, 0), (99, 0));

    let mesh = rebuild_chunk(&world, (0, 0, 0), (4, 4, 4));
    assert!(
        !mesh.is_empty(MeshLayer::Opaque),
        "有一个可渲染方块，OPAQUE 层不应为空"
    );
    assert_eq!(
        mesh.layer(MeshLayer::Opaque).len(),
        36,
        "只有 1 个方块产出顶点"
    );
    assert!(!mesh.all_empty());
}

/// 全部方块都被剔除时，该层为空。
#[test]
fn all_culled_layer_is_empty() {
    let mut world = CulledChunk {
        cells: HashMap::new(),
        culled_id: 99,
    };
    world.cells.insert((0, 0, 0), (99, 0));
    world.cells.insert((1, 0, 0), (99, 0));
    let mesh = rebuild_chunk(&world, (0, 0, 0), (4, 4, 4));
    assert!(mesh.is_empty(MeshLayer::Opaque), "全部剔除应为空");
    assert_eq!(mesh.layer(MeshLayer::Opaque).len(), 0);
    assert!(mesh.all_empty());
}
