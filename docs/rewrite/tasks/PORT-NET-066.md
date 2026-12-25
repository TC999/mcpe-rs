---
id: PORT-NET-066
title: "阶段 3 接线：客户端 Message / Chat 消息队列（Gui::addMessage 队列部分）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-008, PORT-NET-009]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：客户端两个消息包处理（不依赖 level）：

- `handle(MessagePacket*)`（ClientSideNetworkHandler.cpp:171-177）：`minecraft->gui.addMessage(packet->message)`；
- `handle(ChatPacket*)`（:885-890）：`minecraft->gui.displayClientMessage(packet->message)` →
  `Gui::displayClientMessage`（Gui.cpp:262-266）→ `addMessage("Client message: " + message)`；
- `Gui::addMessage`（Gui.cpp:234-254）的队列部分：新消息插到最前，超过 30 条丢弃最旧（pop_back）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| MessagePacket | `message="Hello"` | `messages[0] == "Hello"`（新消息在最前，源 Gui.cpp:250） | L1 |
| ChatPacket | `message="world"` | `messages[0] == "Client message: world"`（源 displayClientMessage Gui.cpp:262-266） | L1 |
| 队列顺序 | 依次 Hello、joined、Chat world | `messages == ["Client message: world", "joined", "Hello"]` | L1 |
| 上限 30 | 推入 31 条 | `len() == 30`；最旧的一条被丢弃（源 :251-253） | L1 |
| 无 level 依赖 | handler.level 未设置也可处理（源 handler 无 level 检查） | 正常入队 | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_message/handle_chat` | 调 handler 入队 | L1 |
| 端到端 | 登录后 server 单播 Message + Chat 给 client | `handler.messages` 含两项且新消息在前 | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(MessagePacket*)`（ClientSideNetworkHandler.cpp:171-177）：`LOGI` + `#ifndef STANDALONE_SERVER` `minecraft->gui.addMessage(packet->message.C_String())`。
- `ClientSideNetworkHandler::handle(ChatPacket*)`（:885-890）：`#ifndef STANDALONE_SERVER` `minecraft->gui.displayClientMessage(packet->message)`。
- `Gui::displayClientMessage`（Gui.cpp:262-266）：`addMessage(std::string("Client message: ") + messageId)`。
- `Gui::addMessage`（Gui.cpp:234-254）：`if (!minecraft->font) return;` → 按 `font->width` 折行 →
  `GuiMessage { message, ticks: 0 }` `guiMessages.insert(begin, message)` → `while (size > 30) pop_back()`。

## 4. 映射设计

- `crates/mc-net/src/client_handler.rs`：
  - `ClientSideNetworkHandler` 增 `pub messages: Vec<String>`（新消息在索引 0，对应 `guiMessages`）；
  - `push_gui_message(&mut self, message: String)`：`insert(0, ...)` + `while len > 30 { pop() }`；
  - `handle_message(&mut self, packet: &MessagePacket)` → push `packet.message.clone()`；
  - `handle_chat(&mut self, packet: &ChatPacket)` → push `format!("Client message: {}", packet.message)`；
  - `ClientNetworkCallback` 实现 `handle_message` / `handle_chat` 转发。
- 差异（登记）：
  - 字体宽度折行（`font->width` / `MAX_MESSAGE_WIDTH`）未建模（mc-net 无 font；mc-client `hud::add_message` 已有独立实现，后续由 GUI 层消费原始消息）；
  - `if (!minecraft->font) return;` 守卫未建模（无 font 状态，始终入队）；
  - `GuiMessage.ticks` 不建模（GUI 层职责）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `messages` 新消息在前 + 30 条上限 + Chat 前缀
- [x] 适配器转发 Message/Chat
- [x] 端到端：登录后 server 单播 Message + Chat → client 队列
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 Message / Chat 消息队列 |
| 测试 | `mc-net --lib` **207/207**（新增 3：`message_and_chat_append_to_gui_queue_newest_first`、`message_queue_caps_at_thirty_dropping_oldest`、`client_network_callback_forwards_message_and_chat`）；`raknet_instance_handlers` **13/13**（新增 `client_message_and_chat_after_login`）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | `Gui::addMessage` 新消息插到最前（insert begin）并 `while size > 30 pop_back`；`Gui::displayClientMessage` 是 `addMessage("Client message: " + message)`；两包 handler 均无 level 检查 |
| 后续 | PORT-NET-067：服务端 RemoveBlock 处理或客户端 LevelEvent/TileEvent |
