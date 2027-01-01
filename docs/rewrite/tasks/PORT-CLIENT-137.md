---
id: PORT-CLIENT-137
title: 单机箱子屏接入（槽位快照 / 物品与数量渲染 / 点击搬移写回）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/window_ui.rs
  - crates/mc-client/src/play_window.rs
  - docs/rewrite/tasks/PORT-CLIENT-137.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/ChestScreen.cpp
  - cpp/handheld/src/client/gui/screens/ChestScreen.h
  - cpp/handheld/src/client/gui/components/InventoryPane.cpp
  - cpp/handheld/src/world/level/tile/tileEntity/ChestTileEntity.cpp
depends_on: [PORT-NET-137, PORT-CLIENT-034]
equivalence: L1
estimate: 1d
---

# PORT-CLIENT-137 · 单机箱子屏接入

## 1. 目标

单机存档打开箱子后，窗口容器屏目前只有泥土背景 + 标题（PORT-NET-137 最小实现）。
本卡接入源的箱子屏核心交互：显示背包/箱子两面板的槽位与物品、点击把整组物品在两侧之间搬运，
并把结果写回 `ChestTileEntity`（随存档保存）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 打开箱子记录 `container_pos`（单机） | ✅ |
| 快照：箱子 27 槽 + 背包 36 槽（源 `getItems(inventoryPane)` 槽 9..45） | ✅ |
| 渲染：两面板标题（Inventory / Chest）、32px 槽位背景、物品图标、数量文本 | ✅ |
| 点击左键槽位：整组搬运（源 `handleAddItem` percent=100）到另一侧，剩余留源槽 | ✅ |
| 搬运后写回容器并 `tile_entity_changed`（保存脏标记） | ✅ |
| 关闭容器清 `container_pos` | ✅ |
| 工作台/熔炉/切石机界面内容 | ❌ 仍为标题（后续卡） |
| 长按比例取物 / 飞行物品动画 / 滚动条 / 裁剪 / 九宫格边框 | ❌ 差异登记 |
| 联机容器（`pos=None`） | ❌ 保持最小界面（容器内容未入 Game） |

## 3. 行为规格（Spec）

    ChestScreen::setupPane（ChestScreen.cpp:413-458）:
      inventory 面板 = setup_layout().inventory_pane（左，列数 = pane.w/32）
      chest 面板     = setup_layout().chest_pane（右，x += width/2）
      getItems(inventoryPane) = 背包槽 9..container_size（36 项）
      getItems(chestPane)     = 箱子槽 0..chest.getContainerSize（27 项）
    槽位渲染（InventoryPane.cpp:74-140）:
      gui.png blit(200,46,16,16) → 32x32；物品图标 gui_blocks 16x16 at (+8,+8)；数量 renderSlotText
    handleAddItem（ChestScreen.cpp:307-378）:
      wanted = item.count * percent / 100；percent=100（整组）；to.add(&mut taken)；
      added = taken.count != wanted；源槽 count -= moved；<=0 clearSlot

**易错点**：
- 背包面板槽位 = 库存槽 9 + itemIndex（`getNumLinkedSlots`），不是快捷栏 0..9；
- 源面板是滚动网格；本实现只按 `pane.w / 32` 列铺格并跳过超出面板高度的槽（差异登记）；
- `container_click` 需同时访问 Level 的容器与玩家背包：先取源物品 → 目标 `add` → 写回源槽，最后 `tile_entity_changed`。

## 4. 映射设计

- `play.rs`：`ContainerOpenRequest.pos: Option<(i32,i32,i32)>`、`Game.container_pos`、
  `container_snapshot()`、`container_click(side, index)`；`close_container` 清 pos；
- `window_ui.rs`：`ContainerUi` 持有两面板物品快照，`set_items/render/slot_at/mouse_button`，
  `ScreenAction::ContainerSlot { side, index }`；
- `play_window.rs`：每帧把 `Game::container_snapshot()` 灌入屏，`ContainerSlot` 动作转 `container_click`；
- 无新依赖、无 unsafe。

## 5. 验收标准

1. 单机放箱子并右键：快照为箱子 27 槽 + 背包 36 槽；
2. 点击背包槽：整组物品进箱子（合并/空槽），背包槽清空；点击箱子槽：整组物品回背包；
3. 搬运后箱子槽位数据写回 `ChestTileEntity` 且区块 `unsaved`；
4. 关闭容器后 `container_pos` 为空、快照返回 None；
5. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `cargo test -p mc-client --lib` 119/119（新增 2 项：`play::remote_mesh_tests::singleplayer_chest_click_moves_items_between_sides`（开箱 → 快照 27/36 → 背包→箱子→背包整组搬运 → 写回 ChestTileEntity → 关闭清快照）、`window_ui::tests::container_slot_hit_test_and_item_render`（槽位命中/ContainerSlot 动作/四类纹理批次）） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（exit 0 全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 长按比例取物 | 按住 200ms 起按时间比例取物 | 点击即整组搬运 | 触摸长按状态机未移植 |
| 物品飞行动画 | FlyingItem 动画 | 无 | 触摸动画依赖帧时间轴 |
| 面板滚动/裁剪 | InventoryPane 滚动条 + Scissor | 按列铺格、跳过超界槽 | 无 Scissor 支持 |
| 槽位九宫格 | spritesheet 9-patch 边框 | gui.png 16x16 拉伸 | spritesheet 未入纹理表 |
| 联机容器内容 | 服务器 ContainerSetSlot 同步 | 最小界面 | 容器数据未接入 Game |

## 8. 开放问题

- 无。
