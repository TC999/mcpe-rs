---
id: PORT-NET-065
title: "阶段 3 接线：服务端 PlayerEquipment / PlayerArmorEquipment 处理（库存/护甲覆盖 + 转发 + fillIn）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/packet.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-007, PORT-NET-010, PORT-WORLD-028, PORT-NET-064]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：服务端两个装备包处理：

- `handle(PlayerEquipmentPacket*)`（ServerSideNetworkHandler.cpp:414-439）：
  `getPlayer(source)` 命中且不是服务器自身 owner → `slot = Inventory::MAX_SELECTION_SIZE(9)`；
  `itemId==0` → `clearSlot(slot)`，否则 `ItemInstance(itemId, 128, itemAuxValue)` `replaceSlot(slot, ...)` →
  `moveToSelectedSlot(slot, true)` → `redistributePacket(packet, source)`；
- `handle(PlayerArmorEquipmentPacket*)`（:441-450）：同样前置 → `packet->fillIn(player)` → `redistributePacket(packet, source)`；
  `fillIn`（PlayerArmorEquipmentPacket.h:53-75）：`s < 0` → `setArmor(slot, NULL)`，否则 `ItemInstance(s + 256, 1, 0)`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| PlayerEquipment 前置 | level=None / 无 owner==source 玩家 / server_guid==player.owner | 无动作、无转发（源 :416-420） | L1 |
| PlayerEquipment item_id!=0 | item_id=264, aux=3 | `inventory.base.replace_slot(9, Some(ItemInstance(264,128,3)))`；`move_to_selected_slot(9, true)`（linked 槽指向 9，`get_selected()` 返回该物品）；`send_except(PlayerEquipment, source)` | L1 |
| PlayerEquipment item_id==0 | item_id=0 | `clear_slot(9)` 后 `move_to_selected_slot(9, true)`；`get_selected()` 为 None；转发 | L1 |
| PlayerArmorEquipment 前置 | 同上前置 | 无动作（源 :442-446） | L1 |
| PlayerArmorEquipment fillIn | head=54, torso=-1, legs=-1, feet=53 | `armor[0]=ItemInstance(310,1,0)`、`armor[1..3]=null`、`armor[3]=ItemInstance(309,1,0)`（源 s+256）；`send_except(packet, source)` | L1 |
| 转发排除 source | 命中 | `send_except(packet, source)`（源 redistributePacket） | L1 |
| 适配器转发 | `ServerNetworkCallback::handle_player_equipment/handle_player_armor_equipment` | 调 handler（level 注入） | L1 |
| 端到端 | 登录 + Ready 后 client 发两包 | 服务端玩家库存槽 9/护甲更新；`except` 记录对应包 | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(const RakNetGUID& source, PlayerEquipmentPacket* packet)`（:414-439）：
  ```
  if (!level) return;
  Player* player = getPlayer(source);
  if (!player) return;
  if (rakPeer->GetMyGUID() == player->owner) return;
  int slot = Inventory::MAX_SELECTION_SIZE;
  if (slot >= 0) {
      if (packet->itemId == 0) player->inventory->clearSlot(slot);
      else { ItemInstance newItem(packet->itemId, 128, packet->itemAuxValue); player->inventory->replaceSlot(slot, &newItem); }
      player->inventory->moveToSelectedSlot(slot, true);
      redistributePacket(packet, source);
  }
  ```
- `handle(const RakNetGUID& source, PlayerArmorEquipmentPacket* packet)`（:441-450）：同前置 + `packet->fillIn(player); redistributePacket(packet, source);`
- `PlayerArmorEquipmentPacket::fillIn(Player*)`（PlayerArmorEquipmentPacket.h:53-75）：
  `set(player, head, ArmorItem::SLOT_HEAD)` … `set`：`if (s < 0) p->setArmor(slot, NULL); else { ItemInstance item(s + 256, 1, 0); p->setArmor(slot, &item); }`；
  `SLOT_HEAD=0 / SLOT_TORSO=1 / SLOT_LEGS=2 / SLOT_FEET=3`（ArmorItem.h:12-15）；
  `get`：`item ? item->id - 256 : -1`（存为 signed char）。
- `Inventory::MAX_SELECTION_SIZE = 9`（Inventory.h:20）；`getPlayer(source)`（:701-705）遍历 `level->players` 比较 `owner`。

## 4. 映射设计

- `crates/mc-net/src/packet.rs`：`PlayerArmorEquipmentPacket::fill_in(&self, player: &mut Player)`：
  `head/torso/legs/feet` 分别映射 `set_armor(0..3)`：`<0` → `None`，否则 `ItemInstance::new(s as i32 + 256, 1, 0)`。
- `crates/mc-net/src/server_handler.rs`：
  - `handle_player_equipment(&mut self, level: Option<&mut Level>, source, packet, sink)`：
    `level?` → `level.entities.iter().position(|p| p.owner == source)` 未命中 return → `self.server_guid == player.owner` return →
    `slot = mc_world::inventory::MAX_SELECTION_SIZE as i32` → `clear_slot` / `replace_slot(Some(ItemInstance::new(item_id as i32, 128, aux as i32)))` →
    `move_to_selected_slot(slot, true)` → `sink.send_except(Packet::PlayerEquipment(packet.clone()), source)`；
  - `handle_player_armor_equipment(&mut self, level: Option<&mut Level>, source, packet, sink)`：同前置 → `packet.fill_in(player)` → `send_except`；
  - `ServerNetworkCallback` 实现 `handle_player_equipment` / `handle_player_armor_equipment` 转发。
- 差异（登记）：`getPlayer` 以 `level.entities` 遍历表达（同既有 get_player）；日志/LOGW 不建模；库存 clearSlot/replaceSlot 经 `inventory.base`（FillingContainer）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `PlayerArmorEquipmentPacket::fill_in` 覆盖 s<0 清槽与 s>=0 写入
- [x] `handle_player_equipment` 前置检查 / item!=0 replace+link+转发 / item==0 clear+link+转发
- [x] `handle_player_armor_equipment` 前置检查 / fill_in / 转发
- [x] 适配器转发两包
- [x] 端到端：登录 + Ready 后 client 发两包 → 服务端状态更新 + except 记录
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 PlayerEquipment / PlayerArmorEquipment 处理 |
| 测试 | `mc-net --lib` **204/204**（新增 3：`handle_player_equipment_updates_inventory_and_redispatches`、`handle_player_armor_equipment_fills_armor_and_redispatches`、`server_network_callback_forwards_equipment_packets`）；`raknet_instance_handlers` **12/12**（新增 `equipment_packets_update_player_and_redispatches`）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | PlayerEquipment 固定用 `slot = Inventory::MAX_SELECTION_SIZE(9)`，item_id != 0 时以 `ItemInstance(itemId, 128, aux)`（128 为 depletable hack）replaceSlot 后 `moveToSelectedSlot(9, true)`；PlayerArmorEquipment fillIn 的 s<0 → NULL，s>=0 → `ItemInstance(s+256, 1, 0)` |
| 后续 | PORT-NET-066：客户端 Message/Chat 记录或服务端 RemoveBlock 处理 |
