---
id: PORT-CLIENT-126
title: "S1 选世界屏（SelectWorldScreen/SimpleChooseLevelScreen/ConfirmScreen 窗口层）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/window_ui.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/world_storage.rs
  - crates/mc-client/src/textures.rs
  - crates/mc-client/build.rs
depends_on: [PORT-CLIENT-023, PORT-CLIENT-024, PORT-CLIENT-026, PORT-CLIENT-027, PORT-CLIENT-125]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

闭合 S1「Windows 单人可玩」链路里 PORT-CLIENT-125 登记的差异：Start Game 不再近似直达
Building terrain，而是进入**选世界屏**（源 `screenChooser.setScreen(SCREEN_SELECTWORLD)`），
并可浏览存档、Create new（WIN32 的 `SimpleChooseLevelScreen`）、Delete（`DeleteWorldScreen`）、
Back。

## 2. 行为规格

### 2.1 选世界屏（SelectWorldScreen.cpp:227-486）

- `init`：`worldsList = new WorldSelectionList(minecraft, width, height)`；
  `loadLevelSource()` 扫描存档根 `<external>/games/com.mojang/minecraftWorlds`（`ExternalFileLevelStorageSource.cpp:24-38`），
  `getLevelList` 按 `lastPlayed` 降序（`LevelStorageSource.h:21-23` 的 `operator<`），并过滤 `TempLevelId`
  （`LevelStorageSource.cpp:3` = `_LastJoinedServer`）；`worldsList->commit()` 生成行描述。
- 三个按钮顺序 Delete(1) / Create new(2) / Back(3)，`setupPositions`（:401-417）：`yBase = height - 28`、宽 84、
  `delete.x = width/2 - 4 - 84 - 42`、`create.x = width/2 - 42`、`back.x = width/2 + 4 + 84 - 42`。
- `WorldSelectionList`（:25-133、:142-222）：`RolledSelectionListH(width, height, 0, width, 26, height-32, 120)`；
  `commit` 每行 4 条描述 = name / `getDateString(lastPlayed)`（win32：`<s> s (UTC)`）/ id / `gameTypeToString(gameType)`；
  预览图恒为 `gui/default_world.png`（纹理加载被禁用，:116-122）。
- `render`（:419-447）：`renderBackground()` → 列表（`gui/background.png` 0x202020 平铺 + 行 + 选中框 0x808080 /
  `componentSelected` 时 0x7F89BF + 0x000000 内框 + 四行文字 + 预览图 64×48）→ `Screen::render` 按钮 →
  `drawCenteredString("Select world", width/2, 8, 0xffffffff)`。
- `tick`（:295-381）：`worldsList->tick()` → `hasPickedLevel` → `selectLevel` + Progress；末尾
  `bDelete.active = isIndexValid(selectedItem)`。
- `buttonClicked`（:244-274）：Create → `_state = CREATEWORLD`；Delete → `DeleteWorldScreen`；Back →
  `cancelLocateMultiplayer()` + StartMenu；`keyPressed`（:476-486）在 `bWorldView.selected` 时左右键步进。

### 2.2 新建（WIN32 分支：SimpleChooseLevelScreen.cpp）

- `SelectWorldScreen::tick` 的 `#elif defined(WIN32)`：`getUniqueLevelName("perf")` →
  `setScreen(new SimpleChooseLevelScreen(name))`。
- `SimpleChooseLevelScreen`：Creative(1) / Survival(2) / Back(3)，宽 120，
  `creative.y = height/3 - 40`、`survival.y = 2*height/3 - 40`、`back.y = height - 40`；渲染泥土背景 + 两行说明文本；
  选择后 `getUniqueLevelName(levelName)`、`LevelSettings(getEpochTimeS(), gameType)`、`selectLevel(levelId, levelId, settings)`、
  `hostMultiplayer()`、`ProgressScreen`。

### 2.3 删除确认（DeleteWorldScreen + ConfirmScreen.cpp）

- 标题两行：`Are you sure you want to delete this world?` / `'<name>' will be lost forever!`；
  按钮 Delete(0) / Cancel(1)，宽 120 高 24，`y = height/6 + 72`，`x = width/2 ± (120+4)`。
