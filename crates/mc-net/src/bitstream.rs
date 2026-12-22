//! RakNet `BitStream` 子集（源 `cpp/handheld/src/raknet/BitStream.h` / `BitStream.cpp`；
//! PORT-NET-001）。
//!
//! 只移植 packet codec 需要的部分：位级写入/读取、整数/浮点/布尔的网络字节序位序列、
//! 字节对齐、对齐字节数组与 `RakString` 长度前缀字符串。
//!
//! 关键语义（逐行对齐源）：
//! - `Write<T>`（BitStream.h:1068-1089）：单字节类型直接按位写入；多字节类型在
//!   `DoEndianSwap()` 为真（源未定义 `__BITSTREAM_NATIVE_END`，小端主机为真）时
//!   先反转字节再按位写入 → 大端字节序。
//! - `Write(bool)` 特化（:1116-1122）：**只写 1 bit**（不是 1 字节）。
//! - `WriteBits`（BitStream.cpp:414-469）：位流从每个字节的最高位开始依次写入，
//!   写位置不按字节对齐时跨字节拼接；新分配的字节为 0。
//! - `AlignWriteToByteBoundary`/`AlignReadToByteBoundary`（BitStream.h:580/587）：
//!   向后跳过不足一字节的位到下一个字节边界（已对齐不动）。
//! - `ReadBits`（BitStream.cpp:541-604）：越界返回 `false` 且**不修改** `out`；
//!   `align_bits_to_right = true` 时最后一个不足 8 位的字节右对齐。
//! - `RakString::Serialize/Deserialize`（RakString.cpp:980-1000）：先写 `unsigned short`
//!   字节长度（位级），再 `WriteAlignedBytes` 写字节；长度 0 时只做字节对齐。

/// RakNet `BitStream`（只保留写缓冲 + 读游标；源同时支持读写，这里用同一结构）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BitStream {
    data: Vec<u8>,
    /// 源 `numberOfBitsUsed`（总有效位数，写游标）。
    number_of_bits_used: usize,
    /// 源 `readOffset`（读游标，位）。
    read_offset: usize,
}

impl BitStream {
    /// 源默认构造（空流）。
    pub fn new() -> Self {
        BitStream::default()
    }

    /// 源 `BitStream(data, bytes, copyData=false)` 的读取等价物：以给定字节为数据，
    /// `numberOfBitsUsed = bytes*8`、`readOffset = 0`。
    pub fn from_data(data: &[u8]) -> Self {
        BitStream {
            data: data.to_vec(),
            number_of_bits_used: data.len() * 8,
            read_offset: 0,
        }
    }

    /// 已写出的字节数据（源 `GetData()`；长度 = `GetNumberOfBytesUsed()`）。
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// 源 `GetNumberOfBitsUsed()`。
    pub fn number_of_bits_used(&self) -> usize {
        self.number_of_bits_used
    }

    /// 源 `GetNumberOfBytesUsed()` = `BITS_TO_BYTES(numberOfBitsUsed)`。
    pub fn number_of_bytes_used(&self) -> usize {
        (self.number_of_bits_used + 7) >> 3
    }

    /// 源 `GetReadOffset()`。
    pub fn read_offset(&self) -> usize {
        self.read_offset
    }

    /// 源 `SetReadOffset()`。
    pub fn set_read_offset(&mut self, bit_offset: usize) {
        self.read_offset = bit_offset;
    }

    /// 源 `GetNumberOfUnreadBits()` = `numberOfBitsUsed - readOffset`。
    pub fn number_of_unread_bits(&self) -> usize {
        self.number_of_bits_used.saturating_sub(self.read_offset)
    }

    /// 保证 `data` 至少有 `bits` 位所需字节（新字节清零）。
    fn ensure_bits(&mut self, bits: usize) {
        let need_bytes = (bits + 7) >> 3;
        if self.data.len() < need_bytes {
            self.data.resize(need_bytes, 0);
        }
    }

