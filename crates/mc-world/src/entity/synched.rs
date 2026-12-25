//! 实体同步数据（源 `world/entity/SynchedEntityData.h` / `.cpp`；PORT-NET-005）。
//!
//! 源 = `std::map<int, DataItem*>`（按 id 升序存 `DataItem2<T>`），配 `IDataOutput`/`IDataInput`
//! 的打包/解包：
//! - 每个数据项：`header = ((type << 5) | (id & 0x1f)) & 0xff`（1 字节）+ 值；
//! - 类型：0 byte(i8) / 1 short(i16) / 2 int(i32) / 3 float(f32) / 4 string / 5 item instance /
//!   6 pos；值用 `DataIO` 原语（本机字节序，字符串为小端 u16 长度）；
//! - 列表以 `EOF_MARKER = 0x7f` 结束；
//! - `packAll`：按 id 升序遍历全部项再写 EOF；`packDirty`：只取 `isDirty` 的项并清脏；
//! - `unpack`：循环读 header/值直到 EOF，返回 `DataItem` 列表。
//!
//! 差异（安全等价）：
//! - 源 `set` 用 `itemsById[id]`（`map::operator[]`）会插入空指针项，后续 `packAll` 会解引用空指针；
//!   Rust 对不存在的 id 直接忽略；
//! - 源 `unpack` 遇到未知 type 会把 NULL 压入列表，`assignValues` 解引用会崩；Rust 在此停止解析；
//! - 源 `setFlag/clearFlag/getFlag` 依赖 C++ 模板强转；Rust 仅对 Byte/Short/Int 项生效，
//!   其它类型/越界位忽略（安全等价，PORT-NET-077 补移植）。

use crate::item_instance::ItemInstance;
use crate::pos::Pos;
use mc_core::data_io::{DataInput, DataOutput};
use std::collections::BTreeMap;

/// 源 `SynchedEntityData::MAX_STRING_DATA_LENGTH`（SynchedEntityData.h:109）。
pub const MAX_STRING_DATA_LENGTH: usize = 64;
/// 源 `SynchedEntityData::EOF_MARKER`（:110）。
pub const EOF_MARKER: i8 = 0x7f;

/// 源类型常量（SynchedEntityData.h:123-134）。
pub const TYPE_BYTE: i32 = 0;
pub const TYPE_SHORT: i32 = 1;
pub const TYPE_INT: i32 = 2;
pub const TYPE_FLOAT: i32 = 3;
pub const TYPE_STRING: i32 = 4;
pub const TYPE_ITEMINSTANCE: i32 = 5;
pub const TYPE_POS: i32 = 6;
/// 源 `TYPE_MASK`（:128）。
pub const TYPE_MASK: i32 = 0xe0;
/// 源 `TYPE_SHIFT`（:129）。
pub const TYPE_SHIFT: i32 = 5;
/// 源 `MAX_ID_VALUE = ~TYPE_MASK & 0xff`（:131）。
pub const MAX_ID_VALUE: i32 = !TYPE_MASK & 0xff;

/// 源 `DataItem2<T>::data` 的类型化值。
#[derive(Debug, Clone, PartialEq)]
pub enum DataValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    String(String),
    ItemInstance(ItemInstance),
    Pos(Pos),
}

impl DataValue {
    /// 源 `getTypeId(const T&)`（SynchedEntityData.h:154-160）。
    pub fn type_id(&self) -> i32 {
        match self {
            DataValue::Byte(_) => TYPE_BYTE,
            DataValue::Short(_) => TYPE_SHORT,
            DataValue::Int(_) => TYPE_INT,
            DataValue::Float(_) => TYPE_FLOAT,
            DataValue::String(_) => TYPE_STRING,
            DataValue::ItemInstance(_) => TYPE_ITEMINSTANCE,
            DataValue::Pos(_) => TYPE_POS,
        }
    }
}

