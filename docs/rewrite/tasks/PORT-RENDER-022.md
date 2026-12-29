---
id: PORT-RENDER-022
title: 实体几何烘焙入口：MobRenderer 变换序列 → 世界空间顶点（含亮度调色，L1）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_render.rs
  - crates/mc-render/src/model_bake.rs
  - crates/mc-render/tests/golden_model_bake_entity.rs
  - build/mutate_bake_mob.py
  - docs/rewrite/tasks/PORT-RENDER-022.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/MobRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/EntityRenderDispatcher.cpp
  - cpp/handheld/src/client/renderer/entity/HumanoidMobRenderer.cpp
  - cpp/handheld/src/client/model/geom/ModelPart.cpp
depends_on: [PORT-RENDER-018, PORT-RENDER-021]
equivalence: L1
estimate: 0.5d
---

# PORT-RENDER-022 · 实体几何烘焙入口

## 1. 目标

把 `MobRenderer::render` 的**变换序列**（018 已有轨迹版）与「部件几何烘焙」（021）
合成一个入口：给定 `EntityView` 与模型，直接产出**世界空间顶点数组**，
使窗口能画生物、且顶点色带上源 `glColor4f(br,br,br,1)` 的亮度调制。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `bake_mob`：与 `render_mob` 共用同一段变换序列（单一定义） | ✅ |
| `Dispatcher::bake`：相机偏移 `xOff/yOff/zOff` 语义 | ✅ |
| 亮度调色：顶点色 = 源顶点色 × `glColor`（ABGR 分通道） | ✅ |
| 受伤 overlay 第二遍（`glColor4f(br,0,0,0.4)` + `GL_EQUAL`） | ❌ 后续卡（需混合/深度状态） |
| `additionalRendering`（手持物） | ❌ PORT-RENDER-020 只到轨迹 |
| GPU 上传与绘制 | ❌ 窗口卡 |

## 3. 行为规格（Spec）

    bake_mob(e, model, humanoid, x, y, z, a, stack, out):
      （与 render_mob 完全相同的变换序列）
      push; translate(x, y - heightOffset, z); rotate(180 - bodyRot, 0,1,0)
      if deathTime > 0: rotate(sqrt((deathTime+a-1)/20*1.6) clamp 1, *90, 0,0,1)
      scale(-1,-1,1); translate(0, -24/16 - 0.125/16, 0)
      ws = clamp(walkAnimSpeed 插值, <=1); wp = walkAnimPos - speed*(1-a); if baby: wp*=3
      model.setupAnim(wp, ws, bob, headRot-bodyRot, headRotx)
      对每个部件：compile(1/16) 的局部顶点 × 当前栈顶矩阵，色 = 白 × (br,br,br,1)
      pop

**易错点**：
- 顶点色必须乘亮度；RENDER-021 的 `bake_parts` 保持白色（对拍需要），本卡新增 `modulate_color` 单独处理；
- 受伤 overlay 的第二遍**不烘焙**（会让顶点重复、且需要 `GL_EQUAL` 深度），由 `overlay=false` 显式关闭；
- 坐标是**世界坐标**（`xOff=0`），源用相机相对坐标是因为固定管线没有 view 平移；
- `render_mob` 与 `bake_mob` 必须共用同一段变换序列，禁止复制两份。

## 4. 映射设计

- 抽取 `render_mob_body(e, model, humanoid, x, y, z, a, stack, overlay, pass)`，
  其中 `pass` 是「一轮模型绘制」的回调：轨迹传 `render_model_pass`，烘焙传 `bake_model_pass`；
- `render_mob` 保持原签名与行为（018 golden 逐操作不变）；新增 `bake_mob`；
- `model_bake::modulate_color(tint, c)`：ABGR 分通道乘 `tint`，`clamp(0,255)` 后截断（与 `Tesselator::color_f32` 同口径）；
- 新增依赖：无；unsafe：无。

## 5. 验收标准

1. **等价性**：对 zombie / quadruped / chicken / creeper 四类实体，`bake_mob` 顶点与「`Dispatcher::render` 轨迹 → 逐 `draw` 矩阵重放」逐位一致；
2. `hurt_time > 0` 时顶点数与 `hurt_time = 0` 相同（overlay 第二遍被跳过）；
3. 亮度调色：`br = 0.5` 时顶点色为 `0x7f7f7f7f`；
4. 变异测试 ≥6 全部捕获；
5. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 等价性 | `crates/mc-render/tests/golden_model_bake_entity.rs` **4/4**：zombie / pig / quadruped / chicken / creeper 五类实体的 `bake_mob` 顶点与「`Dispatcher::render` 轨迹 → 逐 `draw` 矩阵重放」逐位一致；`hurt_time>0` 顶点数与静默相同（216）；`br=0.5` → `0xff7f7f7f`；ABGR 通道映射用例 |
| 变异测试 | `python build/mutate_bake_mob.py` → **8/8 捕获**（bake 不乘亮度、误烘焙 overlay、婴儿 walkPos 倍数、ascale 偏移、身体朝向符号、compile 丢 scale、调色 g/b 通道位移） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（263 套全绿）、`python tools/golden/verify.py`（files=204）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 受伤 overlay | 第二遍绘制，`glColor4f(br,0,0,0.4)` + `GL_BLEND` + `GL_EQUAL` 深度 | 不烘焙 | 需 GPU 深度/混合状态卡；源本身只在受击瞬间出现 |
| 坐标空间 | 屏幕相对相机（`xOff` = 相机位置，GL 无 view 平移） | 世界坐标（`xOff=0`），由 MVP 的 view 承担 | 与 021/区块网格一致 |
| 顶点色的字节化 | 固定管线内部对 `glColor4f × 顶点色` 做浮点乘后转 8 位 | `(channel × tint)` 截断 | 与 `Tesselator::color(float)` 同口径，可对拍 |

## 8. 开放问题

- **OPEN-Q-1**：受伤/死亡事件的红色闪烁需 `depth_compare = Equal` 的独立管线；
- **OPEN-Q-2**：`additionalRendering`（手持方块/弓）烘焙需 `ItemInHandRenderer` 与方块物品几何（`TileRenderer::renderTile`），另卡。
- **OPEN-Q-3**：`bake_mob` 与 `render_mob` 共用一个 `render_mob_body`，因此二者的等价性测试无法捕获「公共变换序列」内部的错误；这类错误由 `render/entity_render.json`（RENDER-018）继续兜底，变异脚本同时跑两个测试目标。
