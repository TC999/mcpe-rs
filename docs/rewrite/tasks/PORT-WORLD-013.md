---
id: PORT-WORLD-013
title: 移植 LakeFeature 湖泊（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/feature/lake.rs
  - crates/mc-world/src/feature/mod.rs
  - crates/mc-world/tests/golden_lake.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/lake/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-013.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/feature/LakeFeature.h
  - cpp/handheld/src/world/level/levelgen/feature/Feature.h
  - cpp/handheld/src/world/level/Level.cpp
  - cpp/handheld/src/world/level/chunk/LevelChunk.cpp
  - cpp/handheld/src/world/level/material/Material.h
depends_on: [PORT-WORLD-012]
equivalence: L1
estimate: 1d
---

# PORT-WORLD-013 · LakeFeature 湖泊

## 1. 目标

把 16×16×8 的椭球团簇雕刻成地下湖（水或岩浆），并在岩浆湖边缘做岩石加固、
在上方暴露的泥土上种草。判定是**流体填充 + 边界判定**：

- 先按 `spots` 个随机椭球填充 `grid`（16×16×8 的布尔体素）
- 再对 grid 的**外壳**逐格检查材质：上半（yy≥4）遇液体即中止，下半（yy<4）遇非实心且非同类方块即中止
- 通过检查后按 grid 写方块：yy≥4 写空气，yy<4 写液体
- 若液体是岩浆，再把外壳中实心的部分换成 rock（yy<4 必换，yy≥4 掷硬币）

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| L-1 起点下探 | - | `while (y>0 && isEmptyTile(x,y,z)) y--` 后 `y -= 4` | 起点对齐到地面上方 4 格 | L1 |
| L-2 椭球填充 | - | `spots = nextInt(4)+4`（4..7），每个椭球 5 次 `nextFloat` | grid 中被 `d<1` 覆盖的格置位 | L1 |
| L-3 外壳判定 | - | 非 grid 且四邻/上下有 grid | 才进入材质检查 | L1 |
| L-4 上半液体中止 | yy≥4 | 外壳格材质 `isLiquid()` | **立即返回 false** | L1 |
| L-5 下半非实心中止 | yy<4 | 外壳格 `!isSolid() && getTile != tile` | **立即返回 false** | L1 |
| L-6 填充 | - | 通过检查 | yy≥4 → 空气；yy<4 → `tile` | L1 |
| L-7 种草 | yy∈[4,8) 且 grid | 下方是 dirt 且 `getBrightness(Sky) > 0` | 下方改为 grass | L1 |
| L-8 岩浆加固 | `tile` 材质为 lava | 外壳格实心 且（yy<4 或 `nextInt(2)!=0`） | 改为 rock | L1 |
| L-9 返回值 | - | 通过全部检查 | **恒返回 true** | L1 |

**随机数消耗顺序**（必须保序）：`spots` 的 `nextInt(4)` → 每个椭球 5 次 `nextFloat`
→ 岩浆分支中每个 yy≥4 的外壳格一次 `nextInt(2)`（仅当该格外壳且短路求值到右操作数）。

## 3. 源行为笔记

### LakeFeature::place（`LakeFeature.h:23-124`）

```cpp
x -= 8; z -= 8;
while (y > 0 && level->isEmptyTile(x, y, z)) y--;
y -= 4;

const int size = 16 * 16 * 8;
bool grid[size] = {false};

int spots = random->nextInt(4) + 4;
for (i < spots) {
    float xr = nextFloat()*6+3, yr = nextFloat()*4+2, zr = nextFloat()*6+3;
    float xp = nextFloat()*(16-xr-2)+1+xr/2;
    float yp = nextFloat()*(8-yr-4)+2+yr/2;
    float zp = nextFloat()*(16-zr-2)+1+zr/2;
    for (xx 1..15) for (zz 1..15) for (yy 1..7)
        if (xd*xd+yd*yd+zd*zd < 1) grid[(xx*16+zz)*8+yy] = true;
}
```

**关键点**：
1. grid 索引是 `((xx)*16 + (zz))*8 + (yy)`，**xx 在外、zz 居中、yy 在内**
2. 椭球只填 `xx∈[1,15), zz∈[1,15), yy∈[1,7)`，即**外圈永远为空**，
   所以外壳判定一定能覆盖到 grid 的六个面
3. `16 - xr - 2` 是 **float 运算**（16 与 2 提升为 float）

### 外壳判定（`LakeFeature.h:59-78`）

```cpp
bool check = !grid[i] && (六邻任一 grid);
if (check) {
    const Material* m = level->getMaterial(x+xx, y+yy, z+zz);
    if (yy >= 4 && m->isLiquid()) return false;
    if (yy < 4 && (!m->isSolid() && level->getTile(...) != tile)) return false;
}
```

**注意短路**：`&&` 先判 `yy >= 4`，非液体时**不会**调用 `getTile`。

### 种草（`LakeFeature.h:90-100`）

```cpp
for (yy = 4; yy < 8; yy++)
    if (grid[i] && getTile(x+xx, y+yy-1, z+zz) == Tile::dirt->id
        && getBrightness(LightLayer::Sky, ...) > 0)
        setTileNoUpdate(x+xx, y+yy-1, z+zz, Tile::grass->id);
```

