---
id: PORT-NET-134
title: "ADR-002 阶段 4c 后续-17：窗口屏幕栈与 JoinGameScreen 窗口 UI（渲染 / 按钮 / 列表滚动 / 服务器发现接线）"
status: review
owner: ai
owned_paths:
  - crates/mc-platform/src/window.rs
  - crates/mc-render/src/gpu/mod.rs
  - crates/mc-client/src/window_ui.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/textures.rs
  - crates/mc-client/src/selection_list.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/src/main.rs
  - docs/rewrite/tasks/PORT-NET-134.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-133]
equivalence: L1
estimate: 1d
---

## 0. 范围（PORT-NET-120 §4 差异 1/4/5 · 用户剩余差异 1）

窗口应用目前没有屏幕栈（只有 headless 模型）：`JoinGameScreen` 的 UI 渲染、按钮操作、列表滚动未接入窗口；
`StartMenuScreen` / `ProgressScreen` 也没有窗口呈现。本卡把窗口应用的屏幕栈建立起来，并完成桌面版
`JoinGameScreen` 的渲染/按钮/滚动/服务器发现接线。

## 1. 目标

1. `mc-platform::window`：
   - `InputEvent::CursorMoved { x, y }`（物理像素；源 `Mouse::getX/Y`）；
   - `PlatformApp::wants_cursor_visible()/wants_cursor_grab()`（默认 false/true）→ `WindowRunner` 按需释放/抓取光标
     （源 `Minecraft::releaseMouse` / `grabMouse`；`setScreen` 释放、`setScreen(NULL)` 抓取）；
2. `mc-render::gpu`：采样器 `address_mode_u/v = Repeat`（源 `Textures::assignTexture` 默认 `GL_REPEAT`，`Textures.cpp:99-105`）；
3. `mc-client::textures`：新增 `gui/title.png`（`TITLE`）与 1x1 白纹理（`WHITE`，源 `glDisable(GL_TEXTURE_2D)` 纯色填充的等价物）；
   `play::texture_name_static` 登记；
4. `mc-client::selection_list`：新增 `dirt_background_quad`（源 `renderDirtBackground`）与 `hole_background_quads`（源 `renderHoleBackground`）；
5. 新模块 `mc-client::window_ui`（无 GPU 依赖）：
   - `ScreenBase`：GUI/物理尺寸、按钮、`clicked_button`、`xm/ym`、`mouse_left`、`to_gui_coordinate`、
     `mouse_clicked/mouse_released`（源 `Screen::mouseClicked/mouseReleased`）、`resize`；
   - `UiPainter`：按纹理分组的 `HudBatch`（最后同类合并保序）、纯色填充（白纹理）、泥土平铺、标题 quad、字体阴影文本、按钮（`Button::render_bg/render_face`）；
   - `JoinGameUi`：`JoinGameScreen` 模型 + `SelectionList` + `ServerDiscovery`；`new` 执行源 `init()`
     （`clearServerList`、`SelectionList::new(width,height,24,height-30,28)`、bJoin/bBack）+ `setupPositions`
     （y=height-26、宽 120、`bJoin.x=width/2-4-120`、`bBack.x=width/2+4`）；`tick` 执行发现/模型/按钮 active；
     `frame` 执行源列表 `render` 内的 `handle_mouse` 滚动/选中状态机；`render` 按源顺序：
     `renderBackground`（泥土）→ 列表（`renderDirtBackground`、可见行、选中行、名称/地址文本、`renderHoleBackground`、上下渐隐）
     → 按钮 → 状态文本（`Scanning for WiFi Games...` / `WiFi is disabled`）+ spinner（`((int)(5.5f*getTimeS())%4)`）；
   - `StartMenuUi`：`StartMenu` 模型 + 窗口呈现（背景、`title.png` 标题、版本 `v0.6.1 alpha`、版权字节串、host/join/options 按钮）
     与 `button_clicked` 映射；
   - `ProgressUi`：源 `ProgressScreen`（泥土背景、进度条灰/绿、`Generating world`、状态 `progressMessages[statusId]`、Locating server spinner）；
   - `WindowScreen`：`StartMenu / JoinGame / Progress`，事件分派（鼠标移动/按键/ESC）到具体屏幕；`ScreenAction` 枚举；
