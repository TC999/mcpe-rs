---
id: PORT-WORLD-007
title: 移植 Material 体系与 Tile 方块属性表（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/material.rs
  - crates/mc-world/src/tile.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_tile.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/tile/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-007.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/material/Material.h
  - cpp/handheld/src/world/level/material/Material.cpp
  - cpp/handheld/src/world/level/material/GasMaterial.h
  - cpp/handheld/src/world/level/material/LiquidMaterial.h
  - cpp/handheld/src/world/level/material/DecorationMaterial.h
  - cpp/handheld/src/world/level/material/WebMaterial.h
  - cpp/handheld/src/world/level/tile/Tile.h
  - cpp/handheld/src/world/level/tile/Tile.cpp
depends_on: [PORT-WORLD-006]
equivalence: L1
estimate: 1.5d
---

# PORT-WORLD-007 · Material 与 Tile 属性表

## 1. 目标

移植方块系统的数据底座：

1. `Material` 体系（27 种材质 + 4 个子类的行为覆写）
2. `Tile` 的静态属性表：`id`/`tex`/`destroySpeed`/`explosionResistance`/`lightBlock`/`lightEmission`/`solid`/`translucent`/`gravity`/`friction`

这是特征装饰（树/矿/洞）的前置：那些 Feature 都要按方块 ID 判断放置条件。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 材质数量 | - | - | 27 种材质，各自布尔标志与源一致 | L1 |
| S-2 GasMaterial | - | - | `isSolid=false`、`blocksLight=false`、`blocksMotion=false`、`replaceable=true` | L1 |
| S-3 LiquidMaterial | - | - | `isLiquid=true`、`isSolid=false`、`blocksMotion=false`、`replaceable=true` | L1 |
| S-4 DecorationMaterial | - | - | `isSolid=false`、`blocksLight=false`、`blocksMotion=false` | L1 |
| S-5 WebMaterial | - | - | `blocksMotion=false`、`isAlwaysDestroyable=false` | L1 |
| S-6 默认 Material | - | - | 全 true，除 `_flammable/_neverBuildable/_replaceable` 为 false | L1 |
| S-7 `init()` 派生 | - | - | `solid[id] = isSolidRender()`；`lightBlock[id] = isSolidRender() ? 255 : 0`；`translucent[id] = !material->blocksLight()` | L1 |
| S-8 `setLightEmission(f)` | - | `f` | `lightEmission[id] = (int)(Level::MAX_BRIGHTNESS * f)` | L1 |
| S-9 方块属性表 | - | 每个 ID | `tex`/`destroySpeed`/`explosionResistance`/`lightEmission`/`lightBlock` 与源一致 | L1 |
| S-10 未使用的 ID | - | - | `tiles[id] == null`（如 19, 23, 25, 27-29, 32-34, 36, 51, 52 …） | L1 |

## 3. 源行为笔记

### Material（`Material.h` 116 行 + `Material.cpp` 99 行）

基类 7 个虚方法：`isLiquid`(false)、`letsWaterThrough`(`!isLiquid && !isSolid`)、
`isSolid`(true)、`blocksLight`(true)、`isSolidBlocking`(`_neverBuildable ? false : blocksMotion()`)、
`isAlwaysDestroyable`(`_isAlwaysDestroyable`)、`blocksMotion`(true)、`isFlammable`、`isReplaceable`。

4 个子类（各自覆写）：
| 子类 | 覆写 |
|---|---|
| `GasMaterial` | 构造调 `replaceable()`；`isSolid=false`、`blocksLight=false`、`blocksMotion=false` |
| `LiquidMaterial` | 构造调 `replaceable()`；`isLiquid=true`、`blocksMotion=false`、`isSolid=false` |
| `DecorationMaterial` | `isSolid=false`、`blocksLight=false`、`blocksMotion=false` |
| `WebMaterial` | 构造调 `notAlwaysDestroyable()`；`blocksMotion=false` |

27 种材质的构造链（`Material.cpp:39-65`）：
```
air       = GasMaterial()
dirt      = Material()
wood      = Material().flammable()
stone     = Material().notAlwaysDestroyable()
metal     = Material().notAlwaysDestroyable()
water     = LiquidMaterial()
lava      = LiquidMaterial()
leaves    = Material().flammable().neverBuildable()
plant     = DecorationMaterial()
replaceable_plant = DecorationMaterial().replaceable().flammable()
sponge    = Material()
cloth     = Material().flammable()
fire      = GasMaterial()
sand      = Material()
decoration= DecorationMaterial()
glass     = Material().neverBuildable()
explosive = Material().flammable().neverBuildable()
coral     = Material()
ice       = Material().neverBuildable()
topSnow   = DecorationMaterial().neverBuildable().notAlwaysDestroyable().replaceable()
snow      = Material().notAlwaysDestroyable()
cactus    = Material().neverBuildable()
clay      = Material()
vegetable = Material()
portal    = Material()
cake      = Material()
web       = WebMaterial()
```

### Tile::init() 派生（`Tile.cpp:381-388`）

