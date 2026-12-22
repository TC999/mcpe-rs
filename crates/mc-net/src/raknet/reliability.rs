//! 源 `raknet/ReliabilityLayer.cpp` 内部消息头线格式（PORT-NET-015，L0 golden）。
//!
//! 覆盖 `WriteToBitStreamFromInternalPacket`（:2489-2556）、
//! `CreateInternalPacketFromBitStream`（:2561-2685）、
//! `GetMessageHeaderLengthBits` / `GetMaxMessageHeaderLengthBits`（:2426-2484）。
//! 可靠性/有序投递状态机、ACK/NACK 与分片重组留到后续卡。

use crate::bitstream::BitStream;

/// 源 `PacketReliability` 数值（PacketPriority.h，与 `raknet_instance::PacketReliability` 一致）。
pub const UNRELIABLE: u8 = 0;
pub const UNRELIABLE_SEQUENCED: u8 = 1;
pub const RELIABLE: u8 = 2;
pub const RELIABLE_ORDERED: u8 = 3;
pub const RELIABLE_SEQUENCED: u8 = 4;
pub const UNRELIABLE_WITH_ACK_RECEIPT: u8 = 5;
pub const RELIABLE_WITH_ACK_RECEIPT: u8 = 6;
pub const RELIABLE_ORDERED_WITH_ACK_RECEIPT: u8 = 7;
/// 源 `NUMBER_OF_RELIABILITIES`（8）。
pub const NUMBER_OF_RELIABILITIES: u8 = 8;

/// 源 `InternalPacket::reliableMessageNumber` 未设置时的值：`(MessageNumberType)(const uint32_t)-1`
/// → `uint24_t(uint32_t)` 构造掩码到 24 位 → `0x00FF_FFFF`。
pub const NO_MESSAGE_NUMBER: u32 = 0x00FF_FFFF;

/// 源 `InternalPacket` 中参与消息头线格式的字段。
///
/// 数值类型对应：`reliableMessageNumber` / `sequencingIndex` / `orderingIndex` 为
/// `uint24_t`（3 字节小端）；`splitPacketCount` / `splitPacketIndex` 为 `uint32_t`；
/// `splitPacketId` 为 `uint16_t`；`orderingChannel` 为 `unsigned char`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalPacket {
    pub reliability: u8,
    /// 源 `BitSize_t dataBitLength`（**位数**；写出时截为 u16 并按 `>> 3` 取字节）。
    pub data_bit_length: u32,
    /// uint24_t（只保留低 24 位）。
    pub reliable_message_number: u32,
    pub sequencing_index: u32,
    pub ordering_index: u32,
    pub ordering_channel: u8,
    pub split_packet_count: u32,
    pub split_packet_id: u16,
    pub split_packet_index: u32,
    /// 实际数据字节（源 `data`；写出 `BITS_TO_BYTES(dataBitLength)` 字节）。
    pub data: Vec<u8>,
}

impl Default for InternalPacket {
    fn default() -> Self {
        InternalPacket {
            reliability: UNRELIABLE,
            data_bit_length: 0,
            reliable_message_number: NO_MESSAGE_NUMBER,
            sequencing_index: 0,
            ordering_index: 0,
            ordering_channel: 0,
            split_packet_count: 0,
            split_packet_id: 0,
            split_packet_index: 0,
            data: Vec::new(),
        }
    }
}

/// 源 `BitStream::WriteAlignedVar8/16/32`（BitStream.cpp:1021-1100）：要求字节对齐。
///
/// 本构建未定义 `__BITSTREAM_NATIVE_END` 且 `DoEndianSwap()` 为真（x86 小端）：
/// 16/32 位先 `ReverseBytes` → 线序为**大端**；8 位原样。
fn write_aligned_var8(bs: &mut BitStream, value: u8) {
    bs.align_write_to_byte_boundary();
    bs.write_bits(&[value], 8, true);
}

fn write_aligned_var16(bs: &mut BitStream, value: u16) {
    bs.align_write_to_byte_boundary();
    bs.write_bits(&value.to_be_bytes(), 16, true);
}

fn write_aligned_var32(bs: &mut BitStream, value: u32) {
    bs.align_write_to_byte_boundary();
    bs.write_bits(&value.to_be_bytes(), 32, true);
}

