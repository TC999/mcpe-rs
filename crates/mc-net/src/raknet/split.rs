//! 源 `raknet/ReliabilityLayer.cpp` 分片与有序判定（PORT-NET-018，L0 golden）。
//!
//! 覆盖：
//! - `IsOlderOrderedPacket`（:2778-2799）；
//! - `SplitPacket`（:2805-2910）的纯拆分计算；
//! - `Send` 的分片判定与 reliability 升级（:1469、:1504-1524）；
//! - `GetMaxDatagramSizeExcludingMessageHeaderBytes/Bits`（:3776-3793）、`GetMessageHeaderLengthBits`（已由 PORT-NET-015 移植）。

use crate::raknet::datagram::DatagramHeaderFormat;
use crate::raknet::reliability::{
    get_max_message_header_length_bits, get_message_header_length_bits, InternalPacket, RELIABLE,
    RELIABLE_SEQUENCED, RELIABLE_WITH_ACK_RECEIPT, UNRELIABLE, UNRELIABLE_SEQUENCED,
    UNRELIABLE_WITH_ACK_RECEIPT,
};

const UINT24_MASK: u32 = 0x00FF_FFFF;

fn wrap24(value: u32) -> u32 {
    value & UINT24_MASK
}

/// 源 `BITS_TO_BYTES(x) = x >> 3`。
pub fn bits_to_bytes(bits: usize) -> usize {
    bits >> 3
}

/// 源 `GetMaxDatagramSizeExcludingMessageHeaderBytes`（ReliabilityLayer.cpp:3776-3786）：
/// `congestionManager.GetMTU() - DatagramHeaderFormat::GetDataHeaderByteLength()`。
pub fn max_datagram_size_excluding_message_header_bytes(mtu: u32) -> u32 {
    mtu.wrapping_sub(DatagramHeaderFormat::data_header_byte_length() as u32)
}

/// 源 `GetMaxDatagramSizeExcludingMessageHeaderBits`（:3788-3791）。
pub fn max_datagram_size_excluding_message_header_bits(mtu: u32) -> usize {
    (max_datagram_size_excluding_message_header_bytes(mtu) as usize) * 8
}

/// 源 `Send` 的 `maxDataSizeBytes`（:1507）：
/// `GetMaxDatagramSizeExcludingMessageHeaderBytes() - BITS_TO_BYTES(GetMaxMessageHeaderLengthBits())`。
pub fn max_data_size_bytes(mtu: u32) -> u32 {
    max_datagram_size_excluding_message_header_bytes(mtu)
        .wrapping_sub(bits_to_bytes(get_max_message_header_length_bits()) as u32)
}

/// 源 `Send` 的分片判定（:1509）：`BITS_TO_BYTES(numberOfBitsToSend) > maxDataSizeBytes`。
pub fn needs_split(data_bit_length: u32, mtu: u32) -> bool {
    bits_to_bytes(data_bit_length as usize) > max_data_size_bytes(mtu) as usize
}

/// 源 `Send` 中分片触发的 reliability 升级（:1512-1524）。
///
/// `UNRELIABLE → RELIABLE`、`UNRELIABLE_WITH_ACK_RECEIPT → RELIABLE_WITH_ACK_RECEIPT`、
/// `UNRELIABLE_SEQUENCED → RELIABLE_SEQUENCED`；其他不变（不含 `UNRELIABLE_SEQUENCED_WITH_ACK_RECEIPT`，
/// 源中该行被注释）。
pub fn split_reliability_upgrade(reliability: u8) -> u8 {
    match reliability {
        UNRELIABLE => RELIABLE,
        UNRELIABLE_WITH_ACK_RECEIPT => RELIABLE_WITH_ACK_RECEIPT,
        UNRELIABLE_SEQUENCED => RELIABLE_SEQUENCED,
        other => other,
    }
}

/// 源 `IsOlderOrderedPacket(newPacketOrderingIndex, waitingForPacketOrderingIndex)`（:2778-2799）。
///
/// `OrderingIndexType = uint24_t`：`maxRange = 0xFFFFFF`、`maxRange/2 = 0x7FFFFF`；分支内减法/加法
/// 均按 24 位回绕。
pub fn is_older_ordered_packet(
    new_packet_ordering_index: u32,
    waiting_for_packet_ordering_index: u32,
) -> bool {
    let max_range: u32 = UINT24_MASK;
    let half = max_range / 2; // 0x7FFFFF
    let new_idx = wrap24(new_packet_ordering_index);
    let waiting = wrap24(waiting_for_packet_ordering_index);
    if waiting > half {
        let low = wrap24(wrap24(waiting.wrapping_sub(half)).wrapping_add(1));
        if new_idx >= low && new_idx < waiting {
            return true;
        }
    } else {
        let low = wrap24(waiting.wrapping_sub(wrap24(half.wrapping_add(1))));
        if new_idx >= low || new_idx < waiting {
            return true;
        }
    }
    false
}

