---
id: PORT-RENDER-006
title: 移植仙人掌/栅栏/栅栏门渲染（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/tile_renderer.rs
  - crates/mc-render/src/lib.rs
  - crates/mc-render/tests/golden_special_b.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/render/special_shapes_b.json
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-RENDER-006.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
  - cpp/handheld/src/world/level/tile/FenceTile.h
  - cpp/handheld/src/world/level/tile/FenceGateTile.h
  - cpp/handheld/src/world/Direction.h
  - cpp/handheld/src/world/Facing.h
depends_on: [PORT-RENDER-002, PORT-RENDER-004]
equivalence: L0
estimate: 1.5d
---

# PORT-RENDER-006 · 仙人掌/栅栏/栅栏门

## 1. 目标

移植三个**由方块状态驱动分段**的形状：仙人掌（六面内缩）、栅栏（四向连接分段）、
栅栏门（开关 × 方向分段）。三者都复用 002 的 `renderFace*`，本卡负责形状计算与分段调度。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `tesselateCactusInWorld`（`TileRenderer.cpp:1088-1195`） | ✅ |
| `tesselateFenceInWorld`（`:1197-1250`） | ✅ |
| `tesselateFenceGateInWorld`（`:1252-1445`） | ✅ |
| `FenceTile::connectsTo`（`FenceTile.h:102-114`） | ✅（纯函数实现） |
| `FenceGateTile::isOpen/getDirection`（`FenceGateTile.h:89-95`） | ✅（位运算） |
| 水/楼梯/门/床/薄栅栏 | ❌ 后续卡 |

## 3. 行为规格（Spec）

### 3.1 仙人掌（`:1088-1195`）

与普通方块相同的六面亮度逻辑（系数 0.5/1.0/0.8/0.6、UP 双条件、中心亮度替换），
**区别在两个**：

1. **内缩 1/16**：侧面渲染前 `t.addOffset(0,0,s)`（NORTH +z、SOUTH -z、
   WEST +x、EAST -x，s = 1/16），渲染后复位（`:1152-1154, 1164-1166, 1176-1178, 1188-1190`）；
2. **颜色来自 `getColor`**：`col = getColor(x,y,z)`，r/g/b = 各字节/255，
   六面颜色 `r10*br...` 等由 r/g/b 乘系数（`:1089-1118`）。

**易错点**：DOWN/UP 面**不内缩**；内缩方向与面朝向的符号（NORTH 面 +z、EAST 面 -x）
必须与源一致，否则仙人掌会穿模或缩进错误方向。

### 3.2 栅栏（`:1197-1250`）★

```
bool changed = true;
float a = 6/16, b = 10/16;
setShape(a, 0, a, b, 1, b);                 // 第一段：四角立柱主体
tesselateBlockInWorld(...);

l/r/u/d = connectsTo(x±1/z±1);
vertical = l || r;  horizontal = u || d;
if (!vertical && !horizontal) vertical = true;   // ★ 孤立栅栏默认竖向

h0 = 12/16, h1 = 15/16;
x0 = l ? 0 : a;  x1 = r ? 1 : b;  z0 = u ? 0 : a;  z1 = d ? 1 : b;
// 第二段（上横档）与第三段（下横档，h0=6/16, h1=9/16）
if (vertical)   setShape(x0, h0, a, x1, h1, b);   // 纵向连接杆
if (horizontal) setShape(a, h0, z0, b, h1, z1);   // 横向连接杆
...（下横档同样双分支）
setShape(0, 0, 0, 1, 1, 1);                  // 复位
```

**易错点**：
1. **三段式**：主体（0..1 满高）+ 上横档（12/16..15/16）+ 下横档（6/16..9/16）；
2. 每段都调用完整的 `tesselateBlockInWorld`（含面剔除与亮度），**不是**直接画顶点；
3. 孤立栅栏（四向无连接）强制 `vertical = true`——只有竖杆没有横档；
4. 段间形状不重置 `xx0..zz1` 以外状态，每段独立 `setShape`。

### 3.3 栅栏门（`:1252-1445`）★