6. `mc-client::play_window`：
   - `WindowApp` 持有 `screen: Option<WindowScreen>`、GUID/用户名、`now_ms` 基准、光标位置；
   - 屏幕存在时鼠标/键盘由屏幕消费（游戏不接收），光标显示且释放抓取；`--join` 入口从 `JoinGameScreen` 启动；
   - 动作：Join → `ServerDiscovery::join` → 替换为联机 `PlayApp` + `Progress` 屏；Back → `cancel` + StartMenu；
     StartMenu Join → `locate` + JoinGame；ESC → `setScreen(NULL)`（level 未生成 → StartMenu）；
   - StartGame 到达（remote synced）→ 关闭 Progress 屏（源 `ProgressScreen::render` 的 `isLevelGenerated()` → `setScreen(NULL)`）；
   - 屏幕覆盖期间不渲染 3D 世界/HUD（源 level == NULL 的 else 分支）；屏幕顶点与 HUD 同管线（正交 GUI 坐标）；
   - `run_session`（`--connect`）显示 Progress 屏直到 StartGame；
7. `main.rs`：`--join [--name] [--guid]` 窗口入口；
8. 测试：`window_ui` 9 项（布局/刷新/Join/Back/拖拽滚动与上限/批次纹理与文字/StartMenu/Progress/spinner/坐标换算/ESC）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | JoinGame 布局 | 物理 1024x640 → GUI 341x213 | 按钮 bJoin(2) x=46,y=187,w=120,h=24；bBack(3) x=174,y=187；列表 y0=24,y1=183,itemHeight=28 | L1 |
| 2 | 列表刷新 | 发现 2 台服务器后 tick | `copied_server_list` 2 项；`list.num_items==2`；未选中时 bJoin inactive | L1 |
| 3 | 选择启用 Join | `select_item(1)` 后 tick | `join_active`、bJoin active | L1 |
| 4 | Join 点击 | 选中后点击 bJoin | 返回 `JoinServer(A)`；join/back 按钮立即 inactive | L1 |
| 5 | Back 点击 | 点击 bBack | 返回 `BackToStartMenu` | L1 |
| 6 | 列表滚动 | 首次释放后按住 y=100 → y=40 拖拽，重复 2 轮 | `yo` 增加并钳制到 `10*28-(183-24-4)=125`；释放后 drag_state=NO_DRAG | L1 |
| 7 | 屏幕渲染批次 | JoinGame 有 2 服务器+选中 | 首批次 DIRT；含 GUI/WHITE/FONT；按钮背景顶点色白；文本/按钮非空 | L1 |
| 8 | 屏幕坐标 | 物理 (512,320) | GUI (170,105)（`x*width/mcW`, `y*height/mcH-1`） | L1 |
| 9 | StartMenu | 创建 | 按钮顺序 host(2)/join(3)/options(4)；全部 active；Join→OpenJoinGame；Start→StartSinglePlayer；Options→None；布局同源 | L1 |
| 10 | StartMenu 渲染 | 渲染 | 批次含 DIRT/TITLE/GUI/FONT 且非空 | L1 |
| 11 | Progress | 渲染 | 批次含 DIRT/WHITE/FONT；spinner 相位 0/2/1（t=0/0.5/1.0） | L1 |
| 12 | ESC | Progress 屏按 ESC | `Some(CloseScreen)`；普通键 None | L1 |

## 3. 源行为笔记

