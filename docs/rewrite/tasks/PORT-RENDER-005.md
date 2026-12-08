---
id: PORT-RENDER-005
title: 移植水方块渲染：tesselateWaterInWorld + getWaterHeight（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/tile_renderer.rs
  - crates/mc-render/src/lib.rs
  - crates/mc-render/tests/golden_water.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/render/water.json
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-RENDER-005.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
  - cpp/handheld/src/world/level/tile/LiquidTile.h
  - cpp/handheld/src/world/level/tile/Tile.h
depends_on: [PORT-RENDER-002, PORT-RENDER-004]
equivalence: L0
estimate: 1.5d
---

# PORT-RENDER-005 · 水方块渲染

## 1. 目标

移植 `tesselateWaterInWorld`（`TileRenderer.cpp:510-654`）与
`getWaterHeight`（`:656-682`）。水是 BLEND 层（`LiquidTile::getRenderLayer`），
有独立的顶面波纹贴图与四角高度，是「视觉差异最大」的特殊形状之一。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `tesselateWaterInWorld` 全部顶点逻辑（`:510-654`） | ✅ |
| `getWaterHeight`（`:656-682`） | ✅（作为纯函数实现） |
| `LiquidTile::getHeight(d)`（`LiquidTile.h:16-21`） | ✅（`d >= 8 → 0; (d+1)/9.0f`） |
| 水流动 `getFlow` / `getSlopeAngle`（`LiquidTile.h:185-229, 117-123`） | ⚠️ 见下 |
| 液体更新 `updateLiquid` / tick | ❌ mc-world 后续卡 |

**水流决策**：`getSlopeAngle` 依赖 `getFlow`（邻居深度 + `blocksMotion` + 归一化），
属世界逻辑。本卡把 **4 个角高度 `h0..h3` 与坡角 `angle` 作为输入参数**传入
`tesselate_water_in_world`，渲染层只负责顶点生成——与 002/003 的输入参数化模式一致。
`getWaterHeight` 本身是纯函数（只查材质与 data），在本卡实现并单独对拍。

## 3. 行为规格（Spec）

### 3.1 面剔除（`:514-523`）

    bool up   = shouldRenderFace(x, y + 1, z, 1);   // UP
    bool down = shouldRenderFace(x, y - 1, z, 0);   // DOWN
    dirs[0] = shouldRenderFace(x, y, z - 1, 2);     // NORTH
    dirs[1] = shouldRenderFace(x, y, z + 1, 3);     // SOUTH
    dirs[2] = shouldRenderFace(x - 1, y, z, 4);     // WEST
    dirs[3] = shouldRenderFace(x + 1, y, z, 5);     // EAST
    if (!up && !down && !dirs[0..3]) return false;  // ★ 全不渲染 → false

**易错点**：`noCulling` 时所有面强制渲染，但仍返回 `changed`。

### 3.2 顶面（UP，`:543-570`）★

    int tex = getTexture(1, data);               // 顶面贴图
    float angle = getSlopeAngle(x, y, z, m);
    if (angle > -999) tex = getTexture(2, data); // 有坡度 → 换波浪贴图
    // 中心格 UV：
    uc = (xt + 0.5f * 16) / 256.0f;  vc = (yt + 0.5f * 16) / 256.0f;
    if (angle < -999) angle = 0;                // 无水流 → 角归零
    else { uc = (xt + 1 * 16)/256; vc = (yt + 1 * 16)/256; }  // 有水流 → 下一格
    float s = (sin(angle) * 8) / 256.5f;        // ★ 分母 256.5 不是 256
    float c = (cos(angle) * 8) / 256.5f;
    // 4 顶点，四角高度 h0..h3，UV 带 ±s/±c 扰动
    vertexUV(x+0, y+h0, z+0, uc - c - s, vc - c + s);
    vertexUV(x+0, y+h1, z+1, uc - c + s, vc + c + s);
    vertexUV(x+1, y+h2, z+1, uc + c + s, vc + c - s);
    vertexUV(x+1, y+h3, z+0, uc + c - s, vc - c - s);

**易错点**：
1. `sin/cos` 用 `Mth::sin/Mth::cos`（查表实现，PORT-CORE-002 已对拍）；
2. `256.5f` 是为消除大海洋 fp 抖动的刻意设计，**不能改成 256**；
3. `angle > -999` 与 `angle < -999` 是两个独立判断（先选贴图，再归一角度）。

### 3.3 底面（DOWN，`:572-577`）

    float br = getBrightness(x, y - 1, z);
    t.color(c10 * br, c10 * br, c10 * br);      // 系数 0.5
    renderFaceDown(tt, x, y, z, getTexture(0));  // 复用 002 的 render_face_down

### 3.4 四个侧面（`:579-646`）★

循环 `face = 0..4`，邻居坐标：face0→z-1、face1→z+1、face2→x-1、face3→x+1。
贴图 `getTexture(face + 2, data)`（face 0..3 → 贴图索引 2..5）。

**每面的高度/坐标映射**（决定四角高度组合，极易错）：

