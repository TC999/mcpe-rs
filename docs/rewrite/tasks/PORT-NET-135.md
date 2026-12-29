---
id: PORT-NET-135
title: "ADR-002 阶段 4c 后续-18：客户端 LocalPlayer 动作包触发（UseItem face=255 / DropItem / SetHealth 摔伤 / SendInventory 死亡 / PlayerAction / ContainerClose）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/player.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/inventory_ui.rs
  - crates/mc-client/tests/multiplayer_loopback.rs
  - docs/rewrite/tasks/PORT-NET-135.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-134]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（用户剩余差异 2）

尚未在 Rust 客户端触发的动作包：`UseItem(face=255)`、`SendInventory`（die）、`DropItem`、
`SetHealth`（fall damage）、`PlayerAction(STOP_SLEEPING/RELEASE_USE_ITEM)`、`ContainerClose`。

## 1. 目标

1. `mc-world::Player::start_using_item(instance, duration, is_client_side)`（源 `Player.cpp:293-300`）：
   `use_item`/`use_item_duration` + 非客户端 `setSharedFlag(FLAG_USINGITEM)`；
2. `Game::use_item()`（源 `GameMode::useItem`，GameMode.cpp:114-130）：
   - 本地 `ItemInstance::use` 子集：`Food`/`BowlFood` → `is_hurt && !invulnerable` 时 `startUsingItem(32)`；
     `Bow` → `instabuild || hasResource(262)` 时 `startUsingItem(20*60*60)`；其余无状态；
   - `level.is_client_side` → `UseItemPacket { x/y/z = aim*32768, face: 255, item_id, item_data, entity_id }`；
   - `count <= 0` → `clearSlot(selected)`；
3. 右键入口（源 `Minecraft::handleBuildAction` :1002-1028）：命中方块先 `use_item_on()`（返回是否被吸收），
   未吸收（`mayUse`）→ `use_item()`；`use_item` 不因 `isUsingItem` 重复触发；
   `aim_direction` 每 tick 由 `camera().look_dir()` 更新（源 `GameRenderer::pick` `:679`）；
4. `Game::release_using_item()`（源 `GameMode::releaseUsingItem` :150-156）：
   `level.is_client_side` → `PlayerActionPacket(RELEASE_USE_ITEM,0,0,0,0,entityId)` → `player.release_using_item(is_client_side)`；
   触发：每 tick `tick_local_controls` 复刻 `Minecraft::handleMouseDown` :917-942（使用物品中优先：
   `!mouse_left && !keys_down('U')` → release；使用中不推进破坏/停止破坏）；
5. `DropItem`：
   - `Gui::tickItemDrop` 路径：`InventoryUi::tick` 返回被丢槽位（长按快捷栏槽 40 tick），`Game` 收到 →
     `drop_inventory_slot(slot,false)` + `random.pop` 音效；鼠标槽位取自 `InputEvent::CursorMoved`（`Game.cursor_x/y`）；
   - 源 WIN32 调试键 `O`（Minecraft.cpp:813-817）：丢弃槽 `MAX_SELECTION_SIZE..containerSize` 全部；
   - `local_drop(item, randomly)`（`LocalPlayer::drop` :445-458）：客户端 `DropItemPacket(entityId, drop_type=0, item)`；
     单机 `Player::drop`（生成 ItemEntity）；
6. `SetHealth`（fall damage）：
   - `tick_local_controls` 的 `ai_step` 前后记录 y，`check_local_fall_damage(ya)` 复刻
     `Entity::checkFallDamage`（Entity.cpp:541-564）：落地 `fall_distance>0` → 清零并触发；空中 `ya<0` → 累加；飞行时清零；
   - `local_cause_fall_damage(distance)`（`LocalPlayer::causeFallDamage` :460-471 + `Mob::causeFallDamage` :541-556）：
     `dmg=ceil(distance-3)`；`dmg>0`：客户端发 `SetHealthPacket(HEALTH_MODIFY_OFFSET + dmg)` → `Mob::cause_fall_damage`
     （音效 + `hurt(NULL,dmg)`；非客户端 level 真扣血）；
