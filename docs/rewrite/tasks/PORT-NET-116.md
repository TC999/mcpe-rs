---
id: PORT-NET-116
title: "ADR-002 阶段 4b-3c-5：液体邻居/onPlace/updateLiquid（LiquidTileStatic::setDynamic、岩浆遇水成黑曜石/石砖）+ tickPendingTicks 通用 tile 分派"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_liquid.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/tile_tick.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-world/tests/golden_tile_tick.rs
  - crates/mc-net/src/server_level.rs
  - docs/rewrite/tasks/PORT-NET-116.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-115]
equivalence: L1
estimate: 0.5d
---

## 1. 目标（PORT-NET-114 遗留 + 接线修正）

1. `LiquidTile::onPlace` / `neighborChanged` → `updateLiquid`；`LiquidTileDynamic::onPlace` 追加 `addToTickNextTick(x,y,z,id,getTickDelay())`；
   `LiquidTileStatic::neighborChanged` 追加 `if (getTile == id) setDynamic(level,x,y,z)`（9→8 / 11→10，`id-1`，data 保留，`addToTickNextTick(id-1, delay)`）；
2. `updateLiquid`（仅 lava 材质）：邻位（z-1/z+1/x-1/x+1/y+1）存在 water → `data == 0` → `obsidian(49)`；`data <= 4` → `stoneBrick(4)`；`fizz`（粒子）；
3. `Level::update_neighbors_at` 接通液体 `neighborChanged`（此前仅 HeavyTile/GravelTile）；`Level::on_tile_place` 接通液体 `onPlace`；
4. **tickPendingTicks 通用分派**：源 `Tile::tiles[id]->tick(...)` 对任意 id；Rust 此前只 `tile_heavy::tile_tick` → 7 非重型（动态液体 setDynamic/onPlace 调度的 tick 等）永不执行 → 改为 heavy 走 `tile_heavy::tile_tick`、其余走 `tile_tick::tick_tile`（变更坐标收集到 `tick_tile_changes`）；
5. `Level::tick` 的 `tick_tile_changes` 由 `=` 改为 `extend`（保留 tickPendingTicks 阶段收集的变更）；
6. 非 tickTiles 路径广播：`Level.pending_tile_changes`（`updateLiquid` 的 `setTile(obsidian/stoneBrick)` → 源 `tileChanged` 监听即时广播 `UpdateBlock`）→ `ServerLevel::tick` 广播并清空。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 静态水变动态 | 水 9 data 0；`update_neighbors_at(9,63,8,1)`（邻居通知） | tile→8；data 0；`tick_next_tick_set` 含 `(8,63,8, tile_id=8, delay=5)`；不收集广播 | L1 |
| 岩浆 data0 + 水 | 静态岩浆 11 data 0 旁放水 9 | 岩浆 → obsidian(49)；`pending_tile_changes` 含坐标 | L1 |
| 岩浆 data≤4 + 水 | 动态岩浆 10 data 3 旁放水 | → stoneBrick(4)；pending 含坐标 | L1 |
| 岩浆 data>4 + 水 | data 5（水在上方 y+1） | 不转换；pending 不含 | L1 |
| onPlace 调度 | 动态水 8 → delay 5；动态岩浆 10 → delay 30；静态 9/11 → 不调度 | 按源 | L1 |
| 调度 tick 执行 | 静态水被邻居通知 → setDynamic(8,delay5) → `Level::tick`（time 5） | tickPendingTicks 通用分派执行 `liquid_tick`：下方得 8 data 8；变更入 `tick_tile_changes` | L1 |
| 广播 | 岩浆 11 + 水 9 邻居 → obsidian；`ServerLevel::tick` | `UpdateBlock{x:1,z:1,y:63,block_id:49}`；pending 清空 | L1 |

## 3. 源行为笔记

