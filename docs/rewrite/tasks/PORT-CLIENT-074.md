---
id: PORT-CLIENT-074
title: 水/火屏幕效果参数（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/screen_effect.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_screen_effect.rs
  - tests/golden/client/screen_effect.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-074.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/ItemInHandRenderer.cpp
depends_on: [PORT-CLIENT-073]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-074 · 水/火屏幕效果参数

## 1. 目标

移植 ItemInHandRenderer 的 renderWater/renderFire 纯参数：UV 偏移、顶点、平移/旋转。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 水：uo=-yRot/64、vo=xRot/64、4 顶点 UV、alpha 0.5 | ✅ |
| 火：两层 UV（xt/256、+15.99）、平移 ∓0.24、绕 Y ∓10° | ✅ |
| GL 绘制 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    水：uo=-yRot/64、vo=xRot/64；顶点 (-1,-1,-0.5)..(1,1,-0.5)；UV (4+uo,4+vo)(uo,4+vo)(uo,vo)(4+uo,vo)；alpha 0.5
    火：tex=fireTex+i*16；xt=(tex&0xf)<<4、yt=tex&0xf0；u/v 用 /256 且 +15.99；
      顶点 ±0.5、z=-0.5；平移 x=-∓0.24、y=-0.3；绕 Y ∓10°

**易错点**：水 UV 偏移用 /64；火 UV 的 +15.99（不是 +16）；火平移符号随 i 翻转。

## 4. 映射设计

- `water_overlay` + `fire_layers`（WaterOverlay/FireLayer）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：水 1 组 + 火 2 组；
2. 变异测试：≥5 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/screen_effect.json：水/火参数全部一致 |
| 变异测试 | 7/7 捕获（uo/vo 符号、/64、alpha、15.99、0.24、10°） |
| 关键发现 | 初版水 UV 断言用的是测试自己算的值而非函数返回，变异全部漏检；改为读 `w.uvs` 后 7/7 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| GL 绘制/混合 | 状态机 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：屏幕效果的纹理绑定与混合模式。