7. `SendInventory`（die）：`local_player_die()`（`LocalPlayer::die` :368-386）：客户端 `SendInventoryPacket(this,true)`
   （`num_items = containerSize - MAX_SELECTION_SIZE`；items = 背包槽 + 4 护甲）→ `inventory.dropAll(isClientSide)`
   （客户端只清空/单机真实掉落）→ 护甲逐件 drop（保留源 `!isArmorItem → return` 早退）→ `Player::die`；
   `tick_local_controls` 末尾 `health<=0` 首次触发（`local_player_dead` 防重发）；
8. `PlayerAction(STOP_SLEEPING)`：`Game::stop_sleeping(forceful, update_level_list, save_respawn_point)`
   （`LocalPlayer::stopSleepInBed` :488-497）→ 客户端发 `PlayerActionPacket(STOP_SLEEPING,0,0,0,0,entityId)` → `Player::stop_sleep_in_bed`；
9. `ContainerClose`：`Game::close_container(container_id)`（`LocalPlayer::closeContainer` :220-227）→
   `ContainerClosePacket { container_id }`；
10. `WorldMobLevel`（play.rs 内部）：`Level` 的 `MobLevel` 适配（`is_client_side` 透传 Level、`spawn_at_location` → Level::spawn_item、
    `play_sound` 收集后按玩家位置播放），供本地玩家 `Mob::cause_fall_damage` / `Player::die` 使用；
11. 测试：`multiplayer_loopback` 新增 `remote_game_sends_local_player_action_packets`（7 个动作包真实 UDP 验证）；
    `inventory_ui` 既有 unit 测试随 `tick` 返回值编译通过。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | UseItem(face=255) | 联机客户端选 Bow(261)，`instabuild=true`，`aim=(0,0,1)`，`use_item()` | 服务端收到 `UseItem{face=255, x=0,y=0,z=32768, item_id=261, entity_id=50}`；`use_item.id=261`、`duration=20*3600` | L1 |
| 2 | RELEASE_USE_ITEM | 使用中且左键未按/U 未按，tick | 服务端收到 `PlayerAction{action=5, zeros, entity_id=50}`；`use_item` 清空 | L1 |
| 3 | DropItem(O 键) | 主背包槽 9 放 (1,2)，`handle_key_pressed('O')` | 服务端收到 `DropItem{entity_id=50, drop_type=0, item=(1,2)}`；槽 9 清空 | L1 |
| 4 | SetHealth(fall) | `on_ground=true, fall_distance=6`，`check_local_fall_damage(0)` | 服务端收到 `SetHealth{health=-61}`（`-64+ceil(6-3)`）；`fall_distance=0` | L1 |
| 5 | SendInventory(die) | `health=0`，tick | 服务端收到 `SendInventory{entity_id=50, extra=1, num_items=containerSize-9, items=num_items+4}`；背包已清 | L1 |
| 6 | STOP_SLEEPING | `stop_sleeping(true,true,true)` | 服务端收到 `PlayerAction{action=6, entity_id=50}` | L1 |
| 7 | ContainerClose | `close_container(7)` | 服务端收到 `ContainerClose{container_id=7}` | L1 |

## 3. 源行为笔记

