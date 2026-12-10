---
id: PORT-CLIENT-106
title: 渲染统计报告与天空色（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/render_stats.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_render_stats.rs
  - tests/golden/client/render_stats.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-106.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
depends_on: [PORT-CLIENT-105]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-106 · 渲染统计报告与天空色

## 1. 目标

移植 gatherStats1/2 的字符串格式与 renderSky 的 anaglyph 重算、蓝通道钳制。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| stats1：`C: r/t. F: f, O: o, E: e\n` | ✅ |
| stats2：`E: r/t. B: c, I: (t-c)-r` | ✅ |
| 天空 anaglyph 三通道重算 | ✅ |
| `glColor4f2(sr, sg, min(1, sb), 1)` 的蓝钳制 | ✅ |
| GL 调用与天空顶点 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    stats1 = "C: {rendered}/{total}. F: {offscreen}, O: {occluded}, E: {empty}\n"
    stats2 = "E: {rendered}/{total}. B: {culled}, I: {(total-culled)-rendered}"
    anaglyph: r=(r·30+g·59+b·11)/100、g=(r·30+g·70)/100、b=(r·30+b·70)/100
    蓝钳制：min(1.0, sb)

**易错点**：stats1 末尾带**换行**；只有**蓝通道**被钳制到 1（红绿不钳）；
anaglyph 与雾色用同一组系数（30/59/11、30/70、30/70）。

## 4. 映射设计

- ChunkStats/EntityStats + gather_stats1/2 + sky_anaglyph + clamp_blue
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：2 组 stats1 + 2 组 stats2 + 1 组 anaglyph + 2 组钳制；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/render_stats.json：7 组统计/颜色全部一致 |
| 变异测试 | **12/12 捕获**（stats1 四处、stats2 三处、anaglyph 三处、钳制两处） |
| 工程要点 | 含换行的字符串写入 golden JSON 必须转义为 `\\n`，否则 JSON 非法 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| GL 调用 | glColor4f2 等 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：HUD 里统计字符串的显示位置与字体。
