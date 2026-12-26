---
id: PORT-NET-110
title: "ADR-002 阶段 4b-3c-3a：Tile::tick 覆写第一批（红石矿熄灭 74→73 / 冰融化 / 雪与顶层雪融化 / 蘑菇扩散）+ tickTiles 变更广播"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_tick.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/tile_drop.rs
  - crates/mc-world/tests/golden_tile_tick.rs
  - crates/mc-net/src/server_level.rs
  - docs/rewrite/tasks/PORT-NET-110.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-109, PORT-NET-102]
equivalence: L1
estimate: 0.5d
---

## 0. ADR-002 阶段 4b-3c-3 拆分（本卡裁定）

`Tile::tick` 的 20 个 `shouldTick` 方块拆批移植：

| 批次 | 范围 | 卡 |
|---|---|---|
| 4b-3c-3a | 红石矿（74→73）/ 冰（79→9）/ 雪（80→0）/ 顶层雪（78→0）/ 蘑菇（39/40 扩散）+ tickTiles 变更广播（UpdateBlock） | PORT-NET-110（本卡） |
| 4b-3c-3b | GrassTile / TorchTile / LeafTile / CropTile / FarmTile / StemTile 生长类 | 待开卡 |
| 4b-3c-3c | CactusTile / ReedTile / Bush / LiquidTile（流动） | 待开卡 |

## 1. 目标

在 PORT-NET-109 的 `tick_tile` 分派点上填第一批 `Tile::tick` 覆写，并让 tickTiles 造成的方块变更经服务端广播 `UpdateBlock`：

- `RedStoneOreTile::tick`（lit 74 → 73）；
- `IceTile::tick`（`getBrightness(Block) > 11 - lightBlock[79]` → `spawnResources` + `setTile(9 calmWater)`）；
- `SnowTile::tick`（`getBrightness(Block) > 11` → `spawnResources(odds=0)` + `setTile(0)`）；
- `TopSnowTile::tick`（`getBrightness(Block) > 11` → `spawnResources(odds=1.0)` + `setTile(0)`）；
- `Mushroom::tick`（`nextInt(25)==0` 且周围 5 格内同 id 未达上限 → 4 次随机尝试扩散）；
- `Level::tick_tiles` 收集变更坐标（`tick_tile_changes`），`ServerLevel::tick` 广播 `UpdateBlockPacket`（源 `setTile` → `tileChanged` 监听）。

源路径：
- `cpp/handheld/src/world/level/tile/RedStoneOreTile.h:52-56`（tick）；
- `cpp/handheld/src/world/level/tile/IceTile.h:33-38`（tick）；
- `cpp/handheld/src/world/level/tile/SnowTile.h:30-35`（tick，spawnResources odds=0）；
- `cpp/handheld/src/world/level/tile/TopSnowTile.h:72-77`（tick）；
- `cpp/handheld/src/world/level/tile/Mushroom.cpp:11-39`（tick）、`:49-55`（canSurvive）；
- `cpp/handheld/src/world/level/tile/Tile.cpp:455-476`（spawnResources 基类：`odds` 判定）；
- `cpp/handheld/src/world/level/tile/SnowTile.h:22-28` / `IceTile.h:29-31` / `TopSnowTile.h:64-70`（getResource/getResourceCount）；
- `cpp/handheld/src/world/item/Item.cpp:250`（`Item::snowBall = new SnowballItem(76)`）；
- `cpp/handheld/src/world/level/Level.cpp:327-330`（`Tile::shouldTick[id]` → `tick(this, x+xo, y, z+zo, &random)`）；
- `cpp/handheld/src/network/ServerSideNetworkHandler.cpp:43-52`（`tileChanged` → `UpdateBlockPacket` 广播，PORT-NET-010 已有）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 红石矿熄灭 | tile 74 在 (x,y,z) | `set_tile(73)`（tile=73）；返回变更坐标 | L1 |
| 红石矿非 lit | tile 73 | 无变化 | L1 |
| 冰融化（暗） | tile 79、`get_light_brightness(Block) <= 11 - light_block[79]`（=8） | 不变 | L1 |
| 冰融化（亮） | tile 79、block light > 8 | `spawn_resources(79, odds=1.0)`（count=0 → 无掉落）+ `set_tile(9)` | L1 |
| 雪融化 | tile 80、block light > 11 | `spawn_resources(80, odds=0)`（count=4 但 odds=0 → 通常无掉落）+ `set_tile(0)` | L1 |
| 顶层雪融化 | tile 78、block light > 11 | `spawn_resources(78, odds=1.0)`（count=0 → 无掉落）+ `set_tile(0)` | L1 |
| 蘑菇扩散 | tile 39/40、`level.random.nextInt(25)==0`、5 格内同 id <5、可存活（`raw_brightness<13 && solid below`） | 4 次随机尝试后可能 `set_tile(x2,y2,z2,id)` | L1 |
| 蘑菇上限 | 5×9×9 内同 id ≥5 | `nextInt(25)==0` 时直接 return，不扩散 | L1 |
| 变更收集 | `tick_tiles()` 命中上述 tick 且发生 `set_tile` | `tick_tile_changes` 记坐标 | L1 |
| UpdateBlock 广播 | `ServerLevel::tick` | 对每个变更坐标广播 `UpdateBlockPacket{x,z,y,block_id,block_data}`（取 level 当前值）并清空 | L1 |
| 副产物 | `tile_drop` 资源表 | `resource_count(78)=0`、`resource_count(79)=0`、`resource_count(80)=4`；`resource(80)=332`（Rust item_table 的 snowball） | L1 |

