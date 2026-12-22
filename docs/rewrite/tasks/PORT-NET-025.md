---
id: PORT-NET-025
title: "RakNet 协议子集阶段 2n：ReliabilityLayer resend 环形链表与 unacknowledgedBytes（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/resend_list.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_resend_list.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/resend_list_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-015]
equivalence: L0
estimate: 1d
---

## 1. 目标

ADR-002 阶段 2n：移植 `ReliabilityLayer` 的 resend 环形双向链表与 `unacknowledgedBytes` 记账：
`MoveToListHead`（:3406-3427）、`RemoveFromList`（:3429-3449）、`AddToListTail`（:3451-3473）、
`PopListHead`（:3475-3479）、`IsResendQueueEmpty`（:3481-3484）、`InsertPacketIntoResendList`（:3217-3226）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| `add_to_list_tail` | - | id/modify | modify 时 `unack += (headerLength+dataBitLength)>>3`；空表自环并设 head；否则插到 head 之前（尾部） | L0 |
| `insert_packet_into_resend_list` | - | time/firstResend 忽略 | 等价 `add_to_list_tail` | L0 |
| `move_to_list_head` | 已在 head | - | 无操作 | L0 |
| `move_to_list_head` | 空表 | id | 自环并设为 head | L0 |
| `move_to_list_head` | 非空 | 非 head id | 从环摘除后插到 head 之前并成为 head | L0 |
| `remove_from_list` | 已入链 | id/modify | 摘除；若为 head → head=next；若 head 仍为该节点（单元素自环）→ head=NULL；modify → `unack -= bytes` | L0 |
| `remove_from_list` | 未入链 | - | 源 UB（`RakAssert`/空指针）→ Rust 忽略（安全差异） | L1 |
| `pop_list_head` | 非空/空 | modify | 非空 → `remove_from_list(head, modify)`；空 → 无操作（源 `RakAssert`） | L0 |
| `is_resend_queue_empty` | - | - | `head == NULL` | L0 |
| 节点链表字段 | - | - | 摘除后节点自身 `resendNext/resendPrev` 不清理；再次 `move_to_list_head` 使用残留指针（golden case 7 锁定） | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.h:378` `InternalPacket *resendLinkedListHead;`、`:529` `uint32_t unacknowledgedBytes;`；
  `InternalPacket::resendNext/resendPrev` 为环指针。
- `MoveToListHead`（:3406-3427）：`if (internalPacket == resendLinkedListHead) return;`；
  `if (head == 0) { next=prev=self; head=this; return; }`；否则先摘除（prev->next=next; next->prev=prev），
  再 `next = head; prev = head->prev; prev->next = this; head->prev = this; head = this;`。
- `RemoveFromList`（:3429-3449）：摘除；`newPosition = next; if (this == head) head = newPosition;
  if (head == this) head = 0;`；`if (modify) { RakAssert(unack >= bytes); unack -= BITS_TO_BYTES(headerLength + dataBitLength); }`。
- `AddToListTail`（:3451-3473）：`if (modify) unack += BITS_TO_BYTES(headerLength + dataBitLength);`；
  空表自环设 head；否则插到 head 之前。
- `PopListHead`（:3475-3479）：`RakAssert(head != 0); RemoveFromList(head, modify);`。
- `IsResendQueueEmpty`（:3481-3484）：`head == 0`。
- `InsertPacketIntoResendList`（:3217-3226）：忽略 `time`/`firstResend`，直接 `AddToListTail(internalPacket, modifyUnacknowledgedBytes)`。
- `headerLength` 在 Update :1914 设置为 `GetMessageHeaderLengthBits(internalPacket)`（位）；
  `unacknowledgedBytes` 用 `BITS_TO_BYTES(headerLength + dataBitLength)`（位和右移 3）。

## 4. 映射设计

- `crates/mc-net/src/raknet/resend_list.rs`（新）：
  - `ResendPacket { data_bit_length, header_length }`；
  - `ResendList { nodes: Vec<ResendNode>, head: Option<usize>, unacknowledged_bytes: u32 }`
    （句柄 0 起始；`new_packet` 分配未入链节点）；
  - `new / new_packet / head / unacknowledged_bytes / is_resend_queue_empty / add_to_list_tail /
    insert_packet_into_resend_list / move_to_list_head / remove_from_list / pop_list_head /
    order / next_of / prev_of`。
- golden：`golden_gen.cpp` 新增 `make_resend_list_cases()`（复刻，1-based 下标数组模拟指针），
  操作程序 `p`（创建包）/ `tail` / `ins` / `head` / `rm` / `pop` / `empty` / `s`（`h=<id|->;u=<unack>;o=<order>`）；
  `net/resend_list_cases.json`（8 组程序）；manifest files 190 → **191**。
- 差异：
  - 源指针操作/未入链节点 UB（`RakAssert`、空指针解引用）→ Rust 未入链 `remove_from_list` 直接忽略；
  - `RakAssert(internalPacket->nextActionTime != 0)`（InsertPacketIntoResendList）未建模；
  - 源 `RakAssert(unacknowledgedBytes >= bytes)` → Rust `wrapping_sub`（契约由调用方保证）；
  - 摘除节点自身 next/prev 不清理（与源一致，golden case 7 通过残留链锁定）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] add_tail/pop_head 与 unacknowledgedBytes 累加/扣减
- [x] move_to_list_head 重排与已为 head 的无操作
- [x] 空表 move_to_list_head 自环；单元素自环 remove 后 head=NULL
- [x] remove 中间节点与 modify 标志
- [x] insert_packet_into_resend_list 忽略 time/firstResend
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2n：resend 环形链表 + unacknowledgedBytes |
| golden | 新增 `net/resend_list_cases.json`（8 组程序）→ files=191；`golden_resend_list` 1/1；共 **22** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **118/118**（新增 resend_list 5） |
| 关键发现（golden 锁定） | `unacknowledgedBytes` 按 `(headerLength+dataBitLength)>>3` 累加/扣减；空表 add 自环设 head；摘除 head 时 head 取 next，单元素自环后 head 变 NULL；摘除节点自身 next/prev 保留（残留指针在后续 move_to_list_head 生效，case 7） |
| confirm | `python tools/golden/verify.py` files=191 |
| 后续 | PORT-NET-026：`ReliabilityLayer::Update` 的 datagram 组包循环（`WriteToBitStreamFromInternalPacket` + `PushDatagram` + 边界列表）或 `RakPeer::ProcessOfflineNetworkPacket` 主流程；最后阶段 3 UDP 套接字与主循环 |
