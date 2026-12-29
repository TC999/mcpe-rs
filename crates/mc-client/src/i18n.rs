//! 本地化语言表（源 `locale/I18n.h` / `locale/I18n.cpp`，PORT-CLIENT-124）。
//!
//! # 源行为（I18n.cpp）
//!
//! - `loadLanguage(platform, code)`（:11-18）：先 `clear()`，再读 `lang/en_US.lang`
//!   （overwrite=true），`code != "en_US"` 时再叠读 `lang/<code>.lang`（overwrite=true）；
//! - `fillTranslations`（:39-64）：按行读（`std::getline`），不含 `=` 的行跳过；
//!   key/value 各自 `Util::stringTrim`（去两端的 `" \t\n\r"`，正好吸收 CRLF 的 `\r`）；
//!   `_strings.insert(pair)` —— **std::map::insert 不覆盖已存在键**，所以重复键以
//!   **首次出现**为准（即使 overwrite=true）；
//! - `get(id, out)`（:20-28）：命中返回 true；`get(id)`（:30-37）：未命中返回 `id + '<'`；
//! - `getDescriptionString(item)`（:66-...）：
//!   - 特判：`item.id == Tile::cloth`（35）→ `aux ? desc.wool : desc.woolstring`；
//!     `Tile::fenceGate`（107）→ `desc.fence`；`Tile::stoneSlabHalf`（44）→ `desc.slab`；
//!   - 把描述 id 逐字符 `tolower`，首字符为 `t`/`i` 时把前缀 `tile.`/`item.` 换成 `desc.`；
//!   - 命中直接返回；否则删去材质词（wood/iron/stone/diamond/gold/brick/emerald/lapis/cloth）
//!     再查一次；再否则 `tile.workbench` → `desc.craftingtable`；
//!   - 都没有返回 `desc + " : couldn't find desc"`。
//!
//! # 差异
//!
//! - 源使用进程级静态 `_strings`；这里做成实例 `I18n`，由调用方持有（可测试、无全局状态）。
//! - 资源读取走 `asset_paths::read_asset`（源 `AppPlatform::readAssetFile` 的文件等价物）。

use mc_world::item_instance::ItemInstance;
use std::collections::BTreeMap;

/// 源 `Util::stringTrim(s)`（StringUtils.cpp:29-31）：去两端 `" \t\n\r"`。
pub fn string_trim(s: &str) -> &str {
    s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
}

/// 源 `Util::stringReplace(s, src, dst)`（StringUtils.cpp:17-27，maxCount 缺省 -1 = 全替换）。
pub fn string_replace(s: &mut String, src: &str, dst: &str) {
    if src.is_empty() {
        return;
    }
    *s = s.replace(src, dst);
}

/// 源 `I18n`（I18n.h:11-27 + I18n.cpp）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct I18n {
    /// 源 `I18n::_strings`（std::map<string,string>，键有序；BTreeMap 保持确定性）。
    strings: BTreeMap<String, String>,
}

impl I18n {
    /// 空语言表（源默认构造；`loadLanguage` 前所有 get 都走 fallback）。
    pub fn new() -> Self {
        I18n::default()
    }