fn read_aligned_var8(bs: &mut BitStream) -> Option<u8> {
    bs.align_read_to_byte_boundary();
    let mut out = [0u8; 1];
    if bs.read_bits(&mut out, 8, true) {
        Some(out[0])
    } else {
        None
    }
}

fn read_aligned_var16(bs: &mut BitStream) -> Option<u16> {
    bs.align_read_to_byte_boundary();
    let mut out = [0u8; 2];
    if bs.read_bits(&mut out, 16, true) {
        Some(u16::from_be_bytes(out))
    } else {
        None
    }
}

fn read_aligned_var32(bs: &mut BitStream) -> Option<u32> {
    bs.align_read_to_byte_boundary();
    let mut out = [0u8; 4];
    if bs.read_bits(&mut out, 32, true) {
        Some(u32::from_be_bytes(out))
    } else {
        None
    }
}

/// 源 `BitStream::Write(const uint24_t&)`（BitStream.h:1151-1170）：对齐后写 3 字节小端。
pub(crate) fn write_u24_le(bs: &mut BitStream, value: u32) {
    bs.align_write_to_byte_boundary();
    let bytes = value.to_le_bytes();
    bs.write_bits(&bytes[..3], 24, true);
}

/// 源 `BitStream::Read(uint24_t&)`（BitStream.h:1510-1535）：对齐后读 3 字节小端，高字节置 0。
pub(crate) fn read_u24_le(bs: &mut BitStream) -> Option<u32> {
    bs.align_read_to_byte_boundary();
    let mut out = [0u8; 4];
    if bs.read_bits(&mut out[..3], 24, true) {
        Some(u32::from_le_bytes(out))
    } else {
        None
    }
}

/// 源 `ReliabilityLayer::GetMessageHeaderLengthBits`（ReliabilityLayer.cpp:2434-2484）。
pub fn get_message_header_length_bits(packet: &InternalPacket) -> usize {
    let reliability = packet.reliability;
    let mut bit_length = 8 + 8 * 2; // 3-bit reliability+1-bit hasSplit 对齐到 1 字节 + 2 字节长度
    if matches!(
        reliability,
        RELIABLE
            | RELIABLE_SEQUENCED
            | RELIABLE_ORDERED
            | RELIABLE_WITH_ACK_RECEIPT
            | RELIABLE_ORDERED_WITH_ACK_RECEIPT
    ) {
        bit_length += 8 * 3;
    }
    if matches!(reliability, UNRELIABLE_SEQUENCED | RELIABLE_SEQUENCED) {
        bit_length += 8 * 3;
    }
    if matches!(
        reliability,
        UNRELIABLE_SEQUENCED
            | RELIABLE_SEQUENCED
            | RELIABLE_ORDERED
            | RELIABLE_ORDERED_WITH_ACK_RECEIPT
    ) {
        bit_length += 8 * 3 + 8;
    }
    if packet.split_packet_count > 0 {
        bit_length += 8 * 4 + 8 * 2 + 8 * 4;
    }
    bit_length
}

/// 源 `ReliabilityLayer::GetMaxMessageHeaderLengthBits`（:2426-2432）：
/// 以 `RELIABLE_SEQUENCED` + `splitPacketCount=1` 计算。
pub fn get_max_message_header_length_bits() -> usize {
    let packet = InternalPacket {
        reliability: RELIABLE_SEQUENCED,
        split_packet_count: 1,
        ..Default::default()
    };
    get_message_header_length_bits(&packet)
}

