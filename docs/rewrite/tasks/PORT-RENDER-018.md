---
id: PORT-RENDER-018
title: 实体渲染调度：EntityRenderDispatcher 插值/分发 + MobRenderer 变换轨迹（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_render.rs
  - crates/mc-render/src/transform.rs
  - crates/mc-render/src/model.rs
  - crates/mc-render/tests/golden_entity_render.rs
  - tests/golden/render/entity_render.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-018.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/EntityRenderDispatcher.h
  - cpp/handheld/src/client/renderer/entity/EntityRenderDispatcher.cpp
  - cpp/handheld/src/client/renderer/entity/EntityRenderer.h
  - cpp/handheld/src/client/renderer/entity/MobRenderer.h
  - cpp/handheld/src/client/renderer/entity/MobRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/HumanoidMobRenderer.h
  - cpp/handheld/src/client/renderer/entity/HumanoidMobRenderer.cpp
  - cpp/handheld/src/world/entity/EntityRendererId.h
  - cpp/handheld/src/world/entity/Entity.h
  - cpp/handheld/src/world/entity/Mob.h
  - cpp/handheld/src/world/entity/Mob.cpp
depends_on: [PORT-RENDER-014, PORT-RENDER-017]
equivalence: L1
estimate: 2d
---

# PORT-RENDER-018 · 实体渲染调度

## 1. 目标

移植实体渲染的两层：`EntityRenderDispatcher`（插值、`distanceToSqr`、渲染器注册表分发）与
`MobRenderer::render`（Push → 位置/朝向/缩放/位移 → `setAttackTime/riding/young` →
`setupAnim` → 逐部件绘制 → 受伤重绘 → Pop），输出完整变换+绘制轨迹。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `prepare` 插值（`playerRotY/X`、`xPlayer/yPlayer/zPlayer`） | ✅（睡眠分支需 Level/Tile，暂缺） |
| `distanceToSqr` | ✅ |
| `assign()` 注册表（17 个 id）与 `getRenderer` 查表语义 | ✅ |
| `render(entity,a)`：位置/朝向插值 + `glColor4f(br,br,br,1)` | ✅ |
| `MobRenderer::render` 变换序列与两次绘制（正常/受伤） | ✅ |
| `HumanoidMobRenderer` 的持物/潜行标志注入 | ✅ |
| `Model::setupAnim` + `ModelPart::render`（复用 014/017） | ✅ |
| `additionalRendering`（手持物/弓/方块） | ❌ 依赖 Item/TileRenderer.canRender，后续卡 |
| `renderName` / 血条 / 护甲层 | ❌ 依赖 Font/Item，后续卡 |
| `isSleeping` 的床朝向分支 | ❌ 依赖 Level/Tile |

## 3. 行为规格（Spec）

    dispatcher.render(entity, a)：
      x = xOld + (x-xOld)*a；y、z 同；r = yRotO + (yRot-yRotO)*a
      color(br,br,br,1)；render(entity, x-xOff, y-yOff, z-zOff, r, a)

    MobRenderer.render：
      push；model.attackTime = getAttackAnim(a)；model.riding = false；model.young = isBaby
      bodyRot/headRot/headRotx 各自插值
      translate(x, y - heightOffset, z)
      rotate(180 - bodyRot, 0,1,0)；deathTime>0 → rotate(fall*90, 0,0,1)，fall=min(1,sqrt((deathTime+a-1)/20*1.6))
      ascale = 1/16；scale(-1,-1,1)；translate(0, -24*ascale - 0.125/16, 0)
      ws = lerp(walkAnimSpeed)，wp = walkAnimPos - walkAnimSpeed*(1-a)，婴儿 wp*=3；ws=min(ws,1)
      model.setupAnim(wp, ws, bob, headRot-bodyRot, headRotx)；逐部件 render(ascale)
      hurtTime>0 || deathTime>0 → color(br,0,0,0.4) 后**再绘制一遍**
      pop

    HumanoidMobRenderer.render：holdingRightHand = 有手持物；sneaking = isSneaking；super; 复位 holding

**易错点**：
- `attackAnim` 的负差值要 +1 回绕（`Mob.cpp:923-928`）；
- 婴儿 wp 在 clamp **之前** ×3；
- 受伤重绘使用同一 `wp/ws/bob`，颜色替换为 (br,0,0,0.4)。

## 4. 映射设计

- `EntityView` 承载 Entity/Mob 的渲染相关字段（Entity 未移植，沿用 BlockWorld 先例）
- `RenderableModel` trait + 8 个模型实现（含 `set_attack_time`/`set_riding`/`set_young`/持物/潜行）
- 轨迹复用 `TransformStack`；新增 `Op::Color`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：8 个渲染场景（zombie 行走/受伤、潜行持物、婴儿猪、四足行走/死亡、鸡、苦力怕）+ prepare 插值 + distanceToSqr 3 例 + 注册表 21 项；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | `render/entity_render.json`（425 行 / 43 KB）：8 场景全轨迹 + 状态量，检查点 >300 全一致 |
| 变异测试 | **8/8 捕获**（attackAnim 回绕、headRot 插值、朝向旋转、死亡系数、z 缩放、y 偏移、婴儿步幅、持物标志），`build/mutate_entity_render.py` |
| 浮点确定性 | 发现 MSVC 将 `cos*1.4f*r` 重排为 `cos*(1.4f*r)`（1 ULP）；生成器改为显式分步（与 Rust 左结合一致） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| Entity/Mob | 类层次 | `EntityView` 纯数据 | 实体模块未移植（后续卡） |
| `getBrightness` | 读 Level 光照 | 输入字段 | Level 未移植 |
| `additionalRendering` | 手持物渲染 | 略 | 依赖 Item/TileRenderer.canRender |
| 护甲/名字/血条 | 绘制 | 略 | 依赖 Font/Item |

## 8. 开放问题

- **OPEN-Q-1**：`additionalRendering` 与护甲层留待 Item/TileRenderer 卡。
- **OPEN-Q-2**：`GameRenderer`/`LevelRenderer` 的实体遍历与相机变换属主循环卡。
