---
id: PORT-NET-112
title: "ADR-002 阶段 4b-3c-3b-2：LeafTile 18/254 的 tick（UPDATE_LEAF_BIT 条件 + checkBuffer 6 邻洪泛 + die）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_tick.rs
  - crates/mc-world/tests/golden_tile_tick.rs
  - docs/rewrite/tasks/PORT-NET-112.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-111]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

移植源 `LeafTile::tick`（LeafTile.h:80-143）：`(data & UPDATE_LEAF_BIT(4)) != 0 && (data & PERSISTENT_LEAF_BIT(8)) == 0` 时，
在 `REQUIRED_WOOD_RANGE = 4` 的 ±4 立方内以 `checkBuffer`（32³，中心 WO=16）做 6 邻洪泛（`treeTrunk(17) → 0`、
`leaves(18) → -2`、其余 `-1`；`i = 1..=4` 把 `== i-1` 的 6 邻中 `== -2` 格置 `i`）；中心 `mid >= 0` →
`setDataNoUpdate(data & ~UPDATE_LEAF_BIT)`；否则 `die`（`spawnResources(data & LEAF_TYPE_MASK, odds=0)` + `setTile(0)`）。
该 tick 覆盖 leaves(18) 与 leaves_carried(254) 两个 id（源 `LeafTile` 两个实例都 `setTicking(true)`）。

源路径：
- `cpp/handheld/src/world/level/tile/LeafTile.h:20-29`（`LEAF_TYPE_MASK=3`、`REQUIRED_WOOD_RANGE=4`、`PERSISTENT_LEAF_BIT=8`、`UPDATE_LEAF_BIT=4`；源注释：相对桌面版两位相反）；
- `cpp/handheld/src/world/level/tile/LeafTile.h:80-143`（tick）；`:200-203`（die）；`:165-177`（spawnResources 覆写，Rust PORT-NET-072 已移植）；
- `cpp/handheld/src/world/level/tile/LeafTile.h:61-76`（onRemove 用 `setDataNoUpdate(data | UPDATE_LEAF_BIT)` 标记周边叶子；Rust onRemove 未接——差异登记）；
- `cpp/handheld/src/world/level/Level.cpp:705-727` 附近 `hasChunksAt`（Rust `Level::has_chunks_at_box`）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 无木衰变 | leaf 18 data=4（UPDATE）、±4 内无 17 | `die`：tile→0；返回 `[(8,63,8)]` | L1 |
| 有木清标记 | leaf 18 data=4、邻位 17（dist 1） | `mid>=0` → `set_data(data & ~4 = 0)`；tile 仍 18；返回空（源 setDataNoUpdate 不广播） | L1 |
| 范围外木 | 木在 dist 5（r=4 之外） | 不参与洪泛 → `die` | L1 |
| 持久叶 | data = 4\|8（12） | 直接返回，不变 | L1 |
| 无标记叶 | data = 0 | 直接返回，不变 | L1 |
| 客户端 | `is_client_side=true` | 直接返回 | L1 |
| 254 | `tick_tile(&mut level, 254, ...)` | 与 18 同一实现（dispatch `18 \| 254`） | L1 |

## 3. 源行为笔记

- `LeafTile::tick`：`if (isClientSide) return;` `currentData = getData; if ((currentData & UPDATE_LEAF_BIT) != 0 && (currentData & PERSISTENT_LEAF_BIT) == 0) { r=4; r2=5; W=32; WW=1024; WO=16; if (!checkBuffer) checkBuffer = new int[32*32*32]; if (hasChunksAt(x-r2,y-r2,z-r2,x+r2,y+r2,z+r2)) { 扫描 ±4 立方填 0/-2/-1；for i=1..=4 顺序扫 ±4 立方，值==i-1 时把 6 邻中 -2 置 i } int mid = checkBuffer[WO*WW + WO*W + WO]; if (mid >= 0) setDataNoUpdate(x,y,z, currentData & ~UPDATE_LEAF_BIT); else die(level,x,y,z); }`；
- `die`：`spawnResources(level,x,y,z, getData & LEAF_TYPE_MASK, 0)` + `setTile(x,y,z, 0)`；
- `LeafTile::spawnResources`（:165-177）：`nextInt(20)==0` → `popResource(sapling, aux=data & LEAF_TYPE_MASK)`；`(data & LEAF_TYPE_MASK) == NORMAL && nextInt(200)==0` → `popResource(apple)`；
- `LeafTile::onRemove`（:61-76）：±1 立方内 leaves 的 data `|= UPDATE_LEAF_BIT`（`setDataNoUpdate`）。

## 4. 映射设计

