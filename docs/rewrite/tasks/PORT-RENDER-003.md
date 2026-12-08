---
id: PORT-RENDER-003
title: 移植 Chunk::rebuild 区块网格构建（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/chunk_mesh.rs
  - crates/mc-render/src/lib.rs
  - crates/mc-render/tests/golden_chunk_mesh.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/render/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-RENDER-003.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/Chunk.h
  - cpp/handheld/src/client/renderer/Chunk.cpp
  - cpp/handheld/src/world/level/tile/Tile.cpp
  - cpp/handheld/src/world/level/tile/LeafTile.h
  - cpp/handheld/src/world/level/tile/LiquidTile.h
  - cpp/handheld/src/world/level/tile/HalfTransparentTile.h
depends_on: [PORT-RENDER-002]
equivalence: L0
estimate: 2d
---

# PORT-RENDER-003 · Chunk::rebuild 区块网格构建

## 1. 目标

移植**区块网格构建**：遍历区块内所有方块，按渲染层分组，
调用 `TileRenderer` 累积顶点，产出每层的顶点数组。

这是「逐方块渲染」到「逐区块渲染」的组装层，也是 wgpu 后端之前的最后一层纯数据。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `Chunk::rebuild` 的**遍历 + 分层 + 累积**逻辑（`Chunk.cpp:69-185`） | ✅ |
| 三层渲染（OPAQUE / ALPHATEST / BLEND）的调度 | ✅ |
| `doRenderLayer` 动态启用与 `renderNextLayer` 提前退出 | ✅ |
| `t.offset(-x, -y, -z)` 坐标归一化 | ✅ |
| `empty[]` / `_empty` 标志维护 | ✅ |
| `Region`（带 1 格边界的视窗） | ✅ 抽象为 trait |
| `t.begin()` / `t.end()` 的 GPU 部分 | ❌ 由 wgpu 后端负责 |
| `glNewList` / `glTranslatef` / `glScalef` | ❌ GPU 调用 |
| `Culler`（视锥剔除） | ❌ 后续卡 |
| `distanceToSqr` / `squishedDistanceToSqr` | ❌ 排序用，后续卡 |
| `occlusion` 相关 | ❌ 遮挡查询，后续卡 |

## 3. 行为规格（Spec）

### 3.1 三层渲染

```cpp
static const int NumLayers = 3;
const int Tile::RENDERLAYER_OPAQUE    = 0;
const int Tile::RENDERLAYER_ALPHATEST = 1;
const int Tile::RENDERLAYER_BLEND     = 2;
```

初始 `doRenderLayer[3] = {true, false, false}`——**只启用 OPAQUE 层**，
其余层在遍历中遇到时动态启用。

### 3.2 主循环（`Chunk.cpp:102-178`）★ 本卡核心

```cpp
bool doRenderLayer[NumLayers] = {true, false, false};
for (int l = 0; l < NumLayers; l++) {
    if (!doRenderLayer[l]) continue;       // ← 未启用则跳过

    bool renderNextLayer = false;
    bool rendered = false;
    bool started = false;

    for (int y = y0; y < y1; y++)
        for (int z = z0; z < z1; z++)
            for (int x = x0; x < x1; x++) {
                int tileId = region.getTile(x, y, z);
                if (tileId > 0) {
                    if (!started) {
                        started = true;
                        t.begin();
                        t.offset(-this->x, -this->y, -this->z);   // ← 关键
                    }
                    Tile* tile = Tile::tiles[tileId];
                    int renderLayer = tile->getRenderLayer();

                    if (renderLayer > l) {
                        renderNextLayer = true;
                        doRenderLayer[renderLayer] = true;        // ← 动态启用
                    } else if (renderLayer == l) {
                        rendered |= tileRenderer.tesselateInWorld(tile, x, y, z);
                    }
                }
            }

    if (started) {
        t.end(false, -1);
        t.offset(0, 0, 0);                 // ← 复位
    } else {
        rendered = false;
    }
    if (rendered) {
        empty[l] = false;
        _empty = false;
    }
    if (!renderNextLayer) break;           // ← 提前退出
}
```

**六个易错点**：

1. **遍历顺序是 y → z → x**（最外层 y）。这影响顶点顺序，必须一致。
2. **`started` 只置一次**：遇到第一个方块时 `begin()` + `offset()`，
   之后不再调用。**即使该层最终没有渲染任何面**（`rendered == false`），
   `begin` 也已发生，必须 `end()` 平衡。
3. **`renderLayer > l` 与 `renderLayer == l` 是互斥的两个分支**：
   前者只标记「需要下一层」，**不渲染**；后者才渲染。
   `renderLayer < l` 的方块在本层**被完全忽略**。
