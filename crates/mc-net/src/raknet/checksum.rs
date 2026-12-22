//! 源 `raknet/CheckSum.{h,cpp}`（PORT-NET-012）：CheckSum 累加器（L0）。

/// 源 `CheckSum`（CheckSum.h:13-45）。
///
/// 构造即 `Clear()`：`sum=0, r=55665 (0xD965), c1=52845 (0xCE6D), c2=22719 (0x58BF)`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckSum {
    r: u16,
    c1: u16,
    c2: u16,
    sum: u32,
}

impl Default for CheckSum {
    fn default() -> Self {
        Self::new()
    }
}

impl CheckSum {
    /// 源 `CheckSum()` → `Clear()`（CheckSum.h:17-33）。
    pub fn new() -> Self {
        CheckSum {
            r: 55665,
            c1: 52845,
            c2: 22719,
            sum: 0,
        }
    }

    /// 源 `Clear()`。
    pub fn clear(&mut self) {
        *self = CheckSum::new();
    }

    /// 源 `Add(unsigned int value)`（CheckSum.cpp:15-27）：按本机字节序逐字节 `Add`。
    pub fn add_u32(&mut self, value: u32) {
        for b in value.to_ne_bytes() {
            self.add_u8(b);
        }
    }

    /// 源 `Add(unsigned short value)`（:35-47）：按本机字节序逐字节 `Add`。
    pub fn add_u16(&mut self, value: u16) {
        for b in value.to_ne_bytes() {
            self.add_u8(b);
        }
    }

    /// 源 `Add(unsigned char value)`（:55-60）：
    /// `cipher = value ^ (r >> 8); r = (cipher + r) * c1 + c2; sum += cipher;`
    /// （`u16` 赋值回绕 = 源整型提升后再截断到 unsigned short）。
    pub fn add_u8(&mut self, value: u8) {
        let cipher = ((value as u16) ^ (self.r >> 8)) as u8;
        self.r = (cipher as u16)
            .wrapping_add(self.r)
            .wrapping_mul(self.c1)
            .wrapping_add(self.c2);
        self.sum = self.sum.wrapping_add(cipher as u32);
    }

    /// 源 `Add(unsigned char *b, unsigned int length)`（:68-73）。
    pub fn add_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.add_u8(b);
        }
    }

    /// 源 `Get()`。
    pub fn get(&self) -> u32 {
        self.sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_restores_initial_state() {
        let mut c = CheckSum::new();
        assert_eq!(c.get(), 0);
        c.add_u8(0x12);
        c.add_bytes(&[1, 2, 3]);
        let after = c.get();
        assert_ne!(after, 0);
        c.clear();
        assert_eq!(c.get(), 0);
        // Clear 后状态与新建一致
        let mut fresh = CheckSum::new();
        c.add_u8(0x34);
        fresh.add_u8(0x34);
        assert_eq!(c.get(), fresh.get());
    }

    #[test]
    fn first_byte_formula() {
        // 首字节：r=55665 → r>>8 = 0xD9 = 217；cipher = 0x01 ^ 0xD9 = 0xD8 = 216
        let mut c = CheckSum::new();
        c.add_u8(0x01);
        assert_eq!(c.get(), 0xD8);
    }
}