```cpp
Tile* Tile::init() {
    Tile::tiles[id] = this;
    setShape(xx0, yy0, zz0, xx1, yy1, zz1);
    solid[id] = isSolidRender();
    lightBlock[id] = isSolidRender() ? 255 : 0;
    translucent[id] = !material->blocksLight();
    return this;
}
```

**注意**：`lightBlock` 被 `init()` 覆盖为 `isSolidRender() ? 255 : 0`，
但随后 `setLightBlock(i)` 可能再覆盖它（如 water 的 `setLightBlock(3)`）。
链式调用顺序是 `->init()->setDestroyTime(...)->setLightBlock(3)`，故**后者生效**。

### isSolidRender()（`Tile.cpp:567`）

需要读源码确认（本卡必须查清，不能猜）。

## 4. 映射设计

- `Material` → `struct Material { flags..., kind: MaterialKind }` + 方法按 `kind` 分支
  （或 trait；但 27 个实例只需 4 种行为，用 enum 更简洁）
- `Tile` → `struct TileDef { id, tex, destroy_speed, explosion_resistance, light_block, light_emission, solid, translucent, gravity, friction, material }`
- 静态表 → `static TILES: [Option<TileDef>; NUM_BLOCK_TYPES]`
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 27 种材质的 8 个布尔/虚方法结果与 C++ 一致
- [x] 每个已注册方块的 `tex`/`destroySpeed`/`explosionResistance`/`lightEmission`/`lightBlock` 与 C++ 一致
- [x] 派生数组 `solid`/`translucent` 与 C++ 一致
- [x] 未使用 ID 正确为 `None`
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `Tile` 的虚方法 | 44+ 个虚函数（渲染/交互/AI） | 本卡只移植**数据属性** | 虚方法依赖 Level/Entity/渲染，属各自模块；数据属性是共同底座 |
| `Material` 继承 | 4 个子类 | `MaterialKind` 枚举 + 匹配 | 03 §4 决策树：封闭集合用 enum |
| `AABB tmpBB` | 成员 | 不移植 | 属碰撞模块 |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-world
python tools/golden/verify.py
```

### 实测结果（2026-12-07）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test -p mc-world` | 31 单测 + 5 tile + 2 surfaces + 2 prepare + 2 heights + 3 biome + 4 chunk + 7 synth，全绿 |
| `python tools/golden/verify.py` | `OK（files=12, inputs=1）` |

**规模**：89 个已注册方块；27 种材质。

### 对拍方式的限制（必须诚实记录）

`Tile.cpp` **无法单独链接**：实测有 **233 个未定义符号**（`Level::*`、`Item::*`、
`Entity*`、`Feature::*`、`RakNet::*` 等），补桩不现实。

因此采用**源码文本提取**（`tools/golden/extract_tiles.py`），并由三类措施保证可靠性：

1. **锚点断言**：提取器内置 6 条断言（bedrock destroySpeed=-1、water/ice lightBlock=3、
   torch lightEmission 含 15、rock destroySpeed=1.5、条目数 ≥80），任一不符即失败。
2. **setter 语义建模**：初版提取器直接读 `setExplodeable(10)` 的**参数** 10，
   但源 `Tile.cpp:683` 实际存的是 `explosionResistance * 3`。已按源语义重写，
   并把 `setDestroyTime` 对 `explosionResistance` 的联动（`Tile.cpp:690`）也建模进去。
3. **哈希锁定**：`tile/cases.json` 纳入 `manifest.json`，源变更会导致 `verify.py` 失败。

**这仍不是理想的「Rust 独立实现 vs C++ 参考实现」对拍**。已登记 OPEN-Q-2。

### 过程中发现的源语义陷阱

| 陷阱 | 初版错误 | 正确行为 |
|---|---|---|
| `setExplodeable(x)` | 直接存 `x` | 存 `x * 3`（`Tile.cpp:683`） |
| `setDestroyTime(v)` | 只设 destroySpeed | 还联动 `explosionResistance = max(旧值, v*5)`（`:690`） |
| 楼梯类无 `setDestroyTime` | 解析为 `null` 报错 | 沿用构造函数默认值 0.0 |
| `(FireTile*) (new FireTile(51,...))` | 正则不匹配，漏掉 id 51 | 支持强制类型转换写法 |

**若不实测这些语义，rock 的 explosionResistance 会写成 10（实际 30），
bedrock 会写成 6000000（实际 18000000）。**

## 8. 风险与开放问题

- **RISK-1**：`isSolidRender()` 的实现必须读源码确认，不能凭「方块是实心的」猜。
- **OPEN-Q-1**：本卡只做数据表，不做 `Tile` 的子类行为（如 `LiquidTile` 的流动、
  `LeafTile` 的腐烂）。这些需要 `Level` 对象，另立卡。
- **OPEN-Q-2（技术债）**：`Tile.cpp` 无法单独链接（233 个未定义符号），方块表用源码文本提取。
  待 `Tile` 子类与 `Level`/`Item` 可独立编译后，应改为直接链接导出。
  `NUM_BLOCK_TYPES = 256`（`Tile.h:103`）已确认。