---
id: PORT-CLIENT-023
title: 选择世界屏逻辑：布局/世界名清洗唯一化/种子解析/按钮状态机（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/select_world.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_select_world.rs
  - tests/golden/gui/select_world.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-023.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/SelectWorldScreen.cpp
  - cpp/handheld/src/client/gui/screens/SelectWorldScreen.h
  - cpp/handheld/src/util/StringUtils.cpp
depends_on: [PORT-CLIENT-016, PORT-CLIENT-022]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-023 · 选择世界屏逻辑

## 1. 目标

移植 `SelectWorldScreen` 的可测逻辑：按钮集合与布局、`getUniqueLevelName`、
创建关卡的输入解析（名字清洗 → 唯一化；种子 → 数字或 Java 哈希；游戏模式）、
删除可用性、`buttonClicked` 状态机、返回键与左右键步进。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 按钮构造与 `setupPositions`（84 宽、`height-28`、三档 x） | ✅ |
| `getUniqueLevelName`（追加 `-`） | ✅ |
| 创建输入解析（trim/非法字符/`no_name`/种子/模式） | ✅ |
| `Util::hashCode`（Java 风格，`s[i]` 有符号） | ✅ |
| 删除可用性、`buttonClicked`、`handleBackEvent`、`keyPressed` | ✅ |
| 世界列表渲染（`WorldSelectionList`）、存档 IO、`SimpleChooseLevelScreen` | ❌ 后续卡/平台强相关 |

## 3. 行为规格（Spec）

    布局：yBase = height-28；三按钮 y=yBase、宽 84；
      delete.x = w/2-4-84-42、create.x = w/2-42、back.x = w/2+4+84-42
    唯一名：与已有 id 相同则不断追加 '-'
    创建：名字 trim → 去非法字符（`/ \n \r \t \0 \f ` ? * \ < > | " :`）→ 空则 `no_name` → 唯一化；
      种子：为空用 epoch，能按 `%d` 解析则用之，否则 Java 哈希；第三项 `survival` → 生存，否则创造
    删除可用：`0 <= selected < levels.size`
    创建点击：仅 `state == DEFAULT && !hasStarted` 时进入创建态

**易错点**：非法字符表含 **反引号**（0x60）与 `\`；`hashCode` 用 `(signed char)`；
`no_name` 也要走唯一化（可能与已有 id 冲突）。

## 4. 映射设计

- `SelectWorldScreen`/`SwButton`/`SwClick`/`CreateRequest`/`LevelSummary` + `hash_code`/`string_trim`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：装配 + 2 组布局 + 唯一名 2 + 创建解析 10 + 删除可用 3 + 点击 7 + 返回 2 + 按键 3；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/select_world.json`：按钮/布局、唯一名、10 组创建解析、删除可用、点击状态机、按键全部一致 |
| 变异测试 | **11/11 捕获**（删除 x、按钮宽、返回 x、唯一名、空名回退、种子顺序、默认模式、删除判据、状态机守卫、哈希乘数、trim），`build/mutate_select_world.py` |
| 关键发现 | 生成器 JS 模板里**反引号会截断字符串**、非 raw 片段会把 `\t\n` 变成控制字符——用单段 `String.raw` 且把反引号写成 `(char)0x60` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 世界列表渲染与滚动 | `WorldSelectionList`（RolledSelectionListH） | 未实现 | 横向滚动列表另立卡 |
| 存档排序/IO | `LevelStorageSource` | 输入已排序列表 | 存储层未移植 |

## 8. 开放问题

- **OPEN-Q-1**：`WorldSelectionList` 的横向滚动与预览图。
