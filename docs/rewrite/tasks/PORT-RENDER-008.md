---
id: PORT-RENDER-008
title: 移植薄栅栏渲染与 tesselateInWorld 分发器（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/tile_renderer.rs
  - crates/mc-render/src/lib.rs
  - crates/mc-render/tests/golden_special_d.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/render/special_shapes_d.json
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-RENDER-008.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
  - cpp/handheld/src/world/level/tile/ThinFenceTile.h
  - cpp/handheld/src/world/level/tile/Tile.h
depends_on: [PORT-RENDER-002, PORT-RENDER-004, PORT-RENDER-005, PORT-RENDER-006, PORT-RENDER-007]
equivalence: L0
estimate: 2d
---

# PORT-RENDER-008 · 薄栅栏与分发器

## 1. 目标

移植 `TileRenderer.cpp` 中**最复杂**的薄栅栏（Iron Fence，约 450 行、
多方向组合分支 + Z-fighting 偏移），以及统一入口 `tesselateInWorld	分发器
（按 `getRenderShape	路由到 004~007 已实现的全部形状）。
完成后 `TileRenderer.cpp	中全部世界渲染形状移植完毕，M3 的「特殊形状」部分收口。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `tesselateThinFenceInWorld	（`TileRenderer.cpp:2301-2748`） | ✅ |
| `tesselateInWorld	分发器（`:131-186	） | ✅ |
| `tesselateInWorldNoCulling	（`:188-193	） | ✅ |
| `renderTile	（GUI 方块，`:2032-2154	） | ❌ GUI 卡（mc-client） |
| `tesselateBlockInWorldWithAmbienceOcclusion	（AO，`:727-1087	） | ❌ AO 卡（需光照系统） |
| 实体/GUI 渲染 | ❌ |

## 3. 行为规格（Spec）

### 3.1 分发器（`:131-193	）

    int shape = tt->getRenderShape();
    tt->updateShape(level, x, y, z);   // mc-world 职责，本卡以参数接收结果

    shape == SHAPE_BLOCK      → tesselateBlockInWorld
    shape == SHAPE_WATER      → tesselateWaterInWorld
    shape == SHAPE_CACTUS     → tesselateCactusInWorld
    shape == SHAPE_CROSS_TEXTURE → tesselateCrossInWorld
    shape == SHAPE_STEM       → tesselateStemInWorld
    shape == SHAPE_ROWS       → tesselateRowInWorld
    shape == SHAPE_TORCH      → tesselateTorchInWorld
    shape == SHAPE_LADDER     → tesselateLadderInWorld
    shape == SHAPE_DOOR       → tesselateDoorInWorld
    shape == SHAPE_STAIRS     → tesselateStairsInWorld
    shape == SHAPE_FENCE      → tesselateFenceInWorld
    shape == SHAPE_FENCE_GATE → tesselateFenceGateInWorld
    shape == SHAPE_IRON_FENCE → tesselateThinFenceInWorld
    shape == SHAPE_BED        → tesselateBedInWorld
    else                      → return false

**易错点**：
1. 路由顺序与源完全一致（含被注释掉的 FIRE/RED_DUST/RAIL/LEVER/DIODE——不实现，返回 false）；
2. 分发器本身**不维护状态**：fixedTexture 的设置/复位（`:131-136	）由调用方处理，
  本卡以参数透传；
3. 未知 shape → `false	（不渲染）。

**SHAPE 常量**（`Tile.h:80-100	）：SHAPE_BLOCK=0, CROSS_TEXTURE=1, TORCH=2, WATER=4,
ROWS=6, DOOR=7, LADDER=8, STAIRS=10, FENCE=11, CACTUS=13, BED=14, IRON_FENCE=18,
STEM=19, FENCE_GATE=21。**注意编号不连续**（3/5/9/12/15-17/20 被注释或未用）。

### 3.2 薄栅栏（`:2301-2748	）★

**结构**：先计算四向连接 `n/s/w/e	与上/下条件，再按组合分支输出顶点。

    const int depth = 128;   // ★ 常量，参与上下边界判断
    br = getBrightness(x, y, z);
    col = getColor(x, y, z);   // r/g/b 各字节 /255
    n = connectsTo(x, y, z-1);  s = connectsTo(x, y, z+1);
    w = connectsTo(x-1, y, z);  e = connectsTo(x+1, y, z);
    up = (y < depth - 1 && isEmptyTile(x, y+1, z));    // 上方空气
    down = (y > 1 && isEmptyTile(x, y-1, z));          // 下方空气

**主干**（无连接或单/双向连接时）：4 个面（顶/底小面 + 两侧面），
坐标 `x0 = x + 5/16, x1 = x + 11/16, z0 = z + 5/16, z1 = z + 11/16	等，
UV 用 `(tex & 0xf) << 4	与 `tex & 0xf0	，v 轴含 `(1 - hh)*16	反转。

**分支组合**（按 `n/s/w/e	的真值表）：
- `(n && s) || (!w && !e && !n && !s)	→ 南北直通（两侧面在 x1 处）
- 单边连接（如 `!w && e	）→ 半步朝东 + 小边纹理（上下条件决定是否加顶/底小面）
- 其他组合 → 对应的交叉分支