    /// 源 `WriteBits`（BitStream.cpp:414-469）。
    ///
    /// `right_aligned_bits`：按字节的非整字节输入时，位从字节低位（bit0）对齐而不是
    /// 左对齐（源注释）。
    pub fn write_bits(&mut self, bytes: &[u8], mut bits_to_write: usize, right_aligned_bits: bool) {
        if bits_to_write == 0 {
            return;
        }
        self.ensure_bits(self.number_of_bits_used + bits_to_write);
        let used_mod8 = self.number_of_bits_used & 7;
        let mut input = 0usize;
        while bits_to_write > 0 {
            let mut data_byte = bytes.get(input).copied().unwrap_or(0);
            input += 1;
            if bits_to_write < 8 && right_aligned_bits {
                data_byte <<= 8 - bits_to_write;
            }
            let byte_index = self.number_of_bits_used >> 3;
            if used_mod8 == 0 {
                self.data[byte_index] = data_byte;
            } else {
                self.data[byte_index] |= data_byte >> used_mod8;
                if 8 - used_mod8 < 8 && 8 - used_mod8 < bits_to_write {
                    self.data[byte_index + 1] = data_byte << (8 - used_mod8);
                }
            }
            if bits_to_write >= 8 {
                self.number_of_bits_used += 8;
                bits_to_write -= 8;
            } else {
                self.number_of_bits_used += bits_to_write;
                bits_to_write = 0;
            }
        }
    }

    /// 源 `WriteBits` 的常用形式：字节数组按原样（左对齐）写入。
    pub fn write_bytes_bits(&mut self, bytes: &[u8], bits: usize) {
        self.write_bits(bytes, bits, true);
    }

    /// 源 `Write0`（BitStream.cpp:295-304）：写 1 bit 0。
    pub fn write0(&mut self) {
        self.ensure_bits(self.number_of_bits_used + 1);
        if (self.number_of_bits_used & 7) == 0 {
            let byte_index = self.number_of_bits_used >> 3;
            self.data[byte_index] = 0;
        }
        self.number_of_bits_used += 1;
    }

    /// 源 `Write1`（BitStream.cpp:307-320）：写 1 bit 1。
    pub fn write1(&mut self) {
        self.ensure_bits(self.number_of_bits_used + 1);
        let mod8 = self.number_of_bits_used & 7;
        if mod8 == 0 {
            let byte_index = self.number_of_bits_used >> 3;
            self.data[byte_index] = 0x80;
        } else {
            let byte_index = self.number_of_bits_used >> 3;
            self.data[byte_index] |= 0x80 >> mod8;
        }
        self.number_of_bits_used += 1;
    }

    /// 源 `AlignWriteToByteBoundary`（BitStream.h:580）。
    pub fn align_write_to_byte_boundary(&mut self) {
        self.number_of_bits_used += 8 - (((self.number_of_bits_used.wrapping_sub(1)) & 7) + 1);
    }

    /// 源 `WriteAlignedBytes`（BitStream.cpp:332-336）：字节对齐后写字节。
    pub fn write_aligned_bytes(&mut self, bytes: &[u8]) {
        self.align_write_to_byte_boundary();
        if bytes.is_empty() {
            return;
        }
        self.ensure_bits(self.number_of_bits_used + bytes.len() * 8);
        // 对齐后写整字节：逐字节拷贝到 (numberOfBitsUsed>>3)
        let start = self.number_of_bits_used >> 3;
        self.data[start..start + bytes.len()].copy_from_slice(bytes);
        self.number_of_bits_used += bytes.len() * 8;
    }

    /// 写 `u8`（源 `Write<T>`，`sizeof == 1`：8 bit，按位写入）。
    pub fn write_u8(&mut self, value: u8) {
        self.write_bits(&[value], 8, true);
    }

    /// 写 `i8`。
    pub fn write_i8(&mut self, value: i8) {
        self.write_u8(value as u8);
    }

    /// 写大端 `u16`（源多字节类型先 `ReverseBytes` 再按位写入）。
    pub fn write_u16(&mut self, value: u16) {
        self.write_bits(&value.to_be_bytes(), 16, true);
    }

    /// 写大端 `i16`。
    pub fn write_i16(&mut self, value: i16) {
        self.write_u16(value as u16);
    }

    /// 写大端 `u32`。
    pub fn write_u32(&mut self, value: u32) {
        self.write_bits(&value.to_be_bytes(), 32, true);
    }

    /// 写大端 `i32`。
    pub fn write_i32(&mut self, value: i32) {
        self.write_u32(value as u32);
    }

    /// 写大端 `u64`。
    pub fn write_u64(&mut self, value: u64) {
        self.write_bits(&value.to_be_bytes(), 64, true);
    }

    /// 写大端 `i64`。
    pub fn write_i64(&mut self, value: i64) {
        self.write_u64(value as u64);
    }

    /// 写大端 `f32`（源按 IEEE-754 位模式写入）。
    pub fn write_f32(&mut self, value: f32) {
        self.write_bits(&value.to_bits().to_be_bytes(), 32, true);
    }

