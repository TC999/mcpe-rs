//! RakNet BitStream 对拍（PORT-NET-001，L0 位级）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_bitstream_cases()，直接链接
//! 只读源 raknet/BitStream.cpp）。每个 case 的 args 自描述：写/读程序 + 期望字节/结果。

use mc_net::bitstream::BitStream;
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

fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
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

fn exec_write(bs: &mut BitStream, program: &str) {
    for op in program.split(';') {
        if op.is_empty() {
            continue;
        }
        let p: Vec<&str> = op.split(',').collect();
        match p[0] {
            "u8" => bs.write_u8(p[1].parse().unwrap()),
            "i8" => bs.write_i8(p[1].parse().unwrap()),
            "u16" => bs.write_u16(p[1].parse().unwrap()),
            "i16" => bs.write_i16(p[1].parse().unwrap()),
            "u32" => bs.write_u32(p[1].parse().unwrap()),
            "i32" => bs.write_i32(p[1].parse().unwrap()),
            "u64" => bs.write_u64(p[1].parse().unwrap()),
            "i64" => bs.write_i64(p[1].parse().unwrap()),
            "f32" => {
                let bits = u32::from_str_radix(p[1], 16).expect("f32 bits");
                bs.write_f32(f32::from_bits(bits));
            }
            "f64" => {
                let bits = u64::from_str_radix(p[1], 16).expect("f64 bits");
                bs.write_f64(f64::from_bits(bits));
            }
            "b" => bs.write_bool(p[1] == "1"),
            "w0" => bs.write0(),
            "w1" => bs.write1(),
            "s" => bs.write_rak_string(p[1]),
            "al" => {
                let data = unhex(p[1]);
                bs.write_aligned_bytes(&data);
            }
            "wb" => {
                let data = unhex(p[1]);
                let n: usize = p[2].parse().unwrap();
                bs.write_bits(&data, n, p[3] == "1");
            }
            other => panic!("unknown write op {other} in {program}"),
        }
    }
}

fn exec_read(bs: &mut BitStream, program: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for op in program.split(';') {
        let p: Vec<&str> = op.split(',').collect();
        let err = "ERR".to_string();
        let r = match p[0] {
            "u8" => bs.read_u8().map(|v| v.to_string()).unwrap_or(err),
            "i8" => bs.read_i8().map(|v| v.to_string()).unwrap_or(err),
            "u16" => bs.read_u16().map(|v| v.to_string()).unwrap_or(err),
            "i16" => bs.read_i16().map(|v| v.to_string()).unwrap_or(err),
            "u32" => bs.read_u32().map(|v| v.to_string()).unwrap_or(err),
            "i32" => bs.read_i32().map(|v| v.to_string()).unwrap_or(err),
            "u64" => bs.read_u64().map(|v| v.to_string()).unwrap_or(err),
            "i64" => bs.read_i64().map(|v| v.to_string()).unwrap_or(err),
            "f32" => bs
                .read_f32()
                .map(|v| format!("{:08x}", v.to_bits()))
                .unwrap_or(err),
            "f64" => bs
                .read_f64()
                .map(|v| format!("{:016x}", v.to_bits()))
                .unwrap_or(err),
            "b" | "bit" => bs
                .read_bool()
                .map(|v| if v { "1" } else { "0" }.to_string())
                .unwrap_or(err),
            "s" => bs
                .read_rak_string()
                .map(|s| hex(s.as_bytes()))
                .unwrap_or(err),
            "al" => {
                let n: usize = p[1].parse().unwrap();
                bs.read_aligned_bytes(n).map(|v| hex(&v)).unwrap_or(err)
            }
            "rb" => {
                let n: usize = p[1].parse().unwrap();
                let mut buf = vec![0u8; n.div_ceil(8)];
                if bs.read_bits(&mut buf, n, p[2] == "1") {
                    hex(&buf)
                } else {
                    err
                }
            }
            "align" => {
                bs.align_read_to_byte_boundary();
                "-".to_string()
            }
            "unread" => bs.number_of_unread_bits().to_string(),
            "off" => bs.read_offset().to_string(),
            other => panic!("unknown read op {other} in {program}"),
        };
        out.push(r);
    }
    out.join(";")
}

#[test]
fn golden_bitstream_matches_cpp() {
    let json = read_golden("net/bitstream.json");

    // ---- 写：程序 → 字节 + 位数 ----
    let writes = case_lines(&json, "write");
    assert_eq!(writes.len(), 12, "write 用例数");
    for line in writes {
        let args = sfield(line, "args");
        let (program, rest) = args.split_once('|').expect("write args 需为 prog|hex|bits");
        let (expect_hex, expect_bits) = rest.split_once('|').expect("write args 需为 hex|bits");
        let mut bs = BitStream::new();
        exec_write(&mut bs, program);
        assert_eq!(hex(bs.data()), expect_hex, "write 字节不一致: {program}");
        assert_eq!(
            bs.number_of_bits_used().to_string(),
            expect_bits,
            "write 位数不一致: {program}"
        );
    }

    // ---- 读：hex + 读程序 → 结果 ----
    for case in ["read", "read_fail"] {
        let lines = case_lines(&json, case);
        assert!(!lines.is_empty(), "{case} 用例为空");
        for line in lines {
            let args = sfield(line, "args");
            let (input_hex, rest) = args.split_once('|').expect("read args 需为 hex|prog|res");
            let (program, expect) = rest.split_once('|').expect("read args 需为 prog|res");
            let mut bs = BitStream::from_data(&unhex(input_hex));
            assert_eq!(exec_read(&mut bs, program), expect, "{case}: {args}");
        }
    }
}
