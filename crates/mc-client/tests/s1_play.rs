//! S1 实机验收测试（PORT-WORLD-044）：主循环 / 移动 / 破坏 / 放置 / 输入。
//!
//! 对拍基准：Minecraft.cpp:508-602（tick 顺序）、SurvivalMode.cpp:19-98（破坏累积）、
//! GameMode.cpp:48-112（破坏/放置）、Level.cpp:184-232（时间推进）。

use mc_client::play::{Camera, FrameClock, Game, TICKS_PER_SECOND};
use mc_client::tile_texture;
use mc_platform::window::{key, InputEvent};

fn fresh_game() -> Game {
    Game::new(12345)
}

#[test]
fn game_creates_world_and_player_on_surface() {
    let game = fresh_game();
    assert!(!game.level.chunks.is_empty(), "世界已生成区块");
    let p = game.player();
    assert!(
        p.mob.entity.y > 60.0,
        "玩家在地表以上（实际 {}）",
        p.mob.entity.y
    );
    assert!(p.mob.entity.x >= 0.0 && p.mob.entity.x < 256.0);
    assert_eq!(p.mob.entity.entity_id, 1, "玩家是 1 号实体");
    // 出生点脚下应有实心方块：bb.y0 = y - heightOffset 是脚部高度
    let bx = p.mob.entity.x as i32;
    let bz = p.mob.entity.z as i32;
    let by = (p.mob.entity.bb.y0 - 0.5) as i32;
    assert_ne!(game.level.get_tile(bx, by, bz), 0, "脚下有地面");
}

#[test]
fn tick_advances_time_and_keeps_player_alive() {
    let mut game = fresh_game();
    let start_y = game.player().mob.entity.y;
    for _ in 0..100 {
        game.tick();
    }
    assert_eq!(game.tick, 100);
    assert_eq!(
        game.level.time, 100,
        "每 tick 时间 +1（源 Level.cpp:220-224）"
    );
    let y = game.player().mob.entity.y;
    assert!(
        (y - start_y).abs() < 0.5,
        "静止时不下坠（实际 {start_y} → {y}）"
    );
    assert!(game.player().mob.is_alive());
}

#[test]
fn wasd_moves_player_horizontally() {
    let mut game = fresh_game();
    let x0 = game.player().mob.entity.x;
    let z0 = game.player().mob.entity.z;
    game.handle_input(&InputEvent::Key {
        key: key::W,
        pressed: true,
    });
    for _ in 0..20 {
        game.tick();
    }
    let p = game.player();
    let moved = ((p.mob.entity.x - x0).powi(2) + (p.mob.entity.z - z0).powi(2)).sqrt();
    assert!(moved > 0.5, "按 W 前进（移动 {moved:.2} 格）");
    // 松开后不再移动
    game.handle_input(&InputEvent::Key {
        key: key::W,
        pressed: false,
    });
    let x1 = game.player().mob.entity.x;
    let z1 = game.player().mob.entity.z;
    for _ in 0..10 {
        game.tick();
    }
    let drift = ((game.player().mob.entity.x - x1).powi(2)
        + (game.player().mob.entity.z - z1).powi(2))
    .sqrt();
    assert!(drift < 0.2, "松键后停止（漂移 {drift:.2}）");
}

#[test]
fn mouse_motion_turns_player() {
    // 源 `GameRenderer::render`（GameRenderer.cpp:124-151）每帧转头：鼠标在 render 累积，
    // tick 末尾折成 `_rotXlast`，下一帧按 `deltaT * _rotXlast` 转头（PORT-CLIENT-138）。
    let mut game = fresh_game();
    let y_rot0 = game.player().mob.entity.y_rot;
    game.handle_input(&InputEvent::MouseMotion { dx: 60.0, dy: 0.0 });
    game.frame_rotation(0.0, true);
    game.tick_frame_rotation(0);
    game.tick = 1;
    game.frame_rotation(0.0, true);
    let y_rot1 = game.player().mob.entity.y_rot;
    assert!(y_rot1 != y_rot0, "鼠标横向移动转头（{y_rot0} → {y_rot1}）");
    // 抬头有 ±90 度夹紧（源 Entity::turn :241-246）
    for _ in 0..50 {
        game.handle_input(&InputEvent::MouseMotion { dx: 0.0, dy: 100.0 });
        game.frame_rotation(0.0, true);
        game.tick_frame_rotation(0);
        game.tick += 1;
        game.frame_rotation(0.0, true);
    }
    assert!(game.player().mob.entity.x_rot <= 90.0 && game.player().mob.entity.x_rot >= -90.0);
}

