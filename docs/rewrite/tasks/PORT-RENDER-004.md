---
id: PORT-RENDER-004
title: 移植悬挂/植物类小形状：十字/火把/茎/梯子/行（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/tile_renderer.rs
  - crates/mc-render/src/lib.rs
  - crates/mc-render/tests/golden_special_a.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/render/special_shapes_a.json
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-RENDER-004.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
  - cpp/handheld/src/client/renderer/TileRenderer.h
  - cpp/handheld/src/world/level/tile/StemTile.h
  - cpp/handheld/src/world/level/tile/Tile.h
depends_on: [PORT-RENDER-002]
equivalence: L0
estimate: 1d
---

# PORT-RENDER-004 · 悬挂/植物类小形状（十字/火把/茎/梯子/行）

## 1. 目标

移植 `TileRenderer.cpp` 中**不依赖面剔除**的悬挂/植物类小形状：
火把、十字、茎、梯子、行。这些形状直接向 Tesselator 输出顶点，
不查询 `shouldRenderFace`，是「单机可走可放方块」视觉完整性的第一块拼图。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `tesselateTorchInWorld` + `tesselateTorch`（`TileRenderer.cpp:195-220, 330-382`） | ✅ |
| `tesselateCrossInWorld` + `tesselateCrossTexture`（`:272-306, 384-422`） | ✅ |
| `tesselateStemInWorld` + `tesselateStemTexture` + `tesselateStemDirTexture`（`:307-329, 423-508`） | ✅ |
| `tesselateLadderInWorld`（`:222-270`） | ✅ |
| `tesselateRowInWorld` + `tesselateRowTexture`（`:1735-1741, 2749-2811`） | ✅ |
| `RenderLevel` trait 扩展：`get_data` / `get_color` / `light_emission` | ✅ |
| 水/仙人掌/栅栏/楼梯/门/床/薄栅栏 | ❌ 后续卡 |
| `renderTile`（GUI 方块，`:2032-2154`） | ❌ GUI 卡 |
| `tesselateInWorld` 分发器 | ❌ PORT-RENDER-008 |

## 3. 行为规格（Spec）

### 3.1 颜色与亮度输入

| 形状 | 颜色来源 | 亮度来源 |
|---|---|---|
| 火把 | `t.color(br, br, br)`，`br = getBrightness(x,y,z)`，**`lightEmission[id] > 0` 时 br = 1.0**（`:201-203`） | 同左 |
| 十字 | `col = getColor(x,y,z)`，r/g/b = 各字节 /255，`color(br*r, br*g, br*b)`（`:276-281`） | `getBrightness(x,y,z)` |
| 茎 | 同十字（`:311-318`） | 同左 |
| 梯子 | `color(br, br, br)`（`:230-231`） | `getBrightness(x,y,z)` |
| 行 | `color(br, br, br)`（`:1737-1738`） | `getBrightness(x,y,z)` |

`lightEmission` 抽象为 `RenderLevel::light_emission(tile_id) -> i32`。

### 3.2 火把（`:195-220, 330-382`）★

    int dir = level->getData(x, y, z);          // 0=立地 1=W 2=E 3=N 4=S
    float r = 0.40f, r2 = 0.5f - r, h = 0.20f;
    dir==1 → tesselateTorch(x - r2, y + h, z, -r, 0)
    dir==2 → tesselateTorch(x + r2, y + h, z, +r, 0)
    dir==3 → tesselateTorch(x,     y + h, z - r2, 0, -r)
    dir==4 → tesselateTorch(x,     y + h, z + r2, 0, +r)
    else   → tesselateTorch(x, y, z, 0, 0)

