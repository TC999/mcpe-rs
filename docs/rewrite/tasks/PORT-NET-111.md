---
id: PORT-NET-111
title: "ADR-002 阶段 4b-3c-3b-1：Tile::tick 第二批（GrassTile 草蔓延/退化、TorchTile onPlace、CropTile/FarmTile/StemTile 生长与保湿）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_tick.rs
  - crates/mc-world/tests/golden_tile_tick.rs
  - docs/rewrite/tasks/PORT-NET-111.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-110]
equivalence: L1
estimate: 0.5d
---

## 0. ADR-002 阶段 4b-3c-3b 拆分（本卡裁定）

| 子阶段 | 范围 | 卡 |
|---|---|---|
| 4b-3c-3b-1 | GrassTile 2、TorchTile 50、CropTile 59、FarmTile 60、StemTile 105 | PORT-NET-111（本卡） |
| 4b-3c-3b-2 | LeafTile 18/254（`checkBuffer` 6 邻洪泛 + `die`） | 待开卡 |
| 4b-3c-3c | Cactus 81 / Reed 83 / Bush 37-38 / LiquidTile 8/10/11 | 待开卡 |

## 1. 目标

在 `tile_tick::tick_tile` 分派点填第二批 `Tile::tick` 覆写（源 `GrassTile.cpp:34-50`、`TorchTile.h:71-89`、
`CropTile.cpp:12-24` + `getGrowthSpeed:30-65`、`FarmTile.h:47-60`、`StemTile.cpp:14-47` + `getGrowthSpeed:53-88`）：

- GrassTile：暗处（`raw_brightness(y+1) < 4 && 上方 blocksLight`）`nextInt(4)==0` → dirt；亮处（`>= 9`）随机邻位 dirt → grass；
- TorchTile：`data==0` → `onPlace` 定向（左 1/右 2/北 3/南 4/下方连接 5）+ `checkCanSurvive`（不成立则掉落 + 清空）；
- FarmTile：近水 → data 7；否则 data>0 → data-1；data==0 且上方无作物 → dirt；
- CropTile：`raw_brightness(x,y,z) >= 9` 且 `age<7` → `nextInt(int(25/growth_speed))==0` → `setData(age+1)`；
- StemTile：`raw_brightness(x,y+1,z) >= 9` → `nextInt(int(25/growth_speed)+1)==0` → age<7 则 age++；否则四邻无 fruit(103) 时找 `air + 下方 farmland/dirt/grass` 放 fruit。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| Grass 暗边 | 草、上方 stone（挡光）、亮度 0、nextInt(4)==0 | `set_tile(3)`（grass→dirt）；返回变更坐标 | L1 |
| Grass 暗 roll≠0 | 同上、nextInt(4)!=0 | 不变 | L1 |
| Grass 蔓延 | 草、`raw_brightness(y+1)>=9`、偏移 (1,0,0) 为 dirt 且上方亮且不挡光 | `set_tile(xt,yt,zt,2)` | L1 |
| Torch onPlace | torch data 0、左侧实心 | `set_data(1)`，保留 torch（mayPlace 通过） | L1 |
| Torch 掉落 | torch data 0、无支撑 | `spawn_resources(50)` + `set_tile(0)`；掉落物 1 个 | L1 |
| Torch 已定向 | torch data 1 | tick 无变化 | L1 |
| Farm 近水 | farmland、±4/y..y+1 内有 water 材质 | `set_data(7)` | L1 |
| Farm 保湿/退耕 | 无水下 data=3 → 2；data=0 且上方无作物 → dirt(3)；上方 crops(59) → 保留 | 按源 | L1 |
| Crop 生长 | crops age 0、`raw_brightness(x,y,z)>=9`、`nextInt(int(25/speed))==0` | `set_data(1)`；age==7 不动 | L1 |
| growth_speed | farmland 在下（干=1/湿=3，中心不除以 4，邻位 /4；横竖/对角同作物 → /2） | 与源公式一致：中心干=2.0、中心湿=4.0、湿+邻位干=4.25 | L1 |
| Stem 生长 | stem 105 age 0、`raw_brightness(y+1)>=9`、`nextInt(int(25/speed)+1)==0` | age++ | L1 |
| Stem 结果 | age 7、四邻无 103、`（x-1,y,z）air + 下方 dirt` | `set_tile(1,63,2,103)`；已有邻位 103 → 不产生 | L1 |

