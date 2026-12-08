---
id: PORT-RENDER-002
title: 移植 TileRenderer 方块面剔除与 UV 计算（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/tile_renderer.rs
  - crates/mc-render/src/lib.rs
  - crates/mc-render/tests/golden_tile_renderer.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/render/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-RENDER-002.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.h
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
  - cpp/handheld/src/world/Facing.h
depends_on: [PORT-RENDER-001]
equivalence: L0
estimate: 2d
---

# PORT-RENDER-002 · TileRenderer 方块面剔除与 UV

## 1. 目标

移植**普通方块**（`SHAPE_BLOCK`）的网格构建：六个面的剔除判定、
UV 计算、亮度着色、顶点输出。

这是 `ChunkMesh` 的直接前置：区块网格 = 对每个方块调用一次本模块。

## 2. 范围边界（严格）

`TileRenderer.cpp` 共 **2811 行**，必须拆分。本卡只做「普通方块」路径：

| 项 | 本卡 | 后续卡 |
|---|---|---|
| `tesselateBlockInWorld`（`TileRenderer.cpp:44-129`） | ✅ | |
| `renderFaceDown/Up/North/South/West/East`（`:1743-2032`） | ✅ | |
| `tesselateInWorld` 的 `SHAPE_BLOCK` 分派（`:143-144`） | ✅ | |
| 环境光遮蔽（`tesselateBlockInWorldWithAmbienceOcclusion`） | ❌ | PORT-RENDER-003 |
| `SHAPE_WATER`（`tesselateWaterInWorld`） | ❌ | PORT-RENDER-004 |
| `SHAPE_CROSS_TEXTURE` / `SHAPE_STEM` / `SHAPE_ROWS` | ❌ | PORT-RENDER-005 |
| `SHAPE_TORCH` / `SHAPE_LADDER` / `SHAPE_DOOR` | ❌ | PORT-RENDER-006 |
| `SHAPE_STAIRS` / `SHAPE_FENCE` / `SHAPE_THIN_FENCE` / `SHAPE_FENCE_GATE` | ❌ | PORT-RENDER-007 |
| `SHAPE_CACTUS` / `SHAPE_BED` | ❌ | PORT-RENDER-008 |
| GUI 渲染（`renderGuiTile`） | ❌ | 后续 |

**只做非 AO 路径**（`applyAmbienceOcclusion == false`）。AO 路径需要 32 个
`ll*` 亮度采样字段，复杂度足以独立成卡。

## 3. 行为规格（Spec）

### 3.1 六个面的剔除与亮度（`TileRenderer.cpp:44-129`）

```cpp
bool tesselateBlockInWorld(Tile* tt, int x, int y, int z, float r, float g, float b) {
    applyAmbienceOcclusion = false;
    float xf = x, yf = y, zf = z;
    Tesselator& t = Tesselator::instance;

    bool changed = false;
    float c10 = 0.5f, c11 = 1, c2 = 0.8f, c3 = 0.6f;

    if (tt == Tile::grass) r = g = b = 1.0f;   // ← 草方块强制白色

    float centerBrightness = tt->getBrightness(level, x, y, z);

    // DOWN
    if (noCulling || tt->shouldRenderFace(level, x, y-1, z, Facing::DOWN)) {
        float br = tt->getBrightness(level, x, y-1, z);
        t.color(r10*br, g10*br, b10*br);
        renderFaceDown(tt, xf, yf, zf, tt->getTexture(level, x, y, z, 0));
        changed = true;
    }
    // UP: 若 yy1 != 1 且非液体 ⇒ br = centerBrightness
    // NORTH: 若 zz0 > 0 ⇒ br = centerBrightness
    // SOUTH: 若 zz1 < 1 ⇒ br = centerBrightness
    // WEST:  若 xx0 > 0 ⇒ br = centerBrightness
    // EAST:  若 xx1 < 1 ⇒ br = centerBrightness
    return changed;
}
```

**方向亮度系数**（源 `:54-57`）：

| 面 | 系数 | 变量 |
|---|---|---|
| DOWN | 0.5 | `c10` |
| UP | 1.0 | `c11` |
| NORTH / SOUTH | 0.8 | `c2` |
| WEST / EAST | 0.6 | `c3` |

**六个面的「中心亮度替换」条件**（易错）：

| 面 | 条件 | 说明 |
|---|---|---|
| DOWN | 无 | 始终用邻居亮度 |
| UP | `yy1 != 1 && !material->isLiquid()` | 半砖等非满高方块用中心亮度 |
| NORTH | `zz0 > 0` | |
| SOUTH | `zz1 < 1` | |
| WEST | `xx0 > 0` | |
| EAST | `xx1 < 1` | |

**注意 UP 面是双条件**（`yy1 != 1` **且** 非液体），其余五面是单条件。

### 3.2 UV 计算（以 `renderFaceDown` 为例，`:1743-1786`）

