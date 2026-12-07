//! 常量 golden 对拍（PORT-CORE-001）：
//! `tests/golden/consts/shared_constants.json` 由 C++ 参考实现生成（`cpp/tools/golden/`），
//! 本测试断言 Rust 侧 `mc_core::consts` 与之逐字段相等（04 §4 对拍矩阵 L1 / 容差 0）。
//!
//! 不引入第三方依赖（02 §12 白名单本卡为零）：golden 是扁平整数对象，用最小手写解析即可。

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

/// 解析「扁平对象，值为十进制整数」的规范化 JSON（04 §3.3 保证格式受控）。
fn parse_flat_int_object(json: &str) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for (lineno, raw) in json.lines().enumerate() {
        let line = raw.trim();
        if line == "{" || line == "}" || line.is_empty() {
            continue;
        }
        let line = line.strip_suffix(',').unwrap_or(line);
        let line = line
            .strip_prefix('"')
            .unwrap_or_else(|| panic!("line {}: expected quote, got {line:?}", lineno + 1));
        let (key, rest) = line
            .split_once("\": ")
            .unwrap_or_else(|| panic!("line {}: expected '\": ', got {line:?}", lineno + 1));
        let value: i64 = rest
            .parse()
            .unwrap_or_else(|_| panic!("line {}: value is not an integer: {rest:?}", lineno + 1));
        out.insert(key.to_string(), value);
    }
    out
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[test]
fn shared_constants_match_golden() {
    let golden = parse_flat_int_object(&read_golden("consts/shared_constants.json"));

    let expected: BTreeMap<&str, i64> = BTreeMap::from([
        (
            "GameProtocolLowestSupportedVersion",
            i64::from(mc_core::consts::GAME_PROTOCOL_LOWEST_SUPPORTED_VERSION),
        ),
        (
            "GameProtocolVersion",
            i64::from(mc_core::consts::GAME_PROTOCOL_VERSION),
        ),
        (
            "GeneratorVersion",
            i64::from(mc_core::consts::GENERATOR_VERSION),
        ),
        ("MaxChatLength", i64::from(mc_core::consts::MAX_CHAT_LENGTH)),
        (
            "NetworkProtocolLowestSupportedVersion",
            i64::from(mc_core::consts::NETWORK_PROTOCOL_LOWEST_SUPPORTED_VERSION),
        ),
        (
            "NetworkProtocolVersion",
            i64::from(mc_core::consts::NETWORK_PROTOCOL_VERSION),
        ),
        (
            "StorageVersion",
            i64::from(mc_core::consts::STORAGE_VERSION),
        ),
        (
            "TicksPerSecond",
            i64::from(mc_core::consts::TICKS_PER_SECOND),
        ),
    ]);

    let expected: BTreeMap<String, i64> = expected
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();

    // 键集合必须完全一致：多一个或少一个都说明源常量表被改动而未同步（04 §3.4）。
    assert_eq!(
        golden.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>(),
        "常量键集合与源 SharedConstants.h 不一致"
    );
    assert_eq!(golden, expected, "常量取值与 C++ 参考实现不一致");
}

#[test]
fn manifest_hashes_match_files() {
    let manifest = read_golden("manifest.json");
    // 生成器标识随任务卡演进（当前为 PORT-CORE-002）；只校验前缀与存在性，
    // 具体版本号变化不应导致对拍失败。
    assert!(
        manifest.contains("\"generator\": \"golden@PORT-CORE-"),
        "manifest 缺少生成器标识"
    );

    // manifest 是本卡自产格式，条目形如 {"fnv1a64": "…", "path": "…"}。
    let mut checked = 0usize;
    for line in manifest.lines() {
        let line = line.trim().trim_end_matches(',');
        let Some(rest) = line.strip_prefix("{\"fnv1a64\": \"") else {
            continue;
        };
        let (hash, rest) = rest
            .split_once("\", \"path\": \"")
            .unwrap_or_else(|| panic!("malformed manifest entry: {line:?}"));
        let path = rest
            .strip_suffix("\"}")
            .unwrap_or_else(|| panic!("malformed manifest entry: {line:?}"));

        let expected_hash = if path.ends_with(".json") {
            format!("{:016x}", fnv1a64(read_golden(path).as_bytes()))
        } else {
            // inputs 条目记录的是 cpp 源文件哈希
            let source = workspace_root().join(path);
            format!(
                "{:016x}",
                fnv1a64(
                    &std::fs::read(&source)
                        .unwrap_or_else(|e| panic!("cannot read {}: {e}", source.display()))
                )
            )
        };
        assert_eq!(hash, expected_hash, "manifest 哈希与文件内容不一致: {path}");
        checked += 1;
    }
    assert!(checked >= 2, "manifest 条目过少: {checked}");
}
