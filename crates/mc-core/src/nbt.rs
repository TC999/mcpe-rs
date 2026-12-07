//! NBT 标签体系与读写（源 `cpp/handheld/src/nbt/`，L0 字节级等价）。
//!
//! 行为规格与源行为笔记见 `docs/rewrite/tasks/PORT-CORE-003.md`。
//!
//! # 两个必须知道的源实现特性
//!
//! 1. **小端**：源 `DataIO.h` 的 `writeInt` 等直接 `writeBytes(&v, 4)` 写内存原始字节，
//!    在 x86/ARM 上产生小端流。**这与 Java 版 MCPE 的标准 NBT（大端）不同**，
//!    按标准 NBT 规范实现的解码器读不了本存档。
//! 2. **Compound 按字典序**：源内部是 `std::map`（`CompoundTag.h:26`），
//!    故用 `BTreeMap`（ADR-004）。

use std::collections::BTreeMap;
use std::fmt;

/// 标签类型 ID（源 `Tag.h:19-29`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TagType {
    End = 0,
    Byte = 1,
    Short = 2,
    Int = 3,
    Long = 4,
    Float = 5,
    Double = 6,
    ByteArray = 7,
    String = 8,
    List = 9,
    Compound = 10,
}

impl TagType {
    pub fn from_id(id: u8) -> Option<TagType> {
        Some(match id {
            0 => TagType::End,
            1 => TagType::Byte,
            2 => TagType::Short,
            3 => TagType::Int,
            4 => TagType::Long,
            5 => TagType::Float,
            6 => TagType::Double,
            7 => TagType::ByteArray,
            8 => TagType::String,
            9 => TagType::List,
            10 => TagType::Compound,
            _ => return None,
        })
    }

    /// `Tag::getTagName`（源 `Tag.cpp:113-139`）；未知类型返回 `"UNKNOWN"`。
    pub fn name(self) -> &'static str {
        match self {
            TagType::End => "TAG_End",
            TagType::Byte => "TAG_Byte",
            TagType::Short => "TAG_Short",
            TagType::Int => "TAG_Int",
            TagType::Long => "TAG_Long",
            TagType::Float => "TAG_Float",
            TagType::Double => "TAG_Double",
            TagType::ByteArray => "TAG_Byte_Array",
            TagType::String => "TAG_String",
            TagType::List => "TAG_List",
            TagType::Compound => "TAG_Compound",
        }
    }
}

/// NBT 标签。名字由容器持有（Compound 的 key / 顶层命名标签），不放在标签内部。
#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List {
        element_type: TagType,
        items: Vec<Tag>,
    },
    Compound(BTreeMap<String, Tag>),
}

impl Tag {
    pub fn tag_type(&self) -> TagType {
        match self {
            Tag::End => TagType::End,
            Tag::Byte(_) => TagType::Byte,
            Tag::Short(_) => TagType::Short,
            Tag::Int(_) => TagType::Int,
            Tag::Long(_) => TagType::Long,
            Tag::Float(_) => TagType::Float,
            Tag::Double(_) => TagType::Double,
            Tag::ByteArray(_) => TagType::ByteArray,
            Tag::String(_) => TagType::String,
            Tag::List { .. } => TagType::List,
            Tag::Compound(_) => TagType::Compound,
        }
    }
}

/// NBT 读写错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NbtError {
    /// 未知标签类型 ID（源 `Tag::newTag` 返回 NULL）。
    UnknownTagType(u8),
    /// 根标签不是 Compound（源 `NbtIo::read` 返回 NULL）。
    BadRootType(TagType),
    /// 输入在读取过程中耗尽（源为越界读 UB；按决策 B 改为错误）。
    UnexpectedEof { needed: usize, available: usize },
    /// 长度字段为负（源为 UB）。
    NegativeLength(i32),
}

impl fmt::Display for NbtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NbtError::UnknownTagType(id) => write!(f, "unknown NBT tag type id {id}"),
            NbtError::BadRootType(t) => write!(f, "root tag is {:?}, expected Compound", t),
            NbtError::UnexpectedEof { needed, available } => {
                write!(
                    f,
                    "unexpected EOF: needed {needed} bytes, {available} available"
                )
            }
            NbtError::NegativeLength(n) => write!(f, "negative length {n}"),
        }
    }
}

impl std::error::Error for NbtError {}