```cpp
if (fixedTexture >= 0) tex = fixedTexture;
int xt = (tex & 0xf) << 4;
int yt = tex & 0xf0;

float u0 = (xt + tt->xx0 * 16) / 256.0f;
float u1 = (xt + tt->xx1 * 16 - 0.01f) / 256.0f;
float v0 = (yt + tt->zz0 * 16) / 256.0f;
float v1 = (yt + tt->zz1 * 16 - 0.01f) / 256.0f;

// 越界回退到整格（用 15.99 而非 16）
if (tt->xx0 < 0 || tt->xx1 > 1) {
    u0 = (xt + 0 * 15.99f) / 256.0f;
    u1 = (xt + 1 * 15.99f) / 256.0f;
}
if (tt->zz0 < 0 || tt->zz1 > 1) {
    v0 = (yt + 0 * 15.99f) / 256.0f;
    v1 = (yt + 1 * 15.99f) / 256.0f;
}
```

**四个易错点**：

1. **`tex & 0xf` 是图集内的 x 索引，`tex & 0xf0` 是 y 索引**（不是移位后）。
   `xt = (tex & 0xf) << 4` 换算成像素偏移。
2. **`- 0.01f` 防渗色**：`u1`/`v1` 减 0.01 像素，避免采样到相邻贴图。
3. **越界用 `15.99f` 而非 `16`**：整格宽度留 0.01 缝隙。
4. **越界回退是整对替换**：`u0`/`u1` 同时改，不是只改一侧。

### 3.3 六个面的顶点顺序

```cpp
// DOWN（y0 = y + yy0）
t.vertexUV(x0, y0, z1, u0, v1);
t.vertexUV(x0, y0, z0, u0, v0);
t.vertexUV(x1, y0, z0, u1, v0);
t.vertexUV(x1, y0, z1, u1, v1);

// UP（y1 = y + yy1）
t.vertexUV(x1, y1, z1, u1, v1);
t.vertexUV(x1, y1, z0, u1, v0);
t.vertexUV(x0, y1, z0, u0, v0);
t.vertexUV(x0, y1, z1, u0, v1);
```

DOWN 与 UP 的绕序**相反**（一个顺时针一个逆时针），保证法线朝外。

### 3.4 `getRenderShape` 分派（`:138-170`）

本卡只处理 `SHAPE_BLOCK`，其余形状返回「未处理」（调用方跳过）。

## 4. 映射设计

- `mc_render::tile_renderer::BlockFace` enum（6 个面）
- `mc_render::tile_renderer::FaceParams`（形状 xx0..zz1 + 亮度 + 颜色）
- `pub trait RenderLevel`：`get_brightness` / `should_render_face` / `get_texture`
- `pub fn render_face(tess, face, params, tex, fixed_texture)`
- `pub fn tesselate_block_in_world(tess, level, params, x, y, z, r, g, b, no_culling) -> bool`
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 六个面的剔除判定与源一致
- [x] 六个面的亮度系数（0.5 / 1.0 / 0.8 / 0.6）一致
- [x] 六个面的「中心亮度替换」条件一致（含 UP 的双条件）
- [x] UV 的 `xt/yt` 解包、`-0.01f`、越界 `15.99f` 回退一致
- [x] 六个面的顶点顺序与 UV 绑定一致
- [x] 草方块强制 `r=g=b=1`
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 `Tesselator::instance` 单例 | 全局可变 | 作为 `&mut Tesselator` 参数 | 消除全局状态 |
| D-2 `fixedTexture` 成员 | 类字段，调用前后修改 | 作为参数传入 | 纯函数化 |
| D-3 `Tile::grass` 指针比较 | `tt == Tile::grass` | `is_grass: bool` 参数 | 不依赖方块实例 |
| D-4 `applyAmbienceOcclusion` | 成员标志 | 本卡固定 `false` | AO 留 PORT-RENDER-003 |
| D-5 `level` 指针 | `LevelSource*` | `&impl RenderLevel` | 类型安全 |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-render
python tools/golden/verify.py
```

### 7.1 实测结果（2026-12-08）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test --workspace` | 全绿（golden_tile_renderer 9 个） |
| `python tools/golden/verify.py` | `OK（files=32, inputs=1, generator=golden@PORT-RENDER-002）` |

**对拍规模**：5 形状 × 5 剔除 × 3 亮度 × 5 颜色 × 2 贴图 × 1 坐标 = **750 组**，
共 **13,500 个顶点**逐位比较（x/y/z/u/v/color 六字段）。

顶点数分布：`{36: 300, 24: 150, 6: 150, 0: 150}`——
36 = 六面全渲染，24 = 四面，6 = 单面，0 = 全剔除。

> 注：6 面 × 4 输入顶点 = 24 个输入，经 `Tesselator` 四边形展开成 36 个输出顶点。
> 我最初把预期写成 24，被测试抓出——这正说明两个模块的耦合必须在测试中体现。

### 7.2 变异测试（04 §9 反作弊）

`build/mutate_trel.py` 注入 19 个缺陷，**19 个全部被捕获（100%）**：

