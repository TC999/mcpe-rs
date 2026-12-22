---
id: PORT-NET-027
title: "RakNet 协议子集阶段 2p：ReliabilityLayer ACK 接收处理与确认状态（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/ack.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_ack.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/ack_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-016, PORT-NET-025]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

ADR-002 阶段 2p：移植 ACK 处理相关状态：
`RemovePacketFromResendListAndDeleteOlderReliableSequenced`（ReliabilityLayer.cpp:2316-2402）、
`SendAcknowledgementPacket`（:2407-2420）、`AreAcksWaiting`（:2241-2244）、
`resendBuffer[512]`（`RESEND_BUFFER_ARRAY_LENGTH/MASK`，RakNetDefines.h:92-94）及 Update 的存储步骤（:1970-1981）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| `store_packet` | - | msg/rel/dataBits/headerBits/serial/splitCnt/splitIdx/time/isRel | `resendBuffer[msg & 511]` 覆盖写入；`messagesInResendBuffer++`；`bytesInResendBuffer += dataBits>>3`；`ResendList` 尾插（modify=isRel） | L0 |
| `receive_ack` 命中 | 槽位 used 且 `reliableMessageNumber == msg` | msg | 清槽；`messagesInResendBuffer--`；`bytesInResendBuffer -= dataBits>>3`；`totalUserDataBytesAcked += (headerBits+dataBits)>>3`；receipt 条件；`RemoveFromList(isReliable)`；返回 true | L0 |
| `receive_ack` 未命中 | 槽空或 messageNumber 不匹配 | msg | 返回 false；槽位保持原样；统计不变 | L0 |
| receipt 生成 | 命中且 `reliability >= RELIABLE_WITH_ACK_RECEIPT(6)` 且（`splitPacketCount == 0` 或 `splitPacketIndex+1 == splitPacketCount`） | - | outputQueue 压入 5 字节：`[ID_SND_RECEIPT_ACKED(14), sendReceiptSerial LE u32]` | L0 |
| isReliable 判定 | - | reliability ∈ {2,3,4,6,7} | `RemoveFromList(..., true)`（扣 unack）；否则 `false`（不动 unack） | L0 |
| 槽冲突 | 两 msg 同低 9 位 | 后写覆盖前写 | 对旧 msg 的 ACK 不匹配 → false；`messagesInResendBuffer` 仅按成功 ACK 递减 | L0 |
| `send_acknowledgement_packet` | - | msg/time | `nextAckTimeToSend = time`；`acknowlegements.Insert(msg)`（`RangeList<uint24_t>`） | L0 |
| `are_acks_waiting` | - | - | `acknowlegements.Size() > 0` | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.h:566` `DataStructures::RangeList<DatagramSequenceNumberType> acknowlegements;`；`:519` `CCTimeType nextAckTimeToSend;`。
- `RemovePacketFromResendListAndDeleteOlderReliableSequenced`（:2316-2402）：
  `internalPacket = resendBuffer[messageNumber & RESEND_BUFFER_ARRAY_MASK];`
  若 `internalPacket && internalPacket->reliableMessageNumber==messageNumber` →
  `resendBuffer[...] = 0; statistics.messagesInResendBuffer--; statistics.bytesInResendBuffer -= BITS_TO_BYTES(dataBitLength);
  totalUserDataBytesAcked += (double) BITS_TO_BYTES(headerLength+dataBitLength);`
  若 `reliability >= RELIABLE_WITH_ACK_RECEIPT && (splitPacketCount==0 || splitPacketIndex+1==splitPacketCount)` →
  5 字节 ackReceipt（`data[0]=ID_SND_RECEIPT_ACKED`；`memcpy(data+1, &sendReceiptSerial, 4)`）入 outputQueue；
  isReliable 判定（:2378-2387）→ `RemoveFromList(internalPacket, isReliable)`；释放；返回 0；否则返回 `(unsigned)-1`。
- Update 存储步骤（:1970-1981）：`if (resendBuffer[slot]!=0) RakAssert(0); resendBuffer[slot]=internalPacket;
  statistics.messagesInResendBuffer++; statistics.bytesInResendBuffer += BITS_TO_BYTES(dataBitLength);
  InsertPacketIntoResendList(internalPacket, time, true, isReliable);`。
- `SendAcknowledgementPacket`（:2407-2420）：`nextAckTimeToSend=time; acknowlegements.Insert(messageNumber);`。
- `AreAcksWaiting`（:2241-2244）：`return acknowlegements.Size() > 0;`。
- `ID_SND_RECEIPT_ACKED` 为 `DefaultMessageIDTypes` 第 14 项（MessageIdentifiers.h，0 基：ID_CONNECTED_PING=0 … ID_SND_RECEIPT_ACKED=14）。

## 4. 映射设计

- `crates/mc-net/src/raknet/ack.rs`（新）：
  - 常量 `RESEND_BUFFER_ARRAY_LENGTH=512`、`RESEND_BUFFER_ARRAY_MASK=511`、`ID_SND_RECEIPT_ACKED=14`；
  - `ResendBufferPacket { reliability, data_bit_length, header_length, send_receipt_serial, split_packet_count, split_packet_index }`；
  - `AckReceiveState`（`new / store_packet / receive_ack / messages_in_resend_buffer / bytes_in_resend_buffer /
    total_user_data_bytes_acked / output_queue / take_output / resend_list`），内部复用 `ResendList` 与 512 槽 `Vec<Option<ResendBufferEntry>>`；
  - `AckSendState`（`new / send_acknowledgement_packet / are_acks_waiting / next_ack_time_to_send /
    acknowledgements / acknowledgements_mut`），内部复用 `datagram::RangeList`。
- golden：`golden_gen.cpp` 新增 `make_ack_cases()`（复刻，复用 `MResendList` 与真实 `RangeList`），
  操作程序 `st/ack/rs/sa/aw/ss`；`net/ack_cases.json`（8 组程序）；manifest files 192 → **193**。
- 差异：
  - 源 `FreeInternalPacketData`/内存池释放、`OnAck` 插件回调未建模；
  - 槽冲突源 `RakAssert(0)` 后覆盖 → Rust 直接覆盖（文档）；
  - `acknowlegements` 的 SendACKs 报文组装/发送（`SendACKs` :3486-3526 的 SendBitStream 部分）不在本卡；
  - `time` 参数仅传递不存储（源未用）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] store → ACK 命中移除与统计/链表 unack 同步（RELIABLE 无 receipt）
- [x] receipt 仅对 `>= RELIABLE_WITH_ACK_RECEIPT` 且（非分片或最后一片）生成 5 字节包
- [x] 槽冲突与未命中：不误删、统计不变
- [x] `UNRELIABLE_WITH_ACK_RECEIPT`(5) 不算 reliable（unack 不扣）且不生成 receipt
- [x] `AckSendState` 的 RangeList 合并（3,4,10）与 `are_acks_waiting`
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2p：ACK 接收处理 + 确认状态 |
| golden | 新增 `net/ack_cases.json`（8 组程序）→ files=193；`golden_ack` 1/1；共 **24** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **128/128**（新增 ack 5） |
| 关键发现（golden 锁定） | `resendBuffer[msg & 511]` 索引且校验 `reliableMessageNumber == msg`；命中后 `bytesInResendBuffer -= bits>>3`、`totalUserDataBytesAcked += (header+data)>>3`；receipt 条件 `reliability >= 6 && (splitCount==0 \|\| splitIndex+1==splitCount)`，5 字节 `0e` + serial LE；isReliable 仅 {2,3,4,6,7} 时扣 unack；`AckSend` 的 RangeList 合并相邻（3,4 与 10） |
| confirm | `python tools/golden/verify.py` files=193 |
| 后续 | PORT-NET-028：`SendACKs` 报文组装（serialize_ack 多次发送）/ `RakPeer::ProcessOfflineNetworkPacket` 主流程；最后阶段 3 UDP 套接字与主循环 |