/// 源 `ReliabilityLayer::WriteToBitStreamFromInternalPacket`（:2489-2556）。
///
/// 返回实际写出的位数（源 `bitStream->GetNumberOfBitsUsed() - start`，含起始对齐填充）。
pub fn write_to_bit_stream(packet: &InternalPacket, bs: &mut BitStream) -> usize {
    let start = bs.number_of_bits_used();
    bs.align_write_to_byte_boundary();
    let temp_char = match packet.reliability {
        UNRELIABLE_WITH_ACK_RECEIPT => UNRELIABLE,
        RELIABLE_WITH_ACK_RECEIPT => RELIABLE,
        RELIABLE_ORDERED_WITH_ACK_RECEIPT => RELIABLE_ORDERED,
        other => other,
    };
    bs.write_bits(&[temp_char], 3, true);
    let has_split_packet = packet.split_packet_count > 0;
    bs.write_bool(has_split_packet);
    bs.align_write_to_byte_boundary();
    let s = packet.data_bit_length as u16;
    write_aligned_var16(bs, s);
    if matches!(
        packet.reliability,
        RELIABLE
            | RELIABLE_SEQUENCED
            | RELIABLE_ORDERED
            | RELIABLE_WITH_ACK_RECEIPT
            | RELIABLE_ORDERED_WITH_ACK_RECEIPT
    ) {
        write_u24_le(bs, packet.reliable_message_number);
    }
    bs.align_write_to_byte_boundary();

    if matches!(
        packet.reliability,
        UNRELIABLE_SEQUENCED | RELIABLE_SEQUENCED
    ) {
        write_u24_le(bs, packet.sequencing_index);
    }
    if matches!(
        packet.reliability,
        UNRELIABLE_SEQUENCED
            | RELIABLE_SEQUENCED
            | RELIABLE_ORDERED
            | RELIABLE_ORDERED_WITH_ACK_RECEIPT
    ) {
        write_u24_le(bs, packet.ordering_index);
        write_aligned_var8(bs, packet.ordering_channel);
    }
    if has_split_packet {
        write_aligned_var32(bs, packet.split_packet_count);
        write_aligned_var16(bs, packet.split_packet_id);
        write_aligned_var32(bs, packet.split_packet_index);
    }
    let data_bytes = (packet.data_bit_length >> 3) as usize;
    let mut data = Vec::with_capacity(data_bytes);
    for i in 0..data_bytes {
        data.push(packet.data.get(i).copied().unwrap_or(0));
    }
    bs.write_aligned_bytes(&data);
    bs.number_of_bits_used() - start
}

