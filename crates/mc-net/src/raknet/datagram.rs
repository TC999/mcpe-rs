//! 源 `raknet/ReliabilityLayer.cpp` `DatagramHeaderFormat`（:98-215）、ACK/NAK 发送（`SendACKs` :3486-3521、
//! NAK :1704-1714）与 `DS_RangeList.h` `RangeList::Serialize/Deserialize/Insert`（:57-211）线格式
//! （PORT-NET-016，L0 golden）。
//!
//! 构建配置：`USE_SLIDING_WINDOW_CONGESTION_CONTROL == 1`（RakNetDefines.h:109-110）→
//! `INCLUDE_TIMESTAMP_WITH_DATAGRAMS == 0`（ReliabilityLayer.h:44-50）：数据报头**无时间戳字段**；
//! `DatagramSequenceNumberType = RakNet::uint24_t`（CCRakNetSlidingWindow.h:63）。

use crate::bitstream::BitStream;
use crate::raknet::reliability::{read_u24_le, write_u24_le};

/// 源 `uint24_t` 掩码。
pub const UINT24_MASK: u32 = 0x00FF_FFFF;

fn wrap24(value: u32) -> u32 {
    value & UINT24_MASK
}

/// 源 `DatagramHeaderFormat`（ReliabilityLayer.cpp:98-215，无时间戳）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DatagramHeaderFormat {
    /// 源 `DatagramSequenceNumberType datagramNumber`（uint24_t）。
    pub datagram_number: u32,
    /// 源 `float AS`。
    pub as_value: f32,
    pub is_ack: bool,
    pub is_nak: bool,
    pub is_packet_pair: bool,
    pub has_b_and_as: bool,
    pub is_continuous_send: bool,
    pub needs_b_and_as: bool,
    pub is_valid: bool,
}

impl Default for DatagramHeaderFormat {
    fn default() -> Self {
        DatagramHeaderFormat {
            datagram_number: 0,
            as_value: 0.0,
            is_ack: false,
            is_nak: false,
            is_packet_pair: false,
            has_b_and_as: false,
            is_continuous_send: false,
            needs_b_and_as: false,
            is_valid: false,
        }
    }
}

impl DatagramHeaderFormat {
    /// 源 `GetDataHeaderByteLength`（:121-129，无时间戳）：`2 + 3 + sizeof(float)*1` = 9。
    pub fn data_header_byte_length() -> usize {
        2 + 3 + 4
    }

    /// 源 `GetDataHeaderBitLength`（:116-119）。
    pub fn data_header_bit_length() -> usize {
        Self::data_header_byte_length() * 8
    }

    /// 源 `Serialize`（:131-171）。
    ///
    /// 注意源第一句是 `b->Write(true)`（写常量 true 作为 isValid 位，不写字段值）。
    pub fn serialize(&self, bs: &mut BitStream) {
        bs.write_bool(true); // IsValid
        if self.is_ack {
            bs.write_bool(true);
            bs.write_bool(self.has_b_and_as);
            bs.align_write_to_byte_boundary();
            if self.has_b_and_as {
                bs.write_f32(self.as_value);
            }
        } else if self.is_nak {
            bs.write_bool(false);
            bs.write_bool(true);
        } else {
            bs.write_bool(false);
            bs.write_bool(false);
            bs.write_bool(self.is_packet_pair);
            bs.write_bool(self.is_continuous_send);
            bs.write_bool(self.needs_b_and_as);
            bs.align_write_to_byte_boundary();
            write_u24_le(bs, self.datagram_number);
        }
    }

    /// 源 `Deserialize`（:172-214）。
    pub fn deserialize(bs: &mut BitStream) -> Option<Self> {
        let is_valid = bs.read_bool()?;
        let is_ack = bs.read_bool()?;
        let mut h = DatagramHeaderFormat {
            is_valid,
            is_ack,
            ..Default::default()
        };
        if is_ack {
            h.is_nak = false;
            h.is_packet_pair = false;
            h.has_b_and_as = bs.read_bool()?;
            bs.align_read_to_byte_boundary();
            if h.has_b_and_as {
                h.as_value = bs.read_f32()?;
            }
        } else {
            h.is_nak = bs.read_bool()?;
            if h.is_nak {
                h.is_packet_pair = false;
            } else {
                h.is_packet_pair = bs.read_bool()?;
                h.is_continuous_send = bs.read_bool()?;
                h.needs_b_and_as = bs.read_bool()?;
                bs.align_read_to_byte_boundary();
                h.datagram_number = read_u24_le(bs)?;
            }
        }
        Some(h)
    }
}