- 屏幕 `width/height`：`Minecraft::setScreen`（Minecraft.cpp:1085-1087）传 `(int)(width*InvGuiScale), (int)(height*InvGuiScale)`；
- `Screen::updateEvents` / `mouseEvent`（Screen.cpp:58-87、72-87）：鼠标按钮 → GUI 坐标 `xm=x*width/minecraft->width`、`ym=y*height/minecraft->height-1`；
- `Screen::mouseClicked`（:193-213）：左键遍历按钮 `button->clicked` → `setPressed`、`clickedButton=button`；
- `Screen::mouseReleased`（:215-234）：仅 left；`clickedButton` 仍命中（active+inside）→ `buttonClicked(button)`、`playUI("random.click",1,1)`、`clickedButton->released`；末尾清空；
- `Screen::render`（:22-28）：逐个 `button->render(minecraft,xm,ym)`（`Button::render` = renderBg + renderFace）；
- `Screen::renderBackground(vo)`（:108-115）：`isLevelGenerated()` false → `renderDirtBackground(vo)`（gui/background.png，s=32，颜色 0x404040）；
- `JoinGameScreen::init`（JoinGameScreen.cpp:106-118）：`buttons.push_back(&bJoin); buttons.push_back(&bBack);`、`raknetInstance->clearServerList()`、`gamesList = new AvailableGamesList(minecraft,width,height)`；
- `JoinGameScreen::setupPositions`（:120-133）：`yBase = height-26`；bJoin/bBack `y=yBase, width=120`；`bJoin.x=width/2-4-bJoin.width`、`bBack.x=width/2+4`；
- `JoinGameScreen::tick`（:61-104）：列表过滤/选择恢复/名称刷新 + `bJoin.active=isIndexValid(selectedItem)`；
- `JoinGameScreen::buttonClicked`（:21-43）：bJoin 有效 → `joinMultiplayer(selectedServer); bJoin.active=false; bBack.active=false; setScreen(new ProgressScreen())`；bBack → `cancelLocateMultiplayer(); setScreen(SCREEN_STARTMENU)`；
- `JoinGameScreen::render`（:135-165）：`hasNetwork=platform()->isNetworkEnabled(true)`；`renderBackground()`；hasNetwork → `gamesList->render(xm,ym,a)`；`Screen::render`；status 文本 `Scanning for WiFi Games...`（width/2, 8）+ spinner 在 `width/2+textWidth/2+6, 8`；否则 `WiFi is disabled` 在 `height/2-8`；
- `AvailableGamesList`（JoinGameScreen.h:14-43）：`ScrolledSelectionList(minecraft,width,height,24,height-30,28)`；`renderItem`：name（special 0xff00b0 / 否则 0xffffa0）在 `(x, y+2)`，address 在 `(x, y+16, 0xffffa0)`；
- `ScrolledSelectionList::render`（ScrolledSelectionList.cpp:74-265）：鼠标按住滚动状态机（`handle_mouse` 已端口）+ 行渲染 + 选中行（外 0x808080/内 0x000000）+ `renderHoleBackground` + 上下渐隐条；`renderDirtBackground`（:283-296）；
- `StartMenuScreen::init/setupPositions/buttonClicked/render`（StartMenuScreen.cpp:39-186）：buttons=[bHost,bJoin,bOptions]；yBase=height/2+25；version=`getGameVersionString()`=`v0.6.1 alpha`；标题 `gui/title.png`（x=width/2,y=4,wh=min(width/2,w/2),scale=2*wh/w,h=scale*h）；version 0xffcccccc @ (versionPosX,62)；copyright `\xffMojang AB` @ (copyrightPosX,height-10,0xffffff)；
- `ProgressScreen::render/tick`（ProgressScreen.cpp:15-99）：`isLevelGenerated()` → setScreen(NULL)；泥土背景；进度条 x=width/2-50,y=height/2+16,w=100,h=2（灰 0x808080、绿 0x80ff80 宽 i）；`Generating world` @ (居中,h/2-20)；status=`progressMessages[statusId]` @ (居中,h/2+4)；statusId==0 时 spinner 在 status 右侧 +6；
- `Minecraft::setScreen`（Minecraft.cpp:1058-1099）：`releaseMouse()`；`this->screen->init(...)`；`screen==NULL` → `grabMouse()`；`screen==NULL && level==NULL` → StartMenu；
- `Minecraft::setSize`（:1168-1210）：`screen->setSize(screenWidth, screenHeight)`；
- `Minecraft::tick`（:508-602）：`tickInput` → `screen->updateEvents()`；`:591-595` `screen->tick()`；
- `GameRenderer::render`（GameRenderer.cpp:124-222）：`isLevelGenerated()` false → 清屏 + setupGuiScreen；true → `if (!screen || screen->renderGameBehind()) renderLevel`；`gui.render`；`screen->render(xMouse,yMouse,a)`。

## 4. 映射设计

- `crates/mc-platform/src/window.rs`：`InputEvent::CursorMoved`（物理像素）；`PlatformApp::wants_cursor_visible()/wants_cursor_grab()` 默认 false/true；`WindowRunner::apply_cursor_state` 在 `resumed`/`about_to_wait` 应用（缓存上次状态）；
- `crates/mc-render/src/gpu/mod.rs`：采样器 Repeat；
- `crates/mc-client/src/window_ui.rs`（新，`lib.rs` 登记）：`UiPainter`（Tesselator + HudBatch 批次，按最后同类合并保序）、`ScreenBase`、`JoinGameUi`、`StartMenuUi`、`ProgressUi`、`WindowScreen`、`ScreenAction`、`to_gui_coordinate`、`spinner_index`；
  - 纯色 quad → `WHITE` 纹理（1x1 白）承载源 `glDisable(GL_TEXTURE_2D)`；按钮背景 `Button::render_bg` 的顶点色补白（`GuiComponent::blit` 不设色、源处于白色 `glColor4f`）；
  - `SelectionList::handle_mouse` 沿用既有端口（含源 `dragState` 初值 `DRAG_OUTSIDE` 的首次按键不拖动行为）；