    /// 语言表是否为空。
    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }

    /// 已加载的条目数。
    pub fn len(&self) -> usize {
        self.strings.len()
    }

    /// 源 `I18n::loadLanguage(platform, languageCode)`（I18n.cpp:11-18）。
    ///
    /// 通过 `crate::asset_paths::read_asset` 读取 `lang/...`。
    pub fn load_language(&mut self, language_code: &str) {
        self.load_language_with(language_code, crate::asset_paths::read_asset);
    }

    /// 同 `load_language`，资源读取由调用方注入（便于测试与平台层替换）。
    ///
    /// 源顺序：先 en_US（overwrite=true），`language_code != "en_US"` 时再读
    /// `lang/<code>.lang`（overwrite=true）。读取失败（空 blob）直接返回。
    pub fn load_language_with<F>(&mut self, language_code: &str, mut read: F)
    where
        F: FnMut(&str) -> Option<Vec<u8>>,
    {
        self.strings.clear();
        if let Some(data) = read("lang/en_US.lang") {
            self.fill_translations(&data, true);
        }
        if language_code != "en_US" {
            let filename = format!("lang/{language_code}.lang");
            if let Some(data) = read(&filename) {
                self.fill_translations(&data, true);
            }
        }
    }

    /// 源 `I18n::fillTranslations`（I18n.cpp:39-64）的数据部分。
    ///
    /// - `std::getline` 按 `\n` 断行（`\r` 留给 `stringTrim` 吸收）；
    /// - 每行找第一个 `=`（`find`），没有就跳过；
    /// - key/value 都做 `stringTrim`；空 key 也会插入（源如此）；
    /// - `!overwrite` 且键已存在 → 跳过；`overwrite` 时走 `insert`，而 `std::map::insert`
    ///   **不覆盖已存在键** → 重复键始终以首次出现为准。
    pub fn fill_translations(&mut self, data: &[u8], overwrite: bool) {
        if data.is_empty() {
            return;
        }
        let text = String::from_utf8_lossy(data);
        for line in text.split('\n') {
            let Some(spos) = line.find('=') else {
                continue;
            };
            let key = string_trim(&line[..spos]);
            if !overwrite && self.strings.contains_key(key) {
                continue;
            }
            let value = string_trim(&line[spos + 1..]);
            self.strings
                .entry(key.to_string())
                .or_insert_with(|| value.to_string());
        }
    }

    /// 源 `I18n::get(id, out)`（I18n.cpp:20-28）：命中返回 Some。
    pub fn get(&self, id: &str) -> Option<&str> {
        self.strings.get(id).map(String::as_str)
    }

    /// 源 `I18n::get(id)`（I18n.cpp:30-37）：未命中返回 `id + '<'`。
    pub fn get_or_fallback(&self, id: &str) -> String {
        match self.strings.get(id) {
            Some(v) => v.clone(),
            None => format!("{id}<"),
        }
    }

    /// 源 `I18n::getDescriptionString(const ItemInstance&)`（I18n.cpp:66-129）。
    pub fn get_description_string(&self, item: &ItemInstance) -> String {
        let desc = item.description_id();
        // 特殊物品（I18n.cpp:78-84）
        if item.id == TILE_CLOTH {
            return self.get_or_fallback(if item.aux_value != 0 {
                "desc.wool"
            } else {
                "desc.woolstring"
            });
        }
        if item.id == TILE_FENCE_GATE {
            return self.get_or_fallback("desc.fence");
        }
        if item.id == TILE_STONE_SLAB_HALF {
            return self.get_or_fallback("desc.slab");
        }

        // tolower + 前缀替换（I18n.cpp:86-94）
        let mut s = desc.to_ascii_lowercase();
        if s.starts_with('t') {
            string_replace(&mut s, "tile.", "desc.");
        }
        if s.starts_with('i') {
            string_replace(&mut s, "item.", "desc.");
        }
        if let Some(trans) = self.get(&s) {
            return trans.to_string();
        }

        // 去掉材质名后再查（I18n.cpp:96-111）
        const MATERIALS: [&str; 9] = [
            "wood", "iron", "stone", "diamond", "gold", "brick", "emerald", "lapis", "cloth",
        ];
        for m in MATERIALS {
            string_replace(&mut s, m, "");
        }
        if let Some(trans) = self.get(&s) {
            return trans.to_string();
        }

        // 特殊映射（I18n.cpp:113-120）
        if desc == "tile.workbench" {
            if let Some(trans) = self.get("desc.craftingtable") {
                return trans.to_string();
            }
        }

        format!("{desc} : couldn't find desc")
    }
}

