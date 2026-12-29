---
id: PORT-CLIENT-133
title: 玩家渲染接入（PlayerRenderer：char.png + 护甲层 + 第一人称跳过）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_batch.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/tests/entity_batch.rs
  - docs/rewrite/tasks/PORT-CLIENT-133.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/PlayerRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/PlayerRenderer.h
  - cpp/handheld/src/world/entity/player/Player.cpp
  - cpp/handheld/src/world/entity/player/Player.h
depends_on: [PORT-CLIENT-127, PORT-CLIENT-128, PORT-CLIENT-130]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-133 · 玩家渲染接入

## 1. 目标

把 `level.entities` 中的玩家（本地 + 其他玩家）接入实体批次：
`HumanoidModel` + `mob/char.png`（源 `Player.cpp:45` `entityRendererId = ER_PLAYER_RENDERER`、`:63` `textureName = "mob/char.png"`），
并实现 `PlayerRenderer::prepareArmor` 的四层护甲；第一人称本地玩家跳过（源 `LevelRenderer::renderEntities` 的 `!thirdPerson && isPlayer`）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 玩家主体：`HumanoidModel` + `mob/char.png` + `renderer_id=16` | ✅ |
| 第一人称本地玩家跳过（`level_cull::select_render_entities` 已有） | ✅ |
| 护甲层：`armorFilenames[10]` + `HumanoidModel(1.0/0.5)` + `visible` 按槽位 + 10 张 `armor/*.png` 纹理注册 | ✅ |
| 受伤/死亡 overlay（`bake_overlay`，含护甲层） | ✅ |
| 睡床位置/旋转（`setupPosition`/`setupRotations` 覆写；Rust Player 无 `bedOffsetX/Z`、`getSleepRotation`） | ❌ 差异登记 |
| 名牌 `renderNameTag`（依赖 Font 渲染） | ❌ 差异登记 |
| 手持物 `additionalRendering`（需 ItemInHandRenderer 3D） | ❌ 差异登记 |

## 3. 行为规格（Spec）

    build_player_batches(level, a, cam_pos, third_person):
      for (i, player) in level.entities.iter().enumerate():
        view = player_view(player, level)   # is_player=true, renderer_id=16,
                                            # x/y/z/x_old.../hurt_time/death_time/brightness
        if !third_person && i == local_player_index: skip   # 第一人称跳过
        verts = Dispatcher::bake(view, a, humanoid=true, HumanoidModel::new())
        push_batch(mob/char.png, verts, false)
        for layer in 0..4:
          armor_item = player.get_armor(layer)
          if !is_armor_item(armor_item): continue
          fn_index = modelIndex*2 + (layer==2 ? 1 : 0)
          armor = HumanoidModel::new(1.0 or 0.5 for layer 2)
          armor.head.visible = layer==0
          armor.body.visible = layer==1 || layer==2
          armor.arm0/arm1.visible = layer==1
          armor.leg0/leg1.visible = layer==2 || layer==3
          verts = Dispatcher::bake(view, a, humanoid=true, armor)
          push_batch(armorFilenames[fn_index], verts, false)

**易错点**：
- 源 `PlayerRenderer::prepareArmor` 的 `fnIndex = modelIndex + modelIndex + (layer == 2 ? 1 : 0)`；
- `armorParts2` 是 `HumanoidModel(0.5f)`（layer 2 = 身体/腿部外层），`armorParts1` 是 `HumanoidModel(1.0f)`；
- 源 `armor->head.visible = layer == 0` 等是**直接改** `HumanoidModel` 部件的 `visible`（`ModelPart.visible`），
  `ModelPart::compile` 与 `render_traced_id` 都检查 `visible`（`model.rs:399`）；
- `HumanoidModel::new(g, 0.0)`：`g=1.0`/`0.5` 是外扩量（源 `HumanoidModel(1.0f)` 默认 `yOffset=0`）；
- `level.entities` 是 `Vec<Player>`，本地玩家下标 = `PlayApp::player_index`；
- 护甲槽顺序：0 头盔 / 1 胸甲 / 2 护腿 / 3 靴子（源 `player->getArmor(layer)`）；
- `is_armor_item` 用 `ItemInstance::is_armor_item(Some(&inst))`（Rust 已有）。

## 4. 映射设计

- `entity_batch.rs`：新增 `player_view` + `armor_texture` + `build_player_batches`；
- `play.rs::entity_batches`：mob 批次后、special 之前插入玩家批次（源 `LevelRenderer::renderEntities` 统一按 `entityRendererId` 排序；
  本卡先玩家在 mob 之后——差异登记）；
- 无新依赖/unsafe。

## 5. 验收标准

1. 玩家实体产出 `mob/char.png` 批次（HumanoidModel：6 部件 × 36 = 216 顶点）；
2. 第一人称本地玩家被跳过（批次为空）；`third_person=true` 时产出；
3. 戴头盔时产出 `armor/<material>_1.png` 且顶点 = head 36；戴胸甲/护腿时 `armor/<material>_2.png` 且 `armorParts2` 的 body+leg 部件；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-client/tests/entity_batch.rs` **19/19**（新增 4 项）：玩家批次 `mob/char.png` 216 顶点；第一人称本地玩家跳过；第三人称产出；戴铁头盔产出 `armor/*_1.png` 批次；另 `textures::tests::default_textures_cover_all_source_names` 32 张（新增 10 张护甲贴图） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（269 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 睡床偏移/旋转 | `setupPosition`/`setupRotations` 覆写 | 不建模 | Rust Player 无 `bedOffsetX/Z`、`getSleepRotation` |
| 名牌 `renderNameTag` | 玩家名显示 | 不画 | 需 3D 字体渲染（当前 HUD 正交） |
| `additionalRendering` 手持物 | `ItemInHandRenderer` | 不画 | 物品/方块手持 3D 未移植 |
| 玩家批次顺序 | 与 mob 统一按 `rendererId` 排序 | 玩家批次在 mob 之后 | 简化；差异登记 |
| `armorParts1`/`armorParts2` 复用 | 源每个 `PlayerRenderer` 持有 | 每次构建新建（等价） | 无状态差异 |

## 8. 开放问题

- **OPEN-Q-1**：`HumanoidModel::new(g, y_offset)` 的 `g` 参数在外扩量上是否与源 `HumanoidModel(1.0f)` 一致（`add_box_g` 的 g 外扩），已按 `new(g, 0.0)` 传。
- **OPEN-Q-2**：`Player::getArmor(layer)` 在 Rust 是 `get_armor(slot)`；槽位含义 0/1/2/3 = 头/胸/腿/脚。
