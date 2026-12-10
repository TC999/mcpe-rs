---
id: PORT-CLIENT-118
title: 文本自动换行（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/word_wrap.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_word_wrap.rs
  - tests/golden/client/word_wrap.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-118.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/Font.cpp
depends_on: [PORT-CLIENT-117]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-118 · 文本自动换行

## 1. 目标

移植 Font::drawWordWrap 的分词与贪心填行。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 分词：按空格/换行/制表/回车拆分，跳过连续与首尾分隔符 | ✅ |
| 贪心填行：候选宽度严格小于 w 才追加 | ✅ |
| 每词后带一个空格（含行尾） | ✅ |
| 实际字体宽度查询与绘制 | ❌ 由 font 模块覆盖 |

## 3. 行为规格（Spec）

    splitWords：按 [空格, 换行, 制表, 回车] 切分并丢弃空段
    每行 = 首词 + 尾空格；当 width(行 + 下一词) < w 时追加该词 + 尾空格
    每组行独立绘制，y 每行递增 lineHeight

**易错点**：判据是**严格小于** w（恰好等于 w 时换行）；
每个词后都补一个空格（含行尾），所以行宽计算包含尾空格。

## 4. 映射设计

- WORD_LIMITERS + split_words + wrap_lines（width_fn 注入）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组分词 + 4 组换行（含恰等宽用例）；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/word_wrap.json：4 组分词 + 4 组换行全部一致 |
| 变异测试 | **8/8 捕获**（2 分隔符、空词过滤、两处尾空格、宽度判据两处、候选构造） |
| 等价变异 | `break` 后加 `pos += 0` 属无操作，已移除 |
| 关键发现 | 严格小于需「候选宽度恰等于 w」的用例（8 字符 × 10 = 80） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| strtok | C 字符串原地切分 | split + filter | 语义等价 |

## 8. 开放问题

- **OPEN-Q-1**：多行文本的垂直分布与对齐。
