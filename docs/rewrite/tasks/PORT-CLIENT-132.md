---
id: PORT-CLIENT-132
title: Spider 接入客户端实体批次（mob_render_info + mob_model）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_batch.rs
  - crates/mc-client/tests/entity_batch.rs
  - docs/rewrite/tasks/PORT-CLIENT-132.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/entity/monster/Spider.cpp
  - cpp/handheld/src/client/renderer/entity/SpiderRenderer.h
depends_on: [PORT-RENDER-027, PORT-RENDER-028, PORT-CLIENT-127]
equivalence: L1
estimate: 0.25d
---

# PORT-CLIENT-132 · Spider 接入客户端实体批次

## 1. 目标

`mob_render_info` 补 `SPIDER => (13, "mob/spider.png", false)`（源 `Spider.cpp:10-11`），
`mob_model` 补 `SPIDER => SpiderModel::new()`；窗口实体批次即可绘制蜘蛛。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `mob_render_info(SPIDER)` | ✅ |
| `mob_model(SPIDER)` | ✅ |
| 蜘蛛腿部动画 / 死亡翻转 | 已由 027 / 028 提供 |
| `mob/spider_eyes.png` 护甲层（源中被注释掉） | ❌ 源未启用 |

## 3. 行为规格（Spec）

    mob_render_info(SPIDER) = Some((13, "mob/spider.png", false))
    mob_model(SPIDER) = Some((Box::new(SpiderModel::new()), false))

**易错点**：
- 源 `SpiderRenderer` 构造 `super(new SpiderModel(), 1.0f)`，humanoid=false；
- `Spider.cpp:10-11`：`entityRendererId = ER_SPIDER_RENDERER`、`textureName = "mob/spider.png"`。

## 4. 映射设计

- `entity_batch.rs`：导入 `SpiderModel`，`mob_render_info` / `mob_model` 加 SPIDER 分支；
- 无新依赖/unsafe。

## 5. 验收标准

1. `mob_render_info(SPIDER)` 返回 `(13, "mob/spider.png", false)`；
2. 蜘蛛实体产出 `mob/spider.png` 批次且顶点数 = 11 部件 × 36 = 396；
3. 未知实体类型仍被跳过；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-client/tests/entity_batch.rs` **15/15**（新增 1 项：蜘蛛批次 `mob/spider.png` 顶点数 11×36=396；`mob_render_info(SPIDER)=Some((13,"mob/spider.png",false))`；`unsupported_mob_is_skipped` 改测未知类型 9999） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（269 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| spider_eyes 层 | 源 `SpiderRenderer.h:27-37` 注释掉 | 不画 | 源未启用 |

## 8. 开放问题

- **OPEN-Q-1**：`SpiderRenderer::scale` 恒 1.0，无需处理（028 已登记）。
