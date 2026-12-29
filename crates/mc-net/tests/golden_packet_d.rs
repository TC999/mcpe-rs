//! SynchedEntityData + AddMob/AddPlayer/SetEntityData 对拍（PORT-NET-005，L0 字节级）。

use mc_core::data_io::{DataInput, DataOutput};
use mc_net::bitstream::BitStream;
use mc_net::packet::*;
use mc_world::entity::synched::{
    DataItem, DataValue, SynchedEntityData, TYPE_BYTE, TYPE_FLOAT, TYPE_INT, TYPE_ITEMINSTANCE,
    TYPE_POS, TYPE_SHORT, TYPE_STRING,
};
use mc_world::item_instance::ItemInstance;
use mc_world::pos::Pos;
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_golden(relative: &str) -> String {
    let path = workspace_root().join("tests/golden").join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()))
}

fn sfield<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": \"");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {line}"))
        + pat.len();
    let rest = &line[start..];
    let end = rest.find('"').expect("字段无终止引号");
    &rest[..end]
}

fn case_line<'a>(json: &'a str, case: &str) -> &'a str {
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect();
    assert_eq!(lines.len(), 1, "{case} 用例数");
    lines[0]
}

fn hex(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len() * 2);
    for b in data {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn unhex(h: &str) -> Vec<u8> {
    assert!(h.len() % 2 == 0, "odd hex: {h}");
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).expect("hex"))
        .collect()
}

fn fbits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

/// 解析 items 程序：分号分隔的 `type,id,value`（value 可含逗号）。
fn parse_items(program: &str) -> Vec<DataItem> {
    program
        .split(';')
        .filter(|s| !s.is_empty())
        .map(|op| {
            let mut parts = op.splitn(3, ',');
            let t: i32 = parts.next().expect("type").parse().expect("type");
            let id: i32 = parts.next().expect("id").parse().expect("id");
            let value = parts.next().expect("value");
            let data = match t {
                TYPE_BYTE => DataValue::Byte(value.parse().expect("byte")),
                TYPE_SHORT => DataValue::Short(value.parse().expect("short")),
                TYPE_INT => DataValue::Int(value.parse().expect("int")),
                TYPE_FLOAT => DataValue::Float(f32::from_bits(
                    u32::from_str_radix(value, 16).expect("float bits"),
                )),
                TYPE_STRING => DataValue::String(value.to_string()),
                TYPE_ITEMINSTANCE => {
                    let v: Vec<i32> = value.split(',').map(|x| x.parse().expect("v")).collect();
                    DataValue::ItemInstance(ItemInstance::new(v[0], v[1], v[2]))
                }
                TYPE_POS => {
                    let v: Vec<i32> = value.split(',').map(|x| x.parse().expect("v")).collect();
                    DataValue::Pos(Pos::new(v[0], v[1], v[2]))
                }
                other => panic!("unknown type {other}"),
            };
            DataItem::new(id, data)
        })
        .collect()
}

