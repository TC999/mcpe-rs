---
id: PORT-CLIENT-030
title: 滚动面板拖拽与减速物理：拖拽映射/减速启动/穿透回弹（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/scrolling_pane.rs
  - crates/mc-client/tests/golden_scroll_physics.rs
  - tests/golden/gui/scroll_physics.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-030.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/components/ScrollingPane.cpp
depends_on: [PORT-CLIENT-028]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-030 · 拖拽与减速物理

## 1. 目标

移植 `ScrollingPane` 的拖拽与惯性：`beginTracking` 的状态初始化、`touchesMoved` 的阈值与软/硬限制、
`startDecelerationAnimation` 的速度与阈值、`stepThroughDecelerationAnimation` 的摩擦/停止/穿透回弹，
以及 `snapContentOffsetToBounds` 与点击选中判定。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `beginTracking`（minPoint、snap、起点快照） | ✅ |
| `touchesMoved`（阈值 5、软限制折半、硬限制夹紧、首拖跳过） | ✅ |
| `startDecelerationAnimation`（速度 = Δ/(Δt/15)、阈值 1/3 或 4/3、force） | ✅ |
| `stepThroughDecelerationAnimation`（帧追赶、硬限制、摩擦 0.95、隐藏 0.05/停止 0.01、穿透 0.03/0.08） | ✅ |
| `snapContentOffsetToBounds` 与 `touchesEnded` 的选中距离 | ✅ |
| 真实时钟（`getTimeMs`）、定时器、渲染 | ❌ 以参数注入时间 |

## 3. 行为规格（Spec）

    拖拽：|Δx|≥5（未锁 X）或 |Δy|≥5（未锁 Y）→ 开始拖拽；首拖只更新起点不位移；
      软限制：越界部分折半；硬限制：夹到 [minPoint, 0]
    减速启动：velocity = (offset - startTimePosition) / ((now - startTime)/15)；
      |velocity| 超过 1/3（分页 4/3）或 force 时进入减速
    减速步：先按 16ms/帧追赶（无动画递归），硬限制夹紧并清零对应速度；
      非分页时速度 ×0.95；两端 ≤0.05 隐藏指示器、≤0.01 停止；
      未到边界且越界时按穿透 0.03（同向）或 0.08（反向）修正速度
    吸附：非分页且未开硬限制时把 offset 夹到 [minPoint, 0]；分页时四舍五入到页
    选中：`|touch - startTouch|² ≤ 36` 且高亮槽位有效

**易错点**：软限制是**减去越界量的一半**（`a -= (a-0)/2` → 一半）；
硬限制只夹到 `[minPoint, 0]`；穿透修正的速度分支条件是 `e*v <= 0`。

## 4. 映射设计

- `ScrollingPane` 增加物理字段与 `begin_tracking`/`touches_began`/`touches_moved`/`start_deceleration`/`step_deceleration`/`snap_content_offset_to_bounds`/`touches_ended_select`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：拖拽脚本 4 步 + 小步阈值 2 + 硬限制 + 减速 7 步 + 强制减速 6 步 + 穿透加速度 4 步 + 低速启动 + 吸附 + 选中 4 项；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/scroll_physics.json`：拖拽偏移、限制、减速速度序列、穿透、吸附、选中全部一致 |
| 变异测试 | **12/12 捕获**（阈值、软限制、首拖、硬限制、速度分母、减速阈值、摩擦、穿透减速/加速、吸附、选中距离、高亮内区），`build/mutate_scroll_physics.py` |
| 关键发现 | 穿透的**加速分支**只在速度与偏移修正同向时触发，需要专门的速度/起点组合；低速启动需 velocity∈(1/3,1/2) 才可区分阈值 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `getTimeMs()` | 真实时钟 | 参数注入 | 可对拍、确定性 |
| 帧定时器 | `callMethodNameAfterDelay` | 由调用方驱动步进 | 无事件循环 |

## 8. 开放问题

- **OPEN-Q-1**：容器屏的具体装配（Chest/Furnace/Armor）。