## 3. 源行为笔记

- `GrassTile::tick`（GrassTile.cpp:34-50）：`if (isClientSide) return;` `getRawBrightness(x,y+1,z) < MIN_BRIGHTNESS(4) && getMaterial(x,y+1,z)->blocksLight()` → `nextInt(4)==0` → `setTile(dirt)`；否则 `>= MAX_BRIGHTNESS(15)-6` → 随机 `(x+nextInt(3)-1, y+nextInt(5)-3, z+nextInt(3)-1)`，dirt 且 `getRawBrightness(xt,yt+1,zt) >= 4` 且上方不挡光 → `setTile(grass)`；
- `TorchTile::tick`（TorchTile.h:71-74）：`super::tick`（`Tile::tick` 基类空）+ `getData==0 → onPlace`；`onPlace`（:76-89）按 左/右/北/南/下方连接 设 data 1..5；`checkCanSurvive`（:165-174）`!mayPlace` 且 `getTile==50` → `spawnResources(50, data)` + `setTile(0)`；`mayPlace`（:43-55）四侧实心或下方 `isConnection`；`isConnection`（:154-163）`isSolidBlockingTile` 或 fence(85)/glass(20)；
- `FarmTile::tick`（FarmTile.h:47-60）：`isNearWater`（:96-107 `x±4 × y..y+1 × z±4` 中存在 `Material::water`）→ `setData(7)`；否则 data>0 → `setData(data-1)`；否则 `!isUnderCrops`（:85-94 `(x,y+1,z)==59`）→ `setTile(dirt)`；
- `CropTile::tick`（CropTile.cpp:12-24）：`getRawBrightness(x,y,z) >= 9` → age<7 → `nextInt(int(25/growthSpeed))==0` → `setData(age+1)`；`getGrowthSpeed`（:30-65）；
- `StemTile::tick`（StemTile.cpp:14-47）：`getRawBrightness(x,y+1,z) >= 9` → `nextInt(int(25/growthSpeed)+1)==0` → age<7 → `setData(age+1)`；否则四邻 fruit(103) 检查，`for a in 0..4 { dir=a; xx/zz 变化; below=getTile(xx,y-1,zz); if (getTile(xx,y,zz)==0 && (below==60||3||2)) { setTile(xx,y,zz, fruit); break; } }`；`getGrowthSpeed`（:53-88）；
- 源 `Level::setData`/`setTile` 都经 `tileUpdated` → `tileChanged` 监听（PORT-NET-110 的 `tick_tile_changes` 收集）。

## 4. 映射设计

- `crates/mc-world/src/tile_tick.rs`：`tick_tile` 分派新增 2 → `grass_tick`、50 → `torch_tick`、59 → `crop_tick`、60 → `farm_tick`、105 → `stem_tick`；
  - `grass_tick`（客户端早退、暗处 random roll、亮处随机邻位）；
  - `torch_tick`/`torch_on_place`/`torch_may_place`/`torch_is_connection`（`set_data`/`set_tile` 成功即收集坐标；掉落经 `call_spawn_resources`）；
  - `farm_tick`/`farm_is_near_water`/`farm_is_under_crops`（`set_data`/`set_tile` 成功收集）；
  - `pub fn growth_speed(level, tile_id, x, y, z) -> f32`（CropTile/StemTile 共用同构公式，源仅 `this->id` 不同）；
  - `crop_tick` / `stem_tick`（`next_int_bounded((25.0/speed) as i32 [±1])`；f32 运算与源一致；`level.random` 取/回写）。
- 测试：`golden_tile_tick.rs` +5（grass/torch/farm/crop+growth_speed/stem）；
- 消息/集合：变更坐标仍走 `tick_tiles` → `Level.tick_tile_changes` → `ServerLevel::tick` 的 `UpdateBlock` 广播（PORT-NET-110，无新改）。