| face | hh0 | hh1 | x0 | x1 | z0 | z1 |
|---|---|---|---|---|---|---|
| 0 (NORTH) | h0 | h3 | x | x+1 | z | z |
| 1 (SOUTH) | h2 | h1 | x+1 | x | z+1 | z+1 |
| 2 (WEST) | h1 | h0 | x | x | z+1 | z |
| 3 (EAST) | h3 | h2 | x+1 | x+1 | z | z+1 |

UV（`:628-633`）：

    u0  = (xTex + 0 * 16) / 256.0f;
    u1  = (xTex + 1 * 16 - 0.01f) / 256.0f;       // ★ -0.01 防渗色
    v01 = (yTex + (1 - hh0) * 16) / 256.0f;       // ★ (1 - h) 反转
    v02 = (yTex + (1 - hh1) * 16) / 256.0f;
    v1  = (yTex + 1 * 16 - 0.01f) / 256.0f;

亮度：`br = getBrightness(xt, yt, zt)`（**邻居坐标**），`face < 2 → br *= 0.8`，
`face >= 2 → br *= 0.6`（`:635-637`）。顶点（`:641-644`）：

    vertexUV(x0, yf + hh0, z0, u0, v01);
    vertexUV(x1, yf + hh1, z1, u1, v02);
    vertexUV(x1, yf + 0,   z1, u1, v1);
    vertexUV(x0, yf + 0,   z0, u0, v1);

### 3.5 getWaterHeight（`:656-682`）

    for i in 0..4:
        xx = x - (i & 1);  zz = z - ((i >> 1) & 1);   // 四个角
        if getMaterial(xx, y+1, zz) == m: return 1;   // 顶格是水 → 满高
        tm = getMaterial(xx, y, zz);
        if tm == m:
            d = getData(xx, y, zz);
            if d >= 8 || d == 0: h += getHeight(d) * 10; count += 10;   // ★ ×10
            h += getHeight(d); count++;
        else if !tm->isSolid(): h += 1; count++;
    return 1 - h / count;

**易错点**：
1. `d >= 8 || d == 0` 时**额外**加一份 `getHeight(d)*10`（深度 0 与满深都算 10 份）；
2. 循环角顺序（源 `xx = x - (i & 1); zz = z - ((i >> 1) & 1)`）：
   `(x,z), (x-1,z), (x,z-1), (x-1,z-1)`——x 方向取 **x 与 x-1**（非 x+1）；
3. `getHeight(d)`：`if (d >= 8) d = 0; return (d + 1) / 9.0f`。

## 4. 接口设计

    pub fn tesselate_water_in_world<L: RenderLevel + ?Sized>(
        t: &mut Tesselator,
        level: &L,
        x: i32, y: i32, z: i32,
        h: [f32; 4],          // h0..h3 四角高度（调用方经 getWaterHeight 计算）
        angle: f32,           // 坡角（-1000 表示无水流，调用方经 getSlopeAngle 计算）
        tex_up: i32,         // getTexture(1, data)
        tex_up_slope: i32,   // getTexture(2, data)
        tex_side: [i32; 4],  // getTexture(face + 2, data)
    ) -> bool;

    pub fn get_water_height<L: RenderLevel + ?Sized>(level: &L, x: i32, y: i32, z: i32, is_water: bool) -> f32;
    pub fn liquid_get_height(d: i32) -> f32;   // LiquidTile::getHeight

**材质抽象**：`getWaterHeight` 需要「材质相等 / `isSolid`」判断。本卡在
`RenderLevel` 上新增 `fn get_material_kind(&self, x, y, z) -> MaterialKind`
（枚举：Water / Lava / Solid / NonSolid），由调用方实现——避免渲染层依赖 mc-world 材质表。

## 5. 验收标准

1. golden 对拍：顶面（有/无坡度 × 2 贴图）× 四角高度组合（平/斜/满）×
   侧面剔除组合（全渲染/单面/双面）× 2 亮度，逐位比较全部顶点；
2. `getWaterHeight` 单测：4 角材质/深度组合（含 `d==0`、`d>=8`、非固体邻居）
   逐位比较浮点；`liquid_get_height` 8 个 data 值全覆盖；
3. 变异测试：≥10 个注入缺陷（256.5→256、-0.01 漏、`(1-h)` 反转漏、
   高度映射表错位、×10 漏、角顺序错、贴图索引 face+2 错）全部捕获；
4. `cargo fmt --check` / `cargo clippy -- -D warnings` / `cargo test` 全绿；
5. 无新增未登记 unsafe；progress.md 回填证据。

## 6. 风险与开放问题

- **RISK-1**：四角高度映射表（3.4）是本卡最易错处，变异测试必须覆盖 4 个 face 的每种组合。
- **RISK-2**：`angle` 输入若调用方传入非 `-1000` 的任意值，`sin/cos` 用 Mth 查表，
  精度与 C++ 逐位一致（Mth 已对拍），但 `256.5f` 除法必须保持 f32 顺序。
- **OPEN-Q-1**：`getSlopeAngle` 的完整移植（含 `getFlow` 的邻居深度与 `blocksMotion`
  判断）属于世界逻辑，待 mc-world 液体卡立项；本卡只消费其输出。