**Z-fighting 偏移**：`noZFightingOffset	常量（源中定义，值需对照源确认），
用于顶/底小面的 y 坐标微调，防止与相邻面共面闪烁。

**易错点**：
1. 分支是 `n/s/w/e	的完整真值表组合（约 8~10 个分支），每个分支的顶点数与绕序不同；
2. `up/down	不仅看 `isEmptyTile	还受 `depth	（128）边界约束；
3. 小边纹理（small edge texture）在单边连接分支内按 `up/down	条件追加；
4. 源中 `x0/x1/z0/z1/ix0/ix1/iz0/iz1	等局部变量多，逐分支对照源抄写，勿自行「简化」。

## 4. 接口设计

    // 分发器
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RenderShape {
        Block = 0, CrossTexture = 1, Torch = 2, Water = 4, Rows = 6,
        Door = 7, Ladder = 8, Stairs = 10, Fence = 11, Cactus = 13,
        Bed = 14, IronFence = 18, Stem = 19, FenceGate = 21,
    }
    impl RenderShape {
        pub fn from_i32(v: i32) -> Option<RenderShape> { ... }   // 未注册值 → None
    }

    pub fn tesselate_in_world<L: RenderLevel + ?Sized>(
        t: &mut Tesselator,
        level: &L,
        shape: RenderShape,
        x: i32, y: i32, z: i32,
        // 形状状态输入（mc-world 计算后传入）
        params: &FaceParams,          // updateShape 的结果（部分形状用）
        tex: &dyn Fn(BlockFace) -> i32,   // getTexture(level,x,y,z,face)
        fixed_texture: Option<i32>,
        no_culling: bool,
        // 特殊形状的附加输入
        water: Option<WaterInput>,    // h[4], angle, tex_up, tex_up_slope, tex_side[4]
        stem: Option<(i32, f32)>,     // (dir, yy1)
        cactus_rgb: (f32, f32, f32),
        bed: Option<BedInput>,        // direction, is_head, tex_up/down/sides
        door: Option<DoorInput>,      // composite_data, tex_base, light_emission
        fence_gate: Option<i32>,      // data（本卡内算 isOpen/direction）
        fence_connects: Option<[bool; 4]>,  // (l, r, u, d)，调用方经 fence_connects_to 计算
        stairs: Option<StairsInput>,  // data + 邻居查询由 level 完成
        torch_dir: i32,
        ladder_face: i32,
        is_tallgrass: bool,
        row_data: i32,
    ) -> bool;

    // 薄栅栏
    pub fn tesselate_thin_fence_in_world<L: RenderLevel + ?Sized>(
        t: &mut Tesselator, level: &L, x: i32, y: i32, z: i32,
        tex: i32, rgb: (f32, f32, f32), no_culling: bool,
    ) -> bool;

**分发器参数策略**：C++ 里分发器通过 `tt->getTexture(...)	等虚函数取状态，
Rust 侧以「输入结构体 + 闭包」模拟，避免渲染层反向依赖 mc-world 的方块类型体系。
分发器内部按 `shape	分支，把对应输入交给 004~007 的函数。

## 5. 验收标准

1. golden 对拍：
   - 分发器：全 14 种 shape 路由 × 未知 shape（→ false）× fixedTexture 透传，
     逐位比较（各形状的顶点由对应卡的函数产出，分发器只验证路由与状态透传）；
   - 薄栅栏：连接组合（无/单/双/四向 × up/down 条件）× 2 亮度 × 2 颜色，逐位比较；
2. 变异测试：≥12 个注入缺陷（shape 编号错位、未知 shape 未返 false、
   薄栅栏分支条件反、noZFightingOffset 漏、depth 边界错、连接判断错位）全部捕获；
3. `cargo fmt --check	/ `cargo clippy -- -D warnings	/ `cargo test	全绿（含 002~007 回归）；
4. 无新增未登记 unsafe；progress.md 回填证据；
5. **M3 特殊形状收口确认**：`TileRenderer.cpp	中 14 种世界渲染 shape 全部有路由，
   未实现的（FIRE/RED_DUST/RAIL/LEVER/DIODE）按源注释返回 false。

## 6. 风险与开放问题

- **RISK-1**：薄栅栏 450 行分支是本卡最大风险，必须逐分支对照源抄写，
  变异测试覆盖每个分支的进入条件。
- **RISK-2**：分发器的输入结构体若设计不当会膨胀参数面，优先用结构体聚合，
  保持函数签名可读。
- **OPEN-Q-1**：`noZFightingOffset	与 `depth=128	的确切值与语义需在实现时
  从源逐行确认（本卡侦察已定位行号，实现时精读 `:2301-2380	）。
- **OPEN-Q-2**：分发器与 ChunkMesh（003）的集成（ChunkLevel::tesselate 的实现）
  属于 mc-client/mc-world 侧接线，不在本卡范围。