---
id: PORT-NET-149
title: "ADR-002 阶段 4c 后续-32：iconcrack 的 TileItem 图标映射（源 TileItem setIcon getTexture(2)）；heightOffset 等价关闭"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-149.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-148]
equivalence: L1
estimate: 0.2d
---

## 0. 范围（PORT-NET-148 §4 登记的剩余差异）

1. `iconcrack` 的 `Item::getIcon(0)`：Rust `ItemDef.icon` 对 TileItem 家族记 -1（依赖 tile 纹理表）→ 补映射；
2. 粒子 `heightOffset` 未单独建模（源 `Particle::Particle` 的 `heightOffset = bbHeight/2`；`Entity::setPos` 的 `bb.y0 = y - heightOffset`）→ 等价关闭。

## 1. 目标

1. 新增 `pub fn breaking_item_icon(item_id: i32) -> i32`（源 `Item::getIcon(0)`；Item.h:244-246）：
   - `item_table::item(item_id)` 不存在 → 0；
   - `def.icon >= 0` → 直接返回（普通物品；Snowball id=332 → icon 14）；
   - TileItem 家族（`icon = -1`）：源 `TileItem` 构造 `setIcon(Tile::tiles[id_+256]->getTexture(2))` →
     `tile_texture(tile_id)`；tile_id 取：`Tile{parent}`/`AuxTile{parent}` → parent；`TilePlanter{tile_id}` → tile_id；
     `ClothTile`/`SlabTile`/`SaplingTile`/`LeafTile` → def.id（Rust item_table 中 TileItem 家族 id 即 tile id）；其它 → 0；
2. `drain_client_effects` 的 `"iconcrack"` 改名用 `breaking_item_icon(data)`；
3. `heightOffset`：源 `Particle::Particle`（Particle.cpp:15-16）：`setSize(0.2,0.2); heightOffset = bbHeight/2;`；
   源 `Entity::setPos`：`bb.y0 = y - heightOffset + ySlideOffset`；Rust `Particle::move_particle`（PORT-NET-148）用
   `bb = [x-w/2, y-h/2, ..., x+w/2, y+h/2, ...]`（`w=bb_width/2,h=bb_height/2`）→
   `y - h = y - bbHeight/2` 与源 `y - heightOffset` 等价（`ySlideOffset=0`）；无需单独字段 → 差异关闭。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 普通物品 icon | `breaking_item_icon(332)` | 14（Snowball icon） | L1 |
| 2 | TileItem icon | `breaking_item_icon(1)`（kind Tile{parent:1}） | `tile_texture(1)`（源 getTexture(2)） | L1 |
| 3 | 未知物品 | `breaking_item_icon(-12345)` | 0 | L1 |
| 4 | 粒子 bb 等价 | 默认 Particle bb=0.2×0.2；move_particle y0=y-0.1 | 与源 heightOffset=bbHeight/2 & bb.y0=y-heightOffset 一致 | L1 |

## 3. 源行为笔记

- `Item::getIcon(int auxValue)`（Item.h:244-246）：返回 `icon`；
- `TileItem::TileItem(int id_)`（TileItem.h:27-30）：`tileId = id_ + 256; setIcon(Tile::tiles[id_+256]->getTexture(2));`；
- Rust `item_table::ItemDef`（item_table.rs:164-169）：`id`（TileItem = tile id）、`icon`（TileItem 依赖 tile 纹理表记 -1）；
- `ItemKind`：`Tile{parent}`/`AuxTile{parent}`/`TilePlanter{tile_id}`/`ClothTile`/`SlabTile`/`SaplingTile`/`LeafTile`；
- `Particle::Particle`（Particle.cpp:15-16）：`setSize(0.2f,0.2f); heightOffset = bbHeight/2;`；
- `Entity::setPos` bb：`x - bbWidth/2, y - heightOffset + ySlideOffset, z - bbWidth/2 .. x + bbWidth/2, y - heightOffset + ySlideOffset + bbHeight, z + bbWidth/2`；
- `Particle::scale`（Particle.cpp:47-52）已由 PORT-NET-148 移植（setSize + size*=scale）。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`breaking_item_icon`；`iconcrack` 分发使用；测试；
- 差异登记：
  1. Cloth/Slab/Sapling/Leaf 以 `def.id` 作为 tile id 计算 `tile_texture`：Rust item_table 中这些 TileItem 家族 id 与 tile id 相同（Tile 家族 id 1..）；
     若某子类源 tileId 与 item id 不同（如 Slab 双台阶映射）需后续核对；
  2. `tile_texture` 为 Rust 既有侧面纹理索引（与源 `getTexture(2)` 对齐，PORT-CLIENT-071/091）；
  3. `heightOffset` 等价已关闭（无独立字段；move_particle bb 半高 = 源 heightOffset）；
  4. 其余剩余差异保留：`ParticleEngine::tick(&level)` 兼容入口固定种子 0；`visible` 遮挡/视锥剔除未建模；
     重建时间预算 Instant 近似；`getTimeMs()` 基准（UNIX_EPOCH vs 源平台计时）不可确定对拍。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `breaking_item_icon` 覆盖普通物品/TileItem 家族/未知 id；`iconcrack` 使用；
- [x] heightOffset 等价论证记录；
- [x] 测试通过；全量回归/fmt/clippy/golden 通过；证据回填。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-32：iconcrack TileItem 图标映射；heightOffset 等价关闭 |
| 实现 | `play.rs`：`breaking_item_icon`（普通物品 icon / TileItem tile_texture 家族 / 未知 0）+ `iconcrack` 使用；测试 |
| 测试 | `mc-client --lib` **95/95**（+1 `breaking_item_icon_resolves_plain_and_tile_items`）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | `ParticleEngine::tick` 兼容入口种子 0；`visible` 遮挡/视锥剔除未建模；时间预算 Instant 近似；`getTimeMs()` 基准不可确定对拍；Cloth/Slab/Sapling/Leaf tile id 映射假设 |