/// 源 `ReliabilityLayer::CreateInternalPacketFromBitStream`（:2561-2685）。
///
/// 解析失败/校验不通过返回 `None`（源返回 0；源对读失败会留下未初始化值，Rust 安全返回 `None`）。
pub fn create_internal_packet_from_bit_stream(bs: &mut BitStream) -> Option<InternalPacket> {
    if bs.number_of_unread_bits() < 32 {
        return None; // sizeof(uint24_t) * 8
    }
    bs.align_read_to_byte_boundary();
    let mut tmp = [0u8; 1];
    if !bs.read_bits(&mut tmp, 3, true) {
        return None;
    }
    let reliability = tmp[0];
    let has_split_packet = bs.read_bool()?;
    bs.align_read_to_byte_boundary();
    let data_bit_length = read_aligned_var16(bs)? as u32;
    let reliable_message_number = if matches!(
        reliability,
        RELIABLE | RELIABLE_SEQUENCED | RELIABLE_ORDERED
    ) {
        read_u24_le(bs)?
    } else {
        NO_MESSAGE_NUMBER
    };
    bs.align_read_to_byte_boundary();

    let sequencing_index = if matches!(reliability, UNRELIABLE_SEQUENCED | RELIABLE_SEQUENCED) {
        read_u24_le(bs)?
    } else {
        0
    };
    let mut ordering_index = 0u32;
    let ordering_channel;
    if matches!(
        reliability,
        UNRELIABLE_SEQUENCED
            | RELIABLE_SEQUENCED
            | RELIABLE_ORDERED
            | RELIABLE_ORDERED_WITH_ACK_RECEIPT
    ) {
        ordering_index = read_u24_le(bs)?;
        ordering_channel = read_aligned_var8(bs)?;
    } else {
        ordering_channel = 0;
    }
    let (mut split_packet_count, mut split_packet_id, mut split_packet_index) = (0u32, 0u16, 0u32);
    if has_split_packet {
        split_packet_count = read_aligned_var32(bs)?;
        split_packet_id = read_aligned_var16(bs)?;
        split_packet_index = read_aligned_var32(bs)?;
    }
    if data_bit_length == 0
        || reliability >= NUMBER_OF_RELIABILITIES
        || ordering_channel >= 32
        || (has_split_packet && split_packet_index >= split_packet_count)
    {
        return None;
    }
    let data_bytes = (data_bit_length >> 3) as usize;
    let data = if data_bytes == 0 {
        // 源 `data[BITS_TO_BYTES(dataBitLength) - 1] = 0` 在 <8 位时下标 -1（UB）；Rust 返回空数据
        Vec::new()
    } else {
        bs.read_aligned_bytes(data_bytes)?
    };
    Some(InternalPacket {
        reliability,
        data_bit_length,
        reliable_message_number,
        sequencing_index,
        ordering_index,
        ordering_channel,
        split_packet_count,
        split_packet_id,
        split_packet_index,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkt(reliability: u8, data: &[u8]) -> InternalPacket {
        InternalPacket {
            reliability,
            data_bit_length: (data.len() as u32) * 8,
            data: data.to_vec(),
            reliable_message_number: 0x010203,
            sequencing_index: 0x0A0B0C,
            ordering_index: 0x040506,
            ordering_channel: 5,
            split_packet_count: 0,
            split_packet_id: 0,
            split_packet_index: 0,
        }
    }

    #[test]
    fn header_lengths() {
        // RELIABLE：8 + 16 + 24 = 48
        assert_eq!(get_message_header_length_bits(&pkt(RELIABLE, &[])), 48);
        // RELIABLE_ORDERED：8 + 16 + 24 + 24 + 8 = 80
        assert_eq!(
            get_message_header_length_bits(&pkt(RELIABLE_ORDERED, &[])),
            80
        );
        // RELIABLE_SEQUENCED：8 + 16 + 24 + 24 + 24 + 8 = 104
        assert_eq!(
            get_message_header_length_bits(&pkt(RELIABLE_SEQUENCED, &[])),
            104
        );
        // UNRELIABLE：24
        assert_eq!(get_message_header_length_bits(&pkt(UNRELIABLE, &[])), 24);
        // split（+80）：RELIABLE + split = 128
        let mut sp = pkt(RELIABLE, &[]);
        sp.split_packet_count = 2;
        assert_eq!(get_message_header_length_bits(&sp), 128);
        // 最大头 = RELIABLE_SEQUENCED + split = 184
        assert_eq!(get_max_message_header_length_bits(), 184);
    }

    #[test]
    fn write_read_roundtrip_reliable_ordered() {
        let p = pkt(RELIABLE_ORDERED, &[0xde, 0xad, 0xbe, 0xef]);
        let mut bs = BitStream::new();
        let written = write_to_bit_stream(&p, &mut bs);
        // 头 80 bit + 数据 32 bit = 112 bit
        assert_eq!(written, 112);
        assert_eq!(bs.data().len(), 14);
        let mut rd = BitStream::from_data(bs.data());
        let parsed = create_internal_packet_from_bit_stream(&mut rd).expect("parse");
        assert_eq!(parsed.reliability, RELIABLE_ORDERED);
        assert_eq!(parsed.data_bit_length, p.data_bit_length);
        assert_eq!(parsed.reliable_message_number, p.reliable_message_number);
        assert_eq!(parsed.ordering_index, p.ordering_index);
        assert_eq!(parsed.ordering_channel, p.ordering_channel);
        assert_eq!(parsed.sequencing_index, 0, "ORDERED 不携带 sequencingIndex");
        assert_eq!(parsed.split_packet_count, 0);
        assert_eq!(parsed.data, p.data);
        assert_eq!(rd.number_of_unread_bits(), 0);
    }

    #[test]
    fn write_read_roundtrip_all_reliabilities() {
        for rel in [
            UNRELIABLE,
            UNRELIABLE_SEQUENCED,
            RELIABLE,
            RELIABLE_ORDERED,
            RELIABLE_SEQUENCED,
            UNRELIABLE_WITH_ACK_RECEIPT,
            RELIABLE_WITH_ACK_RECEIPT,
            RELIABLE_ORDERED_WITH_ACK_RECEIPT,
        ] {
            let p = pkt(rel, &[1, 2, 3]);
            let mut bs = BitStream::new();
            write_to_bit_stream(&p, &mut bs);
            let mut rd = BitStream::from_data(bs.data());
            let parsed = create_internal_packet_from_bit_stream(&mut rd).expect("parse");
            // 线上 reliability 会把 ACK_RECEIPT 变体折叠成基类型
            let expected_wire_rel = match rel {
                UNRELIABLE_WITH_ACK_RECEIPT => UNRELIABLE,
                RELIABLE_WITH_ACK_RECEIPT => RELIABLE,
                RELIABLE_ORDERED_WITH_ACK_RECEIPT => RELIABLE_ORDERED,
                other => other,
            };
            assert_eq!(parsed.reliability, expected_wire_rel, "rel {rel}");
            assert_eq!(parsed.data, p.data);
            assert_eq!(parsed.data_bit_length, p.data_bit_length);
            // 携带 reliableMessageNumber 的类型：RELIABLE / RELIABLE_SEQUENCED / RELIABLE_ORDERED
            // 及 ACK_RECEIPT 变体（UNRELIABLE_SEQUENCED 不携带）
            if matches!(
                rel,
                RELIABLE
                    | RELIABLE_SEQUENCED
                    | RELIABLE_ORDERED
                    | RELIABLE_WITH_ACK_RECEIPT
                    | RELIABLE_ORDERED_WITH_ACK_RECEIPT
            ) {
                assert_eq!(parsed.reliable_message_number, 0x010203, "rel {rel}");
            } else {
                assert_eq!(
                    parsed.reliable_message_number, NO_MESSAGE_NUMBER,
                    "rel {rel}"
                );
            }
            if matches!(
                rel,
                UNRELIABLE_SEQUENCED
                    | RELIABLE_SEQUENCED
                    | RELIABLE_ORDERED
                    | RELIABLE_ORDERED_WITH_ACK_RECEIPT
            ) {
                assert_eq!(parsed.ordering_index, 0x040506);
                assert_eq!(parsed.ordering_channel, 5);
            }
            if matches!(rel, UNRELIABLE_SEQUENCED | RELIABLE_SEQUENCED) {
                assert_eq!(parsed.sequencing_index, 0x0A0B0C);
            }
        }
    }

    #[test]
    fn split_packet_header_and_validation() {
        let mut p = pkt(RELIABLE, &[9, 8]);
        p.split_packet_count = 3;
        p.split_packet_id = 0x1234;
        p.split_packet_index = 1;
        let mut bs = BitStream::new();
        let written = write_to_bit_stream(&p, &mut bs);
        // 48 (RELIABLE header) + 80 (split) + 16 (data) = 144 bit
        assert_eq!(written, 144);
        let mut rd = BitStream::from_data(bs.data());
        let parsed = create_internal_packet_from_bit_stream(&mut rd).expect("parse");
        assert_eq!(parsed.reliability, RELIABLE);
        assert_eq!(parsed.reliable_message_number, p.reliable_message_number);
        assert_eq!(parsed.split_packet_count, 3);
        assert_eq!(parsed.split_packet_id, 0x1234);
        assert_eq!(parsed.split_packet_index, 1);
        assert_eq!(parsed.data, p.data);

        // splitIndex >= splitCount → None
        let mut bad = bs.data().to_vec();
        // splitIndex 位于 header: 1+2+3=6 字节后：count u32(4) id u16(2) index u32(4)
        bad[12] = 3;
        let mut rd = BitStream::from_data(&bad);
        assert!(create_internal_packet_from_bit_stream(&mut rd).is_none());
    }

    #[test]
    fn non_byte_aligned_data_bit_length_uses_floor_bytes() {
        let mut p = pkt(UNRELIABLE, &[0xff]);
        p.data_bit_length = 12; // 源 BITS_TO_BYTES(12) = 1
        let mut bs = BitStream::new();
        let written = write_to_bit_stream(&p, &mut bs);
        // 头 24 bit + 数据 8 bit = 32 bit
        assert_eq!(written, 32);
        let mut rd = BitStream::from_data(bs.data());
        let parsed = create_internal_packet_from_bit_stream(&mut rd).expect("parse");
        assert_eq!(parsed.data_bit_length, 12);
        assert_eq!(parsed.data, vec![0xff]);
    }

    #[test]
    fn parse_rejects_bad_inputs() {
        // 不足 32 bit
        let mut bs = BitStream::from_data(&[0u8; 3]);
        assert!(create_internal_packet_from_bit_stream(&mut bs).is_none());
        // dataBitLength = 0
        let mut bs = BitStream::new();
        bs.write_u8(0);
        bs.write_u16(0);
        bs.write_u32(0);
        let mut rd = BitStream::from_data(bs.data());
        assert!(create_internal_packet_from_bit_stream(&mut rd).is_none());
    }
}
