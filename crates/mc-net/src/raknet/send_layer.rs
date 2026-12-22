//! 源 `raknet/ReliabilityLayer.cpp` `Send`（:1442-1586）的发送管线组合（PORT-NET-024，L0 golden）。
//!
//! 组合已移植的部件：参数修正（:1460-1467）→ 分片判定与 reliability 升级（:1504-1524）→
//! 写索引分配（:1528-1560，PORT-NET-020）→ 分片（:1562-1572，PORT-NET-018）或入队（:1574-1586）
//! → 堆权重（PORT-NET-020）与发送缓冲统计（:1581-1582）。
//!
//! 默认 MTUSize：`RakPeer.cpp:92-96` 的 `mtuSizes = {MAXIMUM_MTU_SIZE(1492), 1200, 576}`、
//! `defaultMTUSize = mtuSizes[2] = 576`（:199）；`Reset` 以 `MTUSize - UDP_HEADER_SIZE(28)` 初始化
//! congestionManager（:349）。

use crate::raknet::reliability::{InternalPacket, RELIABLE, RELIABLE_ORDERED_WITH_ACK_RECEIPT};
use crate::raknet::send_state::{
    OrderingWriteState, OutgoingPacketBuffer, NUMBER_OF_ORDERED_STREAMS, NUMBER_OF_PRIORITIES,
};
use crate::raknet::split::{
    bits_to_bytes, max_data_size_bytes, split_packet, split_reliability_upgrade,
};

/// 源 `PacketPriority.h`：`HIGH_PRIORITY = 1`。
pub const HIGH_PRIORITY: u8 = 1;
/// 源 `CCRakNetSlidingWindow.h:41`：`UDP_HEADER_SIZE = 28`。
pub const UDP_HEADER_SIZE: u32 = 28;
/// 源 `MTUSize.h:26`：`MAXIMUM_MTU_SIZE = 1492`。
pub const MAXIMUM_MTU_SIZE: u32 = 1492;
/// 源 `RakPeer.cpp:199`：`defaultMTUSize = mtuSizes[2] = 576`。
pub const DEFAULT_MTU_SIZE: u32 = 576;

/// 源 `SplitPacket` 产生的分片 + 入队权重。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendChunk {
    /// 源 `GetNextWeight(priority)` 的返回值（入 `outgoingPacketBuffer` 的 weight）。
    pub weight: u64,
    /// 源 `dataBitLength`。
    pub data_bit_length: u32,
    /// 源 `splitPacketIndex`（非分片包保持池默认 0）。
    pub split_packet_index: u32,
    /// 源 `splitPacketId`（非分片包 0）。
    pub split_packet_id: u16,
    /// 源 `splitPacketCount`（非分片包 0）。
    pub split_packet_count: u32,
    /// 分片/包数据字节（`dataBitLength >> 3` 字节）。
    pub data: Vec<u8>,
}

/// 一次 `Send` 的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendOutcome {
    /// 源返回 true/false（`numberOfBitsToSend == 0` → false）。
    pub accepted: bool,
    /// 是否触发分片。
    pub split: bool,
    /// 修正/升级后的 reliability。
    pub reliability: u8,
    /// 修正后的 orderingChannel。
    pub ordering_channel: u8,
    /// 源 `internalPacket->orderingIndex` 是否赋值。
    pub ordering_index: Option<u32>,
    /// 源 `internalPacket->sequencingIndex` 是否赋值。
    pub sequencing_index: Option<u32>,
    /// 分片（split=true 时 `splitPacketCount` 个；否则 1 个，split 字段为 0）。
    pub chunks: Vec<SendChunk>,
}

/// 源 `ReliabilityLayer` 发送侧状态（本卡的组合子集）。
#[derive(Debug, Clone)]
pub struct SendLayerState {
    pub ordering: OrderingWriteState,
    pub heap: OutgoingPacketBuffer,
    /// 源 `statistics.messageInSendBuffer[4]`。
    pub message_in_send_buffer: [u32; NUMBER_OF_PRIORITIES],
    /// 源 `statistics.bytesInSendBuffer[4]`（double，按 `BITS_TO_BYTES(dataBitLength)` 累加）。
    pub bytes_in_send_buffer: [f64; NUMBER_OF_PRIORITIES],
    /// 源 `splitPacketId`（`SplitPacketSplitIdType = uint16_t` 语义，回绕）。
    pub split_packet_id: u16,
    congestion_mtu: u32,
}

