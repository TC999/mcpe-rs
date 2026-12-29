---
id: PORT-RENDER-027
title: SpiderModel 移植（装配 + setupAnim，L0 golden）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_model.rs
  - crates/mc-render/src/entity_render.rs
  - crates/mc-render/tests/golden_entity_model.rs
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-027.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/model/SpiderModel.h
  - cpp/handheld/src/client/renderer/entity/SpiderRenderer.h
depends_on: [PORT-RENDER-014, PORT-RENDER-015]
equivalence: L0
estimate: 0.5d
---

# PORT-RENDER-027 · SpiderModel 移植

## 1. 目标

移植源 `model/SpiderModel.h`（header-only）：11 个部件（head/body0/body1/leg0..leg7）的装配、
`setupAnim` 的 8 腿摆动，并接入 `RenderableModel` 与 `render/entity_model.json` golden。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `SpiderModel::new()` 装配（texOffs/addBox/setPos/apply_tex_size） | ✅ |
| `SpiderModel::setup_anim`（sr/ur/ur2 + c0..c3/s0..s3） | ✅ |
| `RenderableModel for SpiderModel` | ✅ |
| golden `render/entity_model.json` 追加 spider 用例（装配 + 4 anim） | ✅ |
| `getFlipDegrees`(Spider=180) / `SpiderRenderer::scale` | ❌ PORT-RENDER-028 |
| `mob_render_info` / `mob_model` 接入 | ❌ PORT-CLIENT-132 |

## 3. 行为规格（Spec）

    SpiderModel::new():
      yo = 18 + 6 - 9 = 15
      head(32,4)  addBox(-4,-4,-8, 8,8,8, 0) setPos(0, yo, -3)
      body0(0,0)  addBox(-3,-3,-3, 6,6,6, 0) setPos(0, yo, 0)
      body1(0,12) addBox(-5,-4,-6, 10,8,12, 0) setPos(0, yo, 9)
      leg0(18,0) addBox(-15,-1,-1,16,2,2,0) setPos(-4, yo, 2)   leg1 same +setPos(4, yo, 2)
      leg2 same setPos(-4, yo, 1)  leg3 (4, yo, 1)
      leg4 (-4, yo, 0) leg5 (4, yo, 0) leg6 (-4, yo, -1) leg7 (4, yo, -1)
      # 腿盒：leg0/2/4/6 = addBox(-15,-1,-1,16,2,2)；leg1/3/5/7 = addBox(-1,-1,-1,16,2,2)

    setup_anim(time, r, bob, yRot, xRot):
      head.yRot = yRot / (180/PI); head.xRot = xRot / (180/PI)
      sr = PI/4; ur = PI/8; ur2 = sr
      zRot: leg0=-sr leg1=sr leg2=-sr*0.74 leg3=sr*0.74 leg4=-sr*0.74 leg5=sr*0.74 leg6=-sr leg7=sr
      yRot: leg0=ur2 leg1=-ur2 leg2=ur leg3=-ur leg4=-ur leg5=ur leg6=-ur2 leg7=ur2
      c0 = -(cos(time*0.6662f*2 + PI*2*0/4) * 0.4) * r   # 同样 c1←2/4, c2←1/4, c3←3/4
      s0 = abs(sin(time*0.6662f + PI*2*0/4) * 0.4) * r    # s1←2/4, s2←1/4, s3←3/4
      leg0.yRot += c0; leg1.yRot -= c0; leg2.yRot += c1; leg3.yRot -= c1;
      leg4.yRot += c2; leg5.yRot -= c2; leg6.yRot += c3; leg7.yRot -= c3;
      leg0.zRot += s0; leg1.zRot -= s0; leg2.zRot += s1; leg3.zRot -= s1;
      leg4.zRot += s2; leg5.zRot -= s2; leg6.zRot += s3; leg7.zRot -= s3;

**易错点**：
- 只有 leg0 与 leg2..7 的 addBox 起点不同（leg1/3/5/7 是 `(-1,-1,-1)`），不是全部 `(-15,...)`；
- `c` 的相位顺序是 0/4、2/4、1/4、3/4（与 `s` 表同序），不是 0/1/2/3；
- `sr` 与 `ur2` 同一个值；leg2..5 的 zRot 用 `sr*0.74`，leg0/1/6/7 用 `sr`；
- 浮点运算顺序必须逐条照抄（`-(cos(...) * 0.4) * r`）。

## 4. 映射设计

- `entity_model.rs` 末尾追加 `SpiderModel`（`base: Model` + 11 个 `ModelPart`）；
- `entity_render.rs`：`impl_renderable_plain!(SpiderModel, base);`；
- `golden_gen.cpp`：新增 `MSpiderRep` + `make_entity_model_cases` spider 段；
- `golden_entity_model.rs`：`AnyModel` 加 `Spider`。

## 5. 验收标准（Spec）

1. golden `render/entity_model.json` 追加 11 个 spider part 行 + 44 个 spider anim 行，逐位一致；
2. `entity_model` 测试断言 part 62→73、anim 200→244；
3. 变异测试捕获 ≥4；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden | `tests/golden/render/entity_model.json` 追加 spider **11 part + 44 anim** 行（C++ `MSpiderRep` 复刻），逐位一致；`golden_entity_model` 断言 part 62→**73**、anim 200→**244**，测试 5/5 |
| 变异 | `build/mutate_spider_model.py` **7/7**（leg1 盒起点 / zRot 0.74 / s0 相位 / leg0 yR 符号 / head 角度公式 / yo / ur2） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（268 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `getFlipDegrees`/`scale` | Spider 180 / scale 1.0 | 下一卡 | 独立卡 |

## 8. 开放问题

- **OPEN-Q-1**：`SpiderModel::render` 调 `setupAnim` 再 11 次 `render(scale)`；`RenderableModel` 的 `setup_anim` + `parts` 与现有模型一致。