## 3. 源行为笔记

- `RedStoneOreTile::tick`：`if (id == redStoneOre_lit->id) level->setTile(x,y,z, redStoneOre->id)`（74→73）；
- `IceTile::tick`：`if (level->getBrightness(LightLayer::Block, x,y,z) > 11 - Tile::lightBlock[id]) { spawnResources(level,x,y,z,data); setTile(x,y,z, calmWater(9)); }`（ice lightBlock=3 → >8）；
- `SnowTile::tick`：`if (getBrightness(Block) > 11) { spawnResources(level,x,y,z,data,0); setTile(0); }`（odds=0；count=4、resource=snowBall）；
- `TopSnowTile::tick`：`if (getBrightness(Block) > 11) { spawnResources(level,x,y,z,data); setTile(0); }`（odds=1.0；count=0）；
- `Mushroom::tick`：`if (random.nextInt(25)==0) { r=4,max=5; scan x±4,z±4,y-1..y+1 同 id && --max<=0 → return; 4 次 { x2=x+nextInt(3)-1; y2=y+nextInt(2)-nextInt(2); z2=z+nextInt(3)-1; if (isEmptyTile && canSurvive) {x=x2;y=y2;z=z2;} } 最后 if (isEmptyTile && canSurvive) setTile(x2,y2,z2,id); }`；
- `Mushroom::canSurvive`：`y<0 || y>=LEVEL_HEIGHT → false`；`getRawBrightness(x,y,z) < 13 && Tile::solid[below]`（`Tile::solid` = `isSolidRender()`）；
- `Tile::spawnResources(level,x,y,z,data)` = `spawnResources(..., odds=1.0)`；
- `Tile::shouldTick[id]` → `tick(level, x+xo, y, z+zo, &random)`，方块变化经 `Level::setTile` → `tileChanged` 监听 → `ServerSideNetworkHandler::tileChanged` 广播 `UpdateBlockPacket`。

## 4. 映射设计

- `crates/mc-world/src/tile_tick.rs`：
  - `pub fn tick_tile(level, id, x, y, z) -> Vec<(i32, i32, i32)>`：match `74`/`79`/`80`/`78`/`39|40` 调对应内部函数，返回 `set_tile` 成功的坐标；其余返回空；
  - `redstone_ore_tick` / `ice_tick` / `snow_tick` / `top_snow_tick` / `mushroom_tick`（用 `std::mem::replace` 取出 `level.random` 后调用 `tile_drop::spawn_resources`，再回写）；
  - `mushroom_can_survive`（`Level::get_raw_brightness(x,y,z,true) < 13 && collision::is_solid_render(below)`）；
- `crates/mc-world/src/level.rs`：
  - 字段 `pub tick_tile_changes: Vec<(i32, i32, i32)>`（默认空）；
  - `tick_tiles` 返回 `Vec<(i32, i32, i32)>`（变更坐标）；`Level::tick` 末尾 `self.tick_tile_changes = self.tick_tiles();`（每 tick 覆盖）；
- `crates/mc-world/src/tile_drop.rs`：`resource_count` 补 `78 → 0`、`79 → 0`、`80 → 4`；`resource` 补 `80 → 332`（`ITEM_SNOWBALL: i32 = 332`，Rust item_table 的 snowball id = 256 + 源 `Item::snowBall->id(76)`，PORT-NET-097 偏移规则）；
- `crates/mc-net/src/server_level.rs`：`ServerLevel::tick` 在 `level.tick()` 之后遍历 `level.tick_tile_changes` 广播 `UpdateBlockPacket`（读当前 tile/data）并清空（差异：源 `tileChanged` 在 `setTile` 当刻，Rust 在 `level.tick()` 之后；源 `sendEntityData` 在 `Level::tick` 末尾 → 排在变更广播之后）；
- 测试：`crates/mc-world/tests/golden_tile_tick.rs`（新）覆盖红石矿/冰/雪/顶层雪/蘑菇/资源表；`server_level` 单测 +1（变更 → UpdateBlock 广播并清空）；`mc-server` 无新集成测试。

