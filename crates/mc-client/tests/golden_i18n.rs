//! 本地化语言表对拍（PORT-CLIENT-124，L0 字符串级）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_i18n_cases()），
//! 覆盖 I18n.cpp（loadLanguage/fillTranslations/get/getDescriptionString）、
//! ItemInstance::getDescriptionId / getName 在 assets/lang/en_US.lang 上的结果。

use mc_client::i18n::I18n;
use mc_client::play::item_display_name;
use mc_world::item_instance::ItemInstance;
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

/// 与 golden_gen.cpp make_i18n_cases() 里的 lang 样本逐字节相同。
const SAMPLE_LANG: &str = "language.name=English\r\n\
gui.done = Done  \r\n\
no_equals_line\r\n\
empty=\r\n\
dup=first\r\n\
dup=second\r\n\
equals=a=b\r\n\
keywith=value with spaces \r\n";

#[test]
fn golden_i18n_matches_cpp() {
    let json = read_golden("client/i18n.json");

    // ---- 1) 解析：trim / 无 '=' / 空值 / 重复键 / '=' 在值里 / CRLF ----
    {
        let mut i18n = I18n::new();
        i18n.fill_translations(SAMPLE_LANG.as_bytes(), true);
        let keys = [
            "language.name",
            "gui.done",
            "gui.cancel",
            "no_equals_line",
            "empty",
            "dup",
            "equals",
            "keywith",
        ];
        let g = case_lines(&json, "parse");
        assert_eq!(g.len(), keys.len(), "parse 用例数");
        for (i, k) in keys.iter().enumerate() {
            assert_eq!(
                sfield(g[i], "args"),
                i18n.get_or_fallback(k),
                "parse[{i}] {k}"
            );
        }
        // 源 std::map::insert 不覆盖重复键 → 首次出现胜出
        assert_eq!(i18n.get("dup"), Some("first"));
        assert_eq!(i18n.get("no_equals_line"), None);
    }

    // ---- 2) loadLanguage：clear → en_US → 叠加 languageCode ----
    {
        let g = case_lines(&json, "load");
        assert_eq!(g.len(), 7, "load 用例数");
        let reader = |rel: &str| -> Option<Vec<u8>> {
            match rel {
                "lang/en_US.lang" => Some(b"a=1\nb=2\n".to_vec()),
                "lang/zh_CN.lang" => Some(b"b=3\nc=4\n".to_vec()),
                _ => None,
            }
        };
        let mut i18n = I18n::new();
        i18n.load_language_with("en_US", reader);
        assert_eq!(sfield(g[0], "args"), i18n.get_or_fallback("a"));
        assert_eq!(sfield(g[1], "args"), i18n.get_or_fallback("b"));
        i18n.load_language_with("zh_CN", reader);
        assert_eq!(sfield(g[2], "args"), i18n.get_or_fallback("a"));
        assert_eq!(sfield(g[3], "args"), i18n.get_or_fallback("b"));
        assert_eq!(sfield(g[4], "args"), i18n.get_or_fallback("c"));
        i18n.load_language_with("en_US", reader);
        assert_eq!(sfield(g[5], "args"), i18n.get_or_fallback("c"));
        assert_eq!(sfield(g[6], "args"), i18n.get_or_fallback("z"));
    }

    // ---- 3) 真实 en_US.lang：description id / getDescriptionString / getName ----
    {
        let data = mc_client::asset_paths::read_asset("lang/en_US.lang")
            .expect("assets/lang/en_US.lang 必须存在");
        let mut i18n = I18n::new();
        i18n.fill_translations(&data, true);

        let parse_item = |line: &str| -> (ItemInstance, String) {
            let args = sfield(line, "args");
            let (prefix, expected) = args.split_once('|').expect("args 需为 id,aux|value");
            let (id, aux) = prefix.split_once(',').expect("prefix 需为 id,aux");
            let item = ItemInstance::new(id.parse().expect("id"), 1, aux.parse().expect("aux"));
            (item, expected.to_string())
        };

        for group in ["desc_id", "desc_string", "name"] {
            let g = case_lines(&json, group);
            assert_eq!(g.len(), 26, "{group} 用例数");
            for line in g {
                let (item, expected) = parse_item(line);
                let actual = match group {
                    "desc_id" => item.description_id(),
                    "desc_string" => i18n.get_description_string(&item),
                    "name" => item_display_name(&i18n, &item),
                    _ => unreachable!(),
                };
                assert_eq!(
                    actual, expected,
                    "{group} item=({}, {})",
                    item.id, item.aux_value
                );
            }
        }

        // 锁住关键源行为：CoalItem 的 getDescriptionId(ItemInstance*) 不带 const，不覆写
        assert_eq!(ItemInstance::new(263, 1, 1).description_id(), "item.coal");
        // 31 之外的辅值/负值钳制
        assert_eq!(
            ItemInstance::new(351, 1, 99).description_id(),
            "item.dyePowder.white"
        );
    }
}