/// 源 `DataStructures::RangeList<DatagramSequenceNumberType>`（DS_RangeList.h）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RangeList {
    /// 按 minIndex 升序的 (min, max) 区间（uint24_t 值）。
    pub ranges: Vec<(u32, u32)>,
}

impl RangeList {
    /// 源 `Insert(range_type index)`（DS_RangeList.h:151-211）。
    ///
    /// `uint24_t` 的算术按 24 位回绕（`operator=`/`operator+` 掩码 `0x00FFFFFF`）。
    pub fn insert(&mut self, index: u32) {
        let index = wrap24(index);
        if self.ranges.is_empty() {
            self.ranges.push((index, index));
            return;
        }
        let existing = self.ranges.iter().position(|r| r.0 == index);
        let insertion_index =
            existing.unwrap_or_else(|| self.ranges.partition_point(|r| r.0 < index));
        let len = self.ranges.len();
        if insertion_index == len {
            let last_index = len - 1;
            let last_max = self.ranges[last_index].1;
            if index == wrap24(last_max.wrapping_add(1)) {
                self.ranges[last_index].1 = wrap24(last_max.wrapping_add(1));
            } else if index > wrap24(last_max.wrapping_add(1)) {
                self.ranges.push((index, index));
            }
        } else {
            let min = self.ranges[insertion_index].0;
            let max = self.ranges[insertion_index].1;
            if index < wrap24(min.wrapping_sub(1)) {
                self.ranges.insert(insertion_index, (index, index));
            } else if index == wrap24(min.wrapping_sub(1)) {
                self.ranges[insertion_index].0 = wrap24(min.wrapping_sub(1));
                if insertion_index > 0
                    && wrap24(self.ranges[insertion_index - 1].1.wrapping_add(1))
                        == self.ranges[insertion_index].0
                {
                    self.ranges[insertion_index - 1].1 = self.ranges[insertion_index].1;
                    self.ranges.remove(insertion_index);
                }
            } else if index >= min && index <= max {
                // 已存在
            } else if index == wrap24(max.wrapping_add(1)) {
                self.ranges[insertion_index].1 = wrap24(max.wrapping_add(1));
                if insertion_index < len - 1
                    && self.ranges[insertion_index + 1].0
                        == wrap24(self.ranges[insertion_index].1.wrapping_add(1))
                {
                    self.ranges[insertion_index + 1].0 = self.ranges[insertion_index].0;
                    self.ranges.remove(insertion_index);
                }
            }
        }
    }

    /// 源 `Size`。
    pub fn size(&self) -> usize {
        self.ranges.len()
    }

    /// 源 `RangeSum`（DS_RangeList.h:219-232）。
    pub fn range_sum(&self) -> u32 {
        let mut sum: u32 = 0;
        for &(min, max) in &self.ranges {
            sum = sum.wrapping_add(max.wrapping_sub(min).wrapping_add(1));
        }
        sum
    }