- `GameMode::useItem`（GameMode.cpp:114-130）：`item->use(level,player)` → 若 `level->isClientSide` 发 `UseItemPacket(item, entityId, aimDirection)`；
- `UseItemPacket(const ItemInstance*, int, const Vec3&)`（UseItemPacket.h:35-44）：`face=255`，x/y/z = `(int)(aim.x*32768)`；
- `Minecraft::handleBuildAction`（Minecraft.cpp:953-1031）：TILE 分支 `useItemOn` 成功 → `mayUse=false`；`mayUse && isInteract` 且 item 且 `!isUsingItem()` → `gameMode->useItem`；
- `Minecraft::handleMouseDown`（:917-942）：`isUsingItem()` → `!down && !Keyboard::isKeyDown(options.keyUse.key)` → `gameMode->releaseUsingItem(player)`，直接 return；
- `Options.cpp:63`：桌面默认 `keyUse = KEY_U`；`MouseBuildInput.h:15-30`：右键 held 每 10 tick 触发一次 BAI_BUILD|INTERACT；
- `GameMode::releaseUsingItem`（GameMode.cpp:150-156）：`level->isClientSide` 发 `PlayerActionPacket(RELEASE_USE_ITEM,0,0,0,0,player->entityId)` → `player->releaseUsingItem()`；
- `FoodItem::use`（FoodItem.h:48-53）：`!abilities.invulnerable && isHurt()` → `startUsingItem(*instance, EAT_DURATION=20*1.6)`；
- `BowItem::use`（BowItem.h:44-51）：`abilities.instabuild || hasResource(arrow)` → `startUsingItem(*instance, 20*60*60)`；
- `Player::startUsingItem`（Player.cpp:293-300）：`useItem=instance; useItemDuration=duration; if(!isClientSide) setSharedFlag(FLAG_USINGITEM,true)`；
- `Gui::tick`（Gui.cpp:221-232）：`!isCreativeMode()` → `tickItemDrop()`；`:447-471` 长按快捷栏槽 40 tick → `inventory->dropSlot(slot,false)` + `random.pop` 音效；
- `Minecraft.cpp:813-817`（WIN32 调试键 O）：`for i in MAX_SELECTION_SIZE..getContainerSize` → `dropSlot(i,false)`；
- `LocalPlayer::drop`（LocalPlayer.cpp:445-458）：客户端 `DropItemPacket(entityId, *item)` 后 delete item（不本地实体）；否则 `Player::drop`；
- `LocalPlayer::causeFallDamage`（:460-471）：`dmg=ceil(distance-3)`；`dmg>0 && isClientSide` → `SetHealthPacket(HEALTH_MODIFY_OFFSET + dmg)`；随后 `super::causeFallDamage`；
- `Mob::causeFallDamage`（Mob.cpp:541-556）：`dmg>0` → `level->playSound(this, dmg>4?fallbig:fallsmall, 0.75, 1)` → `hurt(NULL,dmg)` → 脚下 tile step 音；
- `Entity::checkFallDamage`（Entity.cpp:541-564）：`onGround && fallDistance>0` → mob 检查 fence fallOn → `causeFallDamage(fallDistance)`、清零；否则 `ya<0` → `fallDistance -= ya`；
- `Entity::move`（:290）末尾 `checkFallDamage(ya, onGround)`；`LocalPlayer::move` 飞行时 `fallDistance=0`（:233-236）；
- `LocalPlayer::die`（:368-386）：`isClientSide` → `SendInventoryPacket(this, true)`；`inventory->dropAll(isClientSide)`；护甲循环 `!isArmorItem → return`，`drop(new ItemInstance(*item), true)` + `setArmor(i,NULL)`；`super::die`；
- `SendInventoryPacket(Player*, bool)`（SendInventoryPacket.h:13-28）：`numItems` = `MAX_SELECTION_SIZE..getContainerSize()` 计数，items = 这些槽 + 4 护甲；`extra = ExtraDrop`；
- `LocalPlayer::stopSleepInBed`（:488-497）：`isClientSide` → `PlayerActionPacket(STOP_SLEEPING,0,0,0,0,entityId)` → `setScreen(NULL)` → `super::stopSleepInBed`；
- `LocalPlayer::closeContainer`（:220-227）：`isClientSide` → `ContainerClosePacket(containerMenu->containerId)` → `super::closeContainer()` → `setScreen(NULL)`；
- `Player::startSleepInBed`（Player.cpp:75-133）/ `BedTile::use`（BedTile.cpp:19+）/ `InBedScreen::buttonClicked`（InBedScreen.cpp:40-45）/ `ClientSideNetworkHandler::handle(ContainerOpenPacket*)`（:820-839）：窗口侧触发点未移植（见差异）。

## 4. 映射设计

