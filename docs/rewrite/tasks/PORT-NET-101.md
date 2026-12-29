---
id: PORT-NET-101
title: "阶段 3 差异收敛：Tile::use 子集 2 — TrapDoorTile::use/setOpen（96）+ FenceGateTile::use（107）+ 服务端接线"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_use.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-world/tests/golden_tile_use.rs
  - docs/rewrite/tasks/PORT-NET-101.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-100, PORT-WORLD-019]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-100 登记的差异：「仅门（64/71）的 `Tile::use` 已移植；其余 `Tile::use` 覆写（床/箱子/工作台/熔炉/openContainer、TrapDoorTile、FenceGateTile 等）未移植」。
本卡移植活板门（`TrapDoorTile::use` / `setOpen`，id 96）与栅栏门（`FenceGateTile::use`，id 107），并在服务端 `handle_use_item` 接入。

源路径：
- `TrapDoorTile::use(Level*, int, int, int, Player*)`（TrapDoorTile.cpp:65-73）；
- `TrapDoorTile::setOpen(Level*, int, int, int, bool)`（TrapDoorTile.cpp:75-84）；
- `FenceGateTile::use(Level*, int, int, int, Player*)`（FenceGateTile.h:70-87）；
- `FenceGateTile::DIRECTION_MASK=3`、`OPEN_BIT=4`、`isOpen`、`getDirection`（FenceGateTile.h:21-23,89-95）；
- `Tile::trapdoor`（Tile.cpp:240：`TrapDoorTile(96, Material::wood)`）；`Tile::fenceGate`（Tile.cpp:247：`FenceGateTile(107, 4)`）；
- `LevelEvent::SOUND_OPEN_DOOR = 1003`（LevelEvent.h:10）；
- `ServerSideNetworkHandler::handle(UseItemPacket*)`（:500-532）：`if (t && t->use(level, x, y, z, player)) return;`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 活板门使用 | 96 data=2（dir2/closed） | handled=true、sound=true、changed=Some((x,y,z))；data→6（dir2\|open4） | L1 |
| 活板门再次使用 | 96 data=6 | data→2（`^ 4`，方向保留） | L1 |
| 活板门 setOpen | 关闭 + false / 打开 + true | `(None,false)`；切换时 `(Some((x,y,z)), true)` 且 data→4 | L1 |
| 非活板门 | tile != 96 | `trapdoor_use` = `(false,None,false)` | L1 |
| 栅栏门开启（对向） | 107 data=0（dir0），yRot=180 | dir = floor(180*4/360+0.5)&3 = 2；原方向 0 == (2+2)%4 → data=2\|4=6；sound=true | L1 |
| 栅栏门关闭 | 107 data=6，任意 yRot | data→2（`data & ~4`，方向位保留）；sound=true | L1 |
| 栅栏门开启（同向朝向） | 107 data=2，yRot=0 | dir=0；current 2 == (0+2)%4 → data=0\|4=4 | L1 |
| 栅栏门非对向朝向 | 107 data=0，yRot=90 | dir=1；current 0 != (1+2)%4=3 → 方向保持 0 → data=4 | L1 |
| 非栅栏门 | tile != 107 | `fence_gate_use` = `(false,None,false)` | L1 |
| `use_tile` 分派 | 96/107/其它（64 门不在本模块） | 仅 96/107 处理，其它 `(false,None,false)` | L1 |
| 服务端使用活板门 | UseItemPacket(x=4,y=64,z=4, item=null)，tile=96 data=2 | sink.all=[UpdateBlock(4,4,64,96,6)]；sink.except=[(owner, LevelEvent(1003,4,64,4,0))]；data→6 | L1 |
| 服务端使用栅栏门 | tile=107 data=0，player.y_rot=180 | UpdateBlock(5,4,64,107,6)；LevelEvent(1003,5,64,4,0)；data→6；第二次使用→data=2（UpdateBlock block_data=2） | L1 |

## 3. 源行为笔记

- `TrapDoorTile::use`（TrapDoorTile.cpp:65-73）：`if (material == Material::metal) return true;`；`dir = level->getData(x,y,z);`
  `level->setData(x,y,z, dir ^ 4);` `level->levelEvent(player, SOUND_OPEN_DOOR, x,y,z, 0); return true;`；
- `TrapDoorTile::setOpen`（:75-84）：`wasOpen = (dir & 4) > 0; if (wasOpen == shouldOpen) return; setData(x,y,z, dir ^ 4); levelEvent(NULL, SOUND_OPEN_DOOR, x,y,z, 0);`；
- `FenceGateTile::use`（FenceGateTile.h:70-87）：读取 data；若 `isOpen(data)` → `setData(x,y,z, data & ~OPEN_BIT)`；否则
  `dir = ((Mth::floor(player->yRot * 4 / 360 + 0.5f)) & 3) % 4;`；`current = getDirection(data);`
  `if (current == ((dir + 2) % 4)) data = dir;`（关闭态 data 仅含方向位）；`setData(x,y,z, data | OPEN_BIT)`；
  随后 `levelEvent(player, SOUND_OPEN_DOOR, x,y,z, 0); return true;`；
- `setData`（Level.cpp:607-622）→ `tileUpdated` → listener `tileChanged(x,y,z)`（UpdateBlockPacket）；`levelEvent` → LevelEventPacket。

## 4. 映射设计