4. **`doRenderLayer[renderLayer] = true` 在遍历中动态修改**：
   而外层 `for` 循环的 `l` 会继续推进，所以后启用的层能被处理。
5. **`if (!renderNextLayer) break;`**：若本层之后没有更高层，直接退出。
   注意这是**层循环**的 break，不是方块循环。
6. **`t.offset(-x, -y, -z)`** 把顶点从世界坐标平移到区块局部坐标。
   结束必须 `offset(0,0,0)` 复位，否则污染下一个层。

### 3.3 渲染层归属（`getRenderLayer` 覆写）

| 方块 | 返回 |
|---|---|
| 默认（`Tile`） | `OPAQUE` (0) |
| `Bush` / `CactusTile` / `GlassTile` / `LadderTile` / `ReedTile` / `ThinFenceTile` / `TorchTile` / `WebTile` | `ALPHATEST` (1) |
| `HalfTransparentTile` | `BLEND` (2) |
| `LeafTile` | `isSolidRender() ? OPAQUE : ALPHATEST` |
| `LiquidTile` | `material == water ? BLEND : OPAQUE` |
| `StairTile` | 委托给 `base->getRenderLayer()` |
| `BedTile` / `DoorTile` / `TrapDoorTile` | 在 `.cpp` 中定义（需另查） |

本卡把 `getRenderLayer` 抽象为 trait 方法，由调用方提供。

### 3.4 `Region` 视窗

```cpp
int r = 1;
Region region(level, x0 - r, y0 - r, z0 - r, x1 + r, y1 + r, z1 + r);
```

`Region` 是带 1 格边界的只读视窗，让 `TileRenderer` 能查询区块外的邻居
（面剔除需要）。

### 3.5 `empty[]` 与 `_empty`

```cpp
for (int l = 0; l < NumLayers; l++) empty[l] = true;   // 重建前全置 true
_empty = true;
...
if (rendered) { empty[l] = false; _empty = false; }
```

`empty[l] == false` 表示该层有内容。`_empty` 是三层的聚合。

## 4. 映射设计

- `mc_render::chunk_mesh::ChunkMesh`（每层一个 `Vec<Vertex>`）
- `mc_render::chunk_mesh::MeshLayer` enum（Opaque / AlphaTest / Blend）
- `pub trait ChunkLevel`：`get_tile` / `get_data` / `get_render_layer` / `tesselate`
- `pub fn rebuild_chunk(...) -> ChunkMesh`
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 遍历顺序 y → z → x 一致
- [x] 三层调度与动态启用一致
- [x] `renderLayer > l` / `== l` / `< l` 三个分支一致
- [x] `renderNextLayer` 提前退出一致
- [x] `offset` 归一化与复位一致
- [x] `empty[]` / `_empty` 维护一致
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 `Tesselator::instance` | 全局单例 | 每层独立实例 | 消除全局状态 |
| D-2 `glNewList` / VBO | GPU 显示列表 | 只返回顶点数组 | 见 §2 |
| D-3 `Region` | 具体类 | `ChunkLevel` trait | 解耦 |
| D-4 `Tile::tiles[]` 全局表 | 数组索引 | trait 方法 | 不依赖方块实例 |
| D-5 `LevelChunk::touchedSky` | 静态标志副作用 | 省略 | 光照相关，后续卡 |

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
| `cargo test --workspace` | 全绿（golden_chunk_mesh 10 个） |
| `python tools/golden/verify.py` | `OK（files=33, inputs=1, generator=golden@PORT-RENDER-003）` |

**对拍规模**：9 场景 × 4 区块盒 = 36 次 rebuild × 3 层 = **108 行**，
共 **4752 个顶点**逐位比较。

三层调度分布覆盖：

| 场景 | OPAQUE | ALPHATEST | BLEND |
|---|---|---|---|
| `empty` | 空 | 空 | 空 |
| `single` | **有** | 空 | 空 |
| `alpha` | 空 | **有** | 空 |
| `blend` | 空 | 空 | **有** |
| `mixed` | **有** | **有** | **有** |
| `no_opaque` | 空 | **有** | **有** |
| `only_blend` | 空 | 空 | **有** |
| `opaque_alpha` | **有** | **有** | 空 |

### 7.2 变异测试（04 §9 反作弊）