- `crates/mc-world/src/tile_tick.rs`：新增常量 `REQUIRED_WOOD_RANGE=4`、`UPDATE_LEAF_BIT=4`、`PERSISTENT_LEAF_BIT=8`；`fn leaf_tick(level, x, y, z) -> Vec<(i32,i32,i32)>`；`tick_tile` 分派 `18 | 254 => leaf_tick`；
  - `check_buffer: Vec<i32>`（32³，0 初始化）；扫描与洪泛按源顺序（xo → yo → zo 嵌套，`i=1..=4`）；中心索引 `wo*ww + wo*w + wo`；
  - `mid >= 0` → `level.set_data(x,y,z, current_data & !4)`，不 push 变更（源 setDataNoUpdate）；
  - `mid < 0` → `tile_drop::spawn_resources(level, 18, x, y, z, data & LEAF_TYPE_MASK, 0.0, &mut random)` + `set_tile(0)` → push 变更；`level.random` 取/回写；
- 测试：`golden_tile_tick.rs` +2（无木衰变/有木清标记/范围外木、持久叶/无标记叶）。

差异登记：
1. 源 `checkBuffer` 为成员数组 `new int[32³]` **未清零**（未初始化/跨调用残留，属 UB）；Rust 每次 `leaf_tick` 分配 0 初始化（外圈 11/21 索引恒 0）；
2. 源 `hasChunksAt(x-r2,y-r2,z-r2,x+r2,y+r2,z+r2)` → Rust `Level::has_chunks_at_box`（同名语义）；
3. 源 `setDataNoUpdate` 不触发 `tileChanged` → 不收集到 `Level.tick_tile_changes`（不广播 `UpdateBlock`）；`die` 的 `setTile(0)` 收集并广播；
4. 源 `LeafTile::onRemove` 的 `setDataNoUpdate(data | UPDATE_LEAF_BIT)`（标记周边叶）尚未在 Rust `Level::set_tile` 的 onRemove 钩子接线（既有 PORT-NET-085 差异）；本卡仅 tick 侧；
5. `LeafTile::tick` 的 `spawnResources` 覆写（PORT-NET-072）已存在（odds 被忽略，源同）；
6. 源 `tile_drop::resource(18)` = `TILE_SAPLING`(6)、`spawn_resources_aux_value` = `data & LEAF_TYPE_MASK` 已存在；
7. `leaves_carried`(254) 与 `leaves`(18) 共用 tick（源两实例均 setTicking(true)）；`die` 用 `spawn_resources(18, ...)`；
8. 其它 `shouldTick` 方块（Cactus 81 / Reed 83 / Bush 37/38 / Liquid 8/10/11）留 4b-3c-3c。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `LeafTile::tick` 的 UPDATE/PERSISTENT 条件、洪泛、清标记、`die` 与源等价；
- [x] 变更收集（die 的 set_tile）与不收集（清标记的 set_data）符合源 `tileChanged` 语义；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3b-2：LeafTile tick |
| 实现 | `mc-world::tile_tick::leaf_tick`（`REQUIRED_WOOD_RANGE=4`、`UPDATE_LEAF_BIT=4`、`PERSISTENT_LEAF_BIT=8`；32³ `check_buffer` 0 初始化；±4 扫描 `17→0 / 18→-2 / 其余 -1`；`i=1..=4` 6 邻洪泛；中心 `mid>=0` → `set_data(data & ~4)` 不广播；否则 `tile_drop::spawn_resources(18, data&3, 0.0)` + `set_tile(0)` 并收集变更）；`tick_tile` 分派 `18 \| 254` |
| 测试 | `mc-world` `golden_tile_tick` **13/13**（+2：无木衰变 / 邻位木清 UPDATE 位且不广播 / 距离 5 木仍 die；持久叶/无标记叶不处理）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) 源 `checkBuffer` 未清零（成员 `new int[32³]`，跨调用残留，UB）→ Rust 每 tick 0 初始化；(2) 源清 UPDATE 位用 `setDataNoUpdate`（不触发 `tileChanged`）→ 不收集到 `tick_tile_changes`、不广播；`die` 用 `setTile(0)` 收集并广播；(3) 洪泛 `xo→yo→zo` 顺序与源一致（`i=1..=4`）；(4) `leaves_carried`(254) 与 `leaves`(18) 共用 tick，`die` 固定用 `spawn_resources(18,...)`；(5) 源 `LeafTile::onRemove` 的 UPDATE 位标记未接（既有差异） |
| 后续 | PORT-NET-113：4b-3c-3c Cactus 81 / Reed 83 / Bush 37-38 / Liquid 8/10/11；PORT-NET-114：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

