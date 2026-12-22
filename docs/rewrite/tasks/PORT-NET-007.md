---
id: PORT-NET-007
title: "包工厂注册表与统一 Packet 分发（M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/packet.rs
  - crates/mc-net/src/packet/registry.rs
  - crates/mc-net/tests/golden_registry.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/registry_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-006]
equivalence: L0
estimate: 1d
---

## 1. 目标

移植源 `MinecraftPackets::createPacket`（`network/Packet.cpp:12-173`）的包工厂表，
并以统一 `Packet` 枚举封装全部包，提供 `create_packet` / `Packet::read` / `Packet::write` /
`create_and_read`，为后续网络处理器（`ClientSideNetworkHandler` / `ServerSideNetworkHandler`）铺路。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 注册表 | - | 线上 id | 49 个 case 分别返回对应 `XxxPacket` 默认实例；`None` 对应源 `NULL` | L0 |
| 未注册项 | - | 129+{0,10,16,17,35}、129+54 | 返回 `None`（源无 case：KEEPALIVE / 注释掉的 TELEPORTENTITY / 无类的 MOVEENTITY_POS、MOVEENTITY_ROT / UPDATEARMOR / END_ID） | L0 |
| 越界 id | - | id < 129 或 > 182 | `None` | L0 |
| `wire_id` | - | 任一包 | `129 + PACKET_X` | L0 |
| `kind` | - | 任一包 | 用户包 id（`PACKET_X`，不含 129） | L0 |
| `Packet::write` | 已构造包 | - | 写入首字节 `129+PACKET_X` 与完整字段（同各包 `write`） | L0 |
| `Packet::read` | 流已剥首字节 | - | 按变体调用对应 `read`（字段语义同各包） | L0 |
| `create_and_read` | - | 线上 id + 剥去 id 的流 | `create_packet(id)?` 后 `read` | L0 |

## 3. 源行为笔记

- `Packet.cpp:12-173`：`switch (id - ID_USER_PACKET_ENUM)` 共 **49** 个 case → `new XxxPacket()`；
  `default: break` 返回 `NULL`。注释掉的 `//case PACKET_TELEPORTENTITY:` 在 :62-64。
- 枚举 `MinecraftPacketIds` 0..53 + `PACKET_END_ID=54`；其中 0/10/16/17/35 无 case。
- `RakNetInstance.cpp:228-230`：`createPacket(packetId)` 成功才 `read` 再 `handle`。
- 各包 `read/write` 已在 NET-002..006 逐包移植（L0 对拍）。

## 4. 映射设计

- `mc-net::packet::registry`（新文件 `crates/mc-net/src/packet/registry.rs`）：
  - `pub enum Packet`：49 个变体（`Login(LoginPacket)` 等），`#[derive(Debug, Clone, PartialEq)]`；
  - `Packet::kind() / wire_id() / write(&self, &mut BitStream) / read(&mut self, &mut BitStream)`；
  - `pub fn create_packet(id: u8) -> Option<Packet>`；
  - `pub fn create_and_read(id: u8, bs: &mut BitStream) -> Option<Packet>`。
- `packet.rs` 增加 `pub mod registry;` 与 `pub use registry::{create_and_read, create_packet, Packet};`。
- golden：`golden_gen.cpp` 新增 `make_registry_cases()`（复刻 49 项表 + 未注册 id 列表），
  `tests/golden/net/registry_cases.json`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 49 个注册 id 与源 createPacket 表一致（golden）
- [x] 6 个未注册 id 返回 None；129..=182 被注册 + 未注册恰好覆盖
- [x] `wire_id` / `kind` 自洽
- [x] `Packet::write` + `create_and_read` 往返（MessagePacket 单测）
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| NULL 返回 | 裸指针 NULL | `Option<Packet>` 的 `None` | 安全等价 |
| 多态分发 | 虚函数 `write/read/handle` | 枚举 match 分发 | 无 `handle`（处理器属下一卡） |
| `handle` | 调 `NetEventCallback` | 未移植 | 属网络处理器卡 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_registry` **1/1 通过**（registry 49 + unregistered 1） |
| 单元 | `mc-net --lib` **15/15**（含 registry 3：注册表/越界/往返） |
| 回归 | 6 个既有 golden 测试全绿 |
| 生成器 | 重建 + 重跑仅新增 `net/registry_cases.json` + manifest（files 175 → 176） |
| 后续 | PORT-NET-008 `NetEventCallback` + `ClientSideNetworkHandler` / `ServerSideNetworkHandler` 处理器 |