    /// 源 `Serialize(in, maxBits, clearSerialized)`（DS_RangeList.h:57-106）。
    ///
    /// 先构造临时位流（每个区间：`minEqualsMax` 1 字节 + min uint24 LE + [max uint24 LE]），
    /// 再在主位流上对齐后写 `countWritten`（u16 大端）并复制临时位流；返回 `bitsWritten`。
    ///
    /// 注意：源 `bitsWritten` 计数用 `sizeof(range_type)`，`uint24_t` 是含 `uint32_t val` 的结构体 →
    /// **4 字节**（实际线上只写 3 字节）；返回值比实际字节数多 1 字节/字段（源行为，golden 锁定）。
    pub fn serialize(
        &mut self,
        bs: &mut BitStream,
        max_bits: usize,
        clear_serialized: bool,
    ) -> usize {
        const SIZEOF_RANGE_TYPE_BITS: usize = 4 * 8;
        let mut temp = BitStream::new();
        let mut bits_written: usize = 0;
        let mut count_written: usize = 0;
        let len = self.ranges.len();
        for i in 0..len {
            if 16 + bits_written + SIZEOF_RANGE_TYPE_BITS * 2 + 1 > max_bits {
                break;
            }
            let (min, max) = self.ranges[i];
            let min_equals_max: u8 = if min == max { 1 } else { 0 };
            temp.write_u8(min_equals_max);
            write_u24_le(&mut temp, min);
            bits_written += SIZEOF_RANGE_TYPE_BITS + 8;
            if min != max {
                write_u24_le(&mut temp, max);
                bits_written += SIZEOF_RANGE_TYPE_BITS;
            }
            count_written += 1;
        }

        bs.align_write_to_byte_boundary();
        let before = bs.number_of_bits_used();
        bs.write_u16(count_written as u16);
        bits_written += bs.number_of_bits_used() - before;
        bs.write_bitstream(&mut temp);

        if clear_serialized && count_written > 0 {
            self.ranges.drain(..count_written);
        }
        bits_written
    }

    /// 源 `Deserialize`（DS_RangeList.h:107-137）。
    pub fn deserialize(&mut self, bs: &mut BitStream) -> bool {
        self.ranges.clear();
        bs.align_read_to_byte_boundary();
        let count = match bs.read_u16() {
            Some(c) => c,
            None => return false,
        };
        for _ in 0..count {
            let max_equals_min = match bs.read_u8() {
                Some(v) => v,
                None => return false,
            };
            let min = match read_u24_le(bs) {
                Some(v) => v,
                None => return false,
            };
            let max = if max_equals_min == 0 {
                let max = match read_u24_le(bs) {
                    Some(v) => v,
                    None => return false,
                };
                if max < min {
                    return false;
                }
                max
            } else {
                min
            };
            self.ranges.push((min, max));
        }
        true
    }
}

/// 源 `SendACKs` 的 ACK 报文（ReliabilityLayer.cpp:3494-3519，无时间戳）：
/// `DatagramHeaderFormat{isACK=true, hasBAndAS, AS}` + `RangeList::Serialize(maxBits, true)`。
pub fn serialize_ack(
    has_b_and_as: bool,
    as_value: f32,
    ranges: &mut RangeList,
    max_bits: usize,
) -> (Vec<u8>, usize) {
    let mut bs = BitStream::new();
    DatagramHeaderFormat {
        is_ack: true,
        has_b_and_as,
        as_value,
        ..Default::default()
    }
    .serialize(&mut bs);
    ranges.serialize(&mut bs, max_bits, true);
    let bits = bs.number_of_bits_used();
    (bs.data().to_vec(), bits)
}

/// 源 NAK 报文（ReliabilityLayer.cpp:1704-1714）：
/// `DatagramHeaderFormat{isNAK=true, isACK=false, isPacketPair=false}` +
/// `NAKs.Serialize(maxBits, true)`。
pub fn serialize_nak(ranges: &mut RangeList, max_bits: usize) -> (Vec<u8>, usize) {
    let mut bs = BitStream::new();
    DatagramHeaderFormat {
        is_nak: true,
        is_ack: false,
        is_packet_pair: false,
        ..Default::default()
    }
    .serialize(&mut bs);
    ranges.serialize(&mut bs, max_bits, true);
    let bits = bs.number_of_bits_used();
    (bs.data().to_vec(), bits)
}

/// 解析 ACK 报文体（头必须是 ACK）。
pub fn parse_ack(data: &[u8]) -> Option<(DatagramHeaderFormat, RangeList)> {
    let mut bs = BitStream::from_data(data);
    let header = DatagramHeaderFormat::deserialize(&mut bs)?;
    if !header.is_ack {
        return None;
    }
    let mut ranges = RangeList::default();
    if !ranges.deserialize(&mut bs) {
        return None;
    }
    Some((header, ranges))
}