差异登记：
1. 源 `tileChanged` 在 `setTile` 内即时广播；Rust 在 `ServerLevel::tick` 的 `level.tick()` 之后统一广播（顺序：变更广播 → sendEntityData → 跳夜；源：tickTiles 内 setTile → tileChanged → sendEntityData）；
2. 源 `getBrightness(LightLayer::Block, ...)` 在 `Tile::tick` 使用 `level->random`；Rust 以 `level.random` 取出传入 `spawn_resources`（同源随机源）；
3. `Mushroom::tick` 的 `random` 是源 `level->random`（tickTiles 传 `&random` = `level->random`）✓；
4. `tile_drop` 资源表此前缺 78/79/80（既有简化）；本卡按源补齐（80 = snowball 332）；
5. 源 `IceTile::tick` 的 `spawnResources` 在 `setTile` 之前调用；顺序一致；
6. `Mushroom::canSurvive` 的 `Tile::solid[below]` 用 `collision::is_solid_render`（= `tile_table::is_solid`，与源 `Tile::solid` 数组同义，PORT-WORLD 既有）；
7. 源 `getRandomPosWithin`/`tickTiles` 的未加载区块行为仍在 PORT-NET-109 登记；
8. 其它 `shouldTick` 方块的 `Tile::tick` 覆写（Grass/Torch/Leaf/Crop/Farm/Stem/Cactus/Reed/Bush/Liquid）留 4b-3c-3b/3c（`tick_tile` 返回空、无变更）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 5 个 `Tile::tick` 覆写与源等价（含 spawnResources 的 odds、资源表补齐）；
- [x] `tick_tiles` 变更收集 + `ServerLevel::tick` UpdateBlock 广播；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3a：Tile::tick 第一批 + 变更广播 |
| 新行为 | `mc-world::tile_tick::tick_tile` 分派并实现：74→73（红石矿）、79（block light > 11 - lightBlock[79]=8 → spawn_resources odds 1.0 + set_tile 9）、80（block light > 11 → spawn_resources odds 0 + set_tile 0）、78（block light > 11 → spawn_resources odds 1.0 + set_tile 0）、39/40（蘑菇：`nextInt(25)==0`、5 格上限、4 次随机尝试、canSurvive → set_tile 扩散）；返回变更坐标 |
| 资源表 | `tile_drop`：`ITEM_SNOWBALL=332`、`TILE_TOP_SNOW=78`/`TILE_ICE=79`/`TILE_SNOW=80`；`resource_count`：78/79 → 0、80 → 4；`resource`：78/80 → 332 |
| 变更广播 | `Level.tick_tile_changes`（`tick_tiles` 的变更）；`ServerLevel::tick` 在 `level.tick()` 后广播 `UpdateBlockPacket`（当前 tile/data）并清空 |
| 修正 | 修正 PORT-NET-109 的 `shouldTick` 表：源 `RedStoneOreTile` 仅 lit（74）`setTicking(true)`（RedStoneOreTile.h:20-22）→ 73 不入表；21 → 20 个 id |
| 测试 | `mc-world` 新增 `golden_tile_tick` **6/6**（红石矿 74→73 且 73 不 tick、冰阈值 8/9、雪/顶层雪 >11、蘑菇扩散（seed 确定性）、蘑菇 5 个上限、资源表）；`mc-world --lib` **83/83**（`should_tick` 20 true / 27 false）；`mc-net --lib` **301/301**（+1 `tick_broadcasts_tile_changes_from_tick_tiles`：74→73 → `UpdateBlock(73)` 广播并清空）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 关键发现 | (1) 源 `RedStoneOreTile` 仅 lit（74）`setTicking(true)`（RedStoneOreTile.h:20-22），73 不在 shouldTick（PORT-NET-109 表误列 73 → 本卡修正为 20 个 id）；(2) `tickTiles` 的 `Tile::tick` 变更经源 `setTile → tileChanged → tileChanged 广播`；Rust 在 `ServerLevel::tick` 的 `level.tick()` 后广播 `UpdateBlock`（顺序差异登记）；(3) `IceTile` 的 lightBlock=3（`tile_table::tile(79).light_block`）→ 阈值 8；(4) `SnowTile::tick` 的 `spawnResources(...,0)` odds=0（count 4 通常无掉落）；`TopSnow`/`Ice` count=0；(5) 蘑菇 `--max<=0` 为整个 tick return（5 格上限），扩散 y 由 `nextInt(2)-nextInt(2)`（左→右求值，源未指定，登记）；(6) `ITEM_SNOWBALL=332`（256 + 源 `Item::snowBall` 的 76，PORT-NET-097 偏移规则） |
| 后续 | PORT-NET-111：4b-3c-3b Grass/Torch/Leaf/Crop/Farm/Stem 生长类；PORT-NET-112：4b-3c-3c Cactus/Reed/Bush/Liquid 流动；PORT-NET-113：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