#[test]
fn pick_finds_block_in_front() {
    let mut game = fresh_game();
    // 抬头看天：无命中
    game.player_mut().mob.entity.set_rot(0.0, -89.0);
    assert!(game.pick().is_none(), "看天空不命中");
    // 低头看地：命中脚下方块
    game.player_mut().mob.entity.set_rot(0.0, 89.0);
    let hit = game.pick();
    assert!(hit.is_some(), "低头应命中地面");
}

#[test]
fn creative_destroy_removes_block() {
    let mut game = fresh_game();
    game.game_mode.creative = true;
    game.player_mut().mob.entity.set_rot(0.0, 89.0);
    game.tick();
    let (x, y, z, _) = game.pick().expect("低头命中地面");
    assert_ne!(game.level.get_tile(x, y, z), 0);
    game.hit = Some((x, y, z, 1));
    game.start_destroy();
    assert_eq!(game.level.get_tile(x, y, z), 0, "创造模式一次破坏");
}

#[test]
fn survival_destroy_needs_multiple_ticks() {
    let mut game = fresh_game();
    assert!(!game.game_mode.creative);
    game.player_mut().mob.entity.set_rot(0.0, 89.0);
    game.tick();
    let (x, y, z, _) = game.pick().expect("低头命中地面");
    game.hit = Some((x, y, z, 1));
    game.mouse_left = true;
    let mut broke_at = None;
    for i in 0..40 {
        game.tick();
        if game.level.get_tile(x, y, z) == 0 {
            broke_at = Some(i);
            break;
        }
    }
    let broke_at = broke_at.expect("生存模式最终会破坏方块");
    assert!(
        broke_at > 0,
        "生存模式不是一 tick 破坏（第 {broke_at} tick）"
    );
}

#[test]
fn use_item_on_places_block() {
    // 源 setupDefault 会把选择区前 9 槽清空（Inventory.cpp:272-289），
    // 生存默认物品也都不可放置；验收时显式给玩家一个方块并选中。
    let mut game = fresh_game();
    let item = mc_world::item_instance::ItemInstance::new(1, 5, 0); // stone
    game.player_mut().inventory.base.add_item(item);
    // 把最后加进去的槽位链到选择区 0
    let total = game.player().inventory.base.num_total_slots;
    let slot = (0..total)
        .rev()
        .find(|&i| {
            game.player().inventory.base.items[i as usize]
                .map(|it| it.id == 1)
                .unwrap_or(false)
        })
        .expect("石头已入包");
    game.player_mut().inventory.base.linked_slots[0] = slot;
    game.player_mut().inventory.select_slot(0);

    game.player_mut().mob.entity.set_rot(0.0, 89.0);
    game.tick();
    let (x, y, z, _) = game.pick().expect("低头命中地面");
    let before = game.level.get_tile(x, y + 1, z);
    assert_eq!(before, 0, "目标格初始为空气");
    // 朝上放置（face=1）
    game.hit = Some((x, y, z, 1));
    game.use_item_on();
    assert_ne!(game.level.get_tile(x, y + 1, z), 0, "右键在方块上方放置");
    assert_eq!(game.level.get_tile(x, y + 1, z), 1, "放置的是石头");
}

#[test]
fn wheel_switches_selected_slot() {
    let mut game = fresh_game();
    assert_eq!(game.selected_slot, 0);
    game.handle_input(&InputEvent::Wheel { delta: -1.0 });
    assert_eq!(game.selected_slot, 1, "向下滚一格 → 槽 1");
    game.handle_input(&InputEvent::Wheel { delta: 1.0 });
    assert_eq!(game.selected_slot, 0, "滚回槽 0");
    game.handle_input(&InputEvent::Wheel { delta: 1.0 });
    assert_eq!(game.selected_slot, 8, "向下越过 0 → 回绕到 8");
}

#[test]
fn flying_toggle_sets_no_physics() {
    let mut game = fresh_game();
    assert!(!game.player().abilities.flying);
    game.handle_input(&InputEvent::Key {
        key: key::F,
        pressed: true,
    });
    assert!(game.player().abilities.flying);
    assert!(
        game.player().mob.entity.no_physics,
        "飞行 = noPhysics（源 input_dispatch）"
    );
}