`build/mutate_cmesh.py` 注入 13 个缺陷，**10 个捕获**：

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 遍历顺序改 `x→z→y` | ✅ |
| `renderLayer > l` 也渲染 | ✅ |
| `renderLayer < l` 也渲染 | ✅ |
| 不动态启用高层 | ✅ |
| `started` 时也不 `begin` | ✅ |
| `empty` 恒为 true | ✅ |
| **`rendered` 不累积** | ✅ |
| `offset` 符号反了 | ✅ |
| `all_empty` 不更新 | ✅ |
| 区块边界用闭区间 | ✅ |
| **`offset` 不复位** | ❌ 等价（见 7.3） |
| **不提前退出** | ❌ 等价（见 7.3） |
| **初始启用全部层** | ❌ 近似等价（见 7.3） |

### 7.3 三个未捕获项论证

**（1）`offset` 不复位 — 等价变异**

源用**全局单例** `Tesselator::instance`，层结束后不复位会污染下一层。
本实现每层 `Tesselator::new()`，实例不跨层复用，故不复位无影响。

这是 D-1 差异（消除全局状态）的**直接后果**，属于设计上的等价。

**（2）不提前退出 — 等价变异**

删掉 `if (!renderNextLayer) break;` 后，循环继续检查 layer 1/2，
但此时 `doRenderLayer[1]`/`doRenderLayer[2]` 必为 `false`（否则 `renderNextLayer` 就为 true），
故直接 `continue`，**行为完全相同**。只多跑两次空循环。

**（3）初始启用全部层 — 近似等价**

`{true,true,true}` 与 `{true,false,false}` 的区别：
前者在没有 OPAQUE 方块时也会处理 ALPHATEST 层；后者会 `break` 跳过。
但两层都是空的，**最终网格相同**，只影响性能。

### 7.4 三个关键发现

**1. `started` 与 `rendered` 是两个独立标志**

```cpp
bool started = false;   // 是否已 begin()
bool rendered = false;  // 是否有面被渲染
```

`started` 在遇到**第一个非空气方块**时置位（无论该方块属于哪一层），
之后必须 `end()` 平衡。而 `rendered` 只在**本层实际渲染了面**时为 true。

合并两者会导致：只有 BLEND 层的区块里，OPAQUE 层 `begin` 了但没 `end`，
或者 `empty[0]` 被误判为 false。已由 `blend_only_keeps_opaque_empty` 守护。

**2. `renderLayer < l` 的方块被静默忽略，且不触发 `renderNextLayer`**

```cpp
if (renderLayer > l) { renderNextLayer = true; doRenderLayer[renderLayer] = true; }
else if (renderLayer == l) { rendered |= tesselate(...); }
// renderLayer < l：什么也不做
```

写成 `renderLayer != l` 会让低层方块在高层的遍历里被重复渲染。

**3. 遍历顺序 y → z → x 是顶点排列的唯一决定因素**

```cpp
for (int y = y0; y < y1; y++)
    for (int z = z0; z < z1; z++)
        for (int x = x0; x < x1; x++)
```

改成 `x → z → y` 会让**顶点在缓冲区中的顺序全乱**，
但三角形集合完全相同 ⇒ **渲染结果视觉上一模一样**。

这是本卡最隐蔽的坑：只有逐位对拍能发现，任何视觉检查都无效。

### 7.5 一个测试基础设施问题

`field()` 解析器用 `find([',', '}'])` 截断值，但 `box` 字段的值形如
`"0,0,0,16,16,16"` —— **内部含逗号**，导致只取到 `"0"`，
后续 `parts[1]` 越界 panic。

修正：解析器先判断值是否以 `"` 开头，若是则找配对引号，否则才按逗号截断。

**教训**：golden 解析器必须区分「带引号字符串值」与「裸数字值」，
不能统一用分隔符截断。

## 8. 风险与开放问题

- **RISK-1**：遍历顺序 **y → z → x** 决定顶点在缓冲区中的排列。
  写成 x → z → y 会让顶点顺序全乱，但**渲染结果视觉上完全相同**
  （三角形集合相同），只有逐位对拍能发现。
- **RISK-2**：`started` 与 `rendered` 是**两个独立标志**。
  `started` 表示「已 begin」，`rendered` 表示「有面被渲染」。
  合并成一个会导致 `begin`/`end` 不平衡或 `empty` 误判。
- **RISK-3**：`renderLayer < l` 的方块在本层被忽略，**但不会**触发
  `renderNextLayer`。若误写成 `renderLayer != l`，会重复渲染。
- **OPEN-Q-1**：`BedTile` / `DoorTile` / `TrapDoorTile` 的 `getRenderLayer`
  在 `.cpp` 中定义，本卡未逐一读取（不影响本卡逻辑，只影响 golden 场景设计）。
