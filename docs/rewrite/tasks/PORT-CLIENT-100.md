---
id: PORT-CLIENT-100
title: 日循环时间与天空/云/雾色（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/day_cycle.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_day_cycle.rs
  - tests/golden/client/day_cycle.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-100.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/Level.cpp
  - cpp/handheld/src/world/level/dimension/NormalDayCycleDimension.h
  - cpp/handheld/src/world/level/dimension/Dimension.cpp
depends_on: [PORT-CLIENT-099]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-100 · 日循环时间与天空/云/雾色

## 1. 目标

移植时间插值（getTimeOfDay）与三种颜色的亮度上限差异（天空 0.75 / 云 1.0 / 雾 1.0）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| TICKS_PER_DAY = 20·60·16 = 19200 | ✅ |
| time_of_day：`(dayStep+a)/TICKS - 0.25`、负回绕 +1、`1-(cos(td·π)+1)·0.5`、`tdo+(td-tdo)/3` | ✅ |
| skyColor 0x3070ff × br（上限 0.75） | ✅ |
| cloudColor 0xffffff × br（上限 1.0） | ✅ |
| fogColor 0x80daff × (br·0.94 + 0.06)（上限 1.0） | ✅ |
| 生物群系温度对天空色的影响 | ❌ 源码中已注释 |

## 3. 行为规格（Spec）

    td = (dayStep + a)/19200 - 0.25；td<0 → +1；td>1 → -1
    tdo = td；td = 1 - (cos(td·π)+1)·0.5；return tdo + (td - tdo)/3
    br = cos(td·2π)·2 + 0.5，clamp [0, max]
    天空：0x3070ff × br（max=0.75）；云：0xffffff × br（max=1.0）；雾：0x80daff × (br·0.94+0.06)（max=1.0）

**易错点**：**三种颜色的亮度上限不同**——天空只到 0.75（夜里天不会全黑），云/雾到 1.0；
雾的通道乘的是 `br·0.94+0.06`（有 0.06 的环境光底噪）；
`td > 1` 的回绕分支在 `time % TICKS_PER_DAY` 前提下**永不执行**（源中为死代码）。

## 4. 映射设计

- TICKS_PER_DAY + time_of_day + sky_color/cloud_color/fog_color_dimension
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组时间 + 3 组天空 + 3 组云 + 3 组雾；
2. 变异测试：≥10 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/day_cycle.json：13 组时间/天空/云/雾全部一致 |
| 变异测试 | **12/12 捕获**（TICKS、时间偏移、负回绕、cos 系数、/3、两上限、三色值、雾系数、clamp 下限） |
| 等价变异 | `td > 1 → td -= 2`：因 dayStep<19200 使 td_raw≤0.75，该分支永不执行，属源中死代码 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 生物群系天空色 | 已注释 | 硬编码 0x3070ff | 源码现状 |

## 8. 开放问题

- **OPEN-Q-1**：云层随时间的移动偏移。
