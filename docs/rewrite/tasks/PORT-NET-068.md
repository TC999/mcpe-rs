---
id: PORT-NET-068
title: "阶段 3 接线：客户端 SetEntityMotion 包处理（Level::get_entity_mut + Entity::lerp_motion）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-009, PORT-WORLD-032, PORT-NET-064, PORT-NET-067]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：`ClientSideNetworkHandler::handle(SetEntityMotionPacket*)`（ClientSideNetworkHandler.cpp:740-753）：

- `if (!level) return;`；
- `if (Entity* e = level->getEntity(packet->id)) e->lerpMotion(packet->xd, packet->yd, packet->zd);`
- `Entity::lerpMotion`（Entity.cpp:775-780）：`this->xd = xd; this->yd = yd; this->zd = zd;`（源 :746-750 的 `e->xd = ...` 是注释掉的旧代码）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_set_entity_motion(None, pkt)` | 无动作（源 :742-743） | L1 |
| 实体未命中 | packet.id 不存在 | 无动作（源 :745） | L1 |
| 命中 Player | id 存在 | `entity.xd/yd/zd` 被覆盖为 packet 值（`lerp_motion`） | L1 |
| 命中 Mob / ItemEntity | id 存在 | 同上 | L1 |
| 覆盖旧值 | 实体原速度非零 | 直接覆盖（不累加） | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_set_entity_motion` | 调 handler（level 注入） | L1 |
| 端到端 | 登录后 server 单播 SetEntityMotion(id=client 实体) | client level 实体速度更新（线上量化 /8000 后一致） | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(const RakNet::RakNetGUID& source, SetEntityMotionPacket* packet)`（:740-753）：
  ```
  if (!level) return;
  if (Entity* e = level->getEntity(packet->id)) {
      /* e->xd = packet->xd; ... */
      e->lerpMotion(packet->xd, packet->yd, packet->zd);
  }
  ```
- `Entity::lerpMotion(float xd, float yd, float zd)`（Entity.cpp:775-780）：`this->xd = xd; this->yd = yd; this->zd = zd;`
- `SetEntityMotionPacket`（SetEntityMotionPacket.h:10-70）：write 把速度钳 `±3.9` 再 `* 8000` 截断为 short；read `/8000.0f` 还原（Rust packet.rs:600-638 已实现）。

## 4. 映射设计

- `crates/mc-net/src/client_handler.rs`：
  - `handle_set_entity_motion(&mut self, level: Option<&mut Level>, packet: &SetEntityMotionPacket)`：
    `level?` → `level.get_entity_mut(packet.id)` 命中 → `entity.lerp_motion(packet.xd, packet.yd, packet.zd)`；
  - `ClientNetworkCallback` 实现 `handle_set_entity_motion` 转发。
- 差异（登记）：无（`lerp_motion` 直接赋值与源 `lerpMotion` 一致；`getEntity` 以 `Level::get_entity_mut` 分表查找，同 PORT-NET-064）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `handle_set_entity_motion` 覆盖 level 缺失 / 未命中 / Player / Mob / ItemEntity / 覆盖旧值
- [x] 适配器转发
- [x] 端到端：登录后 server 单播 SetEntityMotion → client level 实体速度更新
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 SetEntityMotion 包处理 |
| 测试 | `mc-net --lib` **211/211**（新增 2：`handle_set_entity_motion_updates_velocity_for_known_entities`、`client_network_callback_forwards_set_entity_motion`）；`raknet_instance_handlers` **15/15**（新增 `client_set_entity_motion_after_login`）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | 源 :746-750 的 `e->xd = packet->xd` 是注释掉的旧代码；实际调用 `lerpMotion` 直接覆盖 xd/yd/zd；Packet 线上量化（±3.9×8000 short → /8000 还原） |
| 后续 | PORT-NET-069：客户端 EntityEvent / LevelEvent 或服务端 RemoveBlock |