- `crates/mc-world/src/entity/player.rs`：新增 `Player::start_using_item`；
- `crates/mc-client/src/play.rs`：`Game.cursor_x/y`、`local_player_dead`；`WorldMobLevel`；`item_use_local`、`use_item`、`release_using_item`、`stop_sleeping`、`close_container`、`local_drop`、`drop_inventory_slot`、`clear_inventory_slot_only`、`local_player_die`、`flush_mob_sounds`、`check_local_player_death`、`check_local_fall_damage`、`local_cause_fall_damage`；`use_item_on -> bool`；tick/tick_remote 更新 `aim_direction`；`tick_local_controls` 接入摔伤、使用物品释放、长按丢弃、死亡检测；`handle_input` 接 `CursorMoved` 与右键 useItem 回退；`handle_key_pressed` 接 WIN32 `O` 丢弃；
- `crates/mc-client/src/inventory_ui.rs`：`tick` 返回 `Option<i32>`（丢弃槽位）；
- `crates/mc-client/tests/multiplayer_loopback.rs`：ServerState 记录 5 类动作包 + 新测试 `remote_game_sends_local_player_action_packets`；
- 差异登记：
  1. `use_item` 的本地物品行为只移植 Food/BowlFood/Bow 的 `startUsingItem`；其它物品 `Item::use`（水桶等）、`completeUsingItem/useTimeDepleted`、进食粒子/音效、弓释放箭行为（`releaseUsing`）未移植（物品使用系统既有差异）；
  2. 右键只在按下时 `useItemOn`/`useItem`（源 `MouseBuildInput` 右键按住每 10 tick 重触发；因 `isUsingItem` 提前返回，实际使用触发等价的差异仅限右键持续交互）；
  3. `RELEASE_USE_ITEM` 的按键条件取源桌面默认 `keyUse='U'`；源同一 tick `handleMouseDown` 的 down 还包含 touch build；Rust 仅 `mouse_left`（桌面路径）；
  4. 长按快捷栏丢弃使用 `CursorMoved` 的物理坐标（源 `Mouse::getX/Y`）；游戏内光标被隐藏/限制，实际可操作性受平台限制；
  5. WIN32 `O` 键源同时翻转 `options.ambientOcclusion` 并 `levelRenderer->allChanged()`；Rust 只做丢弃部分（options/环境光遮蔽未移植）；
  6. 摔伤：`Entity::move -> checkFallDamage` 在 Rust 世界层 `travel` 仍未接（mobs 仍无摔伤）；本卡只对本地玩家在 `Game` 层复刻（LocalPlayer 的 SetHealth 动作）；
  7. 摔伤音效：`WorldMobLevel::play_sound` 收集后以 volume=1/pitch=1 播放（源 0.75/1）；`Mob::causeFallDamage` 的脚下 tile step 音未接（Rust `play_sound` 仅名字）；
  8. 死亡检测放在每 tick 末尾（源 virtual `dying` 在 hurt 内即时调用）；`health<=0` 首次触发；
  9. `SendInventory` 的 `numItems = containerSize - MAX_SELECTION_SIZE`（默认背包 setupDefault 使 Rust 容器扩到 72 → 63；与源 `getContainerSize()` 实现一致）；
  10. `STOP_SLEEPING` 与 `ContainerClose` 的客户端动作/包已实现并验证，但窗口触发点（InBedScreen + BedTile::use/startSleepInBed；容器界面 + ContainerOpen→openContainer）未移植 → 触发链路仍不完整（依赖未移植子系统；后续卡）；
  11. 死亡后 `setScreen(new DeathScreen())` / 重生未接（窗口 UI 差异）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] UseItem(face=255) 触发（右键回退 + aimDirection + 弓/食物 startUsingItem 子集）；
- [x] RELEASE_USE_ITEM 触发（handleMouseDown 语义 + 使用中跳过破坏）；
- [x] DropItem（长按快捷栏 + WIN32 O 键）触发与源一致；
- [x] SetHealth（摔伤）客户端动作与源一致（本地玩家）；
- [x] SendInventory（die）触发与源一致；
- [x] PlayerAction(STOP_SLEEPING)/ContainerClose 客户端动作层与源一致（窗口触发点待子系统，见差异 10）；
- [x] 真实 UDP loopback 测试覆盖 7 个动作包；`cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client -p mc-world`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-18：客户端 LocalPlayer 动作包触发 |
| 实现 | `mc-world::Player::start_using_item`；`play.rs`：use_item/release_using_item/stop_sleeping/close_container/local_drop/drop_inventory_slot/local_player_die/check_local_fall_damage + 输入/输出接线（右键回退、U 键释放、CursorMoved、O 键丢弃、长按丢弃、摔伤/死亡检测）；`inventory_ui::tick -> Option<i32>`；`WorldMobLevel` |
| 测试 | `mc-client --lib` **74/74**；`multiplayer_loopback` **13/13**（+1 `remote_game_sends_local_player_action_packets` 覆盖 7 个动作包）；`cargo test -j 2 -p mc-client -p mc-world` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 后续 | 用户剩余差异 3~5（世界/存档、事件与实体、渲染细节）；差异 10 的两个窗口触发点 |