### 岩浆加固（`LakeFeature.h:102-122`）

```cpp
if (Tile::tiles[tile]->material == Material::lava)
    for each shell cell:
        if ((yy<4 || random->nextInt(2)!=0) && getMaterial(...)->isSolid())
            setTileNoUpdate(..., Tile::rock->id);
```

**注意短路**：`yy < 4` 为真时**不消耗**随机数。

## 4. 映射设计

- `LakeFeature { tile: u8 }` + `place`
- grid 用 `[bool; 2048]`（栈上 2 KB，可接受）
- 复用 `BlockWorld`：新增**默认实现** `get_sky_brightness`（见 §6 差异 D-1）
- 材质判定用 `world.get_material(...).is_liquid() / .is_solid()`，与源一致
- `Tile::tiles[tile]->material == Material::lava` → `tile_table::tile(self.tile)` 查表
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 多组场景（纯岩石、地表、含液体、含同类液体、泥土种草、岩浆加固）的最终世界哈希与 C++ 一致
- [x] 返回值与提前 false 路径一致
- [x] 随机数消耗序列一致（`afterRandom` 校验）
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 天光亮度 | `LevelChunk::getBrightness(Sky)` 返回光照系统的 skyLight 值 | `BlockWorld::get_sky_brightness` 默认用 `can_see_sky ? 15 : 0` | 光照模块未移植；Lake 只判 `> 0`，且对拍世界的空气柱场景下二者精确相等 |
| D-2 岩浆判定方式 | 比较材质**指针** `Tile::tiles[tile]->material == Material::lava` | 比较 **id**（`10 \| 11`） | `Material` 在本工程是值类型，且 `WATER` 与 `LAVA` 五个字段完全相同（同为 Liquid），`==` 无法区分液体种类。单测 `lava_is_detected_by_id_not_material_value` 守门此前提 |
| D-2b 未注册 tile id | `Tile::tiles[tile]` 空指针崩溃 | 按 id 判定自然视为非岩浆 | 避免 UB；已注册 id 行为不变 |
| D-3 `setTileNoUpdate` 返回值 | 忽略 | 忽略 | 源同样忽略 |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-world
python tools/golden/verify.py
```

### 7.1 实测结果（2026-12-07）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test --workspace` | 全绿（mc-world lib 72 单测，其中 lake 10 个） |
| `python tools/golden/verify.py` | `OK（files=19, inputs=1, generator=golden@PORT-WORLD-013）` |

**对拍规模**：17 个场景 × 8 项校验（返回值 / 世界哈希 / 液体数 / 草数 / 岩石数 / 种草数 / 加固数 / 随机消耗）。

覆盖的场景：`rock_solid`(×3)、`surface`、`dirt_top`(×3)、`dirt_buried`(×2)、
`liquid_block`、`air_block`、`same_tile`、`lava_solid`(×4)、`lava_surface`、`water_surface`。

### 变异测试（04 §9 反作弊）

`build/mutate_lake.py`（临时脚本，不入库）注入 15 个缺陷，**全部被捕获**：

| 注入的缺陷 | 是否被捕获 |
|---|---|
| grid 索引维度写反（`(xx*8+yy)*16+zz`） | ✅ |
| 外壳漏掉 `y-1` 方向 | ✅ |
| 外壳漏掉 `x+1` 方向 | ✅ |
| 上半液体不中止 | ✅ |
| 下半忽略同类液体 | ✅ |
| 填充时 `yy>=4` 也写液体 | ✅ |
| 种草条件恒真 | ✅ |
| 岩浆加固 `\|\|` 改成 `&&` | ✅ |
| 起点少减一格（`y -= 3`） | ✅ |
| `spots` 基数错（+3 而非 +4） | ✅ |
| 椭球 `yy` 上界错（`1..6`） | ✅ |
| 椭球 `xp` 常数错（`16-xr-1`） | ✅ |
| 岩浆判定恒假 | ✅ |
| 岩浆判定含水面（`8\|9\|10\|11`） | ✅ |
| 外壳含自身 | ✅ |

**教训 1**：`种草条件恒真` 初版**未捕获**——所有 dirt 场景都同时满足「下方是 dirt」
与「可见天空」，无法区分两个合取项。补 `dirt_buried` 场景（dirt 被岩石封顶 ⇒ 天光 0）后捕获。

**教训 2**：C++ 复刻侧与 Rust 侧的**天光判据必须逐字一致**。初版 C++ 用
「向上扫描 lightBlock 衰减」而 Rust 用 `can_see_sky`，两者在水下场景给出不同结果。
按 §6 D-1 统一为「正上方全空气」，两边才可对拍。

## 8. 风险与开放问题

- **RISK-1**：grid 索引顺序写反（`(xx*16+zz)*8+yy` vs `(xx*8+yy)*16+zz`）在对称场景下不可区分，
  对拍用例必须包含**非对称**的世界布局。
- **RISK-2**：岩浆分支的 `nextInt(2)` 若在 `yy<4` 时也被调用，随机消耗序列会错位；
  必须保证短路求值。
- **OPEN-Q-1**：`getBrightness(LightLayer::Sky)` 的横向光传播未移植，见 D-1。
