---
id: PORT-NET-079
title: "阶段 3 接线：服务端 Interact / UseItem / SendInventory / DropItem 一次完成（攻击 hurt 分派 + Player::drop + inventory replace/dropAll + UseItemPacket read item）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-world/src/entity/player.rs
  - crates/mc-world/tests/golden_player.rs
  - crates/mc-net/src/packet.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-079.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-010, PORT-NET-007, PORT-WORLD-024, PORT-WORLD-028, PORT-WORLD-033, PORT-WORLD-036, PORT-NET-078]
equivalence: L1
estimate: 1d
---

## 1. 目标

一次性移植 `ServerSideNetworkHandler.cpp` 四个处理器：
- `handle(InteractPacket*)`（:452-471）；
- `handle(UseItemPacket*)`（:500-532）；
- `handle(SendInventoryPacket*)`（:566-579）；
- `handle(DropItemPacket*)`（:581-590）。

支撑移植：
- `Player::drop(ItemInstance*, bool randomly)`（Player.cpp:515-549）；
- `Mob::aimDirection` 字段（Mob.h:191）；
- `GameMode::attack/interact`（GameMode.cpp:34-45）与 `Player::attack/interact`（Player.cpp:696-732）的核心；
- `GameMode::useItemOn`（GameMode.cpp:87-112，Rust 已有 `GameMode::use_item_on`）；
- `FillingContainer::replace/dropAll`（FillingContainer.cpp:330-335, 525-536）；
- `UseItemPacket::read` 的 item 构造（UseItemPacket.h:74-76）；
- `InteractPacket::Interact/Attack` 常量（InteractPacket.h:9-10）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| --- Interact --- | | | |
| level 缺失 | `handle_interact(None, ...)` | 无动作、不转发 | L1 |
| target 未命中 | `target_id` 不存在于 players/mobs/item_entities | 无动作、不转发 | L1 |
| src 非玩家 | `source_id` 为 mob / 未知 | 无动作、不转发 | L1 |
| Attack mob（空手） | src player id50、target zombie id201(health12)、noPvP/noPvM=false | `player.mob.swing()`；dmg=attack_damage()=1；`mob.hurt_base(1, Some((src.x,src.z)), ServerMobLevel)` → health 11、invulnerable_time=20、HURT 广播 `EntityEvent(201,2)`（send_all）；`send_except(Interact(pkt), source)` | L1 |
| Attack + noPvM | `adventure_settings.no_pvm=true`、target mob | 不伤害（health 不变、无广播）；仍 swing + 转发 | L1 |
| Attack + noPvP | target player 51、no_pvp=true | 不伤害；关掉后 `Player::hurt(1,false,Normal,ServerMobLevel)` → health 20→19、HURT 广播(51,2) | L1 |
| Attack item | target ItemEntity | `entity.hurt(dmg)`（仅 mark_hurt）；仍转发 | L1 |
| Interact action | target mob、action=1 | 仅 swing；不伤害（`entity->interact`/`item->interactEnemy` 未移植差异）；仍转发 | L1 |
| 未知 action | action=9 | 不 swing、仍转发（src&&entity&&isPlayer 成立） | L1 |
| --- UseItem --- | | | |
| level 缺失 / entity 未命中 | — | 无动作 | L1 |
| invisible_bedrock | `get_tile(x,y,z)==95` | 早返回（不写 aim、不放置） | L1 |
| item 为空 | `packet.item.is_null()`（itemId==0&&itemData==0） | 早返回 | L1 |
| face != 255 放置 | 选中 dirt(3)×2、click (4,64,4) face=1 | `GameMode::use_item_on`（item=inventory.get_selected() 的 ItemRef）→ `Level::tile_item_use_on` 放置到 (4,65,4)=3、`count 2→1` 写回 carried item；创造模式 count 不消耗 | L1 |
| face == 255 | packet x=16384,y=0,z=-16384 | `mob.aim_direction=(0.5,0.0,-0.5)`；`GameMode::useItem`（Item::use 未移植）无物品效果 | L1 |
| 网络读回 | `UseItemPacket::write`→`read`（跳过 packet id） | read 按源 :74-76 从 itemId/itemData 构造 `item`（null→count 0；否则 count 1） | L1 |
| --- SendInventory --- | | | |
| level 缺失 / entity 未命中 | — | 无动作 | L1 |
| replace | num_items=3, items=[264×2, null, 265×1] | `inventory.base.replace`：先 clearInventory；槽 9=264×2、10 空、11=265×1；旧槽 20 被清 | L1 |
| ExtraDrop | extra & 1、items=[264×2, 265×1] | `dropAll(false)`：每个非 linked 槽 item `Player::drop(item, randomly=true)` → 2 个 ItemEntity（throw_time=40、yd=0.2），源槽清空 | L1 |
| --- DropItem --- | | | |
| level 缺失 / 未命中 / 非玩家(mob id) | — | 无动作 | L1 |
| drop_type=0 | item 264×3、玩家 y_rot=x_rot=0 @ (1,65,2) | ItemEntity@(1, 65-0.3+0.12, 2)（位置精确）；throw_time=40；xd∈(-0.03,0.03)、zd≈0.3±0.03、yd∈(0,0.2) | L1 |
| drop_type!=0 | item 265×1 | randomly：throw_time=40、yd=0.2、|xd|,|zd|≤0.5 | L1 |
| item null | `ItemInstance::null()` | 不生成 ItemEntity | L1 |
| 适配器转发 | `ServerNetworkCallback::handle_interact/use_item/send_inventory/drop_item` | 转发至 handler（level/sink/is_creative/event_random） | L1 |
| 端到端 | 登录 + Ready 后 client 发 DropItem(264×2, dropType=1) 与 SendInventory(num=1, [265×3]) | 服务端生成掉落物（throw_time=40、yd=0.2）；背包槽 9 = 265×3 | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(InteractPacket*)`（:452-471）：`src=getEntity(sourceId)`、`target=getEntity(targetId)`；`src && target && src->isPlayer()` 时：Attack(2) → `player->swing(); gameMode->attack(player,target)`；Interact(1) → `player->swing(); gameMode->interact(player,target)`；随后无条件 `redistributePacket(packet, source)`。
- `GameMode::attack`（GameMode.cpp:39-45）：`noPvP && entity->isPlayer()` 返回；`noPvM && entity->isMob()` 返回；否则 `player->attack(entity)`。
- `Player::attack`（Player.cpp:719-732）：`dmg = inventory->getAttackDamage(entity)`（Rust attack_damage() 无 entity——源实现未用 entity）；`dmg>0` → `entity->hurt(this,dmg)`；`item != NULL && entity->isMob() && abilities.instabuild != true` → `item->hurtEnemy((Mob*)entity)`，`item->count <= 0` → `inventory->clearSlot(inventory->selected)`。
- `GameMode::interact`（:34-36）→ `Player::interact`（:696-706）：`entity->interact(this)` 非真则 `item != NULL && entity->isMob()` → `item->interactEnemy((Mob*)entity)`，`count<=0` → clearSlot。
- `ServerSideNetworkHandler::handle(UseItemPacket*)`（:500-532）：`t = Tile::tiles[getTile(x,y,z)]`；`t == invisible_bedrock(95)` 返回；`t && t->use(...)` 返回；`item.isNull()` 返回；`face==255` → `player->aimDirection.set(x/32768,y/32768,z/32768); gameMode->useItem(player, level, &packet->item)`；否则 `gameMode->useItemOn(player, level, &packet->item, x,y,z,face, Vec3(clickX+x, clickY+y, clickZ+z))`。
- `GameMode::useItemOn`（:87-112）：`item = player->inventory->getSelected()`（覆盖入参）；client 时才发 UseItemPacket；`invisible_bedrock` 早退；`t>0 && Tile::use` 真返回；item NULL 返回；creative → 备份 aux/count → `item->useOn(...)` → 恢复；else 直接 `item->useOn(...)`。
- `GameMode::useItem`（:114-130）：`item->use(level, player)`；client 发 UseItemPacket；返回值比较。
- `UseItemPacket`（UseItemPacket.h:6-84）：线上字段 x,y,z,face,itemId(short),itemData(uchar),entityId,clickX,clickY,clickZ；`read` 末尾 `item.id=itemId; item.setAuxValue(itemData); item.count=(itemId==0&&itemData==0)?0:1;`。
- `ServerSideNetworkHandler::handle(SendInventoryPacket*)`（:566-579）：`p->inventory->replace(packet->items, packet->numItems);` + `extra & ExtraDrop(1)` → `p->inventory->dropAll(false);`。
- `FillingContainer::replace`（:525-536）：`clearInventory()`；`maxCount = maxCount<0?size:min(size,maxCount)`；`base=numLinkedSlots`；`iMax = min(getContainerSize()-base, maxCount)`；`replaceSlot(base+i, newItems[i].isNull()?NULL:&newItems[i])`。
- `FillingContainer::dropAll(false)`（:330-335）→ `for i in numLinkedSlots..items.size(): dropSlot(i,false,true)`；`dropSlot`（:315-328）：`if items[slot] && count { if !onlyClear: doDrop(items[slot]->copy(), randomly); items[slot]->count=0; release; compressLinkedSlotList(slot); }`；`Inventory::doDrop`（Inventory.cpp:333-336）→ `player->drop(item, randomly)`。
- `ServerSideNetworkHandler::handle(DropItemPacket*)`（:581-590）：`p->drop(new ItemInstance(packet->item), packet->dropType != 0)`。
- `Player::drop`（Player.cpp:515-549）：null 返回；`ItemEntity(level, x, y-0.3+getHeadHeight(), z, *item)`；`throwTime = 20*2`；randomly → pow=rng*0.5、dir=rng*PI*2、xd=-sin(dir)*pow、zd=cos(dir)*pow、yd=0.2；else → pow=0.3、xd=-sin(yRot/180*PI)*cos(xRot/180*PI)*pow、zd=cos(yRot/180*PI)*cos(xRot/180*PI)*pow、yd=-sin(xRot/180*PI)*pow+0.1、pow=0.02、dir=rng*PI*2、pow*=rng、xd+=cos(dir)*pow、yd+=(rng-rng)*0.1、zd+=sin(dir)*pow。
- `Mob.h:191 Vec3 aimDirection`（使用物品/投掷方向）。

## 4. 映射设计

- `crates/mc-world/src/entity/mob.rs`：`Mob` 增 `pub aim_direction: (f32, f32, f32)`（Mob::new 初始化 (0,0,0)）。
- `crates/mc-world/src/entity/player.rs`：
  - `pub fn set_carried_item(&mut self, item: Option<ItemInstance>)`（写回 linked 槽；GameMode::useItemOn 指针修改等价）；
  - `pub fn drop(&mut self, item: ItemInstance, randomly: bool, level: &mut Level, random: &mut Random)`（源 515-549 全式；ItemEntity 经 `Level::spawn_item` 后在 `(x,y-0.3+head_height,z)` 生成、覆盖 throw_time=40 与速度）。
- `crates/mc-net/src/packet.rs`：
  - `pub mod interact { pub const INTERACT: i8 = 1; pub const ATTACK: i8 = 2; }`（InteractPacket.h:9-10）；
  - `UseItemPacket::read` 末尾按源 :74-76 构造 `item`（itemId==0&&itemData==0 → count 0，否则 count 1；aux=itemData）。
- `crates/mc-net/src/server_handler.rs`：四个 `handle_*`（`handle_interact`/`handle_use_item`/`handle_send_inventory`/`handle_drop_item`）+ `ServerNetworkCallback` 对应 trait 转发；AimDirection/攻击伤害/丢弃/背包替换按上表。
- 差异（登记）：
  1. `entity->interact(this)`（Cow/Pig/Sheep/HangingEntity/PigZombie/TripodCamera 覆写）与 `item->interactEnemy(mob)` 未移植 → Interact action 仅 swing（count<=0 clear 分支不可达）；
  2. `Tile::use`（床/箱子/工作台/门等）未移植 → 视为 false；
  3. face==255 的 `GameMode::useItem`：`item->use(level, player)`（Item::use 虚拟）未移植 → 仅写 aim_direction，无物品使用效果；
  4. `GameMode::use_item_on` 的 `Level::tile_item_use_on` 为 PORT-WORLD-024 既有子集（仅空位 set_tile + count-1；无方块放置规则/TileItem aux）；
  5. 攻击伤害：Rust `Inventory::attack_damage()` 无 entity 参数（源 `getAttackDamage(entity)` 未用 entity）；目标 Player 以 `Player::hurt(dmg,false,Difficulty::Normal,..)`（source=NULL非敌对语义，源 attacker Player 非 BaseEnemy/Arrow → 无难度调整）；目标 Mob 以 `Mob::hurt_base(dmg, Some((ax,az)), ServerMobLevel)` 表达 `Mob::hurt(this,dmg)`；目标 ItemEntity `Entity::hurt` 仅 mark_hurt；
  6. `item.hurtEnemy(mob)` 以既有 `ItemInstance::hurt_enemy()`（PORT-WORLD-025 hurt_enemy_cost）实现并写回 aux；
  7. `Level` 无 `entityIdLookup` 统一表：interact 的 src 限 players 表、target 按 players→mobs→item_entities；其余三处理器仅 players 表按 entity_id；
  8. `FillingContainer::dropAll` 的 `doDrop` 在 Rust 经 `ContainerDrop` trait 解耦（FillingContainer 无 player 绑定），由 handler 调用 `Player::drop`（等价 Inventory::doDrop）；
  9. `Player::drop` 的 ItemEntity 构造经 `ItemEntity::new_at`（随机消耗顺序与源 ctor 不同，既有差异）；随后覆盖 throw_time/速度（源构造初始速度同样被覆盖）；
  10. `send_except` 广播语义务：仅 Interact 有 redistribute；DropItem/SendInventory/UseItem 无网络输出（源同）；
  11. 源 `source` 参数在 DropItem/SendInventory/UseItem 未使用；Interact 用于 redistribute（同源）；
  12. 服务端 handler 的 `minecraft->gameMode` 以 `is_creative` 布尔注入（Creative/Creator isCreativeType=true；Survival false）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] Interact：level/target/src 守卫、Attack mob/player/item、noPvM/noPvP 门控、swing、hurt 广播、无PvP 关闭后伤害、Interact action 仅 swing、未知 action 不 swing 但转发、redistribute
- [x] UseItem：level/entity 守卫、invisible_bedrock、item null、网络 read 构造 item、face!=255 放置 + carried count 写回、创造模式不消耗、face==255 aim_direction
- [x] SendInventory：replace（clearInventory/槽 9 起/null 槽/旧槽清）、ExtraDrop → dropAll 语义（drop(randomly=true)+清槽）
- [x] DropItem：level/entity/非玩家守卫、directed 与 randomly 速度/throw_time=40/位置、null item 不生成
- [x] `Player::drop` 单测（directed/randomly/null/位置/速度范围/throw_time）
- [x] `ServerNetworkCallback` 四包转发
- [x] 端到端：登录 + Ready 后 client 发 DropItem 与 SendInventory → 服务端掉落 + 背包替换
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 Interact / UseItem / SendInventory / DropItem（一次完成）+ Player::drop + UseItemPacket read item |
| 测试 | `golden_player` **26/26**（新增 `player_drop_spawns_item_entity_with_throw_time_and_velocity`）；`mc-net --lib` **242/242**（新增 5：`handle_drop_item_drops_thrown_item_for_player`、`handle_send_inventory_replaces_and_drops_extra`、`handle_use_item_guards_placement_and_aim`、`handle_interact_attack_and_guards_redistribute`、`server_network_callback_forwards_remaining_handlers`）；`raknet_instance_handlers` **27/27**（新增 `server_drop_item_and_send_inventory_after_login`）；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) `UseItemPacket::read` 此前未按源 `:74-76` 由 itemId/itemData 构造 `item`（网络包 item 恒 null → handler 恒早退）——本卡修复；(2) `aimDirection` 是 **Mob.h:191** 的 Mob 字段（非 Player），Rust 放 Mob；(3) Interact 的 `redistributePacket` 在 `src&&target&&isPlayer` 成立后**无条件**发送（即使 action 未知）；(4) Attack 目标为 Player 时 `Player::hurt` 走 is_hostile=false（源 attacker Player 非 BaseEnemy/Arrow）；目标 Mob 用 `hurt_base(Some((ax,az)))` 走 hurtDir/knockback；目标 ItemEntity `Entity::hurt` 仅 mark_hurt；(5) `dropAll(false)` → `dropSlot(i,false,true)` → `Player::drop(item, randomly=true)`；(6) `drop` 速度：directed 基线 zd=0.3（y_rot=0 时）+ 随机扰动 ≤0.02，randomly 时 yd=0.2。 |
| 后续 | PORT-NET-080：服务端 ContainerClose/ContainerSetSlot/SignUpdate 或客户端实体/装备/容器/StartGame 等剩余处理器（待选） |