- 新增 `crates/mc-world/src/tile_use.rs`：
  - 常量 `TRAPDOOR_ID=96`、`FENCE_GATE_ID=107`、`GATE_OPEN_BIT=4`、`FENCE_GATE_DIRECTION_MASK=3`；
  - `trapdoor_use(level,x,y,z) -> (handled, changed, play_sound)`：id 校验 96；`data ^ 4`；`set_data` 返回变化；`(true, changed, true)`；
  - `trapdoor_set_open(level,x,y,z, should_open) -> (changed, play_sound)`：`was_open == should_open` → `(None,false)`；否则 `^ 4`；
  - `fence_gate_use(level,x,y,z, y_rot) -> (handled, changed, play_sound)`：开→`data & !4`；关→按 `dir` 规则改方向并置 4；`set_data` 返回变化；`(true, changed, true)`；
  - `use_tile(level,x,y,z, y_rot)` 按 id 分派 96/107，其它 `(false,None,false)`；
  - `lib.rs` 增加 `pub mod tile_use;`；
- `crates/mc-net/src/server_handler.rs`：`handle_use_item` 在门分支之后增加活板门/栅栏门分支：
  `tile_id == 96 || 107` → 取 `level.entities[idx].mob.entity.y_rot` → `tile_use::use_tile`；`handled` 时 `changed` → `tile_changed`（UpdateBlock）；`play_sound` → `level_event(Some(player.owner), 1003, x,y,z,0, sink)`；随后 `return`；
- 测试：新增 `crates/mc-world/tests/golden_tile_use.rs`（4 项：活板门 use/setOpen、栅栏门方向规则开关、use_tile 分派）；`mc-net --lib` 新增 `server_use_item_on_trapdoor_and_fence_gate_broadcasts`。

差异登记：
1. 已移植 `Tile::use`：门（64/71，PORT-NET-100）、活板门（96）、栅栏门（107）；其余（BedTile/ChestTile/WorkbenchTile/FurnaceTile/拉杆/按钮/红石等）未移植 → false；
2. `TrapDoorTile::neighborChanged`（`attachesTo` 检查→失支撑掉落 `popResource`、`hasNeighborSignal` 驱动 `setOpen`）未移植；`FenceGateTile` 的 `mayPlace`/`setPlacedBy`/`neighborChanged` 未移植（既有）；`collision.rs` 已有活板门/栅栏门 AABB 形状；
3. `setTilesDirty` 无渲染端 → no-op；`Level::set_data` 不触发邻接方块 `neighborChanged`（既有差异）；
4. 活板门的 `material == Material::metal` 分支：0.6.1 仅木质活板门（id 96，Tile.cpp:240），无金属活板门 id；以 id 96 固定判定（差异说明）；
5. 栅栏门方向使用 `player->yRot`：Rust 取 `level.entities[idx].mob.entity.y_rot`（服务端玩家实体），`Mth::floor(v*4/360+0.5) & 3` 后 `% 4`；
6. `levelEvent(player, ...)` → `send_except(player.owner)`（源 `redistributePacket(..., source->owner)`，玩家自身不收包）；
7. `TrapDoorTile::attack` / `FenceGateTile` 攻击行为未移植；活板门/栅栏门 `setOpen` 调用方（红石信号）未移植。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `trapdoor_use`/`trapdoor_set_open` 位运算与状态守卫；
- [x] `fence_gate_use` 开/关与方向修正规则（对向 `(dir+2)%4`）；
- [x] 服务端 `handle_use_item`：活板门与栅栏门 → UpdateBlock + LevelEvent（except 玩家 owner）；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：Tile::use 子集 2（TrapDoorTile::use/setOpen + FenceGateTile::use） |
| 测试 | `golden_tile_use` **4/4**（新增）；`golden_door` 5/5、`golden_level` 29/29、`golden_mob` 22/22、`golden_kinds` 37/37、`golden_item_entity` 16/16、`golden_tile_drop` 10/10、`golden_tnt` 8/8、`golden_explosion` 11/11、`golden_heavy_tile` 9/9、`golden_mob_spawner` 13/13；`mc-net --lib` **281/281**（新增活板门/栅栏门测试）；`raknet_instance_handlers` 35/35；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 活板门 `use` 与 `setOpen` 都是 `data ^= 4`（无 composite/上下格概念），`setOpen` 有 `wasOpen == shouldOpen` 守卫；(2) 栅栏门开启时方向规则：`current == (dir+2)%4` 才把方向替换为玩家朝向 `dir`，否则保持；关闭时仅清 `OPEN_BIT` 保留方向；(3) 栅栏门方向来自 `player->yRot`，Rust 需读取服务端玩家实体 `y_rot`，故 handler 分支先取 y_rot 再调世界函数；(4) `TrapDoorTile::use` 无 tile id/材料校验（虚分派保证），Rust `use_tile` 以 id 分派 96/107 并返回 handle 标志；(5) 与门一致：UpdateBlock 与 LevelEvent 均在 `packet.item.isNull()` 之前，空手可开关。 |
| 后续 | PORT-NET-102：继续差异收敛（Tile::use：床/箱子/工作台/熔炉/拉杆/按钮；流体 onPlace；ContainerMenu/GUI；未移植实体 Arrow/Egg/Snowball/Painting；StartGame 平台层；Creeper/BedTile 调用方；服务端 AddMob/刷怪接线；mc-client ore/hoe 常量与 golden 差异专项）或 ADR-002 阶段 4 |