#[test]
fn chunk_meshes_built_for_visible_range() {
    let game = fresh_game();
    let meshes = game.build_chunk_meshes(0, 0);
    assert!(!meshes.is_empty(), "有可见区块");
    let with_geometry = meshes.iter().filter(|m| !m.mesh.all_empty()).count();
    assert!(with_geometry > 0, "至少一个区块有几何体");
    let total: usize = meshes.iter().map(|m| m.mesh.total_vertices()).sum();
    assert!(total > 1000, "顶点总数应可观（实际 {total}）");
}

#[test]
fn camera_matches_player_eye() {
    let game = fresh_game();
    let cam = game.camera();
    let p = game.player();
    assert_eq!(cam.x, p.mob.entity.x);
    assert_eq!(cam.z, p.mob.entity.z);
    assert!((cam.y - (p.mob.entity.y + 1.62)).abs() < 1e-4, "眼高 1.62");
    // 视线方向归一化
    let (dx, dy, dz) = cam.look_dir();
    let len = (dx * dx + dy * dy + dz * dz).sqrt();
    assert!((len - 1.0).abs() < 0.02, "视线向量长度 ≈ 1（实际 {len}）");
}

#[test]
fn camera_projection_is_perspective() {
    let game = fresh_game();
    let cam = game.camera();
    let m = cam.projection(16.0 / 9.0);
    assert!((m[11] - (-1.0)).abs() < 1e-6, "透视矩阵 m[11] = -1");
    assert!(m[0] > 0.0 && m[5] > 0.0);
    assert!(m[10].is_finite() && m[14].is_finite());
}

#[test]
fn frame_clock_emits_20_ticks_per_second() {
    let mut clock = FrameClock::new();
    // 首帧可能没有累积，连续轮询在 50ms 内应产出 0~1 tick
    let mut total = 0;
    for _ in 0..5 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        total += clock.poll_ticks();
    }
    assert!(
        (3..=8).contains(&total),
        "250ms 内应产出约 5 tick（实际 {total}，{TICKS_PER_SECOND}/s）"
    );
    assert!(clock.alpha() >= 0.0 && clock.alpha() <= 1.0);
}

#[test]
fn tile_texture_table_covers_core_blocks() {
    // 源 Tile.cpp:161-268 的 tex 参数抽样
    assert_eq!(tile_texture::tile_texture(1), 1, "stone");
    assert_eq!(tile_texture::tile_texture(3), 2, "dirt");
    assert_eq!(tile_texture::tile_texture(4), 16, "stoneBrick");
    assert_eq!(tile_texture::tile_texture(17), 20, "log 侧面");
    assert_eq!(tile_texture::tile_texture(18), 52, "leaves");
    assert_eq!(tile_texture::tile_texture(20), 49, "glass");
    assert_eq!(tile_texture::tile_texture(0), 0, "空气");
    // 渲染层（PORT-CLIENT-141 校正：LeafTile::isSolidRender() = !allowSame = true，
    // 源 LeafTile.h:44 的 getRenderLayer 因此返回 OPAQUE）
    assert_eq!(tile_texture::render_layer(9), 2, "水是 BLEND 层");
    assert_eq!(tile_texture::render_layer(18), 0, "树叶是 OPAQUE 层");
    assert_eq!(tile_texture::render_layer(1), 0, "石头是 OPAQUE 层");
    // 实心渲染
    assert!(tile_texture::is_solid_render(1));
    assert!(tile_texture::is_solid_render(18));
    assert!(!tile_texture::is_solid_render(9));
}

#[test]
fn atlas_is_deterministic_and_opaque() {
    let a = mc_client::atlas::procedural_atlas();
    let b = mc_client::atlas::procedural_atlas();
    assert_eq!(a, b, "程序化图集可复现");
    assert_eq!(a.len(), 256 * 256 * 4);
    assert!(a.chunks_exact(4).all(|px| px[3] == 255));
}

#[test]
fn worldgen_surface_is_deterministic() {
    let g1 = fresh_game();
    let g2 = fresh_game();
    assert_eq!(g1.level.chunks.len(), g2.level.chunks.len());
    for ((cx, cz), c1) in &g1.level.chunks {
        let c2 = g2.level.chunks.get(&(*cx, *cz)).expect("同种子同区块");
        assert_eq!(
            c1.data.blocks, c2.data.blocks,
            "区块 ({cx},{cz}) 逐字节相同"
        );
    }
}

