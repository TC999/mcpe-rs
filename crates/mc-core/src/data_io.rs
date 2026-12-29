//! 字节流读写接口（源 `util/DataIO.h` / `util/DataIO.cpp`；PORT-NET-005）。
//!
//! 源 `IDataOutput`/`IDataInput` 是纯虚接口 + `BytesDataOutput`/`BytesDataInput` 的默认原语：
//! 原语（short/int/float/double/long long）直接把**本机内存字节**交给 `writeBytes`/`readBytes`
//! （`DataIO.h:58-75/87-116`）；`writeString`/`readString`（`DataIO.cpp:7-29`）用
//! `int length = len & 0x7fff` 的 `writeShort`（小端）+ 原始字节，读侧 `len > SHRT_MAX-1`
//! 钳到 32766、按 C 字符串在首个 NUL 截断。
//!
//! 这里用两个 trait 表示「字节供给方」（如 RakNet BitStream 的 `WriteBits`/`ReadBits`），
//! 默认方法提供上面全部原语。

/// 源 `DataIO.h:120` 的 `MAX_STRING_LENGTH` = `SHRT_MAX`（32767）。
pub const MAX_STRING_LENGTH: i32 = i16::MAX as i32;

/// 源 `IDataOutput` / `BytesDataOutput`（`DataIO.h:10-77`）。
pub trait DataOutput {
    /// 源纯虚方法 `writeBytes(const void* data, int bytes)`。
    fn write_bytes(&mut self, data: &[u8]);

    /// 源 `writeByte(char)`：`writeBytes(&v, 1)`。
    fn write_byte(&mut self, v: i8) {
        self.write_bytes(&[v as u8]);
    }

    /// 源 `writeShort(short)`：`writeBytes(&v, 2)`（本机字节序）。
    fn write_short(&mut self, v: i16) {
        self.write_bytes(&v.to_ne_bytes());
    }

    /// 源 `writeInt(int)`：`writeBytes(&v, 4)`。
    fn write_int(&mut self, v: i32) {
        self.write_bytes(&v.to_ne_bytes());
    }

    /// 源 `writeFloat(float)`：`writeBytes(&v, 4)`。
    fn write_float(&mut self, v: f32) {
        self.write_bytes(&v.to_ne_bytes());
    }

    /// 源 `writeDouble(double)`：`writeBytes(&v, 8)`。
    fn write_double(&mut self, v: f64) {
        self.write_bytes(&v.to_ne_bytes());
    }

    /// 源 `writeLongLong(long long)`：`writeBytes(&v, 8)`。
    fn write_long_long(&mut self, v: i64) {
        self.write_bytes(&v.to_ne_bytes());
    }

    /// 源 `BytesDataOutput::writeString`（`DataIO.cpp:7-13`）：
    /// `int length = len & 0x7fff; writeShort(length); writeBytes(v.c_str(), length)`。
    fn write_string(&mut self, s: &str) {
        let bytes = s.as_bytes();
        let len = (bytes.len() & 0x7fff) as i16;
        self.write_short(len);
        self.write_bytes(&bytes[..len as usize]);
    }
}

/// 源 `IDataInput` / `BytesDataInput`（`DataIO.h:82-122`）。
pub trait DataInput {
    /// 源纯虚方法 `readBytes(void* data, int bytes)`。
    ///
    /// 源不检查返回值；底层读取失败时目标内存保持未初始化（UB）。实现方应给出确定值
    /// （例如清零）。
    fn read_bytes(&mut self, out: &mut [u8]);

    /// 源 `readByte()`：`char`（MSVC 上为有符号 1 字节）。
    fn read_byte(&mut self) -> i8 {
        let mut b = [0u8; 1];
        self.read_bytes(&mut b);
        b[0] as i8
    }

    /// 源 `readShort()`：本机字节序。
    fn read_short(&mut self) -> i16 {
        let mut b = [0u8; 2];
        self.read_bytes(&mut b);
        i16::from_ne_bytes(b)
    }

    /// 源 `readInt()`。
    fn read_int(&mut self) -> i32 {
        let mut b = [0u8; 4];
        self.read_bytes(&mut b);
        i32::from_ne_bytes(b)
    }

    /// 源 `readFloat()`。
    fn read_float(&mut self) -> f32 {
        let mut b = [0u8; 4];
        self.read_bytes(&mut b);
        f32::from_ne_bytes(b)
    }

    /// 源 `readDouble()`。
    fn read_double(&mut self) -> f64 {
        let mut b = [0u8; 8];
        self.read_bytes(&mut b);
        f64::from_ne_bytes(b)
    }

    /// 源 `readLongLong()`。
    fn read_long_long(&mut self) -> i64 {
        let mut b = [0u8; 8];
        self.read_bytes(&mut b);
        i64::from_ne_bytes(b)
    }

    /// 源 `BytesDataInput::readString`（`DataIO.cpp:18-29`）。
    ///
    /// `len = readShort()`；`len > MAX_STRING_LENGTH - 1` 时钳到 32766；读 `len` 字节；
    /// 源用 `std::string(buffer)` 构造，遇首个 NUL 截断。
    /// 源对负长度未检查（`new char[len+1]`，UB）→ 本实现按空串处理（差异登记）。
    fn read_string(&mut self) -> String {
        let mut len = self.read_short() as i32;
        if len > MAX_STRING_LENGTH - 1 {
            len = MAX_STRING_LENGTH - 1;
        }
        if len < 0 {
            return String::new();
        }
        let mut buf = vec![0u8; len as usize];
        self.read_bytes(&mut buf);
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct VecOut(Vec<u8>);
    impl DataOutput for VecOut {
        fn write_bytes(&mut self, data: &[u8]) {
            self.0.extend_from_slice(data);
        }
    }

    struct SliceIn<'a>(&'a [u8], usize);
    impl DataInput for SliceIn<'_> {
        fn read_bytes(&mut self, out: &mut [u8]) {
            for b in out {
                *b = self.0.get(self.1).copied().unwrap_or(0);
                self.1 += 1;
            }
        }
    }

    #[test]
    fn string_roundtrip_with_little_endian_length() {
        let mut out = VecOut(Vec::new());
        out.write_string("hi");
        assert_eq!(out.0, vec![2, 0, b'h', b'i']);
        let mut inp = SliceIn(&out.0, 0);
        assert_eq!(inp.read_string(), "hi");
    }

    #[test]
    fn string_truncates_at_nul_on_read() {
        let bytes = [3u8, 0, b'a', 0, b'b'];
        let mut inp = SliceIn(&bytes, 0);
        assert_eq!(inp.read_string(), "a");
    }

    #[test]
    fn primitive_ne_roundtrip() {
        let mut out = VecOut(Vec::new());
        out.write_byte(-1);
        out.write_short(-2);
        out.write_int(-3);
        out.write_float(1.5);
        out.write_double(2.5);
        out.write_long_long(-4);
        let mut inp = SliceIn(&out.0, 0);
        assert_eq!(inp.read_byte(), -1);
        assert_eq!(inp.read_short(), -2);
        assert_eq!(inp.read_int(), -3);
        assert_eq!(inp.read_float(), 1.5);
        assert_eq!(inp.read_double(), 2.5);
        assert_eq!(inp.read_long_long(), -4);
    }
}