    /// 写大端 `f64`。
    pub fn write_f64(&mut self, value: f64) {
        self.write_bits(&value.to_bits().to_be_bytes(), 64, true);
    }

    /// 源 `Write(bool)` 特化（BitStream.h:1116-1122）：**1 bit**。
    pub fn write_bool(&mut self, value: bool) {
        if value {
            self.write1();
        } else {
            self.write0();
        }
    }

    /// 源 `RakString::Serialize`（RakString.cpp:980-985）：`u16` 字节长度（`strlen`）
    /// + `WriteAlignedBytes`。按 C 字符串语义截断到第一个 NUL。
    pub fn write_rak_string(&mut self, s: &str) {
        let bytes = s.as_bytes();
        let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        let len16 = len as u16;
        self.write_u16(len16);
        self.write_aligned_bytes(&bytes[..len.min(len16 as usize)]);
    }

    /// 源 `ReadBits`（BitStream.cpp:541-604）。
    ///
    /// 成功返回 true；越界返回 false 且不修改 `out`（源在检查越界前不改输出）。
    pub fn read_bits(
        &mut self,
        out: &mut [u8],
        mut bits_to_read: usize,
        align_bits_to_right: bool,
    ) -> bool {
        if bits_to_read == 0 {
            return false;
        }
        if self.read_offset + bits_to_read > self.number_of_bits_used {
            return false;
        }
        let mod8 = self.read_offset & 7;
        let out_len = (bits_to_read + 7) >> 3;
        for b in out.iter_mut().take(out_len) {
            *b = 0;
        }
        let mut offset = 0usize;
        while bits_to_read > 0 {
            let mut byte = self.data[self.read_offset >> 3] << mod8;
            if mod8 > 0 && bits_to_read > 8 - mod8 {
                byte |= self.data[(self.read_offset >> 3) + 1] >> (8 - mod8);
            }
            out[offset] |= byte;
            if bits_to_read >= 8 {
                bits_to_read -= 8;
                self.read_offset += 8;
                offset += 1;
            } else {
                let neg = bits_to_read as isize - 8;
                if neg < 0 {
                    if align_bits_to_right {
                        out[offset] >>= -neg;
                    }
                    self.read_offset += bits_to_read;
                } else {
                    self.read_offset += 8;
                }
                bits_to_read = 0;
            }
        }
        true
    }

    /// 源 `AlignReadToByteBoundary`（BitStream.h:587）。
    pub fn align_read_to_byte_boundary(&mut self) {
        self.read_offset += 8 - (((self.read_offset.wrapping_sub(1)) & 7) + 1);
    }

    /// 源 `ReadAlignedBytes`（BitStream.cpp:359-378）：先字节对齐再读字节；
    /// 越界返回 None（源返回 false，且 readOffset 已对齐）。
    pub fn read_aligned_bytes(&mut self, number_of_bytes: usize) -> Option<Vec<u8>> {
        if number_of_bytes == 0 {
            return None;
        }
        self.align_read_to_byte_boundary();
        if self.read_offset + number_of_bytes * 8 > self.number_of_bits_used {
            return None;
        }
        let start = self.read_offset >> 3;
        let out = self.data[start..start + number_of_bytes].to_vec();
        self.read_offset += number_of_bytes * 8;
        Some(out)
    }

    /// 源 `ReadBit`（BitStream.cpp:322-326）：读 1 bit。
    pub fn read_bit(&mut self) -> Option<bool> {
        if self.read_offset + 1 > self.number_of_bits_used {
            return None;
        }
        let byte = self.data[self.read_offset >> 3];
        let bit = (byte & (0x80 >> (self.read_offset & 7))) != 0;
        self.read_offset += 1;
        Some(bit)
    }

    fn read_raw(&mut self, len: usize) -> Option<Vec<u8>> {
        let mut tmp = vec![0u8; (len + 7) >> 3];
        if !self.read_bits(&mut tmp, len, true) {
            return None;
        }
        Some(tmp)
    }

    /// 读 `u8`（源 `Read<T>`：8 bit，左对齐）。
    pub fn read_u8(&mut self) -> Option<u8> {
        self.read_raw(8).map(|v| v[0])
    }

    /// 读 `i8`。
    pub fn read_i8(&mut self) -> Option<i8> {
        self.read_u8().map(|v| v as i8)
    }

    /// 读大端 `u16`。
    pub fn read_u16(&mut self) -> Option<u16> {
        let v = self.read_raw(16)?;
        Some(u16::from_be_bytes([v[0], v[1]]))
    }