```
data = getData(x,y,z);
isOpen = FenceGateTile::isOpen(data);      // (data & 4) != 0
direction = FenceGateTile::getDirection(data);  // data & 3
h00=6/16, h01=9/16, h10=12/16, h11=15/16, h20=5/16, h21=16/16;

// 边柱（EAST/WEST 方向：z=0..2 与 z=14..16 两根；NORTH/SOUTH 方向：x=0..2 与 x=14..16 两根）
// 边柱形状：x 或 z 方向 7/16..9/16 宽，h20..h21 满高

if (!isOpen) {
    // EAST/WEST：中央 4 块（z 6/16..14/16 分四段，含 h00/h01/h10/h11 组合）
    // NORTH/SOUTH：中央 4 块（x 方向分四段）
}
setShape(0,0,0,1,1,1);  // 复位
```

**易错点**：
1. **边柱与中央板分开**：边柱永远渲染（2 块），中央板仅 `!isOpen` 时渲染（4 块）；
2. 中央板按方向分 4 段（各段高度组合 h00/h01/h10/h11 不同，形成门板纹理）；
3. 方向常量：`Direction::SOUTH=0, WEST=1, NORTH=2, EAST=3`（`Direction.h:10-13`）；
4. 每段仍是 `tesselateBlockInWorld`，段间不重置形状。

## 4. 接口设计

```
// FenceTile::connectsTo（FenceTile.h:102-114）——纯函数
pub fn fence_connects_to<L: RenderLevel + ?Sized>(
    level: &L, x: i32, y: i32, z: i32, self_id: i32, fence_gate_id: i32,
) -> bool {
    let tile = level.get_tile(x, y, z);
    if tile == self_id || tile == fence_gate_id { return true; }
    // 固体且 cube-shaped 且非 vegetable 的方块可连接
    level.can_fence_connect(tile)
}

pub fn tesselate_cactus_in_world<L: RenderLevel + ?Sized>(t, level, x, y, z, r, g, b, no_culling) -> bool;
pub fn tesselate_fence_in_world<L: RenderLevel + ?Sized>(t, level, x, y, z, tex_faces, no_culling) -> bool;
pub fn tesselate_fence_gate_in_world<L: RenderLevel + ?Sized>(t, level, x, y, z, tex_faces, no_culling) -> bool;
```

**RenderLevel 扩展**（004 已加 `get_data/get_color/light_emission`，本卡再加）：
- `fn get_tile(&self, x, y, z) -> i32`（栅栏连接判断需要）；
- `fn can_fence_connect(&self, tile_id: i32) -> bool`（封装「固体 + cube-shaped + 非 vegetable」）。

**形状状态外置**：栅栏的 `connectsTo` 四向结果由调用方经 `get_tile/can_fence_connect` 计算，
本卡不维护方块状态。栅栏门的 `isOpen/direction` 由 `get_data` 位运算得出，本卡内计算。

## 5. 验收标准

1. golden 对拍：
   - 仙人掌：6 面剔除组合 × 2 颜色 × 2 亮度，逐位比较；
   - 栅栏：连接组合（无/单/双/四向 × 竖横）× 2 亮度，逐位比较（含孤立栅栏默认竖向）；
   - 栅栏门：isOpen × 4 方向 × 2 亮度，逐位比较（含边柱与中央板段数）；
2. 变异测试：≥12 个注入缺陷（内缩符号反、孤立栅栏默认方向漏、横档高度错、
   边柱段漏、isOpen 位错、方向常量错位、连接判断漏 vegetable 排除）全部捕获；
3. `cargo fmt --check` / `cargo clippy -- -D warnings` / `cargo test` 全绿；
4. 无新增未登记 unsafe；progress.md 回填证据。

## 6. 风险与开放问题

- **RISK-1**：栅栏门中央板的 4 段高度组合（h00/h01/h10/h11）在不同方向下排布不同，
  必须逐段对照源（`:1292-1440`），变异测试覆盖 4 方向。
- **RISK-2**：`can_fence_connect` 依赖材质表语义（固体/cube-shaped/vegetable），
  渲染层只做布尔转发，具体材质判定由调用方（mc-world）实现——避免渲染层耦合材质表。
- **OPEN-Q-1**：栅栏连接是否考虑栅栏门（`tile == fenceGate->id`）已按源实现；
  未来若栅栏门 id 表变化，需同步本卡测试夹具。