`tesselateTorch` 内部（**20 个输入顶点**：顶面 4 + 四面各 4，四边形展开为 30 输出）：

    tex = getTexture(0)（fixedTexture 覆盖）
    xt = (tex & 0xf) << 4;  yt = tex & 0xf0;
    u0 = xt/256; u1 = (xt + 15.99f)/256; v0 = yt/256; v1 = (yt + 15.99f)/256;
    uc0 = u0 + 7/256; vc0 = v0 + 6/256; uc1 = u0 + 9/256; vc1 = v0 + 8/256;
    x += 0.5f; z += 0.5f;                    // ★ 先居中
    x0 = x - 0.5; x1 = x + 0.5; z0 = z - 0.5; z1 = z + 0.5; r = 1/16;
    h = 10.0f / 16.0f;                       // ★ 顶面高度
    // 顶面（uc/vc 小方块）4 顶点
    // 四面各 4 顶点，底端贴 y+0，顶端贴 y+1，侧面偏移 xxa/zza

**易错点**：`x += 0.5f; z += 0.5f` 在计算 x0/x1 之前执行；顶面用 uc/vc（7~9、6~8 的子格），
侧面用全格 u0/u1/v0/v1；四个侧面绕序各不相同（对照源逐组核对）。

### 3.3 十字（`:272-306, 384-422`）★

**tallgrass 种子抖动**（`:287-294`，仅 `tt == Tile::tallgrass` 时）：

    long seed = (x * 3129871) ^ (z * 116129781l) ^ (y);
    seed = seed * seed * 42317861 + seed * 11;
    xt += ((((seed >> 16) & 0xf) / 15.0f) - 0.5f) * 0.5f;
    yt += ((((seed >> 20) & 0xf) / 15.0f) - 1.0f) * 0.2f;
    zt += ((((seed >> 24) & 0xf) / 15.0f) - 0.5f) * 0.5f;

**易错点**：`yt` 的偏移是 `- 1.0f`（其余两个是 `- 0.5f`）；`seed` 是 `long`（64 位），
Rust 用 `i64`；三个 `& 0xf` 取的是 **bit 16/20/24**。

`tesselateCrossTexture`：`tex = getTexture(0, data)`（**带 data 参数**）；
`x0 = x + 0.05f, x1 = x + 0.95f, z0 = z + 0.05f, z1 = z + 0.95f`；
输出 **4 组四边形（16 顶点）**，构成 X 形交叉（两个对角面 + 两个反对角面）。

### 3.4 茎（`:307-329, 423-508`）

    tt->updateShape(level, x, y, z);           // mc-world 职责，本卡接收结果
    int dir = tt->getConnectDir(level, x, y, z);
    if (dir < 0) {
        tesselateStemTexture(tt, data, tt->yy1, x, y - 1/16.0f, z);
    } else {
        tesselateStemTexture(tt, data, 0.5f, x, y - 1/16.0f, z);
        tesselateStemDirTexture(tt, data, dir, tt->yy1, x, y - 1/16.0f, z);
    }

**易错点**：
- `y - 1/16.0f` 源写法为 `y - 1 / 16.0f` = `y - 0.0625f`。
- `tesselateStemTexture`：`v1 = (yt + 15.99f * h) / 256.0f`（**v1 乘 h**，u 不乘）；
  `x0 = x + 0.05f, x1 = x + 0.95f`。
- `tesselateStemDirTexture`：`tex = getTexture(0, data) + 16`（**+16 换贴图行**）；
  `x0 = x, x1 = x + 1, z0 = z, z1 = z + 1`（**满格**，非 0.05/0.95）；
  `if ((dir + 1) / 2 % 2 == 1)` 交换 u0/u1（**整数除法**）；
  `dir < 2` → 竖面在 `z = zm`（x 方向展开）；`dir >= 2` → 竖面在 `x = xm`（z 方向展开）。

### 3.5 梯子（`:222-270`）

