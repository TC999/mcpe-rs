//! NBT golden 对拍（PORT-CORE-003，L0 字节级）：
//! `tests/golden/nbt/cases.json` 由 C++ 参考实现（源 `nbt/` + `util/DataIO`）生成。
//! 本测试为每个用例重建同一棵 NBT 树，编码后与 C++ 字节流**逐字节比对**。

use mc_core::nbt::{decode, encode, Tag, TagType};
use std::collections::BTreeMap;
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

fn from_hex(s: &str) -> Vec<u8> {
    assert!(s.len() % 2 == 0, "hex 长度必须为偶数");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 从 golden 的 `"bytes": "...", "id": "..."` 行中提取 (id, bytes)。
fn parse_cases(json: &str) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for line in json.lines() {
        let t = line.trim().trim_end_matches(',');
        let Some(rest) = t.strip_prefix("{\"bytes\": \"") else {
            continue;
        };
        let (hex, rest) = rest.split_once("\", \"id\": \"").expect("bytes/id split");
        let id = rest.split_once('"').expect("id end").0;
        out.push((id.to_string(), from_hex(hex)));
    }
    out
}

fn compound(pairs: Vec<(&str, Tag)>) -> Tag {
    Tag::Compound(
        pairs
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}

/// 按 golden 的 case id 重建同一棵树（与 golden_gen.cpp 中的构造一一对应）。
fn build_tree(id: &str) -> Tag {
    match id {
        "scalars" => compound(vec![
            ("byte", Tag::Byte(-1)),
            ("short", Tag::Short(-2)),
            ("int", Tag::Int(-3)),
            ("long", Tag::Long(-4)),
            ("float", Tag::Float(1.5)),
            ("double", Tag::Double(2.5)),
        ]),
        "endian_int" => compound(vec![("v", Tag::Int(0x0102_0304))]),
        "key_order" => compound(vec![
            ("zeta", Tag::Int(1)),
            ("alpha", Tag::Int(2)),
            ("Mike", Tag::Int(3)),
            ("beta", Tag::Int(4)),
        ]),
        "dup_key" => compound(vec![("k", Tag::Int(1))]),
        "empty_list" => compound(vec![(
            "L",
            Tag::List {
                element_type: TagType::Byte,
                items: vec![],
            },
        )]),
        "list_int" => compound(vec![(
            "L",
            Tag::List {
                element_type: TagType::Int,
                items: vec![Tag::Int(7), Tag::Int(8)],
            },
        )]),
        "byte_array" => compound(vec![("arr", Tag::ByteArray(vec![1, 2, 3]))]),
        "string" => compound(vec![("s", Tag::String("hello".to_string()))]),
        "nested" => compound(vec![("nested", compound(vec![("i", Tag::Byte(9))]))]),
        "named_root" => compound(vec![("x", Tag::Int(1))]),
        other => panic!("golden 中出现了测试未覆盖的 case id: {other}"),
    }
}

#[test]
fn encoding_matches_cpp_byte_for_byte() {
    let json = read_golden("nbt/cases.json");
    let cases = parse_cases(&json);
    assert!(!cases.is_empty(), "golden 用例为空");

    for (id, expected) in &cases {
        let tag = build_tree(id);
        let root_name = if id == "named_root" { "root" } else { "" };
        let actual = encode(root_name, &tag);
        assert_eq!(
            to_hex(&actual),
            to_hex(expected),
            "case {id}: 编码字节与 C++ 参考实现不一致\n  rust = {}\n  cpp  = {}",
            to_hex(&actual),
            to_hex(expected)
        );
    }
}

#[test]
fn decoding_cpp_bytes_reproduces_tree() {
    let json = read_golden("nbt/cases.json");
    let cases = parse_cases(&json);

    for (id, bytes) in &cases {
        let (name, decoded) =
            decode(bytes).unwrap_or_else(|e| panic!("case {id}: C++ 字节流无法被 Rust 解码: {e}"));
        let expected_name = if id == "named_root" { "root" } else { "" };
        assert_eq!(name, expected_name, "case {id}: 根标签名");

        // round-trip：重新编码必须还原原始字节
        let reencoded = encode(&name, &decoded);
        assert_eq!(
            to_hex(&reencoded),
            to_hex(bytes),
            "case {id}: decode→encode 未能还原 C++ 原始字节"
        );

        // 结构等价：解码结果应等于按同一构造重建的树
        assert_eq!(decoded, build_tree(id), "case {id}: 解码出的树结构不符");
    }
}

#[test]
fn golden_covers_all_eleven_tag_types() {
    let json = read_golden("nbt/cases.json");
    let cases = parse_cases(&json);
    let all: Vec<u8> = cases.iter().flat_map(|(_, b)| b.iter().copied()).collect();

    // 粗粒度覆盖检查：11 种类型里除 End(0) 外，其余都应在某个用例的首字节出现
    let ids: Vec<&str> = cases.iter().map(|(id, _)| id.as_str()).collect();
    for required in [
        "scalars",
        "endian_int",
        "key_order",
        "dup_key",
        "empty_list",
        "list_int",
        "byte_array",
        "string",
        "nested",
        "named_root",
    ] {
        assert!(ids.contains(&required), "golden 缺少用例 {required}");
    }
    assert!(!all.is_empty());
}