- `LiquidTile::onPlace`（LiquidTile.h:125-127）：`updateLiquid(level,x,y,z)`；`LiquidTile::neighborChanged`（:129-131）：`updateLiquid`；
- `LiquidTileDynamic::onPlace`（LiquidTileDynamic.h:104-109）：`super::onPlace` + `if (level->getTile(x,y,z) == id) addToTickNextTick(x,y,z,id,getTickDelay())`；
- `LiquidTileStatic::neighborChanged`（LiquidTileStatic.h:21-26）：`super::neighborChanged` + `if (getTile == id) setDynamic(level,x,y,z)`；
- `LiquidTileStatic::setDynamic`（:56-63）：`d = getData; noNeighborUpdate = true; setTileAndDataNoUpdate(x,y,z,id-1,d); setTilesDirty; addToTickNextTick(x,y,z,id-1,getTickDelay()); noNeighborUpdate = false`；
- `LiquidTile::updateLiquid`（LiquidTile.h:163-183）：`if (getTile != id) return; if (material == lava) { 检查 z-1/z+1/x-1/x+1/y+1 的 Material::water（y-1 被注释 `// NM`）→ data==0 → Tile::obsidian(49)；data<=4 → Tile::stoneBrick(4)；fizz }`；
- `Level::updateNeighborsAt`（Level.cpp:706-713）→ `neighborChanged`（:715-719 `noNeighborUpdate || isClientSide` return）→ `Tile::neighborChanged`；
- `Level::tickPendingTicks`（:338-358）：`Tile::tiles[id]->tick(this, td.x, td.y, td.z, &random)`（任意 id）；
- `LiquidTile::getTickDelay`（:78-82）water 5 / lava 30；`Tile::obsidian`（Tile.cpp:201 `ObsidianTile(49,37,false)`）、`Tile::stoneBrick`（:164 `new Tile(4, 16, Material::stone)`）；
- 源 `Level::setTileAndData`（Level.cpp:652-658）→ `tileUpdated` → `updateNeighborsAt` → 邻居 `neighborChanged`（→ 静态液体被 re-dynamicize）。

## 4. 映射设计

- **新模块** `crates/mc-world/src/tile_liquid.rs`（`lib.rs` 登记）：
  - `is_liquid_tile`/`is_water_tile`/`is_lava_tile`、`OBSIDIAN_ID=49`、`STONE_BRICK_ID=4`、`tick_delay(id)`（water 5 / lava 30）；
  - `pub fn update_liquid(level,x,y,z)`（当前方块为 lava 材质才检查；5 邻 water → 转换 + `pending_tile_changes`）；
  - `pub fn on_place(level,x,y,z,id)`（updateLiquid；dynamic 8/10 且仍为 id → addToTickNextTick）；
  - `pub fn neighbor_changed(level,x,y,z,id)`（updateLiquid；static 9/11 且仍为 id → 
    `set_dynamic`）；`fn set_dynamic`（`set_tile_no_update(id-1)` + `set_data(d)` + `add_to_tick_next_tick(id-1, tick_delay(id))`；不收集广播，同源）；
- `crates/mc-world/src/level.rs`：
  - `Level::update_neighbors_at`：heavy → `tile_heavy::neighbor_changed`；else liquid → `tile_liquid::neighbor_changed`；
  - `on_tile_place`：`8 | 9 | 10 | 11 => tile_liquid::on_place(self, x, y, z, tile)`；
  - `tick_pending_ticks`：heavy → `tile_heavy::tile_tick`；其余 → `tick_tile::tick_tile(self, id, ...)` 并把返回坐标 extend 到 `tick_tile_changes`；
  - `Level::tick`：`let changes = self.tick_tiles(); self.tick_tile_changes.extend(changes);`；
  - 新字段 `pending_tile_changes: Vec<(i32,i32,i32)>`；
- `tile_tick.rs`：删除本地 `liquid_tick_delay(is_lava)`，改用 `crate::tile_liquid::tick_delay(id)`；
- `mc-net/src/server_level.rs`：`ServerLevel::tick` 在 tick_tile_changes 广播之后广播 `pending_tile_changes`（`UpdateBlock`，取当前 tile/data）并清空；
- 测试：`golden_level.rs` +4；`golden_tile_tick.rs` 3 个 PORT-NET-114 液体用例期望按源修正（见差异 5）；`server_level.rs` +1（`tick_broadcasts_pending_tile_changes`）。

