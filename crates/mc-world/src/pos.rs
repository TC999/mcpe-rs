//! 整数方块坐标 `Pos`（源 `world/Pos.h`；PORT-NET-005）。

/// 源 `Pos`（Pos.h:9-176）：三个 `int`；相等即三坐标相等。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Pos {
    /// 源 `Pos(x,y,z)`（Pos.h:21-25）。
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Pos { x, y, z }
    }

    /// 源静态 `createHashCode(x,y,z)`（Pos.h:37-39）：`x + (z << 8) + (y << 16)`。
    pub fn create_hash_code(x: i32, y: i32, z: i32) -> i32 {
        x.wrapping_add(z.wrapping_shl(8))
            .wrapping_add(y.wrapping_shl(16))
    }

    /// 源 `hashCode()`（Pos.h:40-42）。
    pub fn hash_code(&self) -> i32 {
        Self::create_hash_code(self.x, self.y, self.z)
    }

    /// 源 `compareTo`（Pos.h:44-46）：`hashCode() - pos.hashCode()`。
    pub fn compare_to(&self, pos: &Pos) -> i32 {
        self.hash_code().wrapping_sub(pos.hash_code())
    }

    /// 源 `offset`（Pos.h:48-50）。
    pub fn offset(&self, x: i32, y: i32, z: i32) -> Pos {
        Pos::new(self.x + x, self.y + y, self.z + z)
    }

    /// 源 `set`（Pos.h:52-56）。
    pub fn set(&mut self, x: i32, y: i32, z: i32) {
        self.x = x;
        self.y = y;
        self.z = z;
    }

    /// 源 `above()` / `above(steps)`（Pos.h:64-70）。
    pub fn above(&self, steps: i32) -> Pos {
        Pos::new(self.x, self.y + steps, self.z)
    }

    /// 源 `below(steps)`（Pos.h:72-78）。
    pub fn below(&self, steps: i32) -> Pos {
        Pos::new(self.x, self.y - steps, self.z)
    }

    /// 源 `north(steps)`（Pos.h:80-86）。
    pub fn north(&self, steps: i32) -> Pos {
        Pos::new(self.x, self.y, self.z - steps)
    }

    /// 源 `south(steps)`（Pos.h:88-94）。
    pub fn south(&self, steps: i32) -> Pos {
        Pos::new(self.x, self.y, self.z + steps)
    }

    /// 源 `west(steps)`（Pos.h:96-102）。
    pub fn west(&self, steps: i32) -> Pos {
        Pos::new(self.x - steps, self.y, self.z)
    }

    /// 源 `east(steps)`（Pos.h:104-110）。
    pub fn east(&self, steps: i32) -> Pos {
        Pos::new(self.x + steps, self.y, self.z)
    }
}

/// 源 `Pos::toString()`（Pos.h:168-172）：`Pos(x,y,z)`（Rust 用 `Display`）。
impl std::fmt::Display for Pos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pos({},{},{})", self.x, self.y, self.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_code_matches_source_formula() {
        let p = Pos::new(3, 4, 5);
        assert_eq!(p.hash_code(), 3 + (5 << 8) + (4 << 16));
        assert_eq!(Pos::create_hash_code(3, 4, 5), p.hash_code());
    }

    #[test]
    fn compare_to_is_hash_difference() {
        let a = Pos::new(1, 2, 3);
        let b = Pos::new(2, 2, 3);
        assert_eq!(a.compare_to(&b), a.hash_code() - b.hash_code());
        assert_eq!(a.compare_to(&a), 0);
    }

    #[test]
    fn directions_and_offset() {
        let p = Pos::new(10, 64, -20);
        assert_eq!(p.above(1), Pos::new(10, 65, -20));
        assert_eq!(p.below(1), Pos::new(10, 63, -20));
        assert_eq!(p.north(1), Pos::new(10, 64, -21));
        assert_eq!(p.south(1), Pos::new(10, 64, -19));
        assert_eq!(p.west(1), Pos::new(9, 64, -20));
        assert_eq!(p.east(1), Pos::new(11, 64, -20));
        assert_eq!(p.offset(1, 2, 3), Pos::new(11, 66, -17));
        assert_eq!(p.to_string(), "Pos(10,64,-20)");
    }
}
