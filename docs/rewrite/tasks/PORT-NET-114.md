---
id: PORT-NET-114
title: "ADR-002 阶段 4b-3c-3c-2：LiquidTileDynamic 8/10 流动 tick（getDepth/getHighest/getSpread/getSlopeDistance/trySpreadTo/setStatic）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_tick.rs
  - crates/mc-world/tests/golden_tile_tick.rs
  - docs/rewrite/tasks/PORT-NET-114.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-113]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

移植源 `LiquidTileDynamic::tick`（LiquidTileDynamic.h:18-91）及配套 `LiquidTile` 辅助（LiquidTile.h:78-82/144-183）：
动态水（8）/ 动态岩浆（10）的流动 tick——深度重算（邻居最高深度 + dropOff）、下流、静态化（8→9 / 10→11）与横向扩散（`getSpread`/`getSlopeDistance`）。
`shouldTick` 20 个 id 至此全部有源等价 tick 实现（`LiquidTileStatic` 11 首行 return、`LiquidTile` 基类空）。

源路径：
- `cpp/handheld/src/world/level/tile/LiquidTileDynamic.h:18-91`（tick）、`:94-102`（getHighest）、`:112-117`（setStatic）、`119-124`（canSpreadTo）、`126-136`（isWaterBlocking）、`138-171`（getSpread）、`173-185`（trySpreadTo）、`187-220`（getSlopeDistance）；
- `cpp/handheld/src/world/level/tile/LiquidTile.h:78-82`（getTickDelay：water 5 / lava 30）、`:144-149`（fizz：仅粒子）、`:150-153`（getDepth）；
- `cpp/handheld/src/world/level/tile/LiquidTileStatic.h:28-63`（tick 首行 return；neighborChanged → setDynamic，既有差异）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 水源静态化 | 水 8 data 0、下方空 | 自身 `8→9`（data 0）；下方 (y-1) 得 8 data 8；返回变更坐标 `[(x,y,z),(x,y-1,z)]` | L1 |
| 流水中断 | 水 8 data 1、下方空、无供水 | 自身变 0；下方得 8 data 7；`changed=[(x,y,z),(x,y-1,z)]` | L1 |
| 岩浆源 | 岩浆 10 data 0、下方空 | 自身 `10→11`；下方得 10 data 8 | L1 |
| 侧向扩散 | 水 8 data 1、下方实心、邻居水源 data 0、三侧空 | 自身静态化为 9；三侧空方得 8 data 2（neighbor=depth 1+dropOff 1）；邻居水源不变 | L1 |
| 深度重算 | 水 8 data 1、邻居水源 data 0 | `newDepth = highest(0) + dropOff(1) = 1`（与 depth 同 → 静态化） | L1 |
| 供水源判定 | `maxCount >= 2 && water` 且下方实心/同材质 data 0 | `newDepth = 0`（源 `LiquidTileDynamic.h:43-50`） | L1 |
| 岩浆随机 | `lava && depth < 8 && newDepth < 8 && newDepth > depth` | `random.nextInt(4) != 0` → `newDepth = depth` 且不静态化 | L1 |

## 3. 源行为笔记

- `tick`：`depth = getDepth`；`dropOff = (lava && !dimension->ultraWarm) ? 2 : 1`；`if depth > 0 { highest = -100; maxCount = 0; highest = 邻居 4 向 getHighest; newDepth = highest + dropOff; if (newDepth>=8 || highest<0) newDepth=-1; if (getDepth(above) >= 0) newDepth = above>=8 ? above : above+8; if (maxCount>=2 && water) { 下方实心 → 0；下方同材质且 data==0 → 0 } lava 随机判定; if (newDepth != depth) { 更新/清除 + addToTickNextTick + updateNeighborsAt } else if (becomeStatic) setStatic } else setStatic；`
  然后 `if (canSpreadTo(x,y-1,z)) setTileAndData(x,y-1,z, id, depth>=8 ? depth : depth+8)`；`else if (depth>=0 && (depth==0 || isWaterBlocking(x,y-1,z))) { spreads = getSpread; neighbor = depth>=8 ? 1 : depth+dropOff; if (neighbor < 8) 四向 trySpreadTo }`；
- `getHighest`：`d<0 → current`；`d==0 → maxCount++`；`d>=8 → d=0`；`current<0 || d<current → d`；
- `getSlopeDistance(pass, from)`：4 向（排除来源反向）；`isWaterBlocking` 跳过；同材质 data==0 跳过；`!isWaterBlocking(下)` → 返回 pass；`pass < 4` 递归；
- `getSpread`：`dist[d] = isWaterBlocking ? 1000（continue）: 同材质 data0 ? 1000 : 下方不挡 ? 0 : getSlopeDistance(...,1,d)`；`lowest = min`；`result[d] = dist[d]==lowest`；
- `trySpreadTo`：`canSpreadTo` → 旧方块 > 0：lava → `fizz`（仅粒子），water → `Tile::tiles[old]->spawnResources(level,x,y,z,data)`（odds=1.0）→ `setTileAndData(id, neighbor)`；
- `setStatic`：`setTileAndDataNoUpdate(x,y,z,id+1,d)` + `setTilesDirty` + `sendTileUpdated`；`canSpreadTo`：目标同材质/lava → false，否则 `!isWaterBlocking`；`isWaterBlocking`：`t==0 → false`，`door_wood 64/sign 63/ladder 65/reeds 83 → true`，材质 `blocksMotion() || isSolid()`；
- `getTickDelay`：water 5 / lava 30。

## 4. 映射设计

