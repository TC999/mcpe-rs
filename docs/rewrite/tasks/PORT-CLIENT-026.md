---
id: PORT-CLIENT-026
title: 世界列表 Tween：缓动/吸附状态机/step/commit（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/world_list.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_world_list.rs
  - tests/golden/gui/world_list.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-026.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/SelectWorldScreen.cpp
  - cpp/handheld/src/client/gui/TweenData.h
depends_on: [PORT-CLIENT-024]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-026 · 世界列表 Tween

## 1. 目标

移植 `WorldSelectionList` 的横向吸附：`quadraticInOut` 缓动、`tweenInited` 的惯性反推、
`tick` 的吸附状态机（高速衰减 → 低速吸附 → Tween 推进）、`getPos` 覆盖、
`capXPosition` 清模式、`stepLeft/stepRight` 与 `commit` 的条目描述构造。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `quadraticInOut` 与 `tweenInited` | ✅ |
| `tick`：速度阈值、吸附目标与 Tween 时长、完成时落位 | ✅ |
| `getPos`（mode==1）、`capXPosition`（清 mode） | ✅ |
| `stepLeft/stepRight` 边界 | ✅ |
| `commit` 的预览图名与四行描述 | ✅ |
| `renderItem` 的条目绘制与预览图纹理加载 | ❌ 纹理/ItemRenderer 组合，另行处理 |

## 3. 行为规格（Spec）

    quadraticInOut：T = (t/dur)*2；T<1 → 0.5*delta*T²+start；否则 -0.5*delta*((T-1)(T-3)-1)+start
    tick：先 base.tick()；拖动中返回；mode==1 → ++cur==dur 时落位（mode=0、惯性清零、xo=xoo=stop、取中心槽），
      否则 tweenInited 继续；速度 ≥5 → *0.9 返回；否则 *0.8；speed<1 且未拖动 → 由 pxo=xo+(w-itemW)/2 预测
      最近槽，diff 补偿半格后 |diff|<1 且 speed<0.1 直接落位，否则 td.stop=xo+diff、dur=min(7,1+|diff|*0.25)、mode=1
    tweenInited：xInertia = x0 - x1（相邻两帧差）
    commit：预览图恒为 gui/default_world.png（源中纹理加载被禁用）；条目四行 = name/date/id/gameType；
      循环内 selectedItem=0

**易错点**：`quadraticInOut` 在 T=1 处两支**恰好相等**（分段判据 `<` 与 `<=` 等价）；
吸附预测里 `index++` 后 `indexPos` 未使用；预览图因纹理加载被注释而恒为默认图。

## 4. 映射设计

- `WorldList`（组合 `RolledListH`）+ `TweenData` + `WorldEntry`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：缓动 4 + 反推 2 + 吸附 2 + 速度衰减 3 + 吸附预测 2 + cap 1 + step 6 + commit；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/world_list.json`：缓动值、惯性反推、吸附参数、衰减、预测/时长、cap、step、commit 全部一致 |
| 变异测试 | **12/12 捕获**（缓动系数/后半式、反推方向、高速阈值、两种衰减系数、吸附偏移、取整阈值、时长上限、cap 清模式、step 边界、commit 选中），`build/mutate_world_list.py` |
| 关键发现 | 分段判据 `<1` 与 `<=1` 在 T=1 等价；预测里 `index++` 与半格补偿相互抵消，需改用取整阈值做变异 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 预览图纹理 | `loadTexture` 被注释 → InvalidId | 恒为默认图 | 与源当前行为一致 |
| 条目渲染 | `renderItem` 绘制文字与预览图 | 未实现 | 依赖 Textures/ItemRenderer 组合 |

## 8. 开放问题

- **OPEN-Q-1**：`WorldSelectionList::renderItem` 的条目绘制。