// ---------- 小端原语（源 DataIO.h 直接写内存原始字节 → 小端） ----------

fn write_i16(out: &mut Vec<u8>, v: i16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_i64(out: &mut Vec<u8>, v: i64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_i16(input: &[u8], pos: &mut usize) -> Result<i16, NbtError> {
    let b = take(input, pos, 2)?;
    Ok(i16::from_le_bytes([b[0], b[1]]))
}

fn read_i32(input: &[u8], pos: &mut usize) -> Result<i32, NbtError> {
    let b = take(input, pos, 4)?;
    Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_i64(input: &[u8], pos: &mut usize) -> Result<i64, NbtError> {
    let b = take(input, pos, 8)?;
    Ok(i64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn take<'a>(input: &'a [u8], pos: &mut usize, n: usize) -> Result<&'a [u8], NbtError> {
    if input.len() - *pos < n {
        return Err(NbtError::UnexpectedEof {
            needed: n,
            available: input.len() - *pos,
        });
    }
    let s = &input[*pos..*pos + n];
    *pos += n;
    Ok(s)
}

/// `SHRT_MAX`（源 `DataIO.h:120` 的 `MAX_STRING_LENGTH`）。
const MAX_STRING_LENGTH: i32 = i16::MAX as i32;

/// `BytesDataOutput::writeString`（源 `DataIO.cpp:7-13`）：`len & 0x7fff` + 原始字节。
fn write_string(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = (bytes.len() as i32 & 0x7fff) as usize;
    write_i16(out, len as i16);
    out.extend_from_slice(&bytes[..len]);
}

/// `BytesDataInput::readString`（源 `DataIO.cpp:18-28`）。
///
/// **复刻源缺陷**：源用 `std::string(buffer)` 构造，遇 NUL 截断；
/// 故含 NUL 的字符串读回后被截断（规格 S-5）。
fn read_string(input: &[u8], pos: &mut usize) -> Result<String, NbtError> {
    let mut len = read_i16(input, pos)? as i32;
    if len > MAX_STRING_LENGTH - 1 {
        len = MAX_STRING_LENGTH - 1;
    }
    if len < 0 {
        return Err(NbtError::NegativeLength(len));
    }
    let bytes = take(input, pos, len as usize)?;
    // 源：buffer[len] = 0; std::string out(buffer); → 在第一个 NUL 处截断
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
}

// ---------- 序列化 ----------

/// `Tag::writeNamedTag`（源 `Tag.cpp:74-80`）：`[type][name][payload]`。
pub fn write_named_tag(out: &mut Vec<u8>, name: &str, tag: &Tag) {
    out.push(tag.tag_type() as u8);
    if tag.tag_type() == TagType::End {
        return;
    }
    write_string(out, name);
    write_payload(out, tag);
}

/// 标签 payload（不含类型与名字）。
fn write_payload(out: &mut Vec<u8>, tag: &Tag) {
    match tag {
        Tag::End => {}
        Tag::Byte(v) => out.push(*v as u8),
        Tag::Short(v) => write_i16(out, *v),
        Tag::Int(v) => write_i32(out, *v),
        Tag::Long(v) => write_i64(out, *v),
        Tag::Float(v) => out.extend_from_slice(&v.to_le_bytes()),
        Tag::Double(v) => out.extend_from_slice(&v.to_le_bytes()),
        Tag::ByteArray(bytes) => {
            write_i32(out, bytes.len() as i32);
            out.extend_from_slice(bytes);
        }
        Tag::String(s) => write_string(out, s),
        Tag::List {
            element_type,
            items,
        } => {
            // 源 ListTag::write（ListTag.h:27-33）：
            //   if (list.size() > 0) type = list.front()->getId(); else type = TAG_Byte;
            let ty = if items.is_empty() {
                TagType::Byte
            } else {
                items[0].tag_type()
            };
            let _ = element_type; // 写出时源总是按首元素重算，忽略读入的类型
            out.push(ty as u8);
            write_i32(out, items.len() as i32);
            for item in items {
                // 元素不带名字（源：(*it)->write(dos)）
                write_payload(out, item);
            }
        }
        Tag::Compound(map) => {
            // BTreeMap 按字典序遍历，与源 std::map 一致
            for (k, v) in map {
                write_named_tag(out, k, v);
            }
            out.push(TagType::End as u8);
        }
    }
}

/// 编码为字节流（根为命名 Compound）。
pub fn encode(name: &str, tag: &Tag) -> Vec<u8> {
    let mut out = Vec::new();
    write_named_tag(&mut out, name, tag);
    out
}

// ---------- 反序列化 ----------

/// `Tag::readNamedTag`（源 `Tag.cpp:61-71`）。返回 `(name, tag)`。
pub fn read_named_tag(input: &[u8], pos: &mut usize) -> Result<(String, Tag), NbtError> {
    let type_id = take(input, pos, 1)?[0];
    if type_id == TagType::End as u8 {
        return Ok((String::new(), Tag::End));
    }
    let ty = TagType::from_id(type_id).ok_or(NbtError::UnknownTagType(type_id))?;
    let name = read_string(input, pos)?;
    let tag = read_payload(input, pos, ty)?;
    Ok((name, tag))
}

fn read_payload(input: &[u8], pos: &mut usize, ty: TagType) -> Result<Tag, NbtError> {
    Ok(match ty {
        TagType::End => Tag::End,
        TagType::Byte => Tag::Byte(take(input, pos, 1)?[0] as i8),
        TagType::Short => Tag::Short(read_i16(input, pos)?),
        TagType::Int => Tag::Int(read_i32(input, pos)?),
        TagType::Long => Tag::Long(read_i64(input, pos)?),
        TagType::Float => {
            let b = take(input, pos, 4)?;
            Tag::Float(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        }
        TagType::Double => {
            let b = take(input, pos, 8)?;
            Tag::Double(f64::from_le_bytes([
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
            ]))
        }
        TagType::ByteArray => {
            let len = read_i32(input, pos)?;
            if len < 0 {
                return Err(NbtError::NegativeLength(len));
            }
            Tag::ByteArray(take(input, pos, len as usize)?.to_vec())
        }
        TagType::String => Tag::String(read_string(input, pos)?),
        TagType::List => {
            let elem_id = take(input, pos, 1)?[0];
            let element_type =
                TagType::from_id(elem_id).ok_or(NbtError::UnknownTagType(elem_id))?;
            let size = read_i32(input, pos)?;
            if size < 0 {
                return Err(NbtError::NegativeLength(size));
            }
            let mut items = Vec::with_capacity(size as usize);
            for _ in 0..size {
                items.push(read_payload(input, pos, element_type)?);
            }
            Tag::List {
                element_type,
                items,
            }
        }
        TagType::Compound => {
            let mut map = BTreeMap::new();
            loop {
                let (k, v) = read_named_tag(input, pos)?;
                if v.tag_type() == TagType::End {
                    break;
                }
                // 源用 map::insert → 重复键保留第一次的值
                map.entry(k).or_insert(v);
            }
            Tag::Compound(map)
        }
    })
}

/// `NbtIo::read`（源 `NbtIo.h:12-17`）：要求根为 Compound。
pub fn decode(input: &[u8]) -> Result<(String, Tag), NbtError> {
    let mut pos = 0usize;
    let (name, tag) = read_named_tag(input, &mut pos)?;
    if tag.tag_type() != TagType::Compound {
        return Err(NbtError::BadRootType(tag.tag_type()));
    }
    Ok((name, tag))
}

// ---------- Compound getter（决策 A：返回 Option，不复刻 errorState） ----------

impl Tag {
    /// 取 Compound 中的子标签。非 Compound 或键不存在返回 `None`。
    pub fn get(&self, key: &str) -> Option<&Tag> {
        match self {
            Tag::Compound(map) => map.get(key),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getByte`；类型不符返回 `None`（不复刻 `errorState`）。
    pub fn get_byte(&self, key: &str) -> Option<i8> {
        match self.get(key) {
            Some(Tag::Byte(v)) => Some(*v),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getShort`。
    pub fn get_short(&self, key: &str) -> Option<i16> {
        match self.get(key) {
            Some(Tag::Short(v)) => Some(*v),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getInt`。
    pub fn get_int(&self, key: &str) -> Option<i32> {
        match self.get(key) {
            Some(Tag::Int(v)) => Some(*v),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getLong`。
    pub fn get_long(&self, key: &str) -> Option<i64> {
        match self.get(key) {
            Some(Tag::Long(v)) => Some(*v),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getFloat`。
    pub fn get_float(&self, key: &str) -> Option<f32> {
        match self.get(key) {
            Some(Tag::Float(v)) => Some(*v),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getDouble`。
    pub fn get_double(&self, key: &str) -> Option<f64> {
        match self.get(key) {
            Some(Tag::Double(v)) => Some(*v),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getString`。
    pub fn get_string(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Tag::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getByteArray`。
    pub fn get_byte_array(&self, key: &str) -> Option<&[u8]> {
        match self.get(key) {
            Some(Tag::ByteArray(v)) => Some(v.as_slice()),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getCompound`。
    pub fn get_compound(&self, key: &str) -> Option<&BTreeMap<String, Tag>> {
        match self.get(key) {
            Some(Tag::Compound(m)) => Some(m),
            _ => None,
        }
    }

    /// 源 `CompoundTag::getList`。
    pub fn get_list(&self, key: &str) -> Option<&[Tag]> {
        match self.get(key) {
            Some(Tag::List { items, .. }) => Some(items.as_slice()),
            _ => None,
        }
    }

    /// 源 `CompoundTag::contains`。
    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// 源 `CompoundTag::contains(name, type)`：同时校验类型。
    pub fn contains_typed(&self, key: &str, ty: TagType) -> bool {
        self.get(key).map(|t| t.tag_type() == ty).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound(pairs: Vec<(&str, Tag)>) -> Tag {
        Tag::Compound(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn tag_ids_match_source() {
        assert_eq!(TagType::End as u8, 0);
        assert_eq!(TagType::Byte as u8, 1);
        assert_eq!(TagType::Short as u8, 2);
        assert_eq!(TagType::Int as u8, 3);
        assert_eq!(TagType::Long as u8, 4);
        assert_eq!(TagType::Float as u8, 5);
        assert_eq!(TagType::Double as u8, 6);
        assert_eq!(TagType::ByteArray as u8, 7);
        assert_eq!(TagType::String as u8, 8);
        assert_eq!(TagType::List as u8, 9);
        assert_eq!(TagType::Compound as u8, 10);
    }

    #[test]
    fn int_is_little_endian() {
        // 源 DataIO.h writeInt 直接写内存字节 → x86 上是小端
        let tag = compound(vec![("v", Tag::Int(0x0102_0304))]);
        let bytes = encode("", &tag);
        assert_eq!(
            bytes,
            vec![
                0x0a, 0x00, 0x00, // Compound + 空名字
                0x03, 0x01, 0x00, b'v', // Int + "v"
                0x04, 0x03, 0x02, 0x01, // 0x01020304 小端
                0x00, // End
            ]
        );
    }

    #[test]
    fn long_is_eight_bytes_little_endian() {
        let tag = compound(vec![("L", Tag::Long(0x0102_0304_0506_0708))]);
        let bytes = encode("", &tag);
        assert_eq!(
            &bytes[7..15],
            &[0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
    }

    #[test]
    fn compound_writes_in_lexicographic_order() {
        // 源用 std::map（CompoundTag.h:26）→ 字典序；实验证实 Mike < alpha < beta < zeta
        let tag = compound(vec![
            ("zeta", Tag::Int(1)),
            ("alpha", Tag::Int(2)),
            ("Mike", Tag::Int(3)),
            ("beta", Tag::Int(4)),
        ]);
        let bytes = encode("", &tag);
        let text = String::from_utf8_lossy(&bytes);
        let p_mike = text.find("Mike").expect("Mike");
        let p_alpha = text.find("alpha").expect("alpha");
        let p_beta = text.find("beta").expect("beta");
        let p_zeta = text.find("zeta").expect("zeta");
        assert!(
            p_mike < p_alpha && p_alpha < p_beta && p_beta < p_zeta,
            "期望 Mike < alpha < beta < zeta，实际 {p_mike} {p_alpha} {p_beta} {p_zeta}"
        );
    }

    #[test]
    fn empty_list_writes_byte_type() {
        // 源 ListTag.h:29：空 list 的 type 被设为 TAG_Byte
        let tag = compound(vec![(
            "L",
            Tag::List {
                element_type: TagType::Int,
                items: vec![],
            },
        )]);
        let bytes = encode("", &tag);
        // ... 09 01 00 4c 01 00 00 00 00 00
        let l_pos = bytes.iter().position(|&b| b == b'L').expect("L");
        assert_eq!(bytes[l_pos + 1], 1, "空 list 类型必须是 TAG_Byte(1)");
    }

    #[test]
    fn string_with_nul_is_truncated_on_read() {
        // 源用 std::string(buffer) 构造，遇 NUL 截断（规格 S-5）
        let tag = compound(vec![("s", Tag::String("ab\0cd".to_string()))]);
        let bytes = encode("", &tag);
        let (_, back) = decode(&bytes).expect("decode");
        match back {
            Tag::Compound(map) => match map.get("s") {
                Some(Tag::String(s)) => assert_eq!(s, "ab", "源在 NUL 处截断"),
                other => panic!("unexpected: {other:?}"),
            },
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn unknown_tag_type_is_error() {
        let bytes = vec![0x0bu8];
        assert_eq!(
            decode(&bytes),
            Err(NbtError::UnknownTagType(11)),
            "未知类型应返回错误而非 panic"
        );
    }

    #[test]
    fn non_compound_root_is_error() {
        let mut bytes = Vec::new();
        write_named_tag(&mut bytes, "", &Tag::Int(1));
        assert!(matches!(decode(&bytes), Err(NbtError::BadRootType(_))));
    }

    #[test]
    fn duplicate_keys_keep_first_value() {
        // 源 put 用 map::insert → 保留第一次
        let mut bytes = Vec::new();
        bytes.push(0x0a);
        write_string(&mut bytes, "");
        write_named_tag(&mut bytes, "k", &Tag::Int(1));
        write_named_tag(&mut bytes, "k", &Tag::Int(2));
        bytes.push(0x00);
        let (_, tag) = decode(&bytes).expect("decode");
        match tag {
            Tag::Compound(map) => assert_eq!(map.get("k"), Some(&Tag::Int(1))),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn round_trip_preserves_bytes() {
        let tag = compound(vec![
            ("byte", Tag::Byte(-1)),
            ("short", Tag::Short(-2)),
            ("int", Tag::Int(-3)),
            ("long", Tag::Long(-4)),
            ("float", Tag::Float(1.5)),
            ("double", Tag::Double(2.5)),
            ("bytes", Tag::ByteArray(vec![1, 2, 3])),
            ("str", Tag::String("hello".to_string())),
            (
                "list",
                Tag::List {
                    element_type: TagType::Int,
                    items: vec![Tag::Int(7), Tag::Int(8)],
                },
            ),
            ("nested", compound(vec![("inner", Tag::Byte(9))])),
        ]);
        let bytes = encode("root", &tag);
        let (name, decoded) = decode(&bytes).expect("decode");
        assert_eq!(name, "root");
        assert_eq!(decoded, tag);
        let reencoded = encode(&name, &decoded);
        assert_eq!(reencoded, bytes, "round-trip 必须逐字节相等");
    }

    #[test]
    fn getters_return_none_on_type_mismatch() {
        // 决策 A：不复刻 errorState，类型不符返回 None
        let tag = compound(vec![
            ("i", Tag::Int(42)),
            ("s", Tag::String("hi".to_string())),
            (
                "list",
                Tag::List {
                    element_type: TagType::Byte,
                    items: vec![Tag::Byte(1)],
                },
            ),
        ]);

        assert_eq!(tag.get_int("i"), Some(42));
        assert_eq!(tag.get_string("s"), Some("hi"));
        assert_eq!(tag.get_byte("i"), None, "类型不符必须返回 None");
        assert_eq!(tag.get_int("s"), None);
        assert_eq!(tag.get_int("missing"), None, "键不存在返回 None");
        assert_eq!(tag.get_list("list").map(|l| l.len()), Some(1));
        assert_eq!(tag.get_compound("i"), None);
    }

    #[test]
    fn contains_and_typed_contains() {
        let tag = compound(vec![("i", Tag::Int(1))]);
        assert!(tag.contains("i"));
        assert!(!tag.contains("nope"));
        assert!(tag.contains_typed("i", TagType::Int));
        assert!(!tag.contains_typed("i", TagType::String));
    }

    #[test]
    fn getters_on_non_compound_return_none() {
        let tag = Tag::Int(5);
        assert_eq!(tag.get("x"), None);
        assert_eq!(tag.get_int("x"), None);
        assert!(!tag.contains("x"));
    }
}