/// 源 `SplitPacket` 的单个分片结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitChunk {
    pub split_packet_index: u32,
    pub split_packet_id: u16,
    pub split_packet_count: u32,
    /// 源 `dataBitLength`（位数）。
    pub data_bit_length: u32,
    /// 分片数据字节（`dataBitLength >> 3` 字节，从原数据 `splitPacketIndex * maximumSendBlockBytes` 起）。
    pub data: Vec<u8>,
}

/// 源 `SplitPacket` 的纯计算结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitResult {
    pub chunks: Vec<SplitChunk>,
    /// 源 `splitPacketId++` 之后的值（u16 回绕）。
    pub next_split_packet_id: u16,
}

/// 源 `SplitPacket`（:2805-2910）的纯拆分计算。
///
/// 源在 `dataByteLength == 0` 时 `(dataByteLength - 1)/max` 下溢、`maximumSendBlockBytes <= 0` 时除零
/// （均 UB）；Rust 返回 `None`（差异登记）。数据不足部分以 0 填充（源为越界读）。
pub fn split_packet(
    packet: &InternalPacket,
    mtu: u32,
    split_packet_id: u16,
) -> Option<SplitResult> {
    // 源先把 splitPacketCount 置 1，以让 GetMessageHeaderLengthBits 计入 split 头
    let mut probe = packet.clone();
    probe.split_packet_count = 1;
    let _header_length_bytes = bits_to_bytes(get_message_header_length_bits(&probe));
    let data_byte_length = bits_to_bytes(packet.data_bit_length as usize);
    if data_byte_length == 0 {
        return None;
    }
    let max_send_block = max_datagram_size_excluding_message_header_bytes(mtu)
        .wrapping_sub(bits_to_bytes(get_max_message_header_length_bits()) as u32);
    if max_send_block == 0 {
        return None;
    }
    let split_count = (data_byte_length as u32 - 1) / max_send_block + 1;
    let mut chunks = Vec::with_capacity(split_count as usize);
    for i in 0..split_count {
        let byte_offset = i * max_send_block;
        let mut bytes_to_send = data_byte_length as u32 - byte_offset;
        if bytes_to_send > max_send_block {
            bytes_to_send = max_send_block;
        }
        let data_bit_length = if bytes_to_send != max_send_block {
            packet
                .data_bit_length
                .wrapping_sub(i.wrapping_mul(max_send_block << 3))
        } else {
            bytes_to_send << 3
        };
        let start = byte_offset as usize;
        let mut data = vec![0u8; bytes_to_send as usize];
        for (k, slot) in data.iter_mut().enumerate() {
            *slot = packet.data.get(start + k).copied().unwrap_or(0);
        }
        chunks.push(SplitChunk {
            split_packet_index: i,
            split_packet_id,
            split_packet_count: split_count,
            data_bit_length,
            data,
        });
    }
    Some(SplitResult {
        chunks,
        next_split_packet_id: split_packet_id.wrapping_add(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raknet::reliability::RELIABLE_ORDERED;

    fn pkt(reliability: u8, bits: u32, data: &[u8]) -> InternalPacket {
        InternalPacket {
            reliability,
            data_bit_length: bits,
            data: data.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn mtu_math() {
        assert_eq!(max_datagram_size_excluding_message_header_bytes(1400), 1391);
        assert_eq!(
            max_datagram_size_excluding_message_header_bits(1400),
            1391 * 8
        );
        // 1400 - 9 - 23 = 1368
        assert_eq!(max_data_size_bytes(1400), 1368);
        assert_eq!(max_data_size_bytes(40), 8);
        assert!(needs_split(1369 * 8, 1400));
        assert!(!needs_split(1368 * 8, 1400));
        assert!(needs_split(30 * 8, 40));
        assert!(!needs_split(8 * 8, 40));
    }

    #[test]
    fn reliability_upgrade() {
        assert_eq!(split_reliability_upgrade(UNRELIABLE), RELIABLE);
        assert_eq!(
            split_reliability_upgrade(UNRELIABLE_WITH_ACK_RECEIPT),
            RELIABLE_WITH_ACK_RECEIPT
        );
        assert_eq!(
            split_reliability_upgrade(UNRELIABLE_SEQUENCED),
            RELIABLE_SEQUENCED
        );
        for r in [RELIABLE, RELIABLE_ORDERED, RELIABLE_SEQUENCED, 6u8, 7] {
            assert_eq!(split_reliability_upgrade(r), r);
        }
    }

    #[test]
    fn older_ordered() {
        assert!(!is_older_ordered_packet(10, 5)); // 10 >=? 5, 10<5 false
        assert!(is_older_ordered_packet(5, 10)); // 5 < 10
        assert!(!is_older_ordered_packet(5, 5));
        assert!(is_older_ordered_packet(0x7FFFFF, 0x800000));
        assert!(!is_older_ordered_packet(0x800000, 0x400000));
        assert!(is_older_ordered_packet(2, 0x800000));
        assert!(!is_older_ordered_packet(1, 0x800000));
    }

    #[test]
    fn split_into_four_chunks() {
        // mtu 40 → max_send_block = 8；30 字节 → 4 块（8,8,8,6）
        let data: Vec<u8> = (0..30u8).collect();
        let p = pkt(RELIABLE, 30 * 8, &data);
        let r = split_packet(&p, 40, 0x1234).expect("split");
        assert_eq!(r.chunks.len(), 4);
        assert_eq!(r.next_split_packet_id, 0x1235);
        for (i, c) in r.chunks.iter().enumerate() {
            assert_eq!(c.split_packet_index, i as u32);
            assert_eq!(c.split_packet_id, 0x1234);
            assert_eq!(c.split_packet_count, 4);
            let expect_bits = if i == 3 { 6 * 8 } else { 8 * 8 };
            assert_eq!(c.data_bit_length, expect_bits);
            assert_eq!(c.data, data[i * 8..i * 8 + (expect_bits / 8) as usize]);
        }
    }

    #[test]
    fn split_single_chunk_and_wrap() {
        // 8 字节 == max_send_block(8) → 1 块（bytesToSend==max → bits = 64）
        let data: Vec<u8> = (0..8u8).collect();
        let p = pkt(RELIABLE_ORDERED, 64, &data);
        let r = split_packet(&p, 40, 0xFFFF).expect("split");
        assert_eq!(r.chunks.len(), 1);
        assert_eq!(r.chunks[0].data_bit_length, 64);
        assert_eq!(r.next_split_packet_id, 0);
        // 不足一字节块（< max）：保留原始 dataBitLength（含非 8 倍数尾位）
        let p2 = pkt(RELIABLE, 20, &[0xAB, 0xCD]);
        let r2 = split_packet(&p2, 40, 1).expect("split");
        assert_eq!(r2.chunks.len(), 1);
        assert_eq!(r2.chunks[0].data_bit_length, 20);
        assert_eq!(r2.chunks[0].data, vec![0xAB, 0xCD]);
    }

    #[test]
    fn split_degenerate_inputs() {
        let p0 = pkt(RELIABLE, 0, &[]);
        assert!(split_packet(&p0, 40, 1).is_none());
        let p1 = pkt(RELIABLE, 16, &[1, 2]);
        assert!(
            split_packet(&p1, 32, 1).is_none(),
            "mtu-32 == 0 → max block 0"
        );
    }
}
// ---------------------------------------------------------------------------
// 分片重组（源 ReliabilityLayer.cpp:2915-3124，PREALLOCATE_LARGE_MESSAGES==0）
// ---------------------------------------------------------------------------

/// 源 `SplitPacketChannel`（ReliabilityLayer.h:65-83，非预分配分支）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SplitPacketChannel {
    pub last_update_time: u64,
    pub split_packet_list: Vec<InternalPacket>,
    /// 源 `firstPacket`：splitPacketIndex==0 的包。
    pub first_packet: Option<InternalPacket>,
}

/// 源 `ReliabilityLayer::splitPacketChannelList`（按 splitPacketId 有序）的重组子集。
#[derive(Debug, Clone, Default)]
pub struct SplitPacketReassembler {
    /// 按 split_packet_id 升序。
    channels: Vec<(u16, SplitPacketChannel)>,
}

impl SplitPacketReassembler {
    pub fn new() -> Self {
        Self::default()
    }

    /// 通道数（测试/诊断）。
    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    /// 通道 id 列表（升序）。
    pub fn channel_ids(&self) -> Vec<u16> {
        self.channels.iter().map(|(id, _)| *id).collect()
    }

    /// 源 `InsertIntoSplitPacketList(internalPacket, time)`（:2915-3050，非预分配分支）。
    ///
    /// 进度通知（`splitMessageProgressInterval`）在本工程恒为 0（RakPeer.cpp:228 初始化且无调用者），未建模。
    pub fn insert_packet(&mut self, packet: InternalPacket, time: u64) {
        let id = packet.split_packet_id;
        let idx = match self.channels.binary_search_by(|(k, _)| k.cmp(&id)) {
            Ok(i) => i,
            Err(i) => {
                self.channels.insert(i, (id, SplitPacketChannel::default()));
                i
            }
        };
        let ch = &mut self.channels[idx].1;
        ch.last_update_time = time;
        if packet.split_packet_index == 0 {
            ch.first_packet = Some(packet.clone());
        }
        ch.split_packet_list.push(packet);
    }

    /// 源 `BuildPacketFromSplitPacketList(splitPacketId, time, ...)`（:3096-3124）：
    /// 若 `splitPacketList.Size() == splitPacketList[0]->splitPacketCount` → 重组并移除通道返回 Some，
    /// 否则 None（通道保留）。通道不存在 → None（源越界，安全差异）。
    pub fn build_packet(&mut self, split_packet_id: u16, time: u64) -> Option<InternalPacket> {
        let idx = self
            .channels
            .binary_search_by(|(k, _)| k.cmp(&split_packet_id))
            .ok()?;
        let ready = {
            let ch = &self.channels[idx].1;
            !ch.split_packet_list.is_empty()
                && ch.split_packet_list.len() as u32 == ch.split_packet_list[0].split_packet_count
        };
        if !ready {
            return None;
        }
        let (_, channel) = self.channels.remove(idx);
        Self::build_from_channel(&channel, time)
    }

    /// 源 `BuildPacketFromSplitPacketList(SplitPacketChannel*, time)`（:3057-3094，非预分配分支）。
    ///
    /// `internalPacket = CreateInternalPacketCopy(list[0], 0, 0, time)`（复制 reliability/序号/通道等；
    /// 池分配默认 splitPacketCount=0）→ `dataBitLength = Σ 分片 dataBitLength` →
    /// `splitPacketPartLength = BITS_TO_BYTES(firstPacket->dataBitLength)` →
    /// 每片 memcpy 到 `data + index * splitPacketPartLength`（长度 `BITS_TO_BYTES(片 dataBitLength)`）。
    ///
    /// 缺 `firstPacket` 或分片索引导致写出界（源空指针/越界 UB）→ 返回 None（差异登记）。
    fn build_from_channel(channel: &SplitPacketChannel, _time: u64) -> Option<InternalPacket> {
        let first = channel.first_packet.as_ref()?;
        let first_part = channel.split_packet_list.first()?;
        let part_len = bits_to_bytes(first.data_bit_length as usize);
        let mut total_bits: u32 = 0;
        for p in &channel.split_packet_list {
            total_bits = total_bits.wrapping_add(p.data_bit_length);
        }
        let total_bytes = bits_to_bytes(total_bits as usize);
        let mut data = vec![0u8; total_bytes];
        for p in &channel.split_packet_list {
            let off = p.split_packet_index as usize * part_len;
            let len = bits_to_bytes(p.data_bit_length as usize);
            let end = off.checked_add(len)?;
            if end > data.len() {
                return None;
            }
            let src_len = len.min(p.data.len());
            data[off..off + src_len].copy_from_slice(&p.data[..src_len]);
        }
        Some(InternalPacket {
            reliability: first_part.reliability,
            data_bit_length: total_bits,
            reliable_message_number: first_part.reliable_message_number,
            sequencing_index: first_part.sequencing_index,
            ordering_index: first_part.ordering_index,
            ordering_channel: first_part.ordering_channel,
            split_packet_count: 0,
            split_packet_id: 0,
            split_packet_index: 0,
            data,
        })
    }
}

#[cfg(test)]
mod reassembly_tests {
    use super::*;

    fn fragment(
        id: u16,
        index: u32,
        count: u32,
        bits: u32,
        data: &[u8],
        rel: u8,
    ) -> InternalPacket {
        InternalPacket {
            reliability: rel,
            data_bit_length: bits,
            reliable_message_number: 0x112233,
            sequencing_index: 7,
            ordering_index: 9,
            ordering_channel: 3,
            split_packet_count: count,
            split_packet_id: id,
            split_packet_index: index,
            data: data.to_vec(),
        }
    }

    #[test]
    fn reassemble_scrambled_fragments() {
        // 原始数据 30 字节 → mtu 40 拆 4 块（8,8,8,6）
        let original: Vec<u8> = (0..30u8).collect();
        let src = InternalPacket {
            reliability: RELIABLE,
            data_bit_length: 30 * 8,
            data: original.clone(),
            ..Default::default()
        };
        let split = split_packet(&src, 40, 0x1234).expect("split");
        let mut reasm = SplitPacketReassembler::new();
        // 乱序插入：3,1,0,2
        for &i in &[3usize, 1, 0, 2] {
            let c = &split.chunks[i];
            let p = fragment(
                0x1234,
                c.split_packet_index,
                c.split_packet_count,
                c.data_bit_length,
                &c.data,
                RELIABLE,
            );
            reasm.insert_packet(p, 100);
            assert_eq!(reasm.channel_count(), 1);
        }
        let out = reasm.build_packet(0x1234, 200).expect("reassembled");
        assert_eq!(out.data_bit_length, 30 * 8);
        assert_eq!(out.data, original);
        assert_eq!(out.reliability, RELIABLE);
        assert_eq!(out.reliable_message_number, 0x112233);
        assert_eq!(out.split_packet_count, 0);
        assert_eq!(reasm.channel_count(), 0, "build 后通道移除");
        assert!(reasm.build_packet(0x1234, 300).is_none(), "通道已不存在");
    }

    #[test]
    fn build_returns_none_until_complete() {
        let src = InternalPacket {
            reliability: RELIABLE,
            data_bit_length: 30 * 8,
            data: (0..30u8).collect(),
            ..Default::default()
        };
        let split = split_packet(&src, 40, 7).expect("split");
        let mut reasm = SplitPacketReassembler::new();
        for (k, c) in split.chunks.iter().take(2).enumerate() {
            let p = fragment(
                7,
                c.split_packet_index,
                c.split_packet_count,
                c.data_bit_length,
                &c.data,
                RELIABLE,
            );
            reasm.insert_packet(p, k as u64);
            assert!(
                reasm.build_packet(7, 50).is_none(),
                "未收齐 → None 且保留通道"
            );
            assert_eq!(reasm.channel_count(), 1);
        }
        for c in split.chunks.iter().skip(2) {
            let p = fragment(
                7,
                c.split_packet_index,
                c.split_packet_count,
                c.data_bit_length,
                &c.data,
                RELIABLE,
            );
            reasm.insert_packet(p, 9);
        }
        let out = reasm.build_packet(7, 60).expect("complete");
        assert_eq!(out.data, (0..30u8).collect::<Vec<u8>>());
    }

    #[test]
    fn two_channels_interleaved_and_sorted() {
        let mut reasm = SplitPacketReassembler::new();
        reasm.insert_packet(fragment(0x0002, 1, 2, 16, &[3, 4], RELIABLE), 1);
        reasm.insert_packet(fragment(0x0001, 1, 2, 16, &[1, 2], RELIABLE), 1);
        reasm.insert_packet(fragment(0x0002, 0, 2, 16, &[2, 1], RELIABLE), 2);
        reasm.insert_packet(fragment(0x0001, 0, 2, 16, &[1, 1], RELIABLE), 2);
        assert_eq!(reasm.channel_ids(), vec![1u16, 2]);
        assert_eq!(reasm.channel_count(), 2);
        // 先完成 0x0001
        let out1 = reasm.build_packet(1, 3).expect("channel 1");
        assert_eq!(out1.data, vec![1, 1, 1, 2]);
        assert_eq!(reasm.channel_ids(), vec![2u16]);
        let out2 = reasm.build_packet(2, 4).expect("channel 2");
        assert_eq!(out2.data, vec![2, 1, 3, 4]);
        assert_eq!(reasm.channel_count(), 0);
    }

    #[test]
    fn missing_first_packet_or_bad_index_is_safe() {
        // 缺 index 0 的包：len==count 但 firstPacket 为空（源空指针 UB）→ Rust None
        let mut reasm = SplitPacketReassembler::new();
        reasm.insert_packet(fragment(5, 1, 1, 16, &[9, 9], RELIABLE), 0);
        assert!(reasm.build_packet(5, 1).is_none());
        // 索引越界（源越界写 UB）→ None
        let mut r2 = SplitPacketReassembler::new();
        r2.insert_packet(fragment(6, 0, 2, 16, &[1, 2], RELIABLE), 0);
        r2.insert_packet(fragment(6, 5, 2, 16, &[3, 4], RELIABLE), 0);
        assert!(r2.build_packet(6, 1).is_none());
    }
}