/// 源 `DataItem` + `DataItem2<T>`（SynchedEntityData.h:14-80）。
#[derive(Debug, Clone, PartialEq)]
pub struct DataItem {
    pub id: i32,
    pub data: DataValue,
    /// 源 `DataItem::dirty`：构造为 true（:21），`DataItem::set` 值变化时置 true。
    pub dirty: bool,
}

impl DataItem {
    /// 源 `DataItem2(type, id, data)`（:57-60）：构造时 dirty=true。
    pub fn new(id: i32, data: DataValue) -> Self {
        DataItem {
            id,
            data,
            dirty: true,
        }
    }

    /// 源 `getId()`。
    pub fn get_id(&self) -> i32 {
        self.id
    }

    /// 源 `getType()`：由值类型决定。
    pub fn get_type(&self) -> i32 {
        self.data.type_id()
    }

    /// 源 `isDirty()`。
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// 源 `setDirty(bool)`。
    pub fn set_dirty(&mut self, dirty: bool) {
        self.dirty = dirty;
    }

    /// 源 `DataItem::isDataEqual(rhs)`（:37-39）：默认只比较 type。
    pub fn is_data_equal(&self, rhs: &DataItem) -> bool {
        self.get_type() == rhs.get_type()
    }
}

/// 源 `SynchedEntityData`（SynchedEntityData.h:106-253）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SynchedEntityData {
    /// 源 `std::map<int, DataItem*>`（按 id 升序）。
    items: BTreeMap<i32, DataItem>,
    is_dirty: bool,
}

impl SynchedEntityData {
    /// 源构造（SynchedEntityData.cpp:4-8）：`_isDirty = false`。
    pub fn new() -> Self {
        Self::default()
    }

    /// 源 `define<T>(idd, value)`（SynchedEntityData.h:163-180）：
    /// `idd > MAX_ID_VALUE` 或已存在时输出日志并忽略；新项构造为 dirty。
    /// 返回是否成功定义。
    pub fn define(&mut self, id: i32, value: DataValue) -> bool {
        if !(0..=MAX_ID_VALUE).contains(&id) {
            return false;
        }
        if self.items.contains_key(&id) {
            return false;
        }
        self.items.insert(id, DataItem::new(id, value));
        true
    }

    /// 源 `getByte(id)`（SynchedEntityData.cpp:175-184）：类型不符或不存在返回 0。
    pub fn get_byte(&self, id: i32) -> i8 {
        match self.items.get(&id) {
            Some(item) => match item.data {
                DataValue::Byte(v) => v,
                _ => 0,
            },
            None => 0,
        }
    }

    /// 源 `getShort(id)`（:186-195）。
    pub fn get_short(&self, id: i32) -> i16 {
        match self.items.get(&id) {
            Some(DataItem {
                data: DataValue::Short(v),
                ..
            }) => *v,
            _ => 0,
        }
    }

    /// 源 `getInt(id)`（:197-206）。
    pub fn get_int(&self, id: i32) -> i32 {
        match self.items.get(&id) {
            Some(DataItem {
                data: DataValue::Int(v),
                ..
            }) => *v,
            _ => 0,
        }
    }

    /// 源 `getFloat(id)`（:208-217）。
    pub fn get_float(&self, id: i32) -> f32 {
        match self.items.get(&id) {
            Some(DataItem {
                data: DataValue::Float(v),
                ..
            }) => *v,
            _ => 0.0,
        }
    }

    /// 源 `getString(id)`（:219-228）。
    pub fn get_string(&self, id: i32) -> String {
        match self.items.get(&id) {
            Some(DataItem {
                data: DataValue::String(v),
                ..
            }) => v.clone(),
            _ => String::new(),
        }
    }

    /// 源 `getItemInstance(id)`（:230-239）：缺失返回空 `ItemInstance()`。
    pub fn get_item_instance(&self, id: i32) -> ItemInstance {
        match self.items.get(&id) {
            Some(DataItem {
                data: DataValue::ItemInstance(v),
                ..
            }) => *v,
            _ => ItemInstance::null(),
        }
    }

