---
id: PORT-NET-100
title: "阶段 3 差异收敛：Tile::use 子集 — DoorTile::use / setOpen（木门开关 + UpdateBlock + SOUND_OPEN_DOOR 广播）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_door.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-world/tests/golden_door.rs
  - docs/rewrite/tasks/PORT-NET-100.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-041, PORT-NET-091, PORT-WORLD-019]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-099/091 登记的差异：「`Tile::use`（床/箱子/工作台/门等方块交互）：Rust 未移植 → `tile_use` 视为 false」。
本卡移植门（木门 64 / 铁门 71）的 `DoorTile::use` / `DoorTile::setOpen`，并在服务端 `handle_use_item` 接入。

源路径：
- `DoorTile::use(Level*, int, int, int, Player*)`（DoorTile.cpp:110-126）；
- `DoorTile::setOpen(Level*, int, int, int, bool)`（DoorTile.cpp:133-149）；
- `DoorTile::getCompositeData`（DoorTile.cpp:214-230；Rust `collision::door_composite_data`）；
- `DoorTile::C_OPEN_MASK / C_LOWER_DATA_MASK / C_IS_UPPER_MASK`（DoorTile.h:20-25）；
- `Tile::door_wood` / `door_iron`（Tile.cpp:215/221：`DoorTile(64, Material::wood)` / `DoorTile(71, Material::metal)`）；
- `LevelEvent::SOUND_OPEN_DOOR = 1003`（LevelEvent.h:10）；
- `Level::setData`（Level.cpp:607-622）→ `tileUpdated` → `tileChanged`（ServerSideNetworkHandler :43-52）；`Level::levelEvent`（Level.cpp:968-972）→ ServerSideNetworkHandler `levelEvent`（:689-693）；
- `ServerSideNetworkHandler::handle(UseItemPacket*)`（:500-532）：`if (t && t->use(level, x, y, z, player)) return;`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 木门下格使用（关闭） | 下格 64 data=0（dir0/closed）、上格 data=8 | `use_tile` → handled=true、changed=Some((x,y,z))、sound=true；下格 data→4；上格不变 | L1 |
| 木门再次使用 | 下格 data=4 | 下格 data→0（`(composite & 7) ^ 4`） | L1 |
| 木门上格使用 | 下格 data=0、上格 data=8 | changed=Some((x,y-1,z))；下格 data→4；上格数据不变 | L1 |
| 方向/铰链位保留 | 下格 data=3、上格 data=9 | 下格→7（dir3|open4），再上格使用→3（铰链位不进下格写入） | L1 |
| 铁门使用 | 71 data=0 上下格 | handled=true（源 `material==metal → return true`）；changed=None、sound=false、数据不变 | L1 |
| 非门方块 | tile=1 | `use_tile` = (false, None, false) | L1 |
| `set_open` | 关闭门 + true | changed=Some((x,y,z))、sound=true、data→4；再 true → (None,false)；上格 setOpen(false) → 写下格 y-1 | L1 |
| 服务端使用木门 | UseItemPacket(x=4,y=64,z=4, item=null) | sink.all=[UpdateBlock(x=4,z=4,y=64,id=64,data=4)]；sink.except=[(player.owner, LevelEvent(1003,4,64,4,0))]；门 data→4；不消耗/不放置物品 | L1 |
| 服务端使用木门上格 | y=65 | UpdateBlock 写向下格 (4,64,4) data=0；LevelEvent 坐标为使用坐标 (4,65,4) | L1 |
| 服务端使用铁门 | 71 | handled=true 但无包（all/except 空）；数据不变 | L1 |

## 3. 源行为笔记

- `DoorTile::use`（:110-126）：`if (material == Material::metal) return true;`；`composite = getCompositeData`；
  `lowerData = composite & 7; lowerData ^= 4;`；`if ((composite & 8) == 0) setData(x,y,z, lowerData) else setData(x, y-1, z, lowerData)`；
  `setTilesDirty(...)`；`levelEvent(player, SOUND_OPEN_DOOR, x, y, z, 0)`；`return true`；
- `DoorTile::setOpen`（:133-149）：`isOpen == shouldOpen` → return；否则同 bit 切换 + `levelEvent(NULL, SOUND_OPEN_DOOR, x,y,z,0)`；
- `DoorTile::getCompositeData`：上格 data 的 bit0 为铰链、下格 data 的 bit 0..2 为方向/open；组合 `(lower & 7) | (isUpper?8:0) | (hinge?16:0)`；
- `Level::setData`（Level.cpp:607-622）：`setDataNoUpdate` 成功 → `tileUpdated(x,y,z,getTile)` → listener `tileChanged(x,y,z)`（UpdateBlockPacket 广播，含 block id + data）；
- `Level::levelEvent`（Level.cpp:968-972）：遍历 `_listeners` → `ServerSideNetworkHandler::levelEvent(source, type,x,y,z,data)`（:689-693）→ `LevelEventPacket` 经 `redistributePacket(..., source?source->owner:GetMyGUID())` → `send_except(owner)`。

## 4. 映射设计