#[test]
fn camera_view_matrix_is_finite() {
    let game = fresh_game();
    let cam: Camera = game.camera();
    let v = cam.view();
    assert!(v.iter().all(|x| x.is_finite()));
    // 视图矩阵的平移项是 -eye（旋转部分在左）
    assert!(v[15].abs() > 0.0);
}

// ---------- 变异测试 ----------

#[test]
fn mutation_tick_order_time_after_entities() {
    // 源 Minecraft::tick：level->tickEntities() 在 level->tick() 之前
    let mut game = fresh_game();
    let t0 = game.level.time;
    game.tick();
    assert_eq!(game.level.time, t0 + 1, "tick 后时间前进 1");
}

#[test]
fn mutation_creative_flag_short_circuits_survival() {
    // 创造模式不走 survival_continue_destroy 的累积路径
    let mut game = fresh_game();
    game.game_mode.creative = true;
    game.player_mut().mob.entity.set_rot(0.0, 89.0);
    game.tick();
    let (x, y, z, _) = game.pick().unwrap();
    game.hit = Some((x, y, z, 1));
    game.start_destroy();
    assert_eq!(game.level.get_tile(x, y, z), 0);
    assert_eq!(game.level.destroy_progress, 0.0, "创造模式不累积进度");
}

#[test]
fn mutation_wheel_wraps_within_nine_slots() {
    let mut game = fresh_game();
    for _ in 0..20 {
        game.handle_input(&InputEvent::Wheel { delta: -1.0 });
    }
    assert!((0..9).contains(&game.selected_slot), "槽位始终在 0..9");
}

#[test]
fn mutation_eye_height_is_1_62() {
    let game = fresh_game();
    let cam = game.camera();
    let diff = cam.y - game.player().mob.entity.y;
    assert!((diff - 1.62).abs() < 1e-4, "眼高常量（实际 {diff}）");
}

#[test]
fn mutation_view_distance_bounds_mesh_count() {
    let game = fresh_game();
    let meshes = game.build_chunk_meshes(0, 0);
    let max = ((mc_client::play::VIEW_CHUNKS * 2 + 1) * (mc_client::play::VIEW_CHUNKS * 2 + 1))
        as usize
        * mc_client::play::CHUNK_SECTIONS as usize;
    assert!(
        meshes.len() <= max,
        "网格数不超过视距范围（每列 8 个 16³ 子块）"
    );
}

#[test]
fn hud_vertices_include_crosshair_hotbar_health() {
    let game = fresh_game();
    let verts = mc_client::play::build_hud_vertices(&game, 1024, 640);
    // 十字 2 个 quad + 快捷栏 1 + 选中 1 + 生命 10 = 14 quads；
    // Tesselator 把每个 quad 拆成 2 三角形 = 6 顶点 → 84 顶点
    assert_eq!(verts.len(), 84, "HUD 顶点数（14 个四边形 × 6）");
    // 全在 3 倍数缩放后的屏幕坐标内
    let sw = 1024.0 / 3.0;
    let sh = 640.0 / 3.0;
    for v in &verts {
        assert!(v.x >= 0.0 && v.x <= sw, "x 越界 {}", v.x);
        assert!(v.y >= 0.0 && v.y <= sh + 0.01, "y 越界 {}", v.y);
    }
}

#[test]
fn ortho_matrix_maps_screen_to_clip() {
    let m = mc_client::play::ortho_matrix(100.0, 50.0);
    // x: 0→-1, 100→1；y: 0→1, 50→-1（屏幕 y 向下）
    let tx = |x: f32, y: f32| (m[0] * x + m[4] * y + m[12], m[1] * x + m[5] * y + m[13]);
    assert!((tx(0.0, 0.0).0 + 1.0).abs() < 1e-6);
    assert!((tx(100.0, 0.0).0 - 1.0).abs() < 1e-6);
    assert!((tx(0.0, 0.0).1 - 1.0).abs() < 1e-6);
    assert!((tx(0.0, 50.0).1 + 1.0).abs() < 1e-6);

    // z：GUI 的 blitOffset(-90) 必须落在 wgpu 的 NDC [0,1] 内
    let tz = |z: f32| m[10] * z + m[14];
    assert!(
        (tz(-90.0) - (1.0 - 90.0 / 2000.0)).abs() < 1e-6,
        "blitOffset 不应被裁剪"
    );
    assert!((tz(0.0) - 1.0).abs() < 1e-6);
    assert!((tz(-2000.0) - 0.0).abs() < 1e-6);
    assert!(tz(-90.0) >= 0.0 && tz(-90.0) <= 1.0);
}