差异登记：
1. 源 `Tile::tick` 基类为空；Rust 不建模基类（各覆写直接实现）；
2. `TorchTile::tick` 的 `super::tick` 基类空 ✓；`onPlace` + `checkCanSurvive` 顺序按源（先定向后检查存活）；
3. `CropTile`/`StemTile` 的 `getGrowthSpeed` 中 `int(25 / growthSpeed)` 用 `(25.0 / speed) as i32`（截断向零）等价；`nextInt(n)` 用 `next_int_bounded(n)`；
4. `GrassTile` 的 `getRawBrightness(x,y+1,z)` 用 `get_raw_brightness(x,y+1,z,true)`（源默认 propagate=true）；
5. 源 `FarmTile::isNearWater` 用 `getMaterial == Material::water`；Rust `get_material_at == materials::WATER`；
6. `TorchTile` 掉落物经 `tile_drop::spawn_resources(50, ...)`：source `TorchTile` 未覆写 getResource/getResourceCount（基线 1/自身 id）→ Rust 默认 `resource_count=1`、`resource=50` 一致；
7. 源 `setData` 的 `updateNeighborsAt` 未建模（Rust `Level::set_data` 不更新邻居/光，既有差异）；
8. 源随机求值顺序未指定的表达式（`y + nextInt(5) - 3` 等单次调用，无歧义）；`tick_tiles` 的未加载区块差异仍在 PORT-NET-109；
9. `LeafTile`（18/254）与 Cactus/Reed/Bush/Liquid 留后续卡（4b-3c-3b-2 / 4b-3c-3c）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] Grass/Torch/Farm/Crop/Stem 的 `Tile::tick` 与源等价（含 growth_speed 公式）；
- [x] 变更坐标收集（set_data/set_tile）与 PORT-NET-110 的广播通道衔接；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3b-1：Tile::tick 第二批 |
| 新实现 | `mc-world::tile_tick::tick_tile` 分派新增：2 `grass_tick`（暗处 `nextInt(4)==0` → dirt；亮处（>=9）随机邻位 dirt → grass）、50 `torch_tick`/`torch_on_place`（`data==0` 定向 1..5 + `check_can_survive`）、59 `crop_tick`（`raw_brightness(x,y,z)>=9` 且 age<7 → `nextInt(int(25/speed))==0` → age++）、60 `farm_tick`（近水 data 7 / data-1 / 无作物退耕）、105 `stem_tick`（`raw_brightness(x,y+1,z)>=9` → `nextInt(int(25/speed)+1)==0` → age++ 或四邻放 103）；`growth_speed`（公开，Crop/Stem 共用公式） |
| 变更收集 | `set_data`/`set_tile` 成功即 push `(x,y,z)` → `Level.tick_tile_changes` → `ServerLevel::tick` 的 `UpdateBlock` 广播（复用 PORT-NET-110 通道） |
| 测试 | `mc-world` `golden_tile_tick` **11/11**（+5：grass 暗/roll/蔓延、torch 定向/掉落/已定向、farm 近水/保湿/退耕/有作物、crop 生长 + `growth_speed` 2.0/4.0/4.25、stem 生长/结果/邻 fruit）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) `TorchTile::tick` 只处理 `data==0`（onPlace 定向）+ 存活；`isConnection` = 实心或 fence 85 / glass 20；(2) `CropTile` 亮度查 `(x,y,z)`，`StemTile` 查 `(x,y+1,z)`；`growthSpeed` 同构（仅 self id 不同），`nextInt(int(25/speed))` vs `nextInt(int(25/speed)+1)`；(3) `FarmTile::isUnderCrops` r=0 仅 `(x,y+1,z)==59`；(4) 草退化条件 `raw_brightness(y+1) < MIN_BRIGHTNESS(4) && 上方 blocks_light`，蔓延阈值 `MAX_BRIGHTNESS(15)-6 = 9`；(5) 源 `setData` 同样触发 `tileChanged` → tick 的 data 变更也须收集（本卡已收集）；(6) `(25.0/speed) as i32` 截断向零 = 源 `int(25/growthSpeed)` |
| 后续 | PORT-NET-112：4b-3c-3b-2 LeafTile（checkBuffer 洪泛 + die）；PORT-NET-113：4b-3c-3c Cactus/Reed/Bush/Liquid；PORT-NET-114：4b-3c-4 ChunkSource::tick / tileEntities tick / pendingRemoved 清理 |

