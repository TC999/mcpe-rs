//! SignTileEntity（PORT-WORLD-031）。
//!
//! 源 world/level/tile/entity/SignTileEntity.h/.cpp：4 行文本、MAX_LINE_LENGTH=15
//! 字节截断、save/load NBT、load 后 editable=false（只读）。

use super::{tile_entity_type, TileEntityBase};
use mc_core::nbt::Tag;
use std::collections::BTreeMap;

/// 源 `MAX_LINE_LENGTH`（SignTileEntity.h:16）。
pub const MAX_LINE_LENGTH: usize = 15;
/// 源 `NUM_LINES`（SignTileEntity.h:17）。
pub const NUM_LINES: usize = 4;

/// 源 `SignTileEntity`。
#[derive(Debug, Clone, PartialEq)]
pub struct SignTileEntity {
    pub base: TileEntityBase,
    /// 源 `messages[4]`。
    pub messages: [String; 4],
    /// 源 `selectedLine`（构造 -1）。
    pub selected_line: i32,
    /// 源 `editable`（构造 true；load 后 false）。
    pub editable: bool,
}

impl Default for SignTileEntity {
    /// 源构造默认值。
    fn default() -> Self {
        Self::new()
    }
}

impl SignTileEntity {
    /// 源构造（:4-10）。
    pub fn new() -> Self {
        SignTileEntity {
            base: TileEntityBase::new(tile_entity_type::SIGN),
            messages: [String::new(), String::new(), String::new(), String::new()],
            selected_line: -1,
            editable: true,
        }
    }

    /// 源 `save(tag)`（:12-21）：Text1..4 String。
    pub fn save(&self, base: &mut BTreeMap<String, Tag>) -> bool {
        if !self.base.save_base(base) {
            return false;
        }
        for (i, msg) in self.messages.iter().enumerate() {
            base.insert(format!("Text{}", i + 1), Tag::String(msg.clone()));
        }
        true
    }

    /// 源 `load(tag)`（:23-35）：editable=false 先置 + Text1..4 + 字节截断到 15。
    pub fn load(&mut self, base: &BTreeMap<String, Tag>) {
        self.editable = false;
        self.base.load_base(base);
        for i in 0..NUM_LINES {
            let key = format!("Text{}", i + 1);
            if let Some(Tag::String(v)) = base.get(&key) {
                self.messages[i] = truncate_bytes(v, MAX_LINE_LENGTH);
            } else {
                self.messages[i] = String::new();
            }
        }
    }

    /// 源 `shouldSave()`（:37-39）：恒 true。
    pub fn should_save(&self) -> bool {
        true
    }

    /// 源 `isEditable()`（:41-43）。
    pub fn is_editable(&self) -> bool {
        self.editable
    }

    /// 源 `setEditable(b)`（:45-47）。
    pub fn set_editable(&mut self, b: bool) {
        self.editable = b;
    }
}

/// 源 `std::string::resize(n)` 字节截断的 UTF-8 安全等价（差异登记：多字节字符不切半）。
fn truncate_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}