- `postResult(true)` → `storageSource->deleteLevel(id)` → `setScreen(SCREEN_SELECTWORLD)`；
  `postResult(false)`/ESC → 同样回 SelectWorld。

## 3. 源行为笔记

- 存档根 = `externalStoragePath + "/games/com.mojang" + "/minecraftWorlds"`；win32 `externalStoragePath = "."`
  （`main_win32.h:273`），Rust 侧取可执行文件同目录（`build.rs` 已把 assets 复制到 exe 同目录的既有约定）。
- `LevelSummary`（`LevelStorageSource.h:13-24`）字段：id / name / lastPlayed / gameType / sizeOnDisk；
  本实现新增 `world_storage::WorldSummary` 承载扫描结果，逻辑层 `select_world::LevelSummary` 保持不变（PORT-CLIENT-023 对拍不受影响）。
- `SelectWorldScreen::render` 的 `_mouseHasBeenUp` 首帧防误触（:393、:429-434）：Rust 侧窗口层每帧传入正确鼠标状态，
  以 `ScreenBase.mouse_left` 为准（见差异）。

## 4. 映射设计

- `world_storage::list_worlds(root)` / `WorldSummary` / `delete_world(dir)` / `TEMP_LEVEL_ID`：扫描、过滤与删除目录；
  `default_worlds_root()` 给窗口默认根。
- `WindowApp`：新增 `worlds_root`、`pending_world: Option<(String, bool)>`；
  `open_select_world()` 扫描并建 `WindowScreen::SelectWorld`。
- `ScreenAction` 扩展：`OpenSelectWorld` / `LoadWorld{dir}` / `OpenCreateWorld{level_id}` / `CreateWorld{level_id, game_type}` /
  `OpenDeleteWorld{dir,name}` / `ConfirmDeleteWorld{dir}` / `ReloadSelectWorld`。
- `window_ui` 新增 `SelectWorldUi`（组合 `SelectWorldScreen` 逻辑层 + `WorldList` + `ScreenBase`）、
  `ChooseModeUi`（SimpleChooseLevelScreen）、`ConfirmUi` + `ConfirmParent`（ConfirmScreen/DeleteWorldScreen）；
  `WindowScreen` 增加 `SelectWorld` / `ChooseMode` / `Confirm` 三个变体。
- `Game` 新增 `level_name: String`（源 `LevelData::levelName`）；`save_world` 增加 `level_name` 参数，`load_world` 读回。
- `textures` 新增 `name::DEFAULT_WORLD = "gui/default_world.png"`，`build.rs` 复制清单加入 `images/gui/default_world.png`。
- `Game::apply_level_settings(level_name, creative)`：源 `Minecraft::selectLevel`（:265）`setIsCreativeMode`
  → `gameMode->initAbilities(player->abilities)`（:1496-1497）。名称 + `game_mode.creative` +
  `level.spawn_mobs`（`LevelData(const LevelSettings&, levelName)` :41 `spawnMobs = gameType == Survival`）
  + abilities 一并落地；`LevelPrepare` 完成后由窗口层调用。
- `ChooseModeUi.has_chosen`：源 `SimpleChooseLevelScreen::hasChosen`（:14、:74-75、:90）防重入；
  `bBack` 判断在其之前（:70-73），故选中后仍可返回。
- 无 unsafe；无新依赖。

## 5. 验收标准