差异登记：
1. `Material` 值相等无法区分 water/lava → tile id 集合（PORT-NET-114 已登记，本 card 沿用）；
2. `fizz`（8 个 largesmoke 粒子）+ 音效为客户端表现 → no-op；`setTilesDirty` 不建模；
3. `setDynamic` 源用 `setTileAndDataNoUpdate`（无钩子/邻居）→ Rust `set_tile_no_update` + `set_data`；源不调 `sendTileUpdated` → 不收集广播（等价）；
4. `Level::noNeighborUpdate` 未建模：本模块用 no-update API，无需抑制；`Level::neighborChanged` 的 `noNeighborUpdate` 守卫仍为差异；
5. **修正 PORT-NET-114 的测试期望**：`update_neighbors_at` 接通液体后，`liquid_tick` 内下方/侧向的 `set_tile_and_data` → 邻居通知 → 刚才的静态液体（9/11）被 `LiquidTileStatic::neighborChanged` 转回动态（8/10，data 保留）；这是源行为（`setTileAndData → tileUpdated → updateNeighborsAt`），114 的测试因当时邻居分派未接而保持 static；
6. `update_neighbors_at` 仍只分派 Heavy(12/13) + Liquid(8/9/10/11)；其余方块（Bush/Cactus/Chest/Farm/Fire/Ladder/Sign/Reed...）的 `neighborChanged` 未移植（既有差异）；
7. `pending_tile_changes` 与 `tick_tile_changes` 两条广播队列的发送顺序为「tick_tile_changes 后 pending」（源为各 `setTile` 当时广播，时间顺序）；
8. `tick_pending_ticks` 的 `insta_tick` 分支仍只调 `tile_heavy::tile_tick`（源 `instaTick` 时立即 `Tile::tick` 任意 id；instaTick 默认 false，差异登记）；
9. `add_to_tick_next_tick` 的 `insta_tick` 分支同样只 heavy（同上，instaTick 未用于液体调度）；
10. 源 `Level::swap` 未迁移（既有）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `tile_liquid` 的 `on_place`/`neighbor_changed`/`update_liquid`/`set_dynamic` 与源等价；
- [x] `update_neighbors_at`/`on_tile_place` 液体分派；`tick_pending_ticks` 通用分派 + `tick_tile_changes` extend；
- [x] `pending_tile_changes` 广播（`ServerLevel::tick`）；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-5：液体邻居/onPlace/updateLiquid + tickPendingTicks 通用分派 |
| 实现 | 新模块 `mc-world/src/tile_liquid.rs`（`is_liquid_tile`/`is_water_tile`/`is_lava_tile`/`OBSIDIAN_ID=49`/`STONE_BRICK_ID=4`/`tick_delay`/`update_liquid`/`on_place`/`neighbor_changed`/`set_dynamic`）；`level.rs`：`update_neighbors_at` 液体分支、`on_tile_place` 8..=11、`tick_pending_ticks` 通用分派（heavy→tile_heavy，其余→tick_tile + extend 到 tick_tile_changes）、`Level::tick` 的 `tick_tile_changes` 改 extend、新字段 `pending_tile_changes`；`tile_tick.rs` 复用 `tile_liquid::tick_delay`；`server_level.rs` 广播 `pending_tile_changes` |
| 测试 | `mc-world` `golden_level` **36/36**（+4：静态水 9 邻居通知 → 8 + 调度 delay 5 / 岩浆 data0+水 → obsidian 49、data3+水 → stoneBrick 4、data5 不转换（上方水）/ 动态 onPlace 调度 5/30 而静态 9/11 不调度 / `Level::tick` 走 tickPendingTicks 执行 `liquid_tick` 下流并收集变更）；`mc-world` `golden_tile_tick` **20/20**（3 个 PORT-NET-114 液体用例期望按源修正：静态被邻居通知 re-dynamicize）；`mc-net --lib` 304/304（+1 `tick_broadcasts_pending_tile_changes`，端到端 lava+water→obsidian→UpdateBlock）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) 源 `LiquidTileStatic::neighborChanged` → `super::neighborChanged`（updateLiquid）+ `setDynamic`（9→8/11→10 + addToTickNextTick 5/30）；(2) `updateLiquid` 仅 lava：z-1/z+1/x-1/x+1/y+1 邻水 → data==0 obsidian(49)、data<=4 stoneBrick(4)（y-1 源注释 `// NM`）；(3) **`tickPendingTicks` 原 Rust 仅 `tile_heavy::tile_tick`** → 非重型（液体 setDynamic/onPlace 调度）永不 tick；本卡改为通用 `tick_tile::tick_tile` + `tick_tile_changes` extend（`=`→`extend` 防覆盖）；(4) 源 `setTileAndData` → `tileUpdated` → `updateNeighborsAt` → 相邻静态液体被 `LiquidTileStatic::neighborChanged` re-dynamicize（PORT-NET-114 测试期望据此修正）；(5) `setDynamic` 源 `setTileAndDataNoUpdate` + 不 `sendTileUpdated` → Rust `set_tile_no_update`+`set_data`，不收集广播；(6) 新增 `pending_tile_changes`（updateLiquid 的 setTile → UpdateBlock 广播） |
| 后续 | 阶段 4b 全部完成；下一阶段 4c（客户端联机接入，待开卡） |