- `crates/mc-world/src/tile_tick.rs`（`liquid_tick` 族；`tick_tile` 分派 `8 | 10 => liquid_tick(level, id, x, y, z)`）：
  - `is_own_liquid(tile, is_lava)`（water {8,9} / lava {10,11}）、`is_lava_tile`（{10,11}）；**不**用 `Material` 值相等（见差异）；
  - `liquid_get_depth`/`liquid_get_highest`/`liquid_get_slope_distance`（递归 pass<4）/`liquid_get_spread`/`liquid_can_spread_to`/`liquid_is_water_blocking`/`liquid_try_spread_to`/`liquid_set_static`/`liquid_tick_delay`；
  - 变更收集：`set_tile`/`set_data`/`set_tile_and_data` 成功即 push `(x,y,z)`（源 `tileUpdated`/`sendTileUpdated` → `UpdateBlock` 广播）；`update_neighbors_at` 调用（源 `Level::updateNeighborsAt`）；`add_to_tick_next_tick`（源 `addToTickNextTick`）；
  - `level.random` 取/回写（lava `nextInt(4)`、water `spawnResources`）；
- 测试：`golden_tile_tick.rs` +4（水源静态化+下流、流水中断、岩浆源、侧向扩散）；
- 修正：`farm_is_near_water` 用 tile id {8,9} 判 water（原 `get_material_at == materials::WATER` 对 lava 也会成立）。

差异登记：
1. **Material 值相等无法区分 water/lava**（`materials::WATER` 与 `LAVA` 结构完全相同：Liquid + 相同 flags）：本卡液体判定用 tile id 集合 {8,9}/{10,11}；`farm_is_near_water` 同改为 {8,9}；其它 `== materials::WATER` 判定（如流动渲染）未改；
2. `dimension->ultraWarm` 未建模 → lava dropOff 恒 2（Normal 维度，未移植 Nether ultraWarm 维度）；
3. `fizz`（addParticle）无服务端表现 → no-op；`setTilesDirty`（渲染脏标记）不建模；
4. `setStatic` 源 `setTileAndDataNoUpdate` + `sendTileUpdated`（无 updateNeighborsAt）；Rust 用 `set_tile_and_data`（触发 on_tile_remove/on_place/tile_updated_neighbors 钩子）并收集坐标广播；
5. 源 `updateNeighborsAt` 触发全方块 `neighborChanged`；Rust 仅 HeavyTile/GravelTile 已移植（既有差异）→ `LiquidTileStatic::neighborChanged`（setDynamic）未接，静态液体邻居变化不重新动态化；
6. 源 `getSpread`/`getSlopeDistance` 用成员 `maxCount`/`dist`/`result` 共享状态；Rust 用局部变量（每次调用独立，等价）；
7. 源 `material` 指针身份比较在 `isWaterBlocking`/`canSpreadTo` 等处，本卡以 tile id 集合等价（见 1）；
8. 源 `trySpreadTo` 的 water 分支对旧方块调 `Tile::tiles[old]->spawnResources`；Rust `tile_drop::spawn_resources` 虚分派已移植（含 odds=1.0）；
9. 源 `LiquidTileDynamic::tick` 中 `depth` 是局部变量并在后续分支复用（源码 `int depth = getDepth` + 更新）→ Rust 同；
10. 未接：`LiquidTile::onPlace/neighborChanged`（`updateLiquid`：岩浆遇水成黑曜石/石砖，`fizz`）、`handleEntityInside`（流体推力）——tick 之外，后续卡；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `LiquidTileDynamic::tick`（深度重算/下流/静态化/扩散/岩浆随机）与源等价；
- [x] 变更坐标收集与 `UpdateBlock` 广播通道衔接；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3c-2：LiquidTileDynamic 8/10 流动 tick |
| 实现 | `mc-world::tile_tick`：`liquid_tick` 族（`is_own_liquid`/`is_lava_tile`/`liquid_get_depth`/`liquid_get_highest`/`liquid_get_slope_distance`/`liquid_get_spread`/`liquid_can_spread_to`/`liquid_is_water_blocking`/`liquid_try_spread_to`/`liquid_set_static`/`liquid_tick_delay`）；`tick_tile` 分派 `8\|10`；`set_tile`/`set_data`/`set_tile_and_data` 成功收集坐标；`add_to_tick_next_tick`、`update_neighbors_at`、`level.random` 取/回写 |
| 测试 | `mc-world` `golden_tile_tick` **20/20**（+4：水源静态化 8→9 + 下流、流水中断 8 data 1 → 0 + 下流 8 data 7、岩浆源 10→11 + 下流 10 data 8、侧向扩散（下方实心 + 邻居水源 data 0 → 自身 9、三侧 8 data 2、邻居不变））；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) **`materials::WATER` 与 `materials::LAVA` 结构完全相同**（值相等）→ 无法用 `get_material_at == materials::WATER` 区分水/岩浆；本卡液体判定全部改 tile id 集合 {8,9}/{10,11}，并修正 `farm_is_near_water` 为 {8,9}；(2) 水源（data 0）tick 立即 `setStatic`（8→9）并用 `depth(0)+8=8` 下流；流水中断（data 1 无供给）`newDepth=-1` → 清空并下流 data 7；(3) 侧向扩散 `neighbor = depth + dropOff`（水 2）；`getSpread` 的 `dist=1000` 默认/相等语义（`result[d]=dist[d]==lowest`）；(4) `setStatic` 源 `setTileAndDataNoUpdate` + `sendTileUpdated`，Rust 用 `set_tile_and_data` + 变更收集；(5) `LiquidTileStatic::neighborChanged`/`updateLiquid`（岩浆遇水成黑曜石/石砖）、`handleEntityInside` 未接（tick 之外） |
| 后续 | PORT-NET-115：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理；`LiquidTileStatic::neighborChanged`→setDynamic + `LiquidTile::updateLiquid` 留后续卡 |

