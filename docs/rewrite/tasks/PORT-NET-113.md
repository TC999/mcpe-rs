---
id: PORT-NET-113
title: "ADR-002 阶段 4b-3c-3c-1：CactusTile 81 / ReedTile 83 生长 + Bush 37/38 checkAlive + LiquidTileStatic 11 no-op"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_tick.rs
  - crates/mc-world/tests/golden_tile_tick.rs
  - docs/rewrite/tasks/PORT-NET-113.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-112]
equivalence: L1
estimate: 0.5d
---

## 0. ADR-002 阶段 4b-3c-3c 拆分（本卡裁定）

| 子阶段 | 范围 | 卡 |
|---|---|---|
| 4b-3c-3c-1 | Cactus 81 / Reed 83 生长、Bush 37/38 `checkAlive`、LiquidTileStatic 11（源 tick 首行 return） | PORT-NET-113（本卡） |
| 4b-3c-3c-2 | LiquidTileDynamic 8/10 流动 tick（`getDepth`/`getHighest`/`getSpread`/`getSlopeDistance`/`trySpreadTo`/`setStatic` 等） | 待开卡 |

## 1. 目标

填完 `shouldTick` 表中的非液体方形块 tick：

- `CactusTile::tick`（CactusTile.h:26-43）：上方空 → `height`（向下同 id 计数、起始 1）< 3 时：`age >= 10` → 上方 `setTile(81)` + 自身 `setData(0)`，否则 `setData(age+1)`；
- `ReedTile::tick`（ReedTile.h:24-40）：同构，但 `age == 15` 长一格并清零；id 83；
- `Bush::tick`（Bush.h:37-39 → `checkAlive`:73-79）：`!canSurvive` → `spawnResources(level,x,y,z,data)` + `setTile(0)`；
  `canSurvive`（Bush.h:41-43）= `(getRawBrightness(x,y,z) >= 8 || canSeeSky(x,y,z)) && mayPlaceOn(getTile(x,y-1,z))`，`mayPlaceOn`（:69-71）∈ {grass 2, dirt 3, farmland 60}；
- `LiquidTileStatic::tick`（LiquidTileStatic.h:28-50）：首行 `return;`（@fire 禁用）→ 11（calmLava，唯一 lava 的 setTicking）为 no-op。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| Cactus 年龄 | 81、上方空、data=9 | `set_data(10)`，返回 `[(x,y,z)]`；上方仍空 | L1 |
| Cactus 生长 | 81、上方空、data=10 | `set_tile(x,y+1,z,81)` + `set_data(x,y,z,0)`，返回 `[(x,y+1,z),(x,y,z)]` | L1 |
| Cactus 上方非空 | 上方 stone | 不处理 | L1 |
| Cactus 高度上限 | 本列已有 3 个 81（y-1 与 y-2 均 81） | 不增长 | L1 |
| Reed 年龄/生长 | 83、data=14 → 15；data=15 → 上方 83 + 清零 | 同源 | L1 |
| Reed 上限/上方 | 高度 3 或上方非空 | 不处理 | L1 |
| Bush 无地面 | 37、下方 air | `spawn_resources` + `set_tile(0)`；掉落 1 个；返回坐标 | L1 |
| Bush 有光 | 38、下方 grass、`raw_brightness >= 8` | 存活（返回空、tile 不变） | L1 |
| Bush 见天空 | 37、下方 farmland/dirt、无方块光但 `canSeeSky` 真 | 存活 | L1 |
| calmLava 11 | `tick_tile(11, ...)` | no-op（源 `return;`） | L1 |

## 3. 源行为笔记

- `CactusTile::tick`：`if (isEmptyTile(x,y+1,z)) { int height=1; while (getTile(x,y-height,z)==id) height++; if (height<3) { int age=getData; if (age >= 10) { setTile(x,y+1,z,id); setData(x,y,z,0); } else setData(x,y,z,age+1); } }`；
- `ReedTile::tick`：同上但 `if (age == 15) { setTile(x,y+1,z,id); setData(x,y,z,0); } else setData(age+1)`；
- `Bush.h:37-39`：`void tick(...) { checkAlive(level,x,y,z); }`；`checkAlive`（:73-79）：`if (!canSurvive) { spawnResources(level,x,y,z,getData); setTile(0); }`；
- `Bush::canSurvive`（:41-43）：`(getRawBrightness(x,y,z) >= 8 || canSeeSky(x,y,z)) && mayPlaceOn(getTile(x,y-1,z))`；`mayPlaceOn`（:69-71）：`grass(2) || dirt(3) || farmland(60)`；
- `LiquidTileStatic.h:28-31`：`void tick(...) { //@fire
 return; ... }`（永久早期返回；`LiquidTile::tick` 基类 = `Tile::tick` 空）；