    /// 读大端 `i16`。
    pub fn read_i16(&mut self) -> Option<i16> {
        self.read_u16().map(|v| v as i16)
    }

    /// 读大端 `u32`。
    pub fn read_u32(&mut self) -> Option<u32> {
        let v = self.read_raw(32)?;
        Some(u32::from_be_bytes([v[0], v[1], v[2], v[3]]))
    }

    /// 读大端 `i32`。
    pub fn read_i32(&mut self) -> Option<i32> {
        self.read_u32().map(|v| v as i32)
    }

    /// 读大端 `u64`。
    pub fn read_u64(&mut self) -> Option<u64> {
        let v = self.read_raw(64)?;
        Some(u64::from_be_bytes([
            v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7],
        ]))
    }

    /// 读大端 `i64`。
    pub fn read_i64(&mut self) -> Option<i64> {
        self.read_u64().map(|v| v as i64)
    }

    /// 读大端 `f32`。
    pub fn read_f32(&mut self) -> Option<f32> {
        self.read_u32().map(f32::from_bits)
    }

    /// 读大端 `f64`。
    pub fn read_f64(&mut self) -> Option<f64> {
        self.read_u64().map(f64::from_bits)
    }

    /// 源 `Read(bool)`（BitStream.h:1461-1470）：读 1 bit；越界返回 false 且不改输出。
    pub fn read_bool(&mut self) -> Option<bool> {
        self.read_bit()
    }

    /// 源 `RakString::Deserialize`（RakString.cpp:988-1002）：读 u16 长度；
    /// 长度 > 0 时 `ReadAlignedBytes(l)`；长度 0 时仅做字节对齐。
    pub fn read_rak_string(&mut self) -> Option<String> {
        let l = self.read_u16()?;
        if l > 0 {
            let bytes = self.read_aligned_bytes(l as usize)?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        } else {
            self.align_read_to_byte_boundary();
            Some(String::new())
        }
    }
}

impl BitStream {
    /// 源 `Reset()`（BitStream.cpp:137-158）：写游标与读游标归零。
    /// 源不擦除底层字节；这里清空缓冲（可观测字节数等价）。
    pub fn reset(&mut self) {
        self.data.clear();
        self.number_of_bits_used = 0;
        self.read_offset = 0;
    }

    /// 源 `Write(BitStream &bitStream, BitSize_t numberOfBits)`（BitStream.cpp:183-235）：
    /// 从 `other` 的当前读游标复制指定位数到本流末尾（按位顺序），并推进 `other` 的读游标；
    /// `other` 剩余位数不足时源循环条件使其提前结束（复制 min(numberOfBits, unread) 位）。
    pub fn write_bitstream_bits(&mut self, other: &mut BitStream, number_of_bits: usize) {
        let available = other.number_of_unread_bits();
        let mut remaining = number_of_bits.min(available);
        let mut buf = [0u8; 64];
        while remaining > 0 {
            let n = remaining.min(buf.len() * 8);
            if !other.read_bits(&mut buf, n, true) {
                break;
            }
            self.write_bits(&buf, n, true);
            remaining -= n;
        }
    }

    /// 源 `Write(BitStream &bitStream)`（BitStream.cpp:179-182）：复制另一个位流的全部未读位。
    pub fn write_bitstream(&mut self, other: &mut BitStream) {
        let bits = other.number_of_unread_bits();
        self.write_bitstream_bits(other, bits);
    }