- [x] Start Game 进入选世界屏（不再是 Building terrain 近似）
- [x] 选世界屏列表/按钮布局与源 `setupPositions` 一致，标题 + 列表背景/行/选中框/预览图渲染
- [x] Create new → SimpleChooseLevelScreen → 新建世界（epoch 种子 + gameType）→ Building terrain
- [x] 选择模式选中后 `hasChosen` 挡住重复点击（`bBack` 仍可返回）
- [x] 新建世界落地 `LevelSettings`：名称 / `game_mode.creative` / `spawnMobs` / `abilities`（`Game::apply_level_settings`）
- [x] Delete → 确认屏 → 删除目录并回到选世界屏；Cancel/ESC 返回
- [x] 选中已有世界 → 加载存档并进入世界（`Game::load_world`）
- [x] 存档扫描按 `lastPlayed` 降序、过滤 `_LastJoinedServer`、跳过无 `level.dat` 的目录
- [x] 单元测试：布局/动作/行描述/渲染批次/删除确认/选择模式/扫描排序/删除目录；启动链路测试更新
- [x] fmt / clippy -D warnings / workspace test / verify.py 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 桌面 `bWorldView` | 世界预览按钮（TAB 切换 + 点击中间项进入预览） | 未实现（选中即 `selectLevel`）；列表左/右键步进沿用逻辑层 `key_pressed` 但 `world_view.selected` 恒 false | 桌面 TAB 焦点体系未移植（PORT-CLIENT-023 既有登记） |
| `_mouseHasBeenUp` | 进入屏首帧若鼠标仍按下，跳过列表鼠标处理 | 恒处理每帧鼠标 | 窗口层进入该屏由上一屏按钮释放触发，不存在按住进入的场景 |
| Create new 输入框 | 非 WIN32 平台弹平台输入框（名字/种子/模式） | 走 WIN32 分支 `SimpleChooseLevelScreen`（Creative/Survival/Back） | 本工程目标平台为 Windows（`main_win32`）；源 WIN32 即此路径 |
| 新建世界存档目录名 | `getUniqueLevelName("perf")` | 同源（`unique_level_name("perf")`） | —— |
| `sizeOnDisk` | 列表 `LevelSummary.sizeOnDisk` | 未在窗口层使用（只扫描/展示 name/date/id/gameType） | 源列表 UI 不显示大小 |
| `world_storage::list_worlds` 的 `lastPlayed` | 源 `level.dat` 的 `LastPlayed`（Long） | `LevelData.last_played: i32`（源同为 int 截断） | 与 PORT-WORLD-038 既有表示一致 |
| `WorldSelectionList::stepLeft/stepRight` | 由 `bWorldView.selected` 键控 | 模型已有（`WorldList::step`），窗口层未绑定键盘焦点 | 同 `bWorldView` |
| 加载已有世界 | `selectLevel`（ProgressScreen → 后台 load） | 同步 `Game::load_world` 后直接进入世界（无 Progress 帧） | 存档加载为本地同步读取，不引入线程；UI 结果一致 |
| 删除确认屏背景 | `ConfirmScreen::render` 的 `renderBackground()`（无世界→泥土） | 同（泥土 0x404040 平铺） | —— |
| 确认屏 ESC | `ConfirmScreen::handleBackEvent(isDown=false)` → `postResult(false)` | ESC 直接返回 `ReloadSelectWorld` | 桌面窗口无独立返回键事件，ESC 等价 |
| 世界根目录 | `externalStoragePath`（win32 = "."）+ `games/com.mojang/minecraftWorlds` | 可执行文件同目录下同名路径 | 与 `assets` 复制到 exe 同目录的既有约定一致；`--world` 单目录模式保持不变 |
| `read_level_data` v1 存档 | 支持 `v1_read` BitStream | 未支持（既有差异，PORT-WORLD-038） | 既有登记 |
| 删除 `worldsList` 的选中项 | `deleteLevel` 后重建 SelectWorld 屏 | 删除目录后重建 `SelectWorldUi`（重新扫描） | 等价 |
| 标题文本颜色 | `0xffffffff` / ConfirmScreen `0xffffff` | 同（`0x00ff_ffff` / `0xffff_ffff` 按既有 font 通道约定） | 既有窗口层颜色约定 |
| `renderGameBehind` | 默认 true（`Screen.cpp:236`） | SelectWorld/ChooseMode/Confirm 返回 false | 这些屏在 `level == NULL` 时打开，源不会渲染世界；窗口层统一按 `renders_world_behind` 判定，行为等价 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 单元 | `cargo test -p mc-client --lib` **114/114**（含本卡 9 项新测试） |
| 全量 | `cargo test --workspace` 全绿 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`python tools/golden/verify.py`（files=203）全绿 |
| 存档扫描单测 | `list_worlds` 读 `level.dat`、按 `lastPlayed` 降序、跳过空目录；`delete_world` 删除目录 |
| 关键实现 | `window_ui.rs` 的 `SelectWorldUi`/`ChooseModeUi`/`ConfirmUi`、`play_window.rs` 的动作分发、`world_storage.rs` 扫描 |
| 已知未覆盖 | 桌面 `bWorldView` 预览/TAB 焦点、非 WIN32 输入框路径、实机截图（headless 环境） |