/// 解析 NAK 报文体（头必须是 NAK）。
pub fn parse_nak(data: &[u8]) -> Option<(DatagramHeaderFormat, RangeList)> {
    let mut bs = BitStream::from_data(data);
    let header = DatagramHeaderFormat::deserialize(&mut bs)?;
    if !header.is_nak {
        return None;
    }
    let mut ranges = RangeList::default();
    if !ranges.deserialize(&mut bs) {
        return None;
    }
    Some((header, ranges))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_lengths_and_defaults() {
        assert_eq!(DatagramHeaderFormat::data_header_byte_length(), 9);
        assert_eq!(DatagramHeaderFormat::data_header_bit_length(), 72);
        let h = DatagramHeaderFormat::default();
        assert!(!h.is_valid && !h.is_ack && !h.is_nak);
    }

    #[test]
    fn dhf_serialize_bit_lengths() {
        // ACK 无 BAndAS：isValid+isACK+hasBAndAS = 3 bit，随后源无条件 AlignWriteToByteBoundary → 8 bit
        let mut bs = BitStream::new();
        DatagramHeaderFormat {
            is_ack: true,
            ..Default::default()
        }
        .serialize(&mut bs);
        assert_eq!(bs.number_of_bits_used(), 8);
        assert_eq!(bs.data()[0], 0xC0);

        // ACK 有 BAndAS：对齐到字节(8) + float(32) = 40
        let mut bs = BitStream::new();
        DatagramHeaderFormat {
            is_ack: true,
            has_b_and_as: true,
            as_value: 1.5,
            ..Default::default()
        }
        .serialize(&mut bs);
        assert_eq!(bs.number_of_bits_used(), 40);
        assert_eq!(bs.data().len(), 5);

        // NAK：3 bit
        let mut bs = BitStream::new();
        DatagramHeaderFormat {
            is_nak: true,
            ..Default::default()
        }
        .serialize(&mut bs);
        assert_eq!(bs.number_of_bits_used(), 3);

        // Data：6 bit 字段 + 对齐 8 + uint24 24 = 32 bit
        let mut bs = BitStream::new();
        DatagramHeaderFormat {
            datagram_number: 0x000102,
            is_packet_pair: true,
            needs_b_and_as: true,
            ..Default::default()
        }
        .serialize(&mut bs);
        assert_eq!(bs.number_of_bits_used(), 32);
        assert_eq!(bs.data().len(), 4);
    }

    #[test]
    fn dhf_roundtrip() {
        for h in [
            DatagramHeaderFormat {
                is_ack: true,
                ..Default::default()
            },
            DatagramHeaderFormat {
                is_ack: true,
                has_b_and_as: true,
                as_value: -2.25,
                ..Default::default()
            },
            DatagramHeaderFormat {
                is_nak: true,
                ..Default::default()
            },
            DatagramHeaderFormat {
                datagram_number: 0xABCDEF,
                is_packet_pair: true,
                is_continuous_send: true,
                needs_b_and_as: true,
                ..Default::default()
            },
        ] {
            let mut bs = BitStream::new();
            h.serialize(&mut bs);
            let mut rd = BitStream::from_data(bs.data());
            let parsed = DatagramHeaderFormat::deserialize(&mut rd).expect("parse");
            assert!(parsed.is_valid);
            assert_eq!(parsed.is_ack, h.is_ack);
            assert_eq!(parsed.is_nak, h.is_nak);
            assert_eq!(parsed.is_packet_pair, h.is_packet_pair);
            assert_eq!(parsed.is_continuous_send, h.is_continuous_send);
            assert_eq!(parsed.needs_b_and_as, h.needs_b_and_as);
            assert_eq!(parsed.has_b_and_as, h.has_b_and_as);
            if h.is_ack && h.has_b_and_as {
                assert_eq!(parsed.as_value, h.as_value);
            }
            if !h.is_ack && !h.is_nak {
                assert_eq!(parsed.datagram_number, h.datagram_number);
            }
        }
    }

    #[test]
    fn range_insert_merges_like_source() {
        let mut rl = RangeList::default();
        rl.insert(1);
        assert_eq!(rl.ranges, vec![(1, 1)]);
        rl.insert(1);
        assert_eq!(rl.ranges, vec![(1, 1)]);
        rl.insert(2);
        assert_eq!(rl.ranges, vec![(1, 2)]);
        rl.insert(4);
        assert_eq!(rl.ranges, vec![(1, 2), (4, 4)]);
        rl.insert(3); // 连接左右
        assert_eq!(rl.ranges, vec![(1, 4)]);
        rl.insert(10);
        rl.insert(12);
        rl.insert(11);
        assert_eq!(rl.ranges, vec![(1, 4), (10, 12)]);
        assert_eq!(rl.range_sum(), 7);
        assert_eq!(rl.size(), 2);
        // 头/尾延伸
        rl.insert(0);
        assert_eq!(rl.ranges, vec![(0, 4), (10, 12)]);
        rl.insert(13);
        assert_eq!(rl.ranges, vec![(0, 4), (10, 13)]);
    }

    #[test]
    fn range_serialize_deserialize_roundtrip() {
        let mut rl = RangeList::default();
        for i in [1u32, 2, 3, 5, 10, 11, 12, 20] {
            rl.insert(i);
        }
        assert_eq!(rl.ranges, vec![(1, 3), (5, 5), (10, 12), (20, 20)]);
        let mut bs = BitStream::new();
        let bits = rl.serialize(&mut bs, usize::MAX, false);
        // 源 bitsWritten 用 sizeof(uint24_t)==4 计数：16 + (8+32+32) + (8+32) + (8+32+32) + (8+32) = 240
        assert_eq!(bits, 240);
        // 实际线上字节：count 2 + (1+3+3) + (1+3) + (1+3+3) + (1+3) = 24 字节
        assert_eq!(bs.data().len(), 24);
        let mut rd = BitStream::from_data(bs.data());
        let mut parsed = RangeList::default();
        assert!(parsed.deserialize(&mut rd));
        assert_eq!(parsed, rl);

        // clear_serialized 移除已写区间
        let mut rl2 = rl.clone();
        let mut bs2 = BitStream::new();
        rl2.serialize(&mut bs2, usize::MAX, true);
        assert!(rl2.ranges.is_empty());
    }

    #[test]
    fn range_serialize_max_bits_cutoff() {
        let mut rl = RangeList::default();
        for i in [1u32, 3, 5, 7, 9] {
            rl.insert(i);
        }
        // 每条目按 sizeof(uint24_t)=4 计数：判据 16 + bitsWritten + 64 + 1 > maxBits
        // maxBits=106：首条前判 16+0+65=81<=106 通过 → 1 条，bitsWritten=8+32=40；
        // 再判 16+40+65=121>106 停（golden 锁定：countWritten=1，返回 56 bit，实际 6 字节）
        let mut bs = BitStream::new();
        let bits = rl.serialize(&mut bs, 106, false);
        assert_eq!(bits, 56);
        assert_eq!(bs.data().len(), 6);
        let mut rd = BitStream::from_data(bs.data());
        let mut parsed = RangeList::default();
        assert!(parsed.deserialize(&mut rd));
        assert_eq!(parsed.ranges, vec![(1, 1)]);
        assert_eq!(rl.ranges.len(), 5, "未清空时源保留全部区间");
    }

    #[test]
    fn ack_and_nak_roundtrip() {
        let mut rl = RangeList::default();
        rl.insert(3);
        rl.insert(4);
        rl.insert(9);
        let (bytes, bits) = serialize_ack(false, 0.0, &mut rl, usize::MAX);
        // 头 3bit → RangeList 对齐到字节 8 + count 16 + 条目：(3,4) 7 字节 + (9,9) 4 字节 = 88 bit → 总 8+16+88=112
        assert_eq!(bits, 112);
        assert!(rl.ranges.is_empty(), "serialize_ack 清空已写区间");
        let (h, parsed) = parse_ack(&bytes).expect("parse ack");
        assert!(h.is_ack);
        assert_eq!(parsed.ranges, vec![(3, 4), (9, 9)]);

        let mut rl2 = RangeList::default();
        rl2.insert(7);
        let (bytes2, _) = serialize_nak(&mut rl2, usize::MAX);
        let (h2, parsed2) = parse_nak(&bytes2).expect("parse nak");
        assert!(h2.is_nak);
        assert_eq!(parsed2.ranges, vec![(7, 7)]);
        assert!(
            parse_ack(&bytes2).is_none(),
            "NAK 报文不应被 parse_ack 接受"
        );
    }
}
