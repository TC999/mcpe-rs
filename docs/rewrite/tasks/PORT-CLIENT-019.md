---
id: PORT-CLIENT-019
title: 选项数据层：Option 表 / readBool/Int/Float / update 键值应用（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/options.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_options.rs
  - tests/golden/client/options.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-019.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/Options.h
  - cpp/handheld/src/client/Options.cpp
  - cpp/handheld/src/client/OptionStrings.h
  - cpp/handheld/src/client/OptionStrings.cpp
depends_on: [PORT-CLIENT-014]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-019 · 选项数据层

## 1. 目标

移植 `Options` 的数据部分：20 项 `Option` 常量表、`readBool/readInt/readFloat` 解析、
默认值初始化，以及 `update()` 中按键值应用配置（含低画质联动与困难度钳制）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 20 项 `Option` 表与 `isInt()` | ✅ |
| `readBool`/`readInt`/`readFloat`（布尔别名 + `sscanf` 前缀语义） | ✅ |
| `initDefaultValues`（可测子集，平台项作输入） | ✅ |
| `update()` 的键值应用（含 `ctrl_usetouchjoypad` 非触摸清空、`gfx_lowquality` 联动、困难度只允许 0/2） | ✅ |
| `ctrl_sensitivity` 的 `pow` 映射 | ❌ 跨平台 `pow`，见 OPEN-Q-1 |
| `load/save` 文件 IO、`KeyMapping` 表 | ❌ 后续卡 |

## 3. 行为规格（Spec）

    Option 表：ordinal 0..19，caption 见源；isInt = !boolean && !progress
    readBool：true/1/YES → true；false/0/NO → false；其余 false（注意 `s` 被 trim 但比较原串）
    readInt/readFloat：先布尔别名；再用 sscanf 前缀解析（"42abc"→42、"3.9"→3、"x"→失败）
    update：username/serverVisible/invertMouse/lefthanded/touchjoypad/vibration/fancy/lowquality/difficulty
      低画质 → viewDistance=3 且 fancyGraphics=false；困难度 ∉ {0,2} → 2

**易错点**：配置键是 `mp_server_visible_default`（不是 `mp_server_visible`）、`feedback_vibration`；
`ctrl_usetouchjoypad` 在非触摸屏下**强制清空**；`readInt("3.9")` 得 3（`%d` 前缀）。

## 4. 映射设计

- `OptionDef`（避免与 `std::Option` 冲突）/`OPTIONS`/`Applied`/`Options` + 三个解析函数
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：20 行选项表 + 10 readBool + 10 readInt + 10 readFloat + 13 次键值应用；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/options.json`：表项、三种解析、键值应用后的状态串全部一致 |
| 变异测试 | **10/10 捕获**（is_int、read_bool 别名、read_int 别名、指数解析、服务器键、触摸摇杆、低画质、困难度、默认触摸屏、默认视距），`build/mutate_options.py` |
| 关键发现 | 源里 `readBool` 先 `trim` 成 `s` 但比较的是**原串**（未用 `s`），需照抄；配置键名与直觉不同 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `sensitivity` 的 `pow(1.1s,1.3)*0.42` | 浮点 pow | 未实现（返回 Applied::Sensitivity） | 跨平台位级不可保证 |
| 文件读写 | `options.txt` | 未实现 | 后续卡（OptionsFile） |

## 8. 开放问题

- **OPEN-Q-1**：`pow` 位级一致性（与 PORT-CLIENT-018 同源问题）。