| 注入的缺陷 | 是否被捕获 |
|---|---|
| DOWN 系数 0.5 → 0.6 | ✅ |
| UP 系数 1.0 → 0.8 | ✅ |
| N/S 系数 0.8 → 0.6 | ✅ |
| W/E 系数 0.6 → 0.8 | ✅ |
| 草方块不强白 | ✅ |
| UP 去掉非液体条件 | ✅ |
| UP 去掉 `yy1 != 1` 条件 | ✅ |
| NORTH `zz0 > 0` 反了 | ✅ |
| SOUTH `zz1 < 1` 反了 | ✅ |
| WEST `xx0 > 0` 反了 | ✅ |
| EAST `xx1 < 1` 反了 | ✅ |
| UV 去掉 `-0.01f` 防渗色 | ✅ |
| UV 越界回退用 16.0 而非 15.99 | ✅ |
| UV `xt` 不解包（不 `<< 4`） | ✅ |
| UV `yt` 用 `0xf` 而非 `0xf0` | ✅ |
| UP 与 DOWN 绕序相同 | ✅ |
| `fixed_texture` 不生效 | ✅ |
| 侧面 v 不反转 | ✅ |
| `no_culling` 失效 | ✅ |

### 7.3 一个被变异测试抓出的用例缺陷

「WEST `xx0 > 0` 反了」最初 **MISSED**。原因：

我的 golden 形状里有 `full`（`xx0 = 0`）与 `lower_half`/`upper_half`（`xx0 = 0`），
这些形状下 `xx0 > 0` 与 `xx0 < 0` **都为假**，两条分支行为相同，无法区分。

修正：补 `side_face_replacement_conditions` 用例，用**收窄**形状
`FaceParams::new(0.25, 0.0, 0.25, 0.75, 1.0, 0.75)`（`xx0 = 0.25 > 0`），
并同时覆盖四个侧面的条件与满格对照组。

**教训**：变异测试的「MISSED」不一定是等价变异，也可能是**测试输入空间有洞**。
必须先检查「这个变异的触发条件在现有输入里是否可达」，再判定等价性。

### 7.4 三个关键发现

**1. UP 面的亮度替换是唯一的双条件**

```cpp
if (tt->yy1 != 1 && !tt->material->isLiquid()) br = centerBrightness;   // UP
if (tt->zz0 > 0) br = centerBrightness;                                  // NORTH
if (tt->zz1 < 1) br = centerBrightness;                                  // SOUTH
if (tt->xx0 > 0) br = centerBrightness;                                  // WEST
if (tt->xx1 < 1) br = centerBrightness;                                  // EAST
// DOWN 无此逻辑
```

UP 需要同时满足「非满高」**且**「非液体」。写统一逻辑会错。
已由 `up_face_replacement_is_double_condition` 三分支用例守护。

**2. 中心亮度替换后仍要乘面系数**

```cpp
t.color(r11 * br, g11 * br, b11 * br);   // r11 = c11 * r = 1.0 * r
```

`br` 被替换为 `centerBrightness` 后，**仍要乘该面的系数**（0.5/1.0/0.8/0.6）。
我在写单测时两次漏乘（WEST 预期 1.0 实际 0.6、NORTH 预期 0.2 实际 0.16），
都是测试预期错误而非实现错误。

**3. 上下两面用 Z 作 V 轴，四个侧面用 Y 且反转**

| 面 | U 轴 | V 轴 |
|---|---|---|
| DOWN / UP | `xx` | `zz`（不反转） |
| NORTH / SOUTH | `xx` | `16 - yy*16`（**反转**） |
| WEST / EAST | `zz` | `16 - yy*16`（**反转**） |

侧面反转是为了让贴图在竖直方向上不倒置。写同向会让所有侧面贴图上下颠倒。

### 7.5 一个 C++ 复刻侧的错误（已修正）

我最初在复刻里写 `trUV_ZY(texBase + face_index, ...)`，模拟「每个面用不同贴图」。
但源的 `tt->getTexture(level, x, y, z, face)` 对**满格普通方块**返回同一个 tex，
并不会 `+ face`。这个错误导致第 6 个顶点（UP 面首个顶点）的 `u` 值不符。

修正为六面统一用 `texBase`，模拟「贴图由调用方按方块类型决定」。

## 8. 风险与开放问题

- **RISK-1**：UP 面的亮度替换是**双条件**（`yy1 != 1` **且** 非液体），
  其余五面是单条件。写成统一逻辑会错。
- **RISK-2**：UV 越界回退用 `15.99f` 而非 `16.0f`。差 0.01 像素，
  但会导致贴图接缝处采样到相邻格。
- **RISK-3**：DOWN 与 UP 的顶点绕序相反。写同向会导致一个面被背面剔除。
- **OPEN-Q-1**：源的 `tt->getTexture(level, x, y, z, face)` 依赖方块类型
  （如草方块顶面/侧面用不同贴图）。本卡把 `tex` 作为**输入参数**，
  由调用方（未来的 `ChunkMesh`）提供。
- **OPEN-Q-2**：`getBrightness` 依赖光照系统（当前 `mc-world` 未实现）。
  本卡把它抽象为 `RenderLevel` trait 方法，测试时用固定值。