`face = getData(x,y,z)`；`o = 0 / 16.0f`（=0）；`r = 0.05f`；
**只渲染对应面**（face 5=NORTH 侧、4=WEST 侧、3=SOUTH 侧、2=EAST 侧，
注意 C++ 注释里的面号与 Facing 的映射：5→z+1 面、4→x+1 面、3→z 面、2→z+1 反向——
实现时逐行对照源的 vertexUV 坐标，以源为准）。
UV 用全格 `u0 = xt/256, u1 = (xt+15.99f)/256`（**不加 0.01 以外的偏移**）。

### 3.6 行（`:1735-1741, 2749-2811`）

`tesselateRowInWorld`：`color(br,br,br)` 后调 `tesselateRowTexture(data, x, y - 1/16.0f, z)`。
`tesselateRowTexture` 的完整顶点逻辑在 `:2749-2811`，实现时逐行移植（**32 个输入顶点**）。

## 4. 接口设计

    // RenderLevel 扩展（002 既有 trait 增方法，不破坏既有实现）
    pub trait RenderLevel {
        fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32;
        fn should_render_face(&self, x: i32, y: i32, z: i32, face: BlockFace) -> bool;
        fn get_data(&self, x: i32, y: i32, z: i32) -> i32;            // 新增
        fn get_color(&self, x: i32, y: i32, z: i32) -> i32;          // 新增
        fn light_emission(&self, tile_id: i32) -> i32;               // 新增
    }

    pub fn tesselate_torch_in_world<L: RenderLevel + ?Sized>(...) -> bool;
    pub fn tesselate_cross_in_world<L: RenderLevel + ?Sized>(t, level, x, y, z, is_tallgrass: bool) -> bool;
    pub fn tesselate_stem_in_world<L: RenderLevel + ?Sized>(t, level, x, y, z, dir: i32, yy1: f32) -> bool;
    pub fn tesselate_ladder_in_world<L: RenderLevel + ?Sized>(...) -> bool;
    pub fn tesselate_row_in_world<L: RenderLevel + ?Sized>(...) -> bool;
    // 顶点级辅助（pub，供 008 分发器与未来调用方复用）
    pub fn tesselate_torch(t, tex: i32, x, y, z, xxa: f32, zza: f32);
    pub fn tesselate_cross_texture(t, tex: i32, x, y, z);
    pub fn tesselate_stem_texture(t, tex: i32, data: i32, h: f32, x, y, z);
    pub fn tesselate_stem_dir_texture(t, tex: i32, data: i32, dir: i32, h: f32, x, y, z);
    pub fn tesselate_row_texture(t, tex: i32, data: i32, x, y, z);

**形状状态外置**：`updateShape` / `getConnectDir` / `yy1` 是 `mc-world` 方块状态，
本卡以参数接收（`dir`、`yy1`），不在渲染层维护——与 002/003 的「纯数据」边界一致。

## 5. 验收标准

1. golden 对拍：火把（5 方向 × 2 亮度）× 十字（tallgrass/非 tallgrass × 3 种子位）
   × 茎（dir<0 / dir≥2 × 2 h）× 梯子（4 面）× 行（2 data），逐位比较全部顶点 6 字段；
2. 变异测试：≥10 个注入缺陷（种子位错、yt 偏移系数、v1 不乘 h、+16 漏加、
   u0/u1 交换条件、梯子面号映射、`y - 1/16` 写成 `y` 等）全部被捕获；
3. `cargo fmt --check` / `cargo clippy -- -D warnings` / `cargo test` 全绿；
4. 无新增未登记 unsafe；progress.md 回填证据。

## 6. 风险与开放问题

- **RISK-1**：火把 16 顶点的绕序极易抄错（四个侧面各不相同），必须逐组对照源。
- **RISK-2**：tallgrass 种子用 `long` 运算，Rust `i64` 溢出行为与 C++ 一致（回绕），
  但 `seed * seed * 42317861` 在 i64 下不会溢出（值域约 2^62 内），需验证。
- **OPEN-Q-1**：`getTexture(0, data)` 的 data 语义（十字/茎用数据选择贴图变体）
  由调用方传入，本卡不解释 data 含义。