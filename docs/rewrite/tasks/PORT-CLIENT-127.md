---
id: PORT-CLIENT-127
title: 窗口实体绘制接线：mob 批次（EntityView → bake → 按纹理分组 → 3D 通道）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_batch.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/src/textures.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/tests/entity_batch.rs
  - docs/rewrite/tasks/PORT-CLIENT-127.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/EntityRenderDispatcher.cpp
  - cpp/handheld/src/client/renderer/entity/MobRenderer.cpp
  - cpp/handheld/src/world/entity/Entity.cpp
  - cpp/handheld/src/world/entity/EntityRendererId.h
depends_on: [PORT-RENDER-018, PORT-RENDER-021, PORT-RENDER-022, PORT-CLIENT-039]
equivalence: L1
estimate: 1d
---

# PORT-CLIENT-127 · 窗口实体绘制接线

## 1. 目标

让世界里的生物真正出现在窗口 3D 通道：
`Level.mobs` → `EntityView`（亮度/插值/动画字段）→ 按 `entityRendererId` 选模型与纹理
→ `Dispatcher::bake` 产出世界空间顶点 → 按纹理分组 → 主通道逐批上传并绘制。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| mob 7 种（鸡/牛/猪/羊/僵尸/骷髅/苦力怕 + 僵尸猪人）模型与纹理选择 | ✅ |
| 亮度 `Entity::getBrightness(a)`（含 `hasChunksAt` 包围盒判定） | ✅ |
| 纹理：`assets/images/mob/*.png` 载入 `Textures` + 3D 通道绑定组 | ✅ |
| 玩家实体、蜘蛛（`SpiderModel` 未移植） | ❌ 见差异表 |
| 掉落物 / 点燃 TNT / 下落方块（需 `ItemRenderer`/`TntRenderer`/`FallingTileRenderer`） | ❌ 后续卡 |
| 远距/视锥剔除（`shouldRender` + culler） | ❌ 后续卡（当前按实体数全量烘焙） |

## 3. 行为规格（Spec）

    build_mob_batches(level, a):
      for mob in level.mobs:
        info = mob_render_info(mob.entity.entityType)      # None → 跳过（未移植模型）
        model = mob_model(mob.entity.entityType)           # None → 跳过
        view = mob_view(mob, level)                        # 含 brightness / renderer_id
        verts = []; Dispatcher::default().bake(view, a, humanoid, model, stack, verts)
        batches[info.texture] += verts                     # 按纹理分组，保持首次出现顺序

    entity_brightness(level, e):
      xTile = floor(x); hh = (bb.y1-bb.y0)*0.66; yTile = floor(y - heightOffset + hh); zTile = floor(z)
      if level.has_chunks_at_box(floor(bb.x0..bb.z1)) → level.get_brightness(xTile,yTile,zTile)
      else → 0

**易错点**：
- 坐标为**世界坐标**（`Dispatcher::default()` 的 `x_off/y_off/z_off` 为 0），与区块网格共用同一 MVP；
- 亮度 0 时顶点色为 `0xff000000`（alpha 仍为 255，源 `glColor4f(0,0,0,1)`）；
- `PigZombie` 的渲染器 id 继承 `Zombie`（`ER_ZOMBIE_RENDERER`），只有纹理换成 `mob/pigzombie.png`；
- 实体绘制在地形之后、同一 render pass 内（源 `GameRenderer.cpp:314-315`），用 `alpha_test` 管线。

## 4. 映射设计

- 新模块 `mc-client/src/entity_batch.rs`：`mob_render_info` / `mob_model` / `mob_view` / `entity_brightness` / `build_mob_batches`；
- `Textures` 增加 `mob/*.png` 条目（缺图回退 64×32 全透明，保持 UV 稳定）；
- `Renderer` 增加 3D 通道的每纹理绑定组（`world_bind_groups`），`PlayApp::entity_batches()` 汇总；
- 新增依赖：无；unsafe：无。

## 5. 验收标准

1. 僵尸批次：纹理 `mob/zombie.png`、顶点数 216（6 部件 × 36）；
2. 蜘蛛（未移植模型）被跳过；两类生物按纹理分成两批、同类合并；
3. 无区块时亮度 0 → 全部顶点色 `0xff000000`；
4. fmt / clippy / test / golden verify 全绿；实机截图可见生物。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-client/tests/entity_batch.rs` **5/5**：僵尸批次 `mob/zombie.png` + 216 顶点；蜘蛛（`SpiderModel` 未移植）跳过；两类生物分两批、同类合并（双僵尸 432 顶点）；无区块时亮度 0 → 全部顶点色 `0xff000000`；`mob_render_info` 覆盖 8 种 mob 的 id/纹理/humanoid |
| 实机 | 用探针世界在玩家四周 5 格摆 12 只生物（猪/羊/鸡/牛），`build/world_mobs.png` 可见正前方的牛、左下的鸡、右下的猪——模型、贴图、亮度调色、深度遮挡均正常；未改动世界的对照组 `build/world_copy.png` 与改动前一致（无回归） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`、`python tools/golden/verify.py` 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 玩家实体 | `PlayerRenderer`（`mob/char.png` + 护甲层） | 不绘制 | 本地玩家第一人称应跳过；远端玩家待联机渲染卡 |
| 蜘蛛 | `SpiderRenderer` + `SpiderModel` | 跳过（`mob_render_info` 返回 `None`） | `SpiderModel` 尚未移植 |
| 剔除 | `shouldRender` + `Culler` + `noEntityRenderFrames` | 全量烘焙、不剔除 | 先打通可见性；剔除另卡（`level_cull` 已有纯逻辑） |
| 受伤 overlay | 第二遍半透明红 | 不绘制 | 需 `GL_EQUAL` 深度管线（RENDER-022 OPEN-Q-1） |
| 羊皮毛层 | `SheepRenderer::prepareArmor` 第二层 `sheep_fur.png` | 不绘制 | 需护甲层机制，另卡 |

## 8. 开放问题

- **OPEN-Q-1**：每帧新建模型 + 全量烘焙（无缓存）；实体多时可加每实体模型缓存；
- **OPEN-Q-2**：`mob_view` 的 `is_baby` 恒 false（`Mob` 未建 age 字段），与源 `isBaby()` 的差异待 base AI 卡补。
- **OPEN-Q-3**：诊断记录——把测试世界出生点当作玩家位置时相机落在地形内部，背面剔除导致整屏只剩天空；用 `level.dat` 的 `Player` tag 取真实玩家坐标后正常。后续截图脚本应始终读 `loaded_player_tag`。