/// 把解包结果重新编码成 items 程序文本。
fn encode_items(items: &[DataItem]) -> String {
    items
        .iter()
        .map(|item| {
            let v = match &item.data {
                DataValue::Byte(v) => format!("{v}"),
                DataValue::Short(v) => format!("{v}"),
                DataValue::Int(v) => format!("{v}"),
                DataValue::Float(v) => fbits(*v),
                DataValue::String(v) => v.clone(),
                DataValue::ItemInstance(it) => format!("{},{},{}", it.id, it.count, it.aux_value),
                DataValue::Pos(p) => format!("{},{},{}", p.x, p.y, p.z),
            };
            format!("{},{},{}", item.get_type(), item.id, v)
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// 供 DataOutput 使用的字节缓冲。
struct VecOut(Vec<u8>);
impl DataOutput for VecOut {
    fn write_bytes(&mut self, data: &[u8]) {
        self.0.extend_from_slice(data);
    }
}

struct SliceIn<'a> {
    data: &'a [u8],
    pos: usize,
}
impl DataInput for SliceIn<'_> {
    fn read_bytes(&mut self, out: &mut [u8]) {
        for b in out {
            *b = self.data.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
        }
    }
}

fn items_of(json: &str, case: &str) -> Vec<DataItem> {
    let args = sfield(case_line(json, case), "args");
    let (_, program) = args.rsplit_once('|').expect("args 最后一节应为 items");
    parse_items(program)
}

#[test]
fn golden_packets_d_match_cpp() {
    let json = read_golden("net/packet_d_cases.json");

    // ---- SynchedEntityData：pack_all / unpack ----
    let all = items_of(&json, "synched_pack");
    {
        let mut data = SynchedEntityData::new();
        for item in &all {
            assert!(data.define(item.id, item.data.clone()));
        }
        let mut out = VecOut(Vec::new());
        data.pack_all(&mut out);
        let args = sfield(case_line(&json, "synched_pack"), "args");
        let (expect_hex, _) = args.split_once('|').unwrap();
        assert_eq!(hex(&out.0), expect_hex, "synched_pack 字节");
    }
    {
        let args = sfield(case_line(&json, "synched_unpack"), "args");
        let (hex_part, expect_program) = args.split_once('|').unwrap();
        let bytes = unhex(hex_part);
        let mut inp = SliceIn {
            data: &bytes,
            pos: 0,
        };
        let items = SynchedEntityData::unpack(&mut inp);
        assert_eq!(encode_items(&items), expect_program);
    }
    // ---- SynchedEntityData：静态 pack(子集) ----
    {
        let items = items_of(&json, "synched_pack_subset");
        let mut out = VecOut(Vec::new());
        SynchedEntityData::pack(&items, &mut out);
        let args = sfield(case_line(&json, "synched_pack_subset"), "args");
        let (expect_hex, _) = args.split_once('|').unwrap();
        assert_eq!(hex(&out.0), expect_hex);
    }

    // ---- AddMobPacket ----
    {
        let items = items_of(&json, "addmob_write");
        let mut entity_data = SynchedEntityData::new();
        for item in &items {
            entity_data.define(item.id, item.data.clone());
        }
        let mut bs = BitStream::new();
        AddMobPacket {
            entity_id: 42,
            type_: 10,
            x: 1.5,
            y: 64.25,
            z: -3.75,
            x_rot: -45.0,
            y_rot: 90.0,
            entity_data,
            unpack: Vec::new(),
        }
        .write(&mut bs);
        let args = sfield(case_line(&json, "addmob_write"), "args");
        let mut parts = args.splitn(3, '|');
        let expect_hex = parts.next().unwrap();
        let expect_bits = parts.next().unwrap();
        assert_eq!(hex(bs.data()), expect_hex, "addmob_write 字节");
        assert_eq!(bs.number_of_bits_used().to_string(), expect_bits);
    }
    {
        let args = sfield(case_line(&json, "addmob_read"), "args");
        let (payload_hex, expect) = args.split_once('|').unwrap();
        let mut rd = BitStream::from_data(&unhex(payload_hex));
        let p = AddMobPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{};{}",
                p.entity_id,
                p.type_,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z),
                fbits(p.y_rot),
                fbits(p.x_rot),
                encode_items(&p.unpack)
            ),
            expect
        );
        // 源 AddMobPacket.h:59 的 Bug：yRot = Rot_degreesToChar(ry)（不是反算）
        assert_eq!(p.y_rot, 45.0);
        assert_eq!(p.x_rot, -45.0);
    }

    // ---- AddPlayerPacket ----
    {
        let items = items_of(&json, "addplayer_write");
        let mut entity_data = SynchedEntityData::new();
        for item in &items {
            entity_data.define(item.id, item.data.clone());
        }
        let mut bs = BitStream::new();
        AddPlayerPacket {
            owner: 0x1122_3344_5566_7788,
            name: "Steve".to_string(),
            entity_id: 7,
            x: 1.5,
            y: 64.25,
            z: -3.75,
            x_rot: -45.0,
            y_rot: 90.0,
            carried_item_id: 260,
            carried_item_aux_value: 3,
            entity_data,
            unpack: Vec::new(),
        }
        .write(&mut bs);
        let args = sfield(case_line(&json, "addplayer_write"), "args");
        let mut parts = args.splitn(3, '|');
        let expect_hex = parts.next().unwrap();
        let expect_bits = parts.next().unwrap();
        assert_eq!(hex(bs.data()), expect_hex, "addplayer_write 字节");
        assert_eq!(bs.number_of_bits_used().to_string(), expect_bits);
    }
    {
        let args = sfield(case_line(&json, "addplayer_read"), "args");
        let (payload_hex, expect) = args.split_once('|').unwrap();
        let mut rd = BitStream::from_data(&unhex(payload_hex));
        let p = AddPlayerPacket::read(&mut rd);
        assert_eq!(
            format!(
                "{};{};{};{};{};{};{};{};{};{};{}",
                p.owner,
                p.name,
                p.entity_id,
                fbits(p.x),
                fbits(p.y),
                fbits(p.z),
                fbits(p.y_rot),
                fbits(p.x_rot),
                p.carried_item_id,
                p.carried_item_aux_value,
                encode_items(&p.unpack)
            ),
            expect
        );
        assert_eq!(p.y_rot, 45.0);
    }

    // ---- SetEntityDataPacket ----
    {
        let items = items_of(&json, "setentitydata_write");
        let mut bs = BitStream::new();
        SetEntityDataPacket {
            id: 42,
            packed_items: items,
        }
        .write(&mut bs);
        let args = sfield(case_line(&json, "setentitydata_write"), "args");
        let mut parts = args.splitn(3, '|');
        let expect_hex = parts.next().unwrap();
        let expect_bits = parts.next().unwrap();
        assert_eq!(hex(bs.data()), expect_hex, "setentitydata_write 字节");
        assert_eq!(bs.number_of_bits_used().to_string(), expect_bits);
    }
    {
        let args = sfield(case_line(&json, "setentitydata_read"), "args");
        let (payload_hex, expect) = args.split_once('|').unwrap();
        let mut rd = BitStream::from_data(&unhex(payload_hex));
        let p = SetEntityDataPacket::read(&mut rd);
        assert_eq!(
            format!("{};{}", p.id, encode_items(p.get_unpacked_data())),
            expect
        );
    }
}