- `crates/mc-client/src/selection_list.rs`：新增 `dirt_background_quad`/`hole_background_quads`；
- `crates/mc-client/src/textures.rs`：`TITLE`（`images/gui/title.png`，缺失 → 透明 64x64 占位）、`WHITE`（1x1 白）；`play::texture_name_static` 登记；
- `crates/mc-client/src/play_window.rs`：`screen` 状态机/事件路由/动作执行/渲染顺序/光标需求；`run_join`；`run_session` 起始 Progress；
- `crates/mc-client/src/main.rs`：`--join` 入口；
- 测试：`window_ui.rs` 内联 9 项；`textures.rs` 既有测试更新为 10 张（TITLE/WHITE）；
- 差异登记：
  1. 单机 `run()` 仍直接进入世界（源 NinecraftApp 默认 StartMenu）；`--join` 才以 JoinGameScreen 启动；源 StartMenu 的 Start Game → SelectWorldScreen 窗口 UI 未移植（近似进入单机世界），Options 按钮无动作（Options 窗口 UI 未移植）；
  2. `has_network` 恒 true（平台无 `isNetworkEnabled` 查询）；`WiFi is disabled` 分支保留但窗口不触发；
  3. StartMenu 许可状态视为 ready/ok（无平台许可检查）；
  4. GUI 缩放沿用 Rust 现有 `1/3`（源桌面 `Minecraft::setSize` 按窗口宽度取 4/3/2/1；PORT-CLIENT 既有差异）；
  5. 触摸版 `TouchJoinGameScreen` / `RolledSelectionListV` 未接（本卡为桌面版 `JoinGameScreen` / `ScrolledSelectionList`）；滚动仅鼠标拖拽（源桌面屏幕路径不处理滚轮）；
  6. 窗口 `setSize` 时重建列表尺寸（源 `Screen::setSize` 只 `setupPositions`，列表保持构造尺寸）；
  7. Progress 屏：无 10 秒超时 `DisconnectionScreen`；ESC 不处理（保留联机会话）；`statusId` 恒 0（`Locating server`）、进度 0（源由 `prepareLevel/setLevel` 更新，客户端本地生成流程待任务 3）；
  8. StartGame 前窗口跳过 3D/HUD 并渲染 Progress 屏（源 `GameRenderer` else 分支）；`level_generated` 以「无屏幕且 remote 同步」近似源 `isLevelGenerated()`；
  9. `WindowApp` 替换为联机 `PlayApp` 时复用旧 `textures`（Renderer 绑定组按名字建自旧纹理；内容相同）；
  10. `render_frame` 未生成关卡时主通道清屏为黑色（源 `setupGuiScreen(true)` 的 clear color 平台默认）；
  11. 源 `Screen::keyPressed` 的 Tab/Enter 按钮选择未接（只接 ESC）；
  12. 从 JoinGame ESC 直接关闭屏幕并丢弃 `ServerDiscovery`（源 `setScreen(NULL)` 不调 `cancelLocateMultiplayer`）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 窗口存在屏幕栈（StartMenu/JoinGame/Progress/无屏幕）并可路由鼠标/键盘/ESC/Resize；
- [x] JoinGameScreen 渲染（背景/列表/选中/文本/按钮/状态文本+spinner）、按钮操作（Join/Back）、列表滚动（拖拽/惯性/上限/选中）与源一致（L1 单元测试）；
- [x] 服务器发现接入（locate/tick/join/cancel）与窗口动作（Join→Progress、Back→StartMenu、StartMenu Join→JoinGame）；
- [x] StartMenu / Progress 窗口可渲染，`--join` 入口可用；`--connect` 在 StartGame 前显示 Progress；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-platform -p mc-render --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client -p mc-platform -p mc-render`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-17：窗口屏幕栈 + JoinGameScreen 窗口 UI（渲染/按钮/列表滚动/发现接线） |
| 实现 | `mc-platform`：CursorMoved 事件 + 光标可见/抓取需求；`mc-render`：采样器 Repeat；`mc-client::window_ui`（新）：UiPainter/ScreenBase/JoinGameUi/StartMenuUi/ProgressUi/WindowScreen；`play_window`：屏幕栈/动作/渲染/入口；`selection_list`：列表背景几何；`textures`：TITLE/WHITE；`main`：`--join` |
| 测试 | `mc-client --lib` **74/74**（+9 window_ui 测试）；`cargo test -j 2 -p mc-client -p mc-platform -p mc-render` 全绿（exit 0）；`multiplayer_loopback` 12/12 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-platform -p mc-render --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py` 见下 |
| 后续 | 用户剩余差异 2~5（动作包触发、世界/存档、事件与实体、渲染细节） |