    /// 源 `Read(BitStream &bitStream)`（BitStream.cpp:255-259）：
    /// `bitStream.Write(this)` —— 把本流剩余未读位全部写入一个新位流，并推进本流读游标。
    pub fn read_bitstream(&mut self) -> BitStream {
        let mut dest = BitStream::new();
        dest.write_bitstream(self);
        dest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_writes_match_raknet_layout() {
        let mut bs = BitStream::new();
        bs.write_u8(0x8f);
        bs.write_u16(0x1234);
        bs.write_u32(0x1122_3344);
        bs.write_f32(1.5);
        bs.write_bool(true);
        bs.write_rak_string("hi");
        // 与 C++ 探针一致：8f 1234 11223344 3fc00000 + 1bit + 对齐 + 0002 6869
        assert_eq!(
            bs.data(),
            &[
                0x8f, 0x12, 0x34, 0x11, 0x22, 0x33, 0x44, 0x3f, 0xc0, 0x00, 0x00, 0x80, 0x01, 0x00,
                0x68, 0x69
            ]
        );
        assert_eq!(bs.number_of_bits_used(), 128);
        assert_eq!(bs.number_of_bytes_used(), 16);
    }

    #[test]
    fn reads_round_trip() {
        let mut bs = BitStream::new();
        bs.write_u8(7);
        bs.write_i16(-1234);
        bs.write_i32(0x1234_5678);
        bs.write_f64(2.5);
        bs.write_bool(false);
        bs.write_rak_string("hello");
        bs.align_write_to_byte_boundary();
        let mut rd = BitStream::from_data(bs.data());
        assert_eq!(rd.read_u8(), Some(7));
        assert_eq!(rd.read_i16(), Some(-1234));
        assert_eq!(rd.read_i32(), Some(0x1234_5678));
        assert_eq!(rd.read_f64(), Some(2.5));
        assert_eq!(rd.read_bool(), Some(false));
        assert_eq!(rd.read_rak_string(), Some("hello".to_string()));
        assert_eq!(rd.number_of_unread_bits(), 0);
    }

    #[test]
    fn read_past_end_fails_without_touching_output() {
        let mut rd = BitStream::from_data(&[0x12]);
        let mut out = [0xaa, 0xbb];
        assert!(!rd.read_bits(&mut out, 16, true));
        assert_eq!(out, [0xaa, 0xbb]);
        assert_eq!(rd.read_offset(), 0);
        assert_eq!(rd.read_u16(), None);
        assert_eq!(rd.read_bit(), Some(false));
        for _ in 0..7 {
            assert!(rd.read_bit().is_some());
        }
        assert_eq!(rd.read_bit(), None);
    }

    #[test]
    fn aligned_bytes_align_both_sides() {
        let mut bs = BitStream::new();
        bs.write_bool(true);
        bs.write_aligned_bytes(&[0xaa, 0xbb]);
        assert_eq!(bs.number_of_bits_used(), 24);
        let mut rd = BitStream::from_data(bs.data());
        assert_eq!(rd.read_bool(), Some(true));
        rd.align_read_to_byte_boundary();
        assert_eq!(rd.read_aligned_bytes(2), Some(vec![0xaa, 0xbb]));
    }

    #[test]
    fn empty_string_only_aligns() {
        let mut bs = BitStream::new();
        bs.write_bool(true);
        bs.write_rak_string("");
        // bool 1bit + 对齐到 8 + u16 长度 16bit → 24 bits
        assert_eq!(bs.number_of_bits_used(), 24);
        let mut rd = BitStream::from_data(bs.data());
        assert_eq!(rd.read_bool(), Some(true));
        assert_eq!(rd.read_rak_string(), Some(String::new()));
    }

    #[test]
    fn bitstream_copy_and_reset() {
        let mut src = BitStream::new();
        src.write_u8(0xab);
        src.write_u16(0x1234);
        src.read_u8(); // read_offset = 8
        let mut dst = BitStream::new();
        dst.write_bitstream(&mut src);
        assert_eq!(src.number_of_unread_bits(), 0);
        assert_eq!(dst.number_of_bits_used(), 16);
        assert_eq!(dst.data(), &[0x12, 0x34]);

        let mut rd = BitStream::from_data(&[0xde, 0xad, 0xbe, 0xef]);
        rd.read_u8();
        let rest = rd.read_bitstream();
        assert_eq!(rest.data(), &[0xad, 0xbe, 0xef]);
        assert_eq!(rd.number_of_unread_bits(), 0);

        let mut r = BitStream::new();
        r.write_u8(1);
        r.read_u8();
        r.reset();
        assert_eq!(r.number_of_bits_used(), 0);
        assert_eq!(r.read_offset(), 0);
        assert!(r.data().is_empty());
    }

    #[test]
    fn bitstream_copy_partial_bits() {
        let mut src = BitStream::new();
        src.write_bool(true);
        src.write_u8(0x80);
        let mut dst = BitStream::new();
        // rightAligned=true ⇒ 取输入字节的低 3 位（0x05 = 101）
        dst.write_bits(&[0x05], 3, true);
        dst.write_bitstream(&mut src);
        assert_eq!(dst.number_of_bits_used(), 12);
        // 读回验证位序列：101 + (1 + 10000000) = 1011 1000 0000
        let mut rd = BitStream::from_data(dst.data());
        let mut out = [0u8; 2];
        assert!(rd.read_bits(&mut out, 12, true));
        assert_eq!(out[0], 0b1011_1000);
        assert_eq!(out[1] >> 4, 0);
    }
}