- `LiquidTileDynamic::tick`（LiquidTileDynamic.h:18-91）为液体流动，未移植（4b-3c-3c-2）。

## 4. 映射设计

- `crates/mc-world/src/tile_tick.rs`：
  - `tick_tile` 分派新增 `37 | 38 => bush_tick(level, id, x, y, z)`、`81 => cactus_tick`、`83 => reed_tick`、`11 => Vec::new()`（显式 no-op 注释）；
  - `cactus_tick` / `reed_tick`：`height` 循环 + `set_tile`/`set_data` 成功收集坐标；
  - `bush_tick` / `bush_can_survive` / `bush_may_place_on`：`get_raw_brightness(x,y,z,true) >= 8 || crate::levelgen::sky_visible(level,x,y,z)`；`spawn_resources(id, data, 1.0)`（`call_spawn_resources`，`level.random` 取/回写）+ `set_tile(0)` 收集；
- 测试：`golden_tile_tick.rs` +3（cactus、reed、bush + 11 no-op）。

差异登记：
1. 源 `Level::isEmptyTile(x,y,z)` = `getTile == 0` → Rust `get_tile(...) == 0`；
2. 源 `Level::canSeeSky` = `chunk.isSkyLit`（高度图 `y >= heightmap`）→ Rust `levelgen::sky_visible`（`Level::canSeeSky` 转发，PORT-WORLD 既有）；
3. 源 `Bush::spawnResources` 用基类（count=1、resource=自身 id、odds=1.0）→ Rust `tile_drop` 默认一致（item id = tile id，见 PORT-NET-097）；
4. 源 `CactusTile::neighborChanged`（canSurvive 失败 → spawnResources + setTile(0)）、`entityInside`（hurt 1）未在本卡（tick 范围外，既有差异）；
5. 源 `CactusTile::tick` 的 `age >= /*15*/10` 源注释中的 15 被 10 覆写 → Rust 用 10（按源实际代码）；
6. `LiquidTileStatic` 除 11 外（9）不在 `shouldTick`；`LiquidTileDynamic` 8/10 的 tick 留 4b-3c-3c-2（当前 `tick_tile` 返回空——差异登记，4b-3c-3c 未完成）；
7. 源 `canSurvive` 的 `getRawBrightness(x,y,z)` 默认 propagate=true → Rust `get_raw_brightness(x,y,z,true)`；
8. 源 `Bush` 的 `mayPlaceOn` 是 `tile == grass || dirt || farmland`（farmland 60）→ Rust 同。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] Cactus/Reed 生长（年龄/上限/上方检查）与 Bush `checkAlive` 与源等价；
- [x] `11` no-op、`37/38`、`81/83` 分派；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3c-1：Cactus/Reed/Bush tick + LiquidTileStatic 11 no-op |
| 实现 | `mc-world::tile_tick`：`cactus_tick`（上方空、向下同 81 计数 <3、age>=10 → 上方 81 + 自身 data 0，否则 age+1）、`reed_tick`（同构、age==15）、`bush_tick`/`bush_can_survive`/`bush_may_place_on`（`raw_brightness(x,y,z)>=8 \|\| sky_visible` 且下方 ∈ {2,3,60}；否则 `spawn_resources(id, data, 1.0)` + `set_tile(0)`）、`11` 显式 no-op（LiquidTileStatic lava `return;`）；`tick_tile` 分派 `37\|38`、`81`、`83`、`11` |
| 测试 | `mc-world` `golden_tile_tick` **16/16**（+3：cactus 年龄 9→10 / age10 生长+清零 / 上方非空 / 高度上限 3；reed 14→15 / 15 生长 / 上限 / 非空；bush 无地面 die+掉落 1 / 光照 8 存活 /  farmland、dirt+sky_visible 存活 / 11 no-op）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) `CactusTile::tick` 源注释 `/*15*/10` 实际条件为 `age >= 10`（按代码用 10）；`ReedTile` 用 `age == 15`；(2) `Bush::tick` 仅 `checkAlive`（不生长）；`canSurvive` = `(raw_brightness>=8 \|\| canSeeSky)` 且下方 grass/dirt/farmland；(3) `LiquidTileStatic::tick` 首行 `return;`（@fire）→ 11 no-op；`LiquidTile::tick` 基类 = 空；(4) `LiquidTileDynamic` 8/10 的流动 tick 未移植（4b-3c-3c-2）；(5) 源 `Bush` 掉落为基线（count=1/resource=自身 id/odds 1.0） |
| 后续 | PORT-NET-114：4b-3c-3c-2 LiquidTileDynamic 8/10 流动 tick；PORT-NET-115：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