    /// 源 `getPos(id)`（:241-249）。
    pub fn get_pos(&self, id: i32) -> Pos {
        match self.items.get(&id) {
            Some(DataItem {
                data: DataValue::Pos(v),
                ..
            }) => *v,
            _ => Pos::default(),
        }
    }

    /// 源 `set(id, value)`（SynchedEntityData.h:188-205）：类型必须一致；
    /// 值变化才赋值并标脏（项脏 + 整体脏）。
    pub fn set(&mut self, id: i32, value: DataValue) {
        let Some(item) = self.items.get_mut(&id) else {
            return;
        };
        if item.data.type_id() == value.type_id() && item.data != value {
            item.data = value;
            item.dirty = true;
            self.is_dirty = true;
        }
    }

    /// 源 `SynchedEntityData::setFlag(id, flag)`（SynchedEntityData.h:193-202）：
    /// 置位后若 flag 位变化则标记对应项与整体为脏（PORT-NET-077）。
    /// 差异：源为模板 `<T>` 位运算；Rust 只对 Byte/Short/Int 项生效，其它类型/越界位忽略。
    pub fn set_flag(&mut self, id: i32, flag: i32) {
        self.write_flag(id, flag, true);
    }

    /// 源 `SynchedEntityData::clearFlag(id, flag)`（SynchedEntityData.h:203-212）。
    pub fn clear_flag(&mut self, id: i32, flag: i32) {
        self.write_flag(id, flag, false);
    }

    /// 源 `SynchedEntityData::getFlag(id, flag)`（SynchedEntityData.h:213-218）。
    pub fn get_flag(&self, id: i32, flag: i32) -> bool {
        match self.items.get(&id) {
            Some(DataItem {
                data: DataValue::Byte(v),
                ..
            }) => (0..8).contains(&flag) && (*v & (1i8 << flag)) != 0,
            Some(DataItem {
                data: DataValue::Short(v),
                ..
            }) => (0..16).contains(&flag) && (*v & (1i16 << flag)) != 0,
            Some(DataItem {
                data: DataValue::Int(v),
                ..
            }) => (0..32).contains(&flag) && (*v & (1i32 << flag)) != 0,
            _ => false,
        }
    }

    /// 源 `setFlag/clearFlag` 共用：值变化才标脏（源 :199-201 / :209-211）。
    fn write_flag(&mut self, id: i32, flag: i32, value: bool) {
        let Some(item) = self.items.get_mut(&id) else {
            return;
        };
        let changed = match &mut item.data {
            DataValue::Byte(v) => {
                if !(0..8).contains(&flag) {
                    return;
                }
                let mask = 1i8 << flag;
                let old = (*v & mask) != 0;
                if value {
                    *v |= mask;
                } else {
                    *v &= !mask;
                }
                old != value
            }
            DataValue::Short(v) => {
                if !(0..16).contains(&flag) {
                    return;
                }
                let mask = 1i16 << flag;
                let old = (*v & mask) != 0;
                if value {
                    *v |= mask;
                } else {
                    *v &= !mask;
                }
                old != value
            }
            DataValue::Int(v) => {
                if !(0..32).contains(&flag) {
                    return;
                }
                let mask = 1i32 << flag;
                let old = (*v & mask) != 0;
                if value {
                    *v |= mask;
                } else {
                    *v &= !mask;
                }
                old != value
            }
            _ => false,
        };
        if changed {
            item.dirty = true;
            self.is_dirty = true;
        }
    }

    /// 源 `markDirty(id)`（SynchedEntityData.h:234-237）。
    pub fn mark_dirty(&mut self, id: i32) {
        if let Some(item) = self.items.get_mut(&id) {
            item.dirty = true;
            self.is_dirty = true;
        }
    }

    /// 源 `isDirty()`（:239-241）。
    pub fn is_dirty(&self) -> bool {
        self.is_dirty
    }

    /// 源 `pack(DataList* items, IDataOutput* output)`（SynchedEntityData.cpp:17-25）。
    pub fn pack(items: &[DataItem], out: &mut dyn DataOutput) {
        for item in items {
            Self::write_data_item(out, item);
        }
        out.write_byte(EOF_MARKER);
    }

