---
id: PORT-NET-028
title: "RakNet 协议子集阶段 2q：ReliabilityLayer::SendACKs 报文组装（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/ack.rs
  - crates/mc-net/src/raknet/congestion.rs
  - crates/mc-net/tests/golden_send_acks.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/send_acks_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-016, PORT-NET-017, PORT-NET-018, PORT-NET-027]
equivalence: L0
estimate: 1d
---

## 1. 目标

ADR-002 阶段 2q：移植 `ReliabilityLayer::SendACKs`（ReliabilityLayer.cpp:3486-3526）的报文组装：
`DatagramHeaderFormat{isACK}` + `acknowlegements.Serialize(maxDatagramPayload, clearSerialized=true)` 循环，
每帧后 `congestionManager.OnSendAck(time, 字节数)`。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 初始化 | - | reset_mtu | `congestion_mtu = reset_mtu - 28`；`maxDatagramPayload = (congestion_mtu - 9) * 8` | L0 |
| `insert_acknowledgement` | - | msg | `acknowlegements.Insert(msg)`（RangeList 合并相邻区间） | L0 |
| 单帧 | 范围数 × 范围位占 ≤ maxBits | time | 一帧 = ACK 头（`isACK`、`hasBAndAS=false`）+ 计数(u16 BE) + 区间；清空已序列化区间 | L0 |
| 多帧 | 范围装不下 | time | 循环逐帧序列化并清除已写范围，直到 `acknowlegements.Size()==0` | L0 |
| `OnSendAck` | - | time/bytes | `congestionManager.OnSendAck` → `oldestUnsentAck = 0` | L0 |
| 极小 MTU 停滞 | `maxBits` 装不下一个区间 | time | 源死循环（`countWritten==0`）→ Rust 发 1 帧后中断，区间保留（安全差异） | L1 |
| 环绕数字不合并 | 0 与 0xFFFFFF | - | RangeList 不合并为环绕区间（golden 锁定） | L0 |

## 3. 源行为笔记

- `SendACKs`（:3486-3526）：`maxDatagramPayload = GetMaxDatagramSizeExcludingMessageHeaderBits()`；
  `while (acknowlegements.Size()>0) { updateBitStream.Reset(); dhf{isACK=true,isNAK=false,isPacketPair=false,hasBAndAS=(remoteSystemNeedsBAndAS ? ... : false)}; dhf.Serialize(&updateBitStream); acknowledgements.Serialize(&updateBitStream, maxDatagramPayload, true); SendBitStream(...); congestionManager.OnSendAck(time, updateBitStream.GetNumberOfBytesUsed()); }`。
- `INCLUDE_TIMESTAMP_WITH_DATAGRAMS == 0`（本构建）→ `dhf.sourceSystemTime` 不写；`remoteSystemNeedsBAndAS` 分支中
  `congestionManager.OnSendAckGetBAndAS` 在滑窗 CC 下恒 `hasBAndAS=false`（PORT-NET-017）→ ACK 头恒无 B/AS。
- `DatagramHeaderFormat::Serialize`（:131-171）ACK 分支：`Write(true)` isValid、`Write(true)` isACK、`Write(hasBAndAS)`、`AlignWriteToByteBoundary()`；hasBAndAS 时写 `float AS`；本构建 hasBAndAS 恒 false → ACK 头 1 字节（`0xC0`）。
- `RangeList::Serialize`（DS_RangeList.h:57-106）：逐区间写 `minEqualsMax`(1 字节) + min(uint24 LE) + [max(uint24 LE)]，条件 `16 + bits_written + 64 + 1 > maxBits` 截断；随后对齐写 `countWritten`（u16 大端）+ 临时位流；`clearSerialized` 时移除前 countWritten 个区间。
- `CCRakNetSlidingWindow::OnSendAck(time, bytesUsed)`（:240-246）：`oldestUnsentAck=0`。

## 4. 映射设计

- `crates/mc-net/src/raknet/ack.rs` 追加 `SendAcksState`：
  - `new(reset_mtu)`（`CCRakNetSlidingWindow::init(0, reset_mtu - UDP_HEADER_SIZE)`）；
  - `congestion()/congestion_mut()`、`insert_acknowledgement(msg)`、`acknowledgements()`、
    `send_acks(time) -> Vec<Vec<u8>>`（帧字节列表，对应 `SendBitStream` 前的 `updateBitStream`）；
  - `send_acks` 复用 `datagram::serialize_ack(false, 0.0, &mut ack, max_bits)`（PORT-NET-016）与
    `split::max_datagram_size_excluding_message_header_bits(mtu)`（PORT-NET-018）；
    每帧 `congestion.on_send_ack(time, bytes.len() as u32)`；区间数不变（`countWritten==0`）时中断（安全差异）。
- `crates/mc-net/src/raknet/congestion.rs`：新增只读观察 `get_oldest_unsent_ack()`（源字段 `oldestUnsentAck`，无来源 getter；仅测试/对拍用）。
- golden：`golden_gen.cpp` 新增 `make_send_acks_cases()`（复用 `MDatagramHeader`/`mdhf_serialize` 与真实 `RangeList`），
  操作程序 `m/go/sa/rs/o`；`net/send_acks_cases.json`（6 组程序）；manifest files 193 → **194**。
- 差异：
  - 源 `SendBitStream` 的 socket 发送/socket 参数未建模（返回帧字节）；
  - 源 `countWritten==0` 时死循环 → Rust 有进展检查后中断；
  - `remoteSystemNeedsBAndAS` 分支未建模（滑窗 CC 下恒无 B/AS）；
  - `UPDATE` 调用侧（`AreAcksWaiting`/`shouldSendACKs` 调度）不在本卡。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] ACK 头字节（isACK 分支 `c0`）与 RangeList 序列化（含 u16 计数大端）
- [x] 单帧/多帧（reset 100 → 2 帧：11+1 区间；reset 68 → 2 帧）
- [x] `OnSendAck` 置 `oldestUnsentAck=0`（golden 用 on_got_packet 设 12345 再验证归零）
- [x] 极小 MTU 停滞：单帧 + 区间保留（单元测试）
- [x] 0 / 16777215 不合并为环绕区间
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2q：`SendACKs` 报文组装 |
| golden | 新增 `net/send_acks_cases.json`（6 组程序）→ files=194；`golden_send_acks` 1/1；共 **25** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **130/130**（新增 send_acks 2） |
| 关键发现（golden 锁定） | ACK 头 1 字节 `0xC0`（isValid+isACK+hasBAndAS=false+对齐）；RangeList 计数 u16 大端；区间位占计算截断（reset 100 → 每帧 11 个单点区间）；`maxDatagramPayload=(congestion_mtu-9)*8`；`OnSendAck` 清 `oldestUnsentAck`；0 与 0xFFFFFF 不合并 |
| confirm | `python tools/golden/verify.py` files=194 |
| 后续 | PORT-NET-029：`RakPeer::ProcessOfflineNetworkPacket` 主流程（离线消息分发 + 连接建立握手）或 `ReliabilityLayer::Update` NAK 发送/接收；最后阶段 3 UDP 套接字与主循环 |
