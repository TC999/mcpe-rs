---
id: PORT-NET-029
title: "RakNet 协议子集阶段 2r：NAK 发送与 datagram 到达跳号生成（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/ack.rs
  - crates/mc-net/tests/golden_nak.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/nak_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-016, PORT-NET-017, PORT-NET-028]
equivalence: L0
estimate: 1d
---

## 1. 目标

ADR-002 阶段 2r：移植源 `HandleSocketReceiveFromConnectedPlayer` 的 datagram 到达片段（ReliabilityLayer.cpp:842-870）
与 `Update` 的 NAK 发送分支（:1704-1714）：`congestionManager.OnGotPacket` 跳号 → `NAKs.Insert` →
`SendAcknowledgementPacket` → NAK 单帧发送。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| `on_got_datagram` 成功 | - | dn/cont/pair/needsB/time/len | `OnGotPacket` 成功 → `skipped`；`for (off=skipped; off>0; off--) NAKs.Insert(dn - off)`（uint24 回绕）；`remoteSystemNeedsBAndAS = needsB`；`SendAcknowledgementPacket(dn, 0)`（`nextAckTimeToSend=0`、`acknowlegements.Insert(dn)`） | L0 |
| `on_got_datagram` 失败 | `skipped > 50000` | - | 返回 None（源 `OnGotPacket` 失败 → `OnReliabilityLayerPacketError` 后 return）；不写 NAK/ack（但 `oldestUnsentAck` 已置） | L0 |
| `skipped` 截断 | `1000 < skipped <= 50000` | - | `skipped = 1000`，NAK 插入 `dn-1000 .. dn-1` | L0 |
| `isPacketPair` | - | - | `OnGotPacketPair`（滑窗 CC 空实现） | L0 |
| `send_naks` | `naks` 非空 | - | 单帧：NAK 头（`isNAK=true, isACK=false, isPacketPair=false`）+ `RangeList.Serialize(maxDatagramPayload, clearSerialized=true)`；返回字节；不循环 | L0 |
| `send_naks` | 装不下 | - | 剩余区间保留（源只发一帧）；再次调用发送下一帧 | L0 |
| `send_naks` | `naks` 空 | - | None | L0 |
| `send_acks` | 到达后 acks 累积 | - | 复用 PORT-NET-028（ACK 头 + RangeList 循环） | L0 |
| 重复 ACK 插入 | 已有 (0,0) | 再 Insert(0) | RangeList 插入 `index < wrap24(min-1)`（0 < 0xFFFFFF）成立 → 产生重复区间 `0-0;0-0`（源 uint24 回绕怪癖，golden 锁定） | L0 |

## 3. 源行为笔记

- `ReliabilityLayer.h:567` `DataStructures::RangeList<DatagramSequenceNumberType> NAKs;`；`:519` `CCTimeType nextAckTimeToSend;`；
  `remoteSystemNeedsBAndAS`（:862 赋值 `= dhf.needsBAndAs`）。
- `HandleSocketReceiveFromConnectedPlayer`（:842-870）：
  `if (!congestionManager.OnGotPacket(dhf.datagramNumber, dhf.isContinuousSend, timeRead, length, &skippedMessageCount))` →
  `OnReliabilityLayerPacketError("congestionManager.OnGotPacket failed", ...)` 并 `return true`；
  `if (dhf.isPacketPair) congestionManager.OnGotPacketPair(...)`；
  `for (skippedMessageOffset=skippedMessageCount; skippedMessageOffset>0; skippedMessageOffset--) NAKs.Insert(dhf.datagramNumber-skippedMessageOffset);`；
  `remoteSystemNeedsBAndAS=dhf.needsBAndAs;`；`SendAcknowledgementPacket(dhf.datagramNumber, 0)`（`INCLUDE_TIMESTAMP_WITH_DATAGRAMS==0`）。
- `Update`（:1704-1714）：`if (NAKs.Size()>0) { updateBitStream.Reset(); dhfNAK{isNAK=true,isACK=false,isPacketPair=false};
  dhfNAK.Serialize(&updateBitStream); NAKs.Serialize(&updateBitStream, GetMaxDatagramSizeExcludingMessageHeaderBits(), true);
  SendBitStream(...); }`（**单帧**，不循环）。
- `CCRakNetSlidingWindow::OnGotPacket`（:117-150）见 PORT-NET-017；`OnGotPacketPair` 空实现。

## 4. 映射设计

- `crates/mc-net/src/raknet/ack.rs` 扩展 `SendAcksState`：
  - 新字段 `naks: RangeList`、`next_ack_time_to_send: u64`、`remote_system_needs_b_and_as: bool`；
  - 新方法 `insert_nak / naks / next_ack_time_to_send / remote_system_needs_b_and_as /
    send_acknowledgement_packet(msg, time) / send_naks() -> Option<Vec<u8>> /
    on_got_datagram(dn, is_continuous_send, is_packet_pair, needs_b_and_as, time_read, length) -> Option<u32>`；
  - `send_naks` 复用 `datagram::serialize_nak`；`on_got_datagram` 复用 `congestion::on_got_packet`（`/on_got_packet_pair`）。
- golden：`golden_gen.cpp` 新增 `make_nak_cases()`（复刻 OnGotPacket 的 expectedNext/oldestUnsentAck 部分、
  `RangeList` 用真实模板、NAK 头复用 `MDatagramHeader`/`mdhf_serialize`），操作程序
  `m/dg/sn/go/ak/nk/needs/t/o`；`net/nak_cases.json`（9 组程序）；manifest files 194 → **195**。
- 差异：
  - 源 `SendBitStream` socket 发送未建模（返回帧字节）；
  - `OnGotPacket` 之外的拥塞状态（cwnd/RTT 等）在 `congestion` 中已有，本卡只驱动 `on_got_packet`；
  - 源 `goto CONTINUE_SOCKET_DATA_PARSE_LOOP` 后续解析（`CreateInternalPacketFromBitStream`）不在本卡；
  - 源失败路径 `OnReliabilityLayerPacketError` 插件回调未建模。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 顺序 datagram：ack 插入、`nextAckTimeToSend=0`、`oldestUnsentAck` 设置（golden 输出 100）
- [x] 跳号 4 → NAK 1-4、`remoteSystemNeedsBAndAS` 更新
- [x] skipped 截断 1000 与 >50000 错误路径（NAK/ack 不变、oldest 已置）
- [x] 重复 datagram 不产生 NAK；重复 ACK 的 RangeList 回绕怪癖 `0-0;0-0`
- [x] `send_naks` 单帧与剩余区间保留；`send_acks` 复用
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2r：NAK 发送与 datagram 到达跳号生成 |
| golden | 新增 `net/nak_cases.json`（9 组程序）→ files=195；`golden_nak` 1/1；共 **26** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **133/133**（新增 ack 3） |
| 关键发现（golden 锁定） | NAK 头 1 字节 `0xA0`（isValid+isACK=false+isNAK=true+对齐）；跳号范围 `dn-skipped..dn-1`；`skipped>1000` 截 1000；`>50000` 返回错误且不改 NAK/ack（oldestUnsentAck 仍被更新）；`send_naks` 只发一帧、剩余保留（reset 68：帧 1 含 5 个区间、帧 2 含 1 个）；重复 Insert(0) 因 uint24 回绕产生 `0-0;0-0` |
| confirm | `python tools/golden/verify.py` files=195 |
| 后续 | PORT-NET-030：`RakPeer::ProcessOfflineNetworkPacket` 主流程（离线消息分发 + 连接握手）；最后阶段 3 UDP 套接字与主循环 |