    /// 源 `packAll(IDataOutput* output) const`（:44-51）：按 id 升序写全部项 + EOF。
    pub fn pack_all(&self, out: &mut dyn DataOutput) {
        for item in self.items.values() {
            Self::write_data_item(out, item);
        }
        out.write_byte(EOF_MARKER);
    }

    /// 源 `packDirty()`（:27-42）：若整体脏，按 id 升序取脏项并清脏；清整体脏。
    pub fn pack_dirty(&mut self) -> Vec<DataItem> {
        let mut result = Vec::new();
        if self.is_dirty {
            for item in self.items.values_mut() {
                if item.dirty {
                    item.dirty = false;
                    result.push(item.clone());
                }
            }
        }
        self.is_dirty = false;
        result
    }

    /// 源 `unpack(IDataInput* input)`（:53-104）。
    ///
    /// 未知 type 时源会把 NULL 压入列表（后续解引用崩溃）；这里停止解析（差异登记）。
    pub fn unpack(input: &mut dyn DataInput) -> Vec<DataItem> {
        let mut result = Vec::new();
        let mut current_header = input.read_byte();
        while current_header != EOF_MARKER {
            let header = current_header as i32 & 0xff;
            let item_type = (header & TYPE_MASK) >> TYPE_SHIFT;
            let item_id = header & MAX_ID_VALUE;
            let data = match item_type {
                TYPE_BYTE => DataValue::Byte(input.read_byte()),
                TYPE_SHORT => DataValue::Short(input.read_short()),
                TYPE_INT => DataValue::Int(input.read_int()),
                TYPE_FLOAT => DataValue::Float(input.read_float()),
                TYPE_STRING => DataValue::String(input.read_string()),
                TYPE_ITEMINSTANCE => {
                    let id = input.read_short() as i32;
                    let count = input.read_byte() as i32;
                    let aux = input.read_short() as i32;
                    DataValue::ItemInstance(ItemInstance::new(id, count, aux))
                }
                TYPE_POS => {
                    let x = input.read_int();
                    let y = input.read_int();
                    let z = input.read_int();
                    DataValue::Pos(Pos::new(x, y, z))
                }
                _ => break,
            };
            result.push(DataItem::new(item_id, data));
            current_header = input.read_byte();
        }
        result
    }

    /// 源 `assignValues(DataList* items)`（:106-130）。
    pub fn assign_values(&mut self, items: &[DataItem]) {
        for item in items {
            if self.items.contains_key(&item.id) {
                self.set(item.id, item.data.clone());
            }
        }
    }