/// 源 `Tile::cloth->id`（35）。
const TILE_CLOTH: i32 = 35;
/// 源 `Tile::fenceGate->id`（107）。
const TILE_FENCE_GATE: i32 = 107;
/// 源 `Tile::stoneSlabHalf->id`（44）。
const TILE_STONE_SLAB_HALF: i32 = 44;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lang() -> &'static [u8] {
        b"language.name=English\r\ngui.done=Done \r\ngui.cancel = Cancel  \r\nno_eq_line\r\ndup=first\r\ndup=second\r\nempty=\r\nequals=a=b\r\n"
    }

    #[test]
    fn trim_matches_source_charset() {
        assert_eq!(string_trim(" \t\n\r x \r\n\t "), "x");
        assert_eq!(string_trim("\u{00a0}x"), "\u{00a0}x");
    }

    #[test]
    fn fill_parses_and_keeps_first_duplicate() {
        let mut l = I18n::new();
        l.fill_translations(sample_lang(), true);
        assert_eq!(l.get("language.name"), Some("English"));
        assert_eq!(l.get("gui.done"), Some("Done"));
        assert_eq!(l.get("gui.cancel"), Some("Cancel"));
        assert_eq!(l.get("dup"), Some("first"));
        assert_eq!(l.get("empty"), Some(""));
        assert_eq!(l.get("equals"), Some("a=b"));
        assert_eq!(l.get("no_eq_line"), None);
    }

    #[test]
    fn get_fallback_appends_angle() {
        let mut l = I18n::new();
        l.fill_translations(sample_lang(), true);
        assert_eq!(l.get_or_fallback("gui.done"), "Done");
        assert_eq!(l.get_or_fallback("missing.key"), "missing.key<");
    }

    #[test]
    fn load_language_reads_en_then_overlay() {
        let mut l = I18n::new();
        l.load_language_with("en_US", |rel| match rel {
            "lang/en_US.lang" => Some(b"a=1\nb=2\n".to_vec()),
            _ => panic!("unexpected {rel}"),
        });
        assert_eq!(l.get("a"), Some("1"));
        assert_eq!(l.len(), 2);

        let mut l2 = I18n::new();
        l2.load_language_with("zh_CN", |rel| match rel {
            "lang/en_US.lang" => Some(b"a=1\nb=2\n".to_vec()),
            "lang/zh_CN.lang" => Some(b"b=3\nc=4\n".to_vec()),
            _ => None,
        });
        // 第二个文件把同名键 b 覆盖（insert 对已存在键无效）→ 仍为 2
        assert_eq!(l2.get("b"), Some("2"));
        assert_eq!(l2.get("c"), Some("4"));
    }

    #[test]
    fn description_string_special_cases() {
        let mut l = I18n::new();
        l.fill_translations(
            b"desc.wool=Wool\ndesc.woolstring=String\ndesc.fence=Fence\ndesc.slab=Slab\n",
            true,
        );
        let wool = ItemInstance::new(35, 1, 0);
        assert_eq!(l.get_description_string(&wool), "String");
        let wool_colored = ItemInstance::new(35, 1, 1);
        assert_eq!(l.get_description_string(&wool_colored), "Wool");
        let fence = ItemInstance::new(107, 1, 0);
        assert_eq!(l.get_description_string(&fence), "Fence");
        let slab = ItemInstance::new(44, 1, 0);
        assert_eq!(l.get_description_string(&slab), "Slab");
    }

    #[test]
    fn description_string_lowercases_and_strips_material() {
        let mut l = I18n::new();
        l.fill_translations(
            b"desc.pickaxe=Pickaxe\ndesc.sword=Sword\ndesc.craftingtable=Workbench\n",
            true,
        );
        let pick = ItemInstance::new(257, 1, 0);
        // "item.pickaxeIron" → tolower "item.pickaxeiron" → desc.pickaxeiron（未命中）
        // → 去材质 "iron" → desc.pickaxe → Pickaxe
        assert_eq!(l.get_description_string(&pick), "Pickaxe");
        let wb = ItemInstance::new(58, 1, 0);
        // tile.workbench → desc.workbench（未命中）→ 去材质后仍 desc.workbench →
        // 特殊映射 desc.craftingtable → Workbench
        assert_eq!(l.get_description_string(&wb), "Workbench");
        let unknown = ItemInstance::new(1, 1, 0);
        // tile.stone → desc.stone（未命中）→ 去材质后 desc.（未命中）→ fallback 用 desc 原串
        assert_eq!(
            l.get_description_string(&unknown),
            "tile.stone : couldn't find desc"
        );
    }
}