- 新增 `crates/mc-world/src/tile_door.rs`：
  - 常量 `DOOR_WOOD_ID=64`、`DOOR_IRON_ID=71`、`SOUND_OPEN_DOOR=1003`、`DOOR_C_OPEN_MASK=4`、`DOOR_C_LOWER_DATA_MASK=7`、`DOOR_C_IS_UPPER_MASK=8`；
  - 私有 `toggle`（共享位运算：`(composite & 7) ^ 4` 写入下格坐标（未上格 `(x,y,z)` / 上格 `(x,y-1,z)`），`set_data` 返回是否变化）；
  - `pub fn use_tile(level, x,y,z) -> (handled, Option<changed_coord>, play_sound)`：铁门→`(true,None,false)`；木门→`door_composite_data` + toggle + `(true, changed, true)`；非门→`(false,None,false)`；
  - `pub fn set_open(level, x,y,z, should_open) -> (Option<changed_coord>, play_sound)`：状态相同→`(None,false)`；否则 toggle + true；
  - `lib.rs` 增加 `pub mod tile_door;`；
- `crates/mc-net/src/server_handler.rs`：`handle_use_item` 在 TNT 分支之后、`packet.item.is_null()` 之前增加门分支：
  `tile_id == 64 || tile_id == 71` → `use_tile`；`handled` 时 `changed` → `self.tile_changed(level, cx,cy,cz, sink)`（UpdateBlock），`play_sound` → `self.level_event(Some(level.entities[idx].owner), 1003, x,y,z,0, sink)`（LevelEvent，排除玩家自身 owner）；随后 `return`（源 `use` 返回 true 即结束）；
- 测试：新增 `crates/mc-world/tests/golden_door.rs`（5 项：木门开关/方向铰链位/铁门/非门/`set_open`）；`mc-net --lib` 新增 `server_use_item_on_door_toggles_and_broadcasts_tile_and_sound`。

差异登记：
1. 仅门（木门 64 / 铁门 71）的 `Tile::use` 已移植；其余 `Tile::use` 覆写（BedTile::use 睡眠、ChestTile/WorkbenchTile/FurnaceTile 的 openContainer、TrapDoorTile、FenceGateTile、Lever/Button 等）未移植 → false（差异保持）；
2. `setTilesDirty`（渲染/网络 dirty 通知）无渲染端 → no-op；
3. `Level::set_data` 不触发邻接更新（源 `tileUpdated` 对 `Tile::sendTileData` 方块只 tileChanged；Rust `set_data` 文档登记 `updateNeighborsAt` 未建模）→ 门开关不触发邻接方块 `neighborChanged`（既有差异）；
4. `levelEvent(player,...)`：源 `redistributePacket(..., source->owner)` → `send_except(player.owner)`，玩家自身不收到 SOUND_OPEN_DOOR 包（按源保持）；
5. `DoorTile::attack`（`Tile::attack` 的 source 实现是 `use`，见 DoorTile.cpp:108-109）未移植；门被破坏时 `spawnResources`（PORT-NET-072 已有 DoorTile getResource 掉落）未额外改动；
6. `setTilesDirty` 与 `setOpen` 的调用方（门自动关闭/红石等）未移植；`DoorTile::neighborChanged`（门被支撑破坏/掉落）未移植（既有差异）；
7. `door` 在 `Tile::use` 返回前不检查 `packet.item`（源一致）；`UseItemPacket.item` 为 null 时仍执行门切换。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `DoorTile::use` 的木门位运算/上下格坐标/开关切换/铁门早返回/非门 false；
- [x] `DoorTile::setOpen` 状态守卫与切换；
- [x] 服务端 `handle_use_item`：木门 → UpdateBlock + LevelEvent（except 玩家 owner）；上格使用坐标语义；铁门无包；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：DoorTile::use / setOpen（Tile::use 子集） |
| 测试 | `golden_door` **5/5**（新增：木门开关、方向/铰链位、铁门、非门、set_open）；`golden_level` 29/29、`golden_mob` 22/22、`golden_kinds` 37/37、`golden_item_entity` 16/16、`golden_tile_drop` 10/10、`golden_tnt` 8/8、`golden_explosion` 11/11、`golden_heavy_tile` 9/9、`golden_mob_spawner` 13/13；`mc-net --lib` **280/280**（新增门交互测试）；`raknet_instance_handlers` 35/35；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 门占两格，`composite` 数据：下格低 3 位（dir bits0-1 + open bit4 混杂在 7 内）、上格 bit3 表示上格、上格 bit0 为右铰链；`use` 切换下格 `data ^= 4` 并写回下格坐标，上格使用也写下格 `y-1`；(2) 源 `use` 对铁门直接 `return true`（不响不切），与木门区分只在 `material`；(3) 源 `levelEvent(player, SOUND_OPEN_DOOR, x,y,z,0)` 传的是使用时的坐标（上格使用时事件坐标也是上格），而 UpdateBlock 用下格坐标；(4) `redistributePacket(..., source->owner)` → 玩家自身被排除在 LevelEvent 接收者外；(5) 源 `Tile::use` 在 `packet.item.isNull()` 检查之前执行——空手也可开关门。 |
| 后续 | PORT-NET-101：继续差异收敛（Tile::use：床/箱子/工作台/熔炉；流体 onPlace；ContainerMenu/GUI；未移植实体 Arrow/Egg/Snowball/Painting；StartGame 平台层；Creeper/BedTile 调用方；服务端 AddMob/刷怪接线；mc-client ore/hoe 常量与 golden 差异专项）或 ADR-002 阶段 4 |