    /// 源 `writeDataItem(IDataOutput*, const DataItem*)`（:132-173）。
    pub fn write_data_item(out: &mut dyn DataOutput, data_item: &DataItem) {
        let header = ((data_item.get_type() << TYPE_SHIFT) | (data_item.id & MAX_ID_VALUE)) & 0xff;
        out.write_byte(header as i8);
        match &data_item.data {
            DataValue::Byte(v) => out.write_byte(*v),
            DataValue::Short(v) => out.write_short(*v),
            DataValue::Int(v) => out.write_int(*v),
            DataValue::Float(v) => out.write_float(*v),
            DataValue::String(v) => out.write_string(v),
            DataValue::ItemInstance(instance) => {
                // 源：output->writeShort(instance.getItem()->id) —— Item::id（完整物品 id）
                out.write_short(instance.id as i16);
                out.write_byte(instance.count as i8);
                out.write_short(instance.aux_value as i16);
            }
            DataValue::Pos(pos) => {
                out.write_int(pos.x);
                out.write_int(pos.y);
                out.write_int(pos.z);
            }
        }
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
    fn head_layout_byte_and_eof() {
        let mut d = SynchedEntityData::new();
        assert!(d.define(0, DataValue::Byte(-5)));
        let mut out = VecOut(Vec::new());
        d.pack_all(&mut out);
        // type=0 id=0 → header 0x00，值 0xfb，EOF 0x7f
        assert_eq!(out.0, vec![0x00, 0xfb, 0x7f]);
    }

    #[test]
    fn all_types_roundtrip() {
        let mut d = SynchedEntityData::new();
        d.define(0, DataValue::Byte(-5));
        d.define(1, DataValue::Short(-1234));
        d.define(2, DataValue::Int(123456));
        d.define(3, DataValue::Float(1.5));
        d.define(4, DataValue::String("hello".to_string()));
        d.define(5, DataValue::ItemInstance(ItemInstance::new(256, 1, 3)));
        d.define(6, DataValue::Pos(Pos::new(10, 64, -20)));
        let mut out = VecOut(Vec::new());
        d.pack_all(&mut out);
        let mut inp = SliceIn(&out.0, 0);
        let items = SynchedEntityData::unpack(&mut inp);
        assert_eq!(items.len(), 7);
        assert_eq!(items[0].data, DataValue::Byte(-5));
        assert_eq!(items[1].data, DataValue::Short(-1234));
        assert_eq!(items[2].data, DataValue::Int(123456));
        assert_eq!(items[3].data, DataValue::Float(1.5));
        assert_eq!(items[4].data, DataValue::String("hello".to_string()));
        assert_eq!(
            items[5].data,
            DataValue::ItemInstance(ItemInstance::new(256, 1, 3))
        );
        assert_eq!(items[6].data, DataValue::Pos(Pos::new(10, 64, -20)));
    }

    #[test]
    fn pack_dirty_source_semantics() {
        let mut d = SynchedEntityData::new();
        d.define(0, DataValue::Byte(1));
        d.define(1, DataValue::Byte(2));
        // 源 define 只构造 DataItem（dirty=true），不置整体 _isDirty
        assert!(!d.is_dirty());
        // 整体不脏时 packDirty 返回空且**不清**项脏（源 :27-42）
        assert!(d.pack_dirty().is_empty());
        d.set(1, DataValue::Byte(3));
        assert!(d.is_dirty());
        // 此时两项都仍是脏的（define 的初始脏 + set 置脏）
        let dirty = d.pack_dirty();
        assert_eq!(dirty.len(), 2);
        assert_eq!(dirty[0].id, 0);
        assert_eq!(dirty[1].id, 1);
        assert!(dirty.iter().all(|i| !i.dirty));
        assert!(!d.is_dirty());
        assert!(d.pack_dirty().is_empty());
        // 之后只有再次 set 变脏的项
        d.set(0, DataValue::Byte(9));
        let dirty = d.pack_dirty();
        assert_eq!(dirty.len(), 1);
        assert_eq!(dirty[0].id, 0);
        assert_eq!(dirty[0].data, DataValue::Byte(9));
    }

    #[test]
    fn set_requires_same_type() {
        let mut d = SynchedEntityData::new();
        d.define(0, DataValue::Byte(1));
        let _ = d.pack_dirty();
        d.set(0, DataValue::Int(5));
        assert_eq!(d.get_byte(0), 1);
        assert!(!d.is_dirty());
    }

    #[test]
    fn getters_default_when_missing_or_wrong_type() {
        let d = SynchedEntityData::new();
        assert_eq!(d.get_byte(9), 0);
        assert_eq!(d.get_short(9), 0);
        assert_eq!(d.get_int(9), 0);
        assert_eq!(d.get_float(9), 0.0);
        assert_eq!(d.get_string(9), "");
        assert!(d.get_item_instance(9).is_null());
        assert_eq!(d.get_pos(9), Pos::default());
    }

    #[test]
    fn define_rejects_out_of_range_and_duplicate() {
        let mut d = SynchedEntityData::new();
        assert!(!d.define(MAX_ID_VALUE + 1, DataValue::Byte(1)));
        assert!(d.define(0, DataValue::Byte(1)));
        assert!(!d.define(0, DataValue::Byte(2)));
        assert_eq!(d.get_byte(0), 1);
    }
}