impl SendLayerState {
    /// 源 `Reset`（:349）：`congestionManager.Init(GetTimeUS(), MTUSize - UDP_HEADER_SIZE)`。
    /// `reset_mtu` 即传入 `Reset` 的 `MTUSize`（默认 `DEFAULT_MTU_SIZE = 576`）。
    pub fn new(reset_mtu: u32) -> Self {
        SendLayerState {
            ordering: OrderingWriteState::new(),
            heap: OutgoingPacketBuffer::new(),
            message_in_send_buffer: [0; NUMBER_OF_PRIORITIES],
            bytes_in_send_buffer: [0.0; NUMBER_OF_PRIORITIES],
            split_packet_id: 0,
            congestion_mtu: reset_mtu.wrapping_sub(UDP_HEADER_SIZE),
        }
    }

    /// 源 `congestionManager.GetMTU()`。
    pub fn congestion_mtu(&self) -> u32 {
        self.congestion_mtu
    }

    /// 源 `Send`（:1442-1586）的主体。
    ///
    /// 未建模：`makeDataCopy`/`AllocInternalPacketData` 内存池、`messageInternalOrder`、
    /// `sendReceiptSerial`、`creationTime`、`bpsMetrics`、以及 `internalPacket->priority` 字段本身
    /// （这里以 `priority` 参数等价传递）。
    pub fn send(
        &mut self,
        data_bits: u32,
        priority: u8,
        reliability: u8,
        ordering_channel: u8,
        data: &[u8],
    ) -> SendOutcome {
        // :1460-1461 reliability 修正
        let mut reliability = if reliability > RELIABLE_ORDERED_WITH_ACK_RECEIPT {
            RELIABLE
        } else {
            reliability
        };
        // :1463-1464 priority 修正（源为 `priority > NUMBER_OF_PRIORITIES`；priority==4 时源会
        // 在 GetNextWeight 处越界 — Rust 安全起见将其归为 HIGH_PRIORITY，差异登记）
        let mut priority = if priority > NUMBER_OF_PRIORITIES as u8 {
            HIGH_PRIORITY
        } else {
            priority
        };
        if priority as usize >= NUMBER_OF_PRIORITIES {
            priority = HIGH_PRIORITY;
        }
        // :1466-1467 orderingChannel 修正
        let ordering_channel = if (ordering_channel as usize) >= NUMBER_OF_ORDERED_STREAMS {
            0
        } else {
            ordering_channel
        };

        if data_bits == 0 {
            // :1470-1473
            return SendOutcome {
                accepted: false,
                split: false,
                reliability,
                ordering_channel,
                ordering_index: None,
                sequencing_index: None,
                chunks: Vec::new(),
            };
        }

        let number_of_bytes = bits_to_bytes(data_bits as usize);
        // :1507-1509
        let split = number_of_bytes > max_data_size_bytes(self.congestion_mtu) as usize;
        // :1512-1524
        if split {
            reliability = split_reliability_upgrade(reliability);
        }
        // :1528-1560
        let write = self.ordering.assign(reliability, ordering_channel);

        let mut chunks = Vec::new();
        if split {
            // :1562-1572 → SplitPacket（分片：每片 GetNextWeight + PushSeries + 统计）
            let packet = InternalPacket {
                reliability,
                data_bit_length: data_bits,
                data: data.to_vec(),
                ..Default::default()
            };
            if let Some(result) = split_packet(&packet, self.congestion_mtu, self.split_packet_id) {
                self.split_packet_id = result.next_split_packet_id;
                self.heap.start_series();
                for chunk in result.chunks {
                    let weight = self.heap.get_next_weight(priority as usize);
                    self.heap.push_series(weight, priority);
                    self.message_in_send_buffer[priority as usize] += 1;
                    self.bytes_in_send_buffer[priority as usize] +=
                        bits_to_bytes(chunk.data_bit_length as usize) as f64;
                    chunks.push(SendChunk {
                        weight,
                        data_bit_length: chunk.data_bit_length,
                        split_packet_index: chunk.split_packet_index,
                        split_packet_id: chunk.split_packet_id,
                        split_packet_count: chunk.split_packet_count,
                        data: chunk.data,
                    });
                }
            }
            // 源在 maxBlock<=0 / dataLen==0 会 UB；Rust 由 split_packet 返回 None → chunks 为空
        } else {
            // :1574-1586 入队
            let weight = self.heap.get_next_weight(priority as usize);
            self.heap.push(weight, priority);
            self.message_in_send_buffer[priority as usize] += 1;
            self.bytes_in_send_buffer[priority as usize] +=
                bits_to_bytes(data_bits as usize) as f64;
            chunks.push(SendChunk {
                weight,
                data_bit_length: data_bits,
                split_packet_index: 0,
                split_packet_id: 0,
                split_packet_count: 0,
                data: data.iter().copied().take(number_of_bytes).collect(),
            });
        }

        SendOutcome {
            accepted: true,
            split,
            reliability,
            ordering_channel,
            ordering_index: write.ordering_index,
            sequencing_index: write.sequencing_index,
            chunks,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raknet::reliability::{RELIABLE_ORDERED, RELIABLE_SEQUENCED, UNRELIABLE};

    #[test]
    fn small_send_enqueues_with_base_weight() {
        let mut st = SendLayerState::new(DEFAULT_MTU_SIZE);
        assert_eq!(st.congestion_mtu(), 548);
        // 最大不分片数据：516 字节（548 - 9 - 23）
        assert_eq!(max_data_size_bytes(st.congestion_mtu()), 516);
        let out = st.send(16, 1, RELIABLE, 0, &[0xde, 0xad]);
        assert!(out.accepted);
        assert!(!out.split);
        assert_eq!(out.reliability, RELIABLE);
        assert_eq!(out.ordering_index, None);
        assert_eq!(out.sequencing_index, None);
        assert_eq!(out.chunks.len(), 1);
        // 堆空 → GetNextWeight(1) = 3（nextWeights[1] 基值）
        assert_eq!(out.chunks[0].weight, 3);
        assert_eq!(out.chunks[0].data_bit_length, 16);
        assert_eq!(out.chunks[0].data, vec![0xde, 0xad]);
        assert_eq!(out.chunks[0].split_packet_count, 0);
        assert_eq!(st.message_in_send_buffer[1], 1);
        assert_eq!(st.bytes_in_send_buffer[1], 2.0);
    }

    #[test]
    fn zero_bits_rejected() {
        let mut st = SendLayerState::new(DEFAULT_MTU_SIZE);
        let out = st.send(0, 1, RELIABLE, 0, &[]);
        assert!(!out.accepted);
        assert!(out.chunks.is_empty());
        assert_eq!(st.message_in_send_buffer, [0; 4]);
    }

    #[test]
    fn split_large_unreliable_upgrades_and_counts_stats() {
        let mut st = SendLayerState::new(68); // congestion_mtu = 40 → maxBlock = 40-9-23 = 8
        let data: Vec<u8> = (0..30u8).collect();
        let out = st.send(30 * 8, 1, UNRELIABLE, 0, &data);
        assert!(out.accepted);
        assert!(out.split);
        assert_eq!(out.reliability, 2); // UNRELIABLE → RELIABLE
        assert_eq!(out.chunks.len(), 4);
        for (i, c) in out.chunks.iter().enumerate() {
            assert_eq!(c.split_packet_index, i as u32);
            assert_eq!(c.split_packet_id, 0);
            assert_eq!(c.split_packet_count, 4);
        }
        assert_eq!(out.chunks[3].data_bit_length, 6 * 8);
        assert_eq!(st.split_packet_id, 1);
        assert_eq!(st.message_in_send_buffer[1], 4);
        assert_eq!(st.bytes_in_send_buffer[1], 30.0);
        // 分片权重（GetNextWeight(1) 连续 4 次 + PushSeries）
        let weights: Vec<u64> = out.chunks.iter().map(|c| c.weight).collect();
        assert_eq!(weights, vec![3, 3, 8, 13]);
    }

    #[test]
    fn ordered_and_sequenced_write_indices() {
        let mut st = SendLayerState::new(DEFAULT_MTU_SIZE);
        let o1 = st.send(8, 0, RELIABLE_ORDERED, 0, &[1]);
        assert_eq!(o1.ordering_index, Some(0));
        assert_eq!(o1.sequencing_index, None);
        let o2 = st.send(8, 0, RELIABLE_ORDERED, 0, &[2]);
        assert_eq!(o2.ordering_index, Some(1));
        let s1 = st.send(8, 0, RELIABLE_SEQUENCED, 0, &[3]);
        assert_eq!(s1.ordering_index, Some(2)); // orderedWriteIndex 不因 sequenced 递增
        assert_eq!(s1.sequencing_index, Some(0));
        let s2 = st.send(8, 0, RELIABLE_SEQUENCED, 0, &[4]);
        assert_eq!(s2.ordering_index, Some(2));
        assert_eq!(s2.sequencing_index, Some(1));
        // 分片触发的升级发生在写索引之前：UNRELIABLE_SEQUENCED(1) 升级为 RELIABLE_SEQUENCED(4)
        let mut st2 = SendLayerState::new(68);
        let big = vec![0u8; 30];
        let out = st2.send(30 * 8, 0, 1, 0, &big);
        assert!(out.split);
        assert_eq!(out.reliability, RELIABLE_SEQUENCED);
        assert_eq!(out.ordering_index, Some(0));
        assert_eq!(out.sequencing_index, Some(0));
    }
}
