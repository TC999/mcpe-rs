//! 窗口屏幕栈与屏幕 UI（PORT-NET-134）。
//!
//! 源：`client/gui/Screen.cpp`、`StartMenuScreen.cpp`、`JoinGameScreen.cpp`、
//! `components/ScrolledSelectionList.cpp`、`ProgressScreen.cpp`（桌面版路径）。
//! 本模块只做状态/几何/顶点批次（无 GPU 依赖，可在 headless 下单测）；
//! 窗口整合在 `play_window::WindowApp`。

use std::time::{SystemTime, UNIX_EPOCH};

use mc_net::raknet_instance::PingedCompatibleServer;
use mc_render::tesselator::{Tesselator, Vertex};

use crate::button::Button;
use crate::chest_screen::IntRect;
use crate::font::Font;
use crate::hud_render::HudBatch;
use crate::join_game::{JoinGameAction, JoinGameScreen};
use crate::play::ContainerOpenRequest;
use crate::select_world::{LevelSummary, SelectWorldScreen, SwClick};
use crate::selection_list::SelectionList;
use crate::server_list::{address_host, ServerDiscovery, LOCATE_BASE_PORT};
use crate::start_menu::{MenuClick, StartMenu};
use crate::textures::name as tex_name;
use crate::textures::Textures;
use crate::world_list::{WorldEntry, WorldList};
use crate::world_storage::WorldSummary;
use mc_world::item_instance::ItemInstance;

/// 源 `Gui::InvGuiScale` 的 Rust 窗口既有取值（1/3；HUD 渲染同值）。
pub const INV_GUI_SCALE: f32 = 1.0 / 3.0;
/// 源 `SharedConstants.cpp:7` 的版本串（`getGameVersionString()`）。
pub const GAME_VERSION: &str = "v0.6.1 alpha";
/// 源 `JoinGameScreen` 按钮 id（JoinGameScreen.cpp:8-9）。
pub const JOIN_BUTTON_ID: i32 = 2;
pub const BACK_BUTTON_ID: i32 = 3;
/// 源 `StartMenuScreen` 按钮 id（StartMenuScreen.cpp:27-31）。
pub const START_BUTTON_ID: i32 = 2;
pub const MENU_JOIN_BUTTON_ID: i32 = 3;
pub const OPTIONS_BUTTON_ID: i32 = 4;
/// 源 `spinnerTexts[]`（JoinGameScreen.cpp:157、ProgressScreen.cpp:83）。
pub const SPINNER_TEXTS: [&str; 4] = ["-", "\\", "|", "/"];
/// 源 `Minecraft::progressMessages[]`（Minecraft.cpp:115-120）。
pub const PROGRESS_MESSAGES: [&str; 4] = [
    "Locating server",
    "Building terrain",
    "Preparing",
    "Saving chunks",
];

/// 源 `RaKPeer::GetMyGUID` 的运行时 GUID（PORT-NET-126 同式）。
pub fn runtime_guid() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    nanos ^ ((std::process::id() as u64) << 32) ^ NEXT.fetch_add(1, Ordering::Relaxed)
}

/// 源 `getTimeS()`（秒，浮点）。
fn time_s(now_ms: u64) -> f32 {
    now_ms as f32 / 1000.0
}

/// 源 spinner 相位 `((int)(5.5f * getTimeS()) % 4)`。
pub fn spinner_index(now_ms: u64) -> usize {
    ((5.5f32 * time_s(now_ms)) as i32).rem_euclid(4) as usize
}

/// 源 `Screen::toGUICoordinate` 的物理→GUI 换算（`x * width / mc_width`、`y * height / mc_height - 1`）。
pub fn to_gui_coordinate(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    mc_width: i32,
    mc_height: i32,
) -> (i32, i32) {
    (
        x * width / mc_width.max(1),
        y * height / mc_height.max(1) - 1,
    )
}

/// 屏幕动作（由 `WindowApp` 执行，源 `screenChooser.setScreen` / 平台调用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenAction {
    None,
    /// StartMenu 的 Join Game：`locateMultiplayer()` + 进入 JoinGameScreen。
    OpenJoinGame,
    /// JoinGameScreen 的 Join：`joinMultiplayer(selectedServer)` + ProgressScreen。
    JoinServer(PingedCompatibleServer),
    /// JoinGameScreen 的 Back / ESC：`cancelLocateMultiplayer()` + StartMenu。
    BackToStartMenu,
    /// StartMenu 的 Start Game：源 `screenChooser.setScreen(SCREEN_SELECTWORLD)`（StartMenuScreen.cpp:112-141）。
    OpenSelectWorld,
    /// SelectWorld 选中已有存档：源 `selectLevel(id, name, LevelSettings::None())` + ProgressScreen。
    LoadWorld {
        dir: String,
    },
    /// SelectWorld 的 Create new（WIN32 分支）：`setScreen(new SimpleChooseLevelScreen(getUniqueLevelName("perf")))`。
    OpenCreateWorld {
        level_id: String,
    },
    /// SimpleChooseLevelScreen 选定模式：`selectLevel(id, id, LevelSettings(getEpochTimeS(), gameType))` + ProgressScreen。
    CreateWorld {
        level_id: String,
        game_type: i32,
    },
    /// SelectWorld 的 Delete：源 `setScreen(new DeleteWorldScreen(level))`（确认屏）。
    OpenDeleteWorld {
        dir: String,
        name: String,
    },
    /// DeleteWorldScreen 的 `postResult(true)`：`storageSource->deleteLevel(id)` 后回 SelectWorld。
    ConfirmDeleteWorld {
        dir: String,
    },
    /// 删除确认 Cancel / 选择模式 Back / 删除完成后：重建 SelectWorld（源 `screenChooser.setScreen(SCREEN_SELECTWORLD)`）。
    ReloadSelectWorld,
    /// ESC 的 `setScreen(NULL)`（`level == NULL` → StartMenu）。
    CloseScreen,
    /// InBedScreen 的 "Leave Bed" 按钮：`player->stopSleepInBed(true, true, true)` + `setScreen(NULL)`
    /// （PORT-NET-137）。
    LeaveBed,
    /// 容器界面 ESC：`player->closeContainer()`（`LocalPlayer::closeContainer` 客户端发 ContainerClosePacket）+ `setScreen(NULL)`。
    CloseContainer(u8),
    /// 箱子屏槽位点击（PORT-CLIENT-137）：`side` 0=背包面板 / 1=容器面板，`index` 面板项序号。
    ContainerSlot {
        side: u8,
        index: usize,
    },
    /// 游戏内屏幕（InBedScreen）ESC 的 `setScreen(NULL)`（直接关闭屏幕，世界继续）。
    CloseInGameScreen,
}

/// 一批同纹理的顶点（源「绑定纹理 → 批量 draw」）。
struct UiPainter {
    t: Tesselator,
    batches: Vec<HudBatch>,
    current: &'static str,
}

impl UiPainter {
    fn new() -> Self {
        UiPainter {
            t: Tesselator::new(),
            batches: Vec::new(),
            current: tex_name::DIRT,
        }
    }

    fn bind(&mut self, texture: &'static str) {
        self.current = texture;
    }

    /// 仅与**最后一个**同类批次合并，保证绘制顺序（屏幕上背景/文字/按钮有层叠）。
    fn push(&mut self, verts: Vec<Vertex>) {
        if verts.is_empty() {
            return;
        }
        if let Some(last) = self.batches.last_mut() {
            if last.texture == self.current {
                last.verts.extend(verts);
                return;
            }
        }
        self.batches.push(HudBatch {
            texture: self.current,
            verts,
        });
    }

    /// 源关闭 `GL_TEXTURE_2D` 的纯色矩形：以 1x1 白纹理承载（`rgba` = 0xAARRGGBB）。
    fn fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgba: u32) {
        self.bind(tex_name::WHITE);
        self.t.begin_quads();
        self.t.color_rgba(
            ((rgba >> 16) & 0xff) as i32,
            ((rgba >> 8) & 0xff) as i32,
            (rgba & 0xff) as i32,
            ((rgba >> 24) & 0xff) as i32,
        );
        self.t.vertex_uv(x0, y1, 0.0, 0.0, 0.0);
        self.t.vertex_uv(x1, y1, 0.0, 1.0, 0.0);
        self.t.vertex_uv(x1, y0, 0.0, 1.0, 1.0);
        self.t.vertex_uv(x0, y0, 0.0, 0.0, 1.0);
        let v = self.t.end();
        self.push(v);
    }

    /// 源 `gui/background.png` 平铺 quad（32 像素块，UV = 坐标/32，采样器 REPEAT）。
    #[allow(clippy::too_many_arguments)]
    fn dirt_tile(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        rgb: u32,
        alpha: u8,
        offset_v: f32,
    ) {
        self.bind(tex_name::DIRT);
        let s = 32.0f32;
        self.t.begin_quads();
        self.t
            .color_rgb_packed_alpha((rgb & 0xffffff) as i32, alpha as i32);
        self.t.vertex_uv(x0, y1, 0.0, x0 / s, (y1 + offset_v) / s);
        self.t.vertex_uv(x1, y1, 0.0, x1 / s, (y1 + offset_v) / s);
        self.t
            .color_rgb_packed_alpha((rgb & 0xffffff) as i32, alpha as i32);
        self.t.vertex_uv(x1, y0, 0.0, x1 / s, (y0 + offset_v) / s);
        self.t.vertex_uv(x0, y0, 0.0, x0 / s, (y0 + offset_v) / s);
        let v = self.t.end();
        self.push(v);
    }

    /// 源 `StartMenuScreen::render` 的标题 quad（UV 0..1 整张贴图）。
    fn title_quad(&mut self, tex: &'static str, cx: f32, y: f32, wh: f32, h: f32) {
        self.bind(tex);
        self.t.begin_quads();
        self.t.color_rgba(255, 255, 255, 255);
        self.t.vertex_uv(cx - wh, y + h, 0.0, 0.0, 1.0);
        self.t.vertex_uv(cx + wh, y + h, 0.0, 1.0, 1.0);
        self.t.vertex_uv(cx + wh, y, 0.0, 1.0, 0.0);
        self.t.vertex_uv(cx - wh, y, 0.0, 0.0, 0.0);
        let v = self.t.end();
        self.push(v);
    }

    /// 源 `drawString`（`GuiComponent.cpp` 的 Font 阴影文本）。
    fn draw_string(&mut self, font: &Font, s: &str, x: i32, y: i32, color: i32) {
        self.bind(tex_name::FONT);
        let verts = font.draw_shadow_slow(&mut self.t, s, x as f32, y as f32, color);
        self.push(verts);
    }

    /// 源 `drawString(font, copyright, ...)` 的字节版（copyright 首字节 0xFF）。
    fn draw_string_bytes(&mut self, font: &Font, bytes: &[u8], x: i32, y: i32, color: i32) {
        self.bind(tex_name::FONT);
        let mut out = font.draw_slow_bytes(
            &mut self.t,
            bytes,
            x as f32 + 1.0,
            y as f32 + 1.0,
            color,
            true,
        );
        out.extend(font.draw_slow_bytes(&mut self.t, bytes, x as f32, y as f32, color, false));
        self.push(out);
    }

    /// 源 `drawCenteredString`：先减半宽/半高（单行 `height()==0`，与 PORT-CLIENT 既有对拍一致）。
    fn draw_centered(&mut self, font: &Font, s: &str, x: i32, y: i32, color: i32) {
        let cx = x - font.width(s) / 2;
        let cy = y - font.height(s) / 2;
        self.draw_string(font, s, cx, cy, color);
    }

    /// 源 `Screen::render(xm, ym, a)`：逐个 Button 先背景（gui/gui.png）后文字。
    fn render_buttons(&mut self, base: &ScreenBase, font: &Font) {
        let xm = base.xm;
        let ym = base.ym;
        for b in &base.buttons {
            self.bind(tex_name::GUI);
            let mut bg = b.render_bg(&mut self.t, false, xm, ym);
            // 源 Button::renderBg 在 glColor4f(1,1,1,1) 下 blit（GuiComponent::blit 不设色）。
            for v in &mut bg {
                v.color = 0xffff_ffff;
            }
            self.push(bg);
            self.bind(tex_name::FONT);
            let face = b.render_face(font, &mut self.t, false, xm, ym);
            self.push(face);
        }
    }

    /// 带 UV 的四边形（源 `Tesselator::vertexUV`；`rgb` 为 RGB，`alpha` 0-255）。
    #[allow(clippy::too_many_arguments)]
    fn quad(
        &mut self,
        tex: &'static str,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        u0: f32,
        v0: f32,
        u1: f32,
        v1: f32,
        rgb: u32,
        alpha: u8,
    ) {
        self.bind(tex);
        self.t.begin_quads();
        self.t
            .color_rgb_packed_alpha((rgb & 0xffffff) as i32, alpha as i32);
        self.t.vertex_uv(x0, y1, 0.0, u0, v1);
        self.t.vertex_uv(x1, y1, 0.0, u1, v1);
        self.t.vertex_uv(x1, y0, 0.0, u1, v0);
        self.t.vertex_uv(x0, y0, 0.0, u0, v0);
        let v = self.t.end();
        self.push(v);
    }

    /// 列表底色：源 `RolledSelectionListH::render` 的 `gui/background.png`（UV 随 `xo` 平移，:175-184）。
    fn list_background(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, xo: f32, rgb: u32) {
        let s = 32.0f32;
        self.bind(tex_name::DIRT);
        self.t.begin_quads();
        self.t.color_rgb_packed_alpha((rgb & 0xffffff) as i32, 255);
        self.t.vertex_uv(x0, y1, 0.0, (x0 + xo) / s, y1 / s);
        self.t.vertex_uv(x1, y1, 0.0, (x1 + xo) / s, y1 / s);
        self.t.vertex_uv(x1, y0, 0.0, (x1 + xo) / s, y0 / s);
        self.t.vertex_uv(x0, y0, 0.0, (x0 + xo) / s, y0 / s);
        let v = self.t.end();
        self.push(v);
    }

    /// 源 `WorldSelectionList::renderItem`（`SelectWorldScreen.cpp:54-86`）：四行描述 + 预览图。
    fn world_item(
        &mut self,
        font: &Font,
        e: &WorldEntry,
        x: f32,
        y: f32,
        item_w: i32,
        screen_w: i32,
    ) {
        let center_x = x + item_w as f32 / 2.0;
        // 源：`Max(1.1f - |width/2 - centerx| * 0.0055f, 0.2f)`，再夹到 1。
        let a0 = (1.1 - (screen_w as f32 / 2.0 - center_x).abs() * 0.0055).clamp(0.2, 1.0);
        let text_color = ((255.0 * a0) as i32) * 0x010101;
        let text_color2 = ((140.0 * a0) as i32) * 0x010101;
        let tx = (center_x - item_w as f32 / 2.0 + 5.0) as i32;
        let ty = (y + 42.0) as i32;
        self.draw_string(font, &e.name, tx, ty, text_color);
        self.draw_string(font, &e.date, tx, ty + 10, text_color2);
        self.draw_string(font, &e.id, tx, ty + 20, text_color2);
        self.draw_string(font, &e.game_type, tx, ty + 30, text_color2);
        // 预览图：源中纹理加载被禁用 → 恒为 `gui/default_world.png`（:116-122）。
        let iy = y - 8.0;
        self.quad(
            tex_name::DEFAULT_WORLD,
            center_x - 32.0,
            iy,
            center_x + 32.0,
            iy + 48.0,
            0.0,
            0.0,
            1.0,
            1.0,
            (text_color as u32) & 0xffffff,
            255,
        );
    }

    fn finish(self) -> Vec<HudBatch> {
        self.batches
    }
}

/// 源 `Screen` 的窗口层状态（源 `Screen.cpp:11-48`、`:193-234`）。
#[derive(Debug, Clone)]
pub struct ScreenBase {
    /// 源 `Screen::width` / `height`（GUI 坐标，= 物理尺寸 * InvGuiScale）。
    pub width: i32,
    pub height: i32,
    /// 源 `minecraft->width` / `height`（物理像素，事件坐标换算用）。
    pub mc_width: i32,
    pub mc_height: i32,
    pub buttons: Vec<Button>,
    pub clicked_button: Option<usize>,
    /// 源 `xMouse` / `yMouse`（GUI 坐标，`Screen::render` 的参数）。
    pub xm: i32,
    pub ym: i32,
    /// 源 `Mouse::isButtonDown(ACTION_LEFT)`。
    pub mouse_left: bool,
}

impl ScreenBase {
    pub fn new(mc_width: i32, mc_height: i32) -> Self {
        let mc_width = mc_width.max(1);
        let mc_height = mc_height.max(1);
        ScreenBase {
            width: (mc_width as f32 * INV_GUI_SCALE) as i32,
            height: (mc_height as f32 * INV_GUI_SCALE) as i32,
            mc_width,
            mc_height,
            buttons: Vec::new(),
            clicked_button: None,
            xm: 0,
            ym: 0,
            mouse_left: false,
        }
    }

    /// 源 `Screen::toGUICoordinate`（`Screen.cpp:243-246`）。
    pub fn to_gui_coordinate(&self, x: i32, y: i32) -> (i32, i32) {
        to_gui_coordinate(x, y, self.width, self.height, self.mc_width, self.mc_height)
    }

    /// 源 `mouseEvent()` 的坐标换算：物理像素 → GUI 坐标（`xm`, `ym`）。
    pub fn set_mouse(&mut self, physical_x: f32, physical_y: f32) {
        let (xm, ym) = self.to_gui_coordinate(physical_x as i32, physical_y as i32);
        self.xm = xm;
        self.ym = ym;
    }

    /// 源 `Screen::mouseClicked`（`Screen.cpp:193-213`）：左键遍历按钮，命中（active）则 setPressed 并记录。
    pub fn mouse_clicked(&mut self, xm: i32, ym: i32) {
        for i in 0..self.buttons.len() {
            if self.buttons[i].clicked(xm, ym) {
                self.buttons[i].set_pressed();
                self.clicked_button = Some(i);
            }
        }
    }

    /// 源 `Screen::mouseReleased`（`Screen.cpp:215-234`）：仍命中 → 返回按钮 id（调用方执行 buttonClicked + UI 音效）。
    pub fn mouse_released(&mut self, xm: i32, ym: i32) -> Option<i32> {
        let mut activated = None;
        if let Some(idx) = self.clicked_button {
            if self.buttons[idx].clicked(xm, ym) {
                activated = Some(self.buttons[idx].id);
                self.buttons[idx].released();
            }
        }
        self.clicked_button = None;
        activated
    }

    /// 鼠标左键 press/release 的完整处理；release 返回被激活的按钮 id。
    pub fn mouse_button(&mut self, pressed: bool) -> Option<i32> {
        if pressed {
            self.mouse_left = true;
            let (xm, ym) = (self.xm, self.ym);
            self.mouse_clicked(xm, ym);
            None
        } else {
            self.mouse_left = false;
            let (xm, ym) = (self.xm, self.ym);
            self.mouse_released(xm, ym)
        }
    }

    /// 源 `Screen::setSize` 的尺寸更新（GUI 尺寸由物理尺寸 * InvGuiScale）。
    pub fn resize(&mut self, mc_width: i32, mc_height: i32) {
        self.mc_width = mc_width.max(1);
        self.mc_height = mc_height.max(1);
        self.width = (self.mc_width as f32 * INV_GUI_SCALE) as i32;
        self.height = (self.mc_height as f32 * INV_GUI_SCALE) as i32;
        self.clicked_button = None;
    }
}

/// 源 `JoinGameScreen` + `AvailableGamesList` 的窗口 UI（JoinGameScreen.cpp:7-167）。
pub struct JoinGameUi {
    pub base: ScreenBase,
    pub model: JoinGameScreen,
    pub list: SelectionList,
    pub discovery: ServerDiscovery,
    pub guid: u64,
    pub user_name: String,
    /// 源 `platform()->isNetworkEnabled(true)`：Rust 平台无查询 → 恒 true（差异登记）。
    pub has_network: bool,
}

impl JoinGameUi {
    /// 源 `JoinGameScreen::init()`（:106-118）+ `setupPositions()`（:120-133）。
    pub fn new(mc_width: i32, mc_height: i32, guid: u64, user_name: &str, now_ms: u64) -> Self {
        let base = ScreenBase::new(mc_width, mc_height);
        let mut discovery = ServerDiscovery::locate(guid, LOCATE_BASE_PORT, now_ms);
        // 源 `JoinGameScreen::init()`：`raknetInstance->clearServerList()`
        discovery.clear_server_list();
        let mut ui = JoinGameUi {
            base,
            model: JoinGameScreen::new(),
            list: SelectionList::new(1, 1, 24, 0, 28, 0),
            discovery,
            guid,
            user_name: user_name.to_string(),
            has_network: true,
        };
        ui.setup_positions();
        ui
    }

    /// 源 `JoinGameScreen::setupPositions()`（:120-133）：按钮 y = height-26、width = 120、
    /// `bJoin.x = width/2 - 4 - width`、`bBack.x = width/2 + 4`。
    fn setup_positions(&mut self) {
        let w = self.base.width;
        let h = self.base.height;
        self.list = SelectionList::new(
            w,
            h,
            24,
            h - 30,
            28,
            self.model.copied_server_list.len() as i32,
        );
        let mut join = Button::new(JOIN_BUTTON_ID, 0, 0, 200, 24, "Join Game");
        let mut back = Button::new(BACK_BUTTON_ID, 0, 0, 200, 24, "Back");
        join.elem.active = self.model.join_active;
        back.elem.active = self.model.back_active;
        let y_base = h - 26;
        join.elem.y = y_base;
        back.elem.y = y_base;
        join.elem.width = 120;
        back.elem.width = 120;
        join.elem.x = w / 2 - 4 - join.elem.width;
        back.elem.x = w / 2 + 4;
        self.base.buttons = vec![join, back];
    }

    fn sync_buttons(&mut self) {
        if let Some(b) = self.base.buttons.first_mut() {
            b.elem.active = self.model.join_active;
        }
        if let Some(b) = self.base.buttons.get_mut(1) {
            b.elem.active = self.model.back_active;
        }
    }

    /// 源 `JoinGameScreen::tick()`（:61-104）：服务器列表来自 `getServerList()`（已在 discovery 中），
    /// `bJoin.active = isIndexValid(selectedItem)`。
    pub fn tick(&mut self, now_ms: u64) {
        if self.discovery.is_looking {
            self.discovery.tick(now_ms);
        }
        self.model.tick(self.discovery.servers());
        self.list.num_items = self.model.copied_server_list.len() as i32;
        self.sync_buttons();
    }

    /// 每帧（源 `ScrolledSelectionList::render` 的鼠标滚动/选中状态机，`render` 内每帧调用）。
    pub fn frame(&mut self, now_ms: u64) -> ScreenAction {
        let (ym, left) = (self.base.ym, self.base.mouse_left);
        if let Some(slot) = self.list.handle_mouse(left, ym, now_ms as i64) {
            // 源：`selectItem(slot, false)` 直接写 selectedItem（有效性由 isIndexValid 判定）
            self.model.select_item(slot);
        }
        ScreenAction::None
    }

    pub fn mouse_moved(&mut self, physical_x: f32, physical_y: f32) {
        self.base.set_mouse(physical_x, physical_y);
    }

    /// 左键 press/release：press 走 `Screen::mouseClicked`；release 命中按钮 → 返回 (按钮 id, 动作)。
    pub fn mouse_button(&mut self, pressed: bool) -> (Option<i32>, ScreenAction) {
        let id = self.base.mouse_button(pressed);
        let action = match id {
            Some(id) => self.button_action(id),
            None => ScreenAction::None,
        };
        (id, action)
    }

    /// 源 `JoinGameScreen::buttonClicked`（:21-43）。
    pub fn button_action(&mut self, id: i32) -> ScreenAction {
        if id == JOIN_BUTTON_ID {
            match self.model.click_join() {
                JoinGameAction::Join(server) => {
                    // 源 buttonClicked bJoin：`bJoin.active = false; bBack.active = false;`
                    for b in &mut self.base.buttons {
                        b.elem.active = false;
                    }
                    ScreenAction::JoinServer(server)
                }
                JoinGameAction::None => ScreenAction::None,
                JoinGameAction::BackToStartMenu => ScreenAction::BackToStartMenu,
            }
        } else if id == BACK_BUTTON_ID {
            match self.model.click_back() {
                JoinGameAction::BackToStartMenu => ScreenAction::BackToStartMenu,
                JoinGameAction::Join(server) => ScreenAction::JoinServer(server),
                JoinGameAction::None => ScreenAction::None,
            }
        } else {
            ScreenAction::None
        }
    }

    /// 源 `JoinGameScreen::render`（:135-165）：背景 → 列表 → 按钮 → 状态文本 + spinner。
    pub fn render(&self, font: &Font, now_ms: u64) -> Vec<HudBatch> {
        let mut p = UiPainter::new();
        let w = self.base.width;
        let h = self.base.height;
        // renderBackground()：level 未生成 → renderDirtBackground(0)
        p.dirt_tile(0.0, 0.0, w as f32, h as f32, 0x404040, 255, 0.0);
        if self.has_network {
            self.render_list(&mut p, font);
        }
        // Screen::render
        p.render_buttons(&self.base, font);
        if self.has_network {
            let s = JoinGameScreen::status_text(true);
            p.draw_centered(font, s, w / 2, 8, 0xffff_ffffu32 as i32);
            let text_width = font.width(s);
            let spinner_x = w / 2 + text_width / 2 + 6;
            let n = spinner_index(now_ms);
            p.draw_centered(font, SPINNER_TEXTS[n], spinner_x, 8, 0xffff_ffffu32 as i32);
        } else {
            let yy = h / 2 - 8;
            p.draw_centered(
                font,
                JoinGameScreen::status_text(false),
                w / 2,
                yy,
                0xffff_ffffu32 as i32,
            );
        }
        p.finish()
    }

    /// 源 `ScrolledSelectionList::render`（列背景 → 可见行/选中行/条目 → 洞背景 → 上下渐隐）。
    fn render_list(&self, p: &mut UiPainter, font: &Font) {
        // renderDirtBackground()
        p.bind(tex_name::DIRT);
        let bg = self.list.dirt_background_quad(&mut p.t);
        p.push(bg);

        let row_x = self.base.width / 2 - 92 - 16;
        for (i, y, h) in self.list.visible_rows() {
            // 选中行高亮（源关闭 GL_TEXTURE_2D；白纹理承载）
            if self.list.render_selection && i == self.model.selected_item {
                p.bind(tex_name::WHITE);
                let q = self.list.selected_row_quad(y, h, &mut p.t);
                p.push(q);
            }
            let Some(s) = self.model.copied_server_list.get(i as usize) else {
                continue;
            };
            let name_color = if s.is_special { 0xff00b0 } else { 0xffffa0 };
            let y_i = y as i32;
            p.draw_string(font, &s.name, row_x, y_i + 2, name_color);
            p.draw_string(font, &address_host(s.address), row_x, y_i + 16, 0xffffa0);
        }

        // renderHoleBackground(0, y0, 255, 255) + (y1, height, 255, 255)
        p.bind(tex_name::DIRT);
        let hole = self.list.hole_background_quads(&mut p.t);
        p.push(hole);
        // 上下渐隐条（源关闭 GL_TEXTURE_2D）
        p.bind(tex_name::WHITE);
        let fade = self.list.fade_quads(&mut p.t);
        p.push(fade);
    }

    /// 源 `Screen::setSize` → setupPositions（列表尺寸跟随 GUI 尺寸重建；源列表构造尺寸固定，差异登记）。
    pub fn resize(&mut self, mc_width: i32, mc_height: i32) {
        self.base.resize(mc_width, mc_height);
        let w = self.base.width;
        let h = self.base.height;
        self.list = SelectionList::new(
            w,
            h,
            24,
            h - 30,
            28,
            self.model.copied_server_list.len() as i32,
        );
        // 保留当前 join/back 的 active 状态后再重排按钮
        self.setup_positions();
    }
}

/// 源 `StartMenuScreen` 的窗口 UI（StartMenuScreen.cpp:26-208，桌面非 DEMO 非 RPI 路径）。
pub struct StartMenuUi {
    pub base: ScreenBase,
    pub menu: StartMenu,
}

fn button_from_menu(b: &crate::start_menu::MenuButton) -> Button {
    let mut out = Button::new(b.id, b.x, b.y, b.width, b.height, b.msg);
    out.elem.active = b.active;
    out
}

/// 源 `SelectWorldScreen::init` 的三个按钮（Delete/Create new/Back，`SelectWorldScreen.cpp:228-230`、`:389-391`）。
fn buttons_from_world(model: &SelectWorldScreen) -> Vec<Button> {
    let mut out = Vec::new();
    for b in [&model.delete, &model.create, &model.back] {
        let mut btn = Button::new(b.id, b.x, b.y, b.width, b.height, b.msg);
        btn.elem.active = b.active;
        btn.selected = b.selected;
        out.push(btn);
    }
    out
}

impl StartMenuUi {
    pub fn new(mc_width: i32, mc_height: i32, font: &Font) -> Self {
        let base = ScreenBase::new(mc_width, mc_height);
        let mut menu = StartMenu::new(base.width, base.height);
        // 源 `StartMenuScreen::init()`：version = getGameVersionString()（非 PRE_ANDROID23）
        menu.init(GAME_VERSION);
        menu.setup_positions(font);
        // 源 `_updateLicense`：ready && ok → 三按钮启用；Rust 无平台许可查询 → 视为 ready/ok（差异登记）
        menu.license_update(true, true);
        let mut ui = StartMenuUi { base, menu };
        ui.sync_buttons();
        ui
    }

    fn sync_buttons(&mut self) {
        self.base.buttons = vec![
            button_from_menu(&self.menu.host),
            button_from_menu(&self.menu.join),
            button_from_menu(&self.menu.options),
        ];
    }

    /// 源 `StartMenuScreen::tick()`（:108-110）：`_updateLicense()`（每 tick）。
    pub fn tick(&mut self) {
        self.menu.license_update(true, true);
        self.sync_buttons();
    }

    /// 源 `StartMenuScreen::buttonClicked`（:112-141）。
    pub fn button_action(&self, id: i32) -> ScreenAction {
        match self.menu.button_clicked(id) {
            MenuClick::JoinGame => ScreenAction::OpenJoinGame,
            // 源 `screenChooser.setScreen(SCREEN_SELECTWORLD)`（PORT-CLIENT-126）
            MenuClick::SelectWorld => ScreenAction::OpenSelectWorld,
            // 源 OptionsScreen / buyGame（Buy 按钮仅在 DEMO_MODE 加入）：窗口未移植 → 无动作
            _ => ScreenAction::None,
        }
    }

    pub fn mouse_moved(&mut self, physical_x: f32, physical_y: f32) {
        self.base.set_mouse(physical_x, physical_y);
    }

    pub fn mouse_button(&mut self, pressed: bool) -> (Option<i32>, ScreenAction) {
        let id = self.base.mouse_button(pressed);
        let action = match id {
            Some(id) => self.button_action(id),
            None => ScreenAction::None,
        };
        (id, action)
    }

    /// 源 `StartMenuScreen::render`（:145-186）：背景 → 标题 → 版本 → 版权 → 按钮。
    pub fn render(&self, font: &Font, textures: &Textures) -> Vec<HudBatch> {
        let mut p = UiPainter::new();
        let w = self.base.width;
        let h = self.base.height;
        // renderBackground()
        p.dirt_tile(0.0, 0.0, w as f32, h as f32, 0x404040, 255, 0.0);
        // 标题贴图：源 getTemporaryTextureData(id) 为空则不画
        if let Some(tex) = textures.get(tex_name::TITLE) {
            let data_w = tex.width as f32;
            let data_h = tex.height as f32;
            let cx = w as f32 / 2.0;
            let y = 4.0f32;
            let wh = (w as f32 / 2.0).min(data_w / 2.0);
            let scale = 2.0f32 * wh / data_w.max(1.0);
            let hh = scale * data_h;
            p.title_quad(tex_name::TITLE, cx, y, wh, hh);
        }
        // drawString(font, version, versionPosX, 62, 0xffcccccc)
        p.draw_string(
            font,
            &self.menu.version,
            self.menu.version_pos_x,
            62,
            0xffcc_ccccu32 as i32,
        );
        // drawString(font, copyright, copyrightPosX, height - 10, 0xffffff)
        p.draw_string_bytes(
            font,
            &self.menu.copyright,
            self.menu.copyright_pos_x,
            h - 10,
            0x00ff_ffff,
        );
        // Screen::render
        p.render_buttons(&self.base, font);
        p.finish()
    }

    pub fn resize(&mut self, mc_width: i32, mc_height: i32, font: &Font) {
        self.base.resize(mc_width, mc_height);
        self.menu.width = self.base.width;
        self.menu.height = self.base.height;
        self.menu.setup_positions(font);
        self.sync_buttons();
    }
}

/// 源 `ProgressScreen`（ProgressScreen.cpp:10-99）。
pub struct ProgressUi {
    pub base: ScreenBase,
    /// 源 `minecraft->progressStageStatusId`（0 = Locating server，默认）。
    pub status_id: usize,
    /// 源 `minecraft->progressStagePercentage`（0..100）。
    pub progress: i32,
    /// 源 `ProgressScreen::ticks`（10 秒未连接 → DisconnectionScreen；未移植，差异登记）。
    pub ticks: i32,
}

impl ProgressUi {
    pub fn new(mc_width: i32, mc_height: i32) -> Self {
        ProgressUi {
            base: ScreenBase::new(mc_width, mc_height),
            status_id: 0,
            progress: 0,
            ticks: 0,
        }
    }

    pub fn tick(&mut self) {
        self.ticks += 1;
    }

    pub fn mouse_moved(&mut self, physical_x: f32, physical_y: f32) {
        self.base.set_mouse(physical_x, physical_y);
    }

    /// 源 `ProgressScreen::render`（:15-90）。
    pub fn render(&self, font: &Font, now_ms: u64) -> Vec<HudBatch> {
        let mut p = UiPainter::new();
        let w = self.base.width;
        let h = self.base.height;
        // renderBackground() 与 ProgressScreen 的再次泥土底（同参数，合并为一次）
        p.dirt_tile(0.0, 0.0, w as f32, h as f32, 0x404040, 255, 0.0);
        let i = self.progress;
        if i >= 0 {
            let bw = 100;
            let bh = 2;
            let x = w / 2 - bw / 2;
            let y = h / 2 + 16;
            // 灰底 → 绿进度（源同一 Tesselator pass 两个 quad、关闭纹理）
            p.fill(
                x as f32,
                y as f32,
                (x + bw) as f32,
                (y + bh) as f32,
                0xff80_8080u32,
            );
            p.fill(
                x as f32,
                y as f32,
                (x + i) as f32,
                (y + bh) as f32,
                0xff80_ff80u32,
            );
        }
        let title = "Generating world";
        let tx = (w - font.width(title)) / 2;
        p.draw_string(font, title, tx, h / 2 - 4 - 16, 0x00ff_ffff);
        let status = PROGRESS_MESSAGES[self.status_id.min(PROGRESS_MESSAGES.len() - 1)];
        let progress_width = font.width(status);
        let progress_left = (w - progress_width) / 2;
        let progress_y = h / 2 - 4 + 8;
        p.draw_string(font, status, progress_left, progress_y, 0x00ff_ffff);
        if self.status_id == 0 {
            let spinner_x = progress_left + progress_width + 6;
            let n = spinner_index(now_ms);
            p.draw_centered(
                font,
                SPINNER_TEXTS[n],
                spinner_x,
                progress_y,
                0xffff_ffffu32 as i32,
            );
        }
        p.finish()
    }
}

/// 源 `InBedScreen`（InBedScreen.cpp:15-49；PORT-NET-137）：仅一个 "Leave Bed" 按钮（in-game 屏，世界在背后）。
pub struct InBedUi {
    pub base: ScreenBase,
}

impl InBedUi {
    pub fn new(mc_width: i32, mc_height: i32) -> Self {
        let mut ui = InBedUi {
            base: ScreenBase::new(mc_width, mc_height),
        };
        ui.setup_positions();
        ui
    }

    /// 源 `InBedScreen::init/setupPositions`（InBedScreen.cpp:18-38）：
    /// `bWakeUp = Button(1, "Leave Bed")`；width=width/2；height=(int)(height*0.2)；
    /// y = height - (int)(height*1.5)；x = width/2 - width/2。
    fn setup_positions(&mut self) {
        let w = self.base.width;
        let h = self.base.height;
        let mut b = Button::new(1, 0, 0, 200, 24, "Leave Bed");
        b.elem.width = w / 2;
        b.elem.height = (h as f32 * 0.2f32) as i32;
        b.elem.y = h - (b.elem.height as f32 * 1.5f32) as i32;
        b.elem.x = w / 2 - b.elem.width / 2;
        self.base.buttons = vec![b];
    }

    pub fn mouse_moved(&mut self, physical_x: f32, physical_y: f32) {
        self.base.set_mouse(physical_x, physical_y);
    }

    /// 源 `InBedScreen::buttonClicked`（InBedScreen.cpp:40-45）：bWakeUp → `stopSleepInBed(true,true,true)` + setScreen(NULL)。
    pub fn mouse_button(&mut self, pressed: bool) -> (Option<i32>, ScreenAction) {
        let id = self.base.mouse_button(pressed);
        let action = if id == Some(1) {
            ScreenAction::LeaveBed
        } else {
            ScreenAction::None
        };
        (id, action)
    }

    /// 源 `InBedScreen::render`（InBedScreen.cpp:47-53）：仅 `Screen::render`（按钮），无背景。
    pub fn render(&self, font: &Font) -> Vec<HudBatch> {
        let mut p = UiPainter::new();
        p.render_buttons(&self.base, font);
        p.finish()
    }

    pub fn resize(&mut self, mc_width: i32, mc_height: i32) {
        self.base.resize(mc_width, mc_height);
        self.setup_positions();
    }
}

/// 容器界面窗口呈现（源 `ChestScreen` / `FurnaceScreen`；PORT-NET-137 最小实现）。
///
/// 差异登记：源界面有物品槽位、拖拽、分类标签、关闭按钮（`gui/spritesheet.png`）与容器物品渲染；
/// 本卡只呈现背景 + 标题，并在 ESC 时走 `player->closeContainer()`（ContainerClosePacket 触发）。
pub struct ContainerUi {
    pub base: ScreenBase,
    pub request: ContainerOpenRequest,
    /// 箱子侧物品快照（PORT-CLIENT-137，源 `ChestScreen::chestItems`）。
    pub container_items: Vec<Option<ItemInstance>>,
    /// 背包侧物品快照（源 `getItems(inventoryPane)`：库存槽 9.. 的 36 项）。
    pub inventory_items: Vec<Option<ItemInstance>>,
}

impl ContainerUi {
    pub fn new(mc_width: i32, mc_height: i32, request: ContainerOpenRequest) -> Self {
        ContainerUi {
            base: ScreenBase::new(mc_width, mc_height),
            request,
            container_items: Vec::new(),
            inventory_items: Vec::new(),
        }
    }

    pub fn mouse_moved(&mut self, physical_x: f32, physical_y: f32) {
        self.base.set_mouse(physical_x, physical_y);
    }

    /// 灌入两侧物品快照（窗口层每帧从 `Game::container_snapshot` 取得）。
    pub fn set_items(
        &mut self,
        container: Vec<Option<ItemInstance>>,
        inventory: Vec<Option<ItemInstance>>,
    ) {
        self.container_items = container;
        self.inventory_items = inventory;
    }

    /// 点击命中面板槽位：返回 `(side, 面板项序号)`；`side` 0=背包 / 1=箱子。
    /// 槽位 32×32（`InventoryPane` ItemSize=32），列数 = `pane.w / 32`。
    pub fn slot_at(&self, xm: i32, ym: i32) -> Option<(u8, usize)> {
        let layout = crate::chest_screen::setup_layout(self.base.width, self.base.height);
        let panes: [(u8, IntRect, usize); 2] = [
            (0, layout.inventory_pane, self.inventory_items.len()),
            (1, layout.chest_pane, self.container_items.len()),
        ];
        for (side, rect, len) in panes {
            if len == 0
                || xm < rect.x
                || ym < rect.y
                || xm >= rect.x + rect.w
                || ym >= rect.y + rect.h
            {
                continue;
            }
            let cols = (rect.w / 32).max(1);
            let col = (xm - rect.x) / 32;
            let row = (ym - rect.y) / 32;
            let idx = (row * cols + col) as usize;
            if col < cols && idx < len {
                return Some((side, idx));
            }
        }
        None
    }

    /// 源 `ChestScreen` 的槽位点击（本实现整组搬运，按下即触发；差异登记）。
    pub fn mouse_button(&mut self, pressed: bool) -> (Option<i32>, ScreenAction) {
        let id = self.base.mouse_button(pressed);
        let mut action = ScreenAction::None;
        if pressed && id.is_none() {
            if let Some((side, index)) = self.slot_at(self.base.xm, self.base.ym) {
                action = ScreenAction::ContainerSlot { side, index };
            }
        }
        (id, action)
    }

    /// 单面板的 32px 槽位（`gui.png` blit(200,46,16,16) 拉伸）+ 物品图标（`gui_blocks` 16×16）+ 数量。
    /// 超出面板矩形下端/右端的槽跳过（源 InventoryPane 可滚动；差异登记）。
    fn draw_pane(
        &self,
        p: &mut UiPainter,
        font: &Font,
        rect: IntRect,
        items: &[Option<ItemInstance>],
    ) {
        if items.is_empty() {
            return;
        }
        let cols = (rect.w / 32).max(1);
        for (idx, item) in items.iter().enumerate() {
            let col = (idx as i32) % cols;
            let row = (idx as i32) / cols;
            let x = rect.x + col * 32;
            let y = rect.y + row * 32;
            if x + 32 > rect.x + rect.w || y + 32 > rect.y + rect.h {
                continue;
            }
            p.quad(
                tex_name::GUI,
                x as f32,
                y as f32,
                (x + 32) as f32,
                (y + 32) as f32,
                200.0 / 256.0,
                46.0 / 256.0,
                216.0 / 256.0,
                62.0 / 256.0,
                0x00ff_ffff,
                255,
            );
            let Some(it) = item else { continue };
            p.bind(tex_name::GUI_BLOCKS);
            if let Some(verts) = crate::item_icon::render_gui_item_quad(
                &mut p.t,
                it.id,
                it.aux(),
                it.count,
                true,
                (x + 8) as f32,
                (y + 8) as f32,
                16.0,
                16.0,
            ) {
                p.push(verts);
            }
            p.bind(tex_name::FONT);
            if let Some(verts) = crate::hud::render_slot_text(
                font,
                &mut p.t,
                it.count,
                true,
                (x + 16) as f32,
                (y + 16) as f32,
                false,
            ) {
                p.push(verts);
            }
        }
    }

    /// 源 `ChestScreen::renderGameBehind() == false`（ChestScreen.cpp:393-396）：自带背景。
    pub fn render(&self, font: &Font) -> Vec<HudBatch> {
        let mut p = UiPainter::new();
        let w = self.base.width;
        let h = self.base.height;
        p.dirt_tile(0.0, 0.0, w as f32, h as f32, 0x404040, 255, 0.0);
        let layout = crate::chest_screen::setup_layout(w, h);
        // 源 `bHeader` = "Inventory"（左）、`bHeaderChest` = "Chest"（右）（ChestScreen.cpp:117-118）。
        p.draw_centered(
            font,
            "Inventory",
            layout.inventory_pane.x + layout.inventory_pane.w / 2,
            12,
            0xffff_ffffu32 as i32,
        );
        p.draw_centered(
            font,
            &self.request.title,
            layout.chest_pane.x + layout.chest_pane.w / 2,
            12,
            0xffff_ffffu32 as i32,
        );
        self.draw_pane(&mut p, font, layout.inventory_pane, &self.inventory_items);
        self.draw_pane(&mut p, font, layout.chest_pane, &self.container_items);
        p.finish()
    }
}

/// 选世界屏的窗口 UI（源 `SelectWorldScreen.cpp:227-486`）。
///
/// 差异登记：桌面版源的 `bWorldView`（进入/预览世界、TAB 切换）未实现；选中即回 `selectLevel`。
pub struct SelectWorldUi {
    pub base: ScreenBase,
    pub model: SelectWorldScreen,
    pub list: WorldList,
    /// `WorldList::commit` 的条目（源 `worldsList->levels`）。
    pub entries: Vec<WorldEntry>,
    /// 源 `loadLevelSource` 过滤后的存档表（`_tmp` 已剔除；与 `entries` 一一对应）。
    pub summaries: Vec<WorldSummary>,
    /// 当前选中条目（源 `worldsList->levels[worldsList->selectedItem]`）。
    pub selected: Option<WorldSummary>,
}

impl SelectWorldUi {
    pub fn new(mc_width: i32, mc_height: i32) -> Self {
        let base = ScreenBase::new(mc_width, mc_height);
        let (w, h) = (base.width, base.height);
        let mut model = SelectWorldScreen::new(w, h);
        model.setup_positions();
        let mut ui = SelectWorldUi {
            base,
            model,
            list: WorldList::new(w, h),
            entries: Vec::new(),
            summaries: Vec::new(),
            selected: None,
        };
        ui.sync_buttons();
        ui
    }

    /// 源 `init` 的 `buttons.push_back(&bDelete/&bCreate/&bBack)` 与 `delete.active` 同步。
    fn sync_buttons(&mut self) {
        self.base.buttons = buttons_from_world(&self.model);
    }

    /// 源 `init` + `loadLevelSource` + `commit`（SelectWorldScreen.cpp:383-399、:449-459）。
    pub fn reload(&mut self, summaries: Vec<WorldSummary>) {
        // 源 `loadLevelSource`：过滤 TempLevelId（`_tmp`）后装入列表。
        // 源 `loadLevelSource`（:455-458）：`if (levels[i].id != LevelStorageSource::TempLevelId)`。
        self.summaries = summaries
            .into_iter()
            .filter(|s| s.id != crate::world_storage::TEMP_LEVEL_ID)
            .collect();
        self.list.base.num_items = self.summaries.len() as i32;
        self.model.levels = self
            .summaries
            .iter()
            .map(|s| LevelSummary {
                id: s.id.clone(),
                name: s.name.clone(),
            })
            .collect();
        let entries: Vec<(String, String, String, String)> = self
            .summaries
            .iter()
            .map(|s| {
                // 源 `getDateString`（AppPlatform_win32.h:103-107）：`<s> s (UTC)`。
                let date = format!("{} s (UTC)", s.last_played);
                let game_type = match s.game_type {
                    1 => "Survival",
                    2 => "Creative",
                    _ => "Undefined",
                };
                (s.name.clone(), date, s.id.clone(), game_type.to_string())
            })
            .collect();
        self.entries = self.list.commit(&entries);
        self.sync_selected();
    }

    fn sync_selected(&mut self) {
        let idx = self.list.selected_item;
        self.model.selected_item = idx;
        self.selected = if idx >= 0 {
            self.summaries.get(idx as usize).cloned()
        } else {
            None
        };
        // 源 `tick` 末尾：`bDelete.active = isIndexValid(worldsList->selectedItem)`。
        self.model.update_delete_active();
        self.sync_buttons();
    }

    /// 源 `SelectWorldScreen::buttonClicked`（:244-274）。
    pub fn button_action(&mut self, id: i32) -> ScreenAction {
        match self.model.button_clicked(id) {
            SwClick::Back => ScreenAction::BackToStartMenu,
            SwClick::Create => ScreenAction::OpenCreateWorld {
                level_id: self.model.unique_level_name("perf"),
            },
            SwClick::Delete => match &self.selected {
                Some(s) => ScreenAction::OpenDeleteWorld {
                    dir: s.dir.clone(),
                    name: s.name.clone(),
                },
                None => ScreenAction::None,
            },
            SwClick::WorldView | SwClick::None => ScreenAction::None,
        }
    }

    pub fn mouse_moved(&mut self, physical_x: f32, physical_y: f32) {
        self.base.set_mouse(physical_x, physical_y);
    }

    pub fn mouse_button(&mut self, pressed: bool) -> (Option<i32>, ScreenAction) {
        let id = self.base.mouse_button(pressed);
        let action = match id {
            Some(id) => self.button_action(id),
            None => ScreenAction::None,
        };
        (id, action)
    }

    /// 源 `WorldSelectionList::tick` + `Screen::tick`；`mouse_down` 供列表 tick 判据。
    pub fn tick(&mut self, _now_ms: u64) -> bool {
        // 源 `tick`：`if (Mouse::isButtonDown(LEFT) || dragState == 0) return;`
        self.list.mouse_down = self.base.mouse_left;
        let changed = self.list.tick();
        self.sync_selected();
        changed
    }

    /// 源 `render` 的鼠标状态机（`RolledSelectionListH.cpp:101-166`）+ `WorldSelectionList::selectItem`（`:39-48`）。
    /// 返回 `take_picked_level` 的目录（源 `tick` 里 `hasPickedLevel` → `selectLevel`）。
    pub fn frame(&mut self, now_ms: u64) -> Option<String> {
        let xm = self.base.xm;
        let ym = self.base.ym;
        let is_down = self.base.mouse_left;
        let (slot, _cancelled) = self
            .list
            .base
            .handle_mouse(xm, ym, is_down, now_ms as i64, 0.0);
        if let Some(slot) = slot {
            // 源 `selectItem`：`selectedItem < 0 || selectedItem != item` 直接返回。
            if self.list.selected_item >= 0 && self.list.selected_item == slot {
                if let Some(s) = self.summaries.get(slot as usize) {
                    return Some(s.dir.clone());
                }
            }
        }
        None
    }

    /// 源 `SelectWorldScreen::render`（:419-447）。
    pub fn render(&self, font: &Font) -> Vec<HudBatch> {
        let mut p = UiPainter::new();
        let (w, h) = (self.base.width, self.base.height);
        p.dirt_tile(0.0, 0.0, w as f32, h as f32, 0x404040, 255, 0.0);
        // 列表区背景 + 条目 + 选中框。
        self.render_list(&mut p, font);
        p.render_buttons(&self.base, font);
        p.draw_centered(font, "Select world", w / 2, 8, 0x00ff_ffff);
        p.finish()
    }

    fn render_list(&self, p: &mut UiPainter, font: &Font) {
        let (w, h) = (self.base.width, self.base.height);
        let base = &self.list.base;
        let xo = self.list.get_pos(1.0);
        // 列表区：源构造 `RolledSelectionListH(width, height, 0, width, 26, height-32, 120)`。
        let y0 = 26.0;
        let y1 = (h - 32) as f32;
        p.list_background(0.0, y0, w as f32, y1, xo, 0x202020);
        let row_y = h / 2 - 48 + 8;
        let row_base_x = 0.0 - xo;
        for i in 0..base.num_items {
            let x = row_base_x + i as f32 * base.item_width as f32;
            if x > w as f32 || (x + base.item_width as f32) < 0.0 {
                continue;
            }
            // 源 `render`（RolledSelectionListH.cpp:206-235）：选中项先画框，再 `renderItem`。
            if base.render_selection && i == self.list.selected_item {
                let sy0 = h as f32 / 2.0 - 48.0 - 4.0;
                let sy1 = h as f32 / 2.0 + 48.0 - 4.0;
                let color = if base.component_selected {
                    0x7f89bf
                } else {
                    0x808080
                };
                p.quad(
                    tex_name::WHITE,
                    x - 1.0,
                    sy0,
                    x + base.item_width as f32 + 1.0,
                    sy1,
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    color,
                    255,
                );
                p.quad(
                    tex_name::WHITE,
                    x,
                    sy0 + 1.0,
                    x + base.item_width as f32,
                    sy1 - 1.0,
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    0x000000,
                    255,
                );
            }
            if let Some(e) = self.entries.get(i as usize) {
                p.world_item(font, e, x, row_y as f32, base.item_width, w);
            }
        }
        // 上下遮罩（源 `renderHoleBackground`，0x505050）：顶 26 / 底 height-32。
        p.dirt_tile(0.0, 0.0, w as f32, y0, 0x505050, 255, 0.0);
        p.dirt_tile(0.0, y1, w as f32, h as f32, 0x505050, 255, 0.0);
    }

    pub fn resize(&mut self, mc_width: i32, mc_height: i32) {
        self.base.resize(mc_width, mc_height);
        let (w, h) = (self.base.width, self.base.height);
        self.model.width = w;
        self.model.height = h;
        self.model.setup_positions();
        self.sync_buttons();
        self.list.base.width = w;
        self.list.base.height = h;
        self.list.base.x0 = 0.0;
        self.list.base.x1 = w as f32;
        self.list.base.y0 = 26.0;
        self.list.base.y1 = (h - 32) as f32;
    }
}

/// 源 `ConfirmScreen` + `DeleteWorldScreen`（ConfirmScreen.cpp:32-84、SelectWorldScreen.cpp:491-507）。
pub struct ConfirmUi {
    pub base: ScreenBase,
    pub title1: String,
    pub title2: String,
    pub parent: ConfirmParent,
}

/// 确认屏的父屏动作（源 `Screen::postResult` 的 parent->confirmResult）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmParent {
    /// DeleteWorldScreen：`postResult(true)` → `deleteLevel`；false → 回 SelectWorld。
    DeleteWorld { dir: String },
}

impl ConfirmUi {
    pub fn new(
        mc_width: i32,
        mc_height: i32,
        title1: &str,
        title2: &str,
        parent: ConfirmParent,
    ) -> Self {
        let mut base = ScreenBase::new(mc_width, mc_height);
        // 源 `ConfirmScreen::setupPositions`：yes(0)=Delete / no(1)=Cancel，宽 120 高 24。
        let bw = 120;
        let bh = 24;
        base.buttons.push(Button::new(0, 0, 0, bw, bh, "Delete"));
        base.buttons.push(Button::new(1, 0, 0, bw, bh, "Cancel"));
        let y = base.height / 6 + 72;
        base.buttons[0].elem.x = base.width / 2 - bw - 4;
        base.buttons[0].elem.y = y;
        base.buttons[1].elem.x = base.width / 2 + 4;
        base.buttons[1].elem.y = y;
        ConfirmUi {
            base,
            title1: title1.to_string(),
            title2: title2.to_string(),
            parent,
        }
    }

    pub fn mouse_moved(&mut self, physical_x: f32, physical_y: f32) {
        self.base.set_mouse(physical_x, physical_y);
    }

    pub fn mouse_button(&mut self, pressed: bool) -> (Option<i32>, ScreenAction) {
        let id = self.base.mouse_button(pressed);
        let action = match id {
            Some(0) => match &self.parent {
                ConfirmParent::DeleteWorld { dir } => {
                    ScreenAction::ConfirmDeleteWorld { dir: dir.clone() }
                }
            },
            Some(_) => ScreenAction::ReloadSelectWorld,
            None => ScreenAction::None,
        };
        (id, action)
    }

    pub fn key_pressed(&mut self, key: i32) -> Option<ScreenAction> {
        // 源 `ConfirmScreen::handleBackEvent`（:60-64）：ESC（isDown 后）→ `postResult(false)`。
        if key == mc_platform::window::key::ESCAPE {
            return Some(ScreenAction::ReloadSelectWorld);
        }
        None
    }

    /// 源 `ConfirmScreen::render`（:66-74）：泥土背景 + 两行标题 + 按钮。
    pub fn render(&self, font: &Font) -> Vec<HudBatch> {
        let mut p = UiPainter::new();
        let (w, h) = (self.base.width, self.base.height);
        p.dirt_tile(0.0, 0.0, w as f32, h as f32, 0x404040, 255, 0.0);
        p.draw_centered(font, &self.title1, w / 2, 50, 0x00ff_ffff);
        p.draw_centered(font, &self.title2, w / 2, 70, 0x00ff_ffff);
        p.render_buttons(&self.base, font);
        p.finish()
    }

    /// 源 `ConfirmScreen::setSize` → `setupPositions`（:49-58）。
    pub fn resize(&mut self, mc_width: i32, mc_height: i32) {
        self.base.resize(mc_width, mc_height);
        let bw = 120;
        let y = self.base.height / 6 + 72;
        if self.base.buttons.len() >= 2 {
            self.base.buttons[0].elem.x = self.base.width / 2 - bw - 4;
            self.base.buttons[0].elem.y = y;
            self.base.buttons[1].elem.x = self.base.width / 2 + 4;
            self.base.buttons[1].elem.y = y;
        }
    }
}

/// 选择模式屏（源 `SimpleChooseLevelScreen.cpp` WIN32 分支：Creative/Survival/Back）。
pub struct ChooseModeUi {
    pub base: ScreenBase,
    pub level_id: String,
    /// 源 `SimpleChooseLevelScreen::hasChosen`（:14、:74-75、:90）：选中一次后忽略后续模式点击。
    pub has_chosen: bool,
}

impl ChooseModeUi {
    pub fn new(mc_width: i32, mc_height: i32, level_id: String) -> Self {
        let base = ScreenBase::new(mc_width, mc_height);
        ChooseModeUi {
            base,
            level_id,
            has_chosen: false,
        }
    }

    /// 源 `SimpleChooseLevelScreen::setupPositions`（:45-54）。
    pub fn setup_positions(&mut self) {
        let w = self.base.width;
        let h = self.base.height;
        let ids = [1, 2, 3];
        let labels = ["Creative mode", "Survival mode", "Back"];
        self.base.buttons = ids
            .iter()
            .zip(labels.iter())
            .map(|(id, label)| Button::new(*id, 0, 0, 120, 24, label))
            .collect();
        self.base.buttons[0].elem.x = (w - 120) / 2;
        self.base.buttons[0].elem.y = h / 3 - 40;
        self.base.buttons[1].elem.x = (w - 120) / 2;
        self.base.buttons[1].elem.y = 2 * h / 3 - 40;
        self.base.buttons[2].elem.x = self.base.buttons[1].elem.x + 120 - 120;
        self.base.buttons[2].elem.y = h - 40;
    }

    pub fn mouse_moved(&mut self, physical_x: f32, physical_y: f32) {
        self.base.set_mouse(physical_x, physical_y);
    }

    pub fn mouse_button(&mut self, pressed: bool) -> (Option<i32>, ScreenAction) {
        let id = self.base.mouse_button(pressed);
        // 源 `buttonClicked`（:68-91）：先判 bBack 直接回 StartMenu，再 `if (hasChosen) return;`
        // 挡住重复模式点击，选中后置 `hasChosen = true` 再启动准备。
        let action = match id {
            Some(1) if !self.has_chosen => {
                self.has_chosen = true;
                ScreenAction::CreateWorld {
                    level_id: self.level_id.clone(),
                    game_type: 2, // Creative
                }
            }
            Some(2) if !self.has_chosen => {
                self.has_chosen = true;
                ScreenAction::CreateWorld {
                    level_id: self.level_id.clone(),
                    game_type: 1, // Survival
                }
            }
            Some(1) | Some(2) => ScreenAction::None,
            // 源 `buttonClicked` bBack：`setScreen(SCREEN_STARTMENU)`（:70-73）。
            Some(_) => ScreenAction::BackToStartMenu,
            None => ScreenAction::None,
        };
        (id, action)
    }

    /// 源 `SimpleChooseLevelScreen::render`（:56-66）：两行模式说明。
    pub fn render(&self, font: &Font) -> Vec<HudBatch> {
        let mut p = UiPainter::new();
        let (w, h) = (self.base.width, self.base.height);
        p.dirt_tile(0.0, 0.0, w as f32, h as f32, 0x404040, 255, 0.0);
        // 源 :61-62：
        //   drawCenteredString("Mobs, health and gather resources", w/2, bSurvival.y + bSurvival.height + 4)
        //   drawCenteredString("Unlimited resources and flying", w/2, bCreative.y + bCreative.height + 4)
        let color = 0xffcc_ccccu32 as i32;
        if let (Some(creative), Some(survival)) =
            (self.base.buttons.first(), self.base.buttons.get(1))
        {
            p.draw_centered(
                font,
                "Unlimited resources and flying",
                w / 2,
                creative.elem.y + creative.elem.height + 4,
                color,
            );
            p.draw_centered(
                font,
                "Mobs, health and gather resources",
                w / 2,
                survival.elem.y + survival.elem.height + 4,
                color,
            );
        }
        p.render_buttons(&self.base, font);
        p.finish()
    }

    pub fn resize(&mut self, mc_width: i32, mc_height: i32) {
        self.base.resize(mc_width, mc_height);
        self.setup_positions();
    }
}

/// 窗口当前屏幕（源 `Minecraft::screen`，`None` = 游戏内无屏幕）。
#[allow(clippy::large_enum_variant)]
pub enum WindowScreen {
    StartMenu(StartMenuUi),
    JoinGame(Box<JoinGameUi>),
    Progress(ProgressUi),
    /// 源 `InBedScreen`（in-game 屏；世界在背后渲染）。
    InBed(InBedUi),
    /// 容器界面（源 ChestScreen/FurnaceScreen 的最小呈现；ESC → closeContainer）。
    Container(ContainerUi),
    /// 选世界屏（源 `SelectWorldScreen`，PORT-CLIENT-126）。
    SelectWorld(Box<SelectWorldUi>),
    /// 选择模式屏（源 `SimpleChooseLevelScreen` WIN32 分支）。
    ChooseMode(Box<ChooseModeUi>),
    /// 确认屏（源 `ConfirmScreen` / `DeleteWorldScreen`）。
    Confirm(Box<ConfirmUi>),
}

impl WindowScreen {
    /// 每 tick（20Hz，源 `Minecraft::tick` 的 `screen->tick()`）。
    pub fn tick(&mut self, now_ms: u64) {
        match self {
            WindowScreen::StartMenu(ui) => ui.tick(),
            WindowScreen::JoinGame(ui) => ui.tick(now_ms),
            WindowScreen::Progress(ui) => ui.tick(),
            WindowScreen::SelectWorld(ui) => {
                ui.tick(now_ms);
            }
            WindowScreen::ChooseMode(_) | WindowScreen::Confirm(_) => {}
            WindowScreen::InBed(_) | WindowScreen::Container(_) => {}
        }
    }

    /// 源 `Screen::renderGameBehind()`：InBedScreen 继承默认 true（世界/HUD 在背后）；
    /// `ChestScreen::renderGameBehind() == false`（ChestScreen.cpp:393-396）→ 容器屏不渲染世界/HUD。
    pub fn renders_world_behind(&self) -> bool {
        matches!(self, WindowScreen::InBed(_))
    }

    /// 每帧（源 `screen->render` 内的滚动/选中状态机）。
    pub fn frame(&mut self, now_ms: u64) -> ScreenAction {
        match self {
            WindowScreen::JoinGame(ui) => ui.frame(now_ms),
            WindowScreen::SelectWorld(ui) => match ui.frame(now_ms) {
                Some(dir) => ScreenAction::LoadWorld { dir },
                None => ScreenAction::None,
            },
            _ => ScreenAction::None,
        }
    }

    pub fn mouse_moved(&mut self, physical_x: f32, physical_y: f32) {
        match self {
            WindowScreen::StartMenu(ui) => ui.mouse_moved(physical_x, physical_y),
            WindowScreen::JoinGame(ui) => ui.mouse_moved(physical_x, physical_y),
            WindowScreen::Progress(ui) => ui.mouse_moved(physical_x, physical_y),
            WindowScreen::InBed(ui) => ui.mouse_moved(physical_x, physical_y),
            WindowScreen::Container(ui) => ui.mouse_moved(physical_x, physical_y),
            WindowScreen::SelectWorld(ui) => ui.mouse_moved(physical_x, physical_y),
            WindowScreen::ChooseMode(ui) => ui.mouse_moved(physical_x, physical_y),
            WindowScreen::Confirm(ui) => ui.mouse_moved(physical_x, physical_y),
        }
    }

    /// 左键 press/release；release 命中按钮返回 (按钮 id, 动作)。
    pub fn mouse_button(&mut self, pressed: bool) -> (Option<i32>, ScreenAction) {
        match self {
            WindowScreen::StartMenu(ui) => ui.mouse_button(pressed),
            WindowScreen::JoinGame(ui) => ui.mouse_button(pressed),
            WindowScreen::Progress(ui) => (ui.base.mouse_button(pressed), ScreenAction::None),
            WindowScreen::InBed(ui) => ui.mouse_button(pressed),
            WindowScreen::Container(ui) => ui.mouse_button(pressed),
            WindowScreen::SelectWorld(ui) => ui.mouse_button(pressed),
            WindowScreen::ChooseMode(ui) => ui.mouse_button(pressed),
            WindowScreen::Confirm(ui) => ui.mouse_button(pressed),
        }
    }

    /// 源 `Screen::keyPressed`（Screen.cpp:154-159）/ `InBedScreen` / `BaseContainerScreen::keyPressed`：
    /// ESC：普通屏 → `setScreen(NULL)`（level 未生成 → StartMenu）；InBed → 直接关屏；容器 → `player->closeContainer()`。
    pub fn key_pressed(&mut self, key: i32) -> Option<ScreenAction> {
        if key != mc_platform::window::key::ESCAPE {
            return None;
        }
        match self {
            WindowScreen::StartMenu(_) | WindowScreen::JoinGame(_) | WindowScreen::Progress(_) => {
                Some(ScreenAction::CloseScreen)
            }
            WindowScreen::InBed(_) => Some(ScreenAction::CloseInGameScreen),
            WindowScreen::Container(ui) => {
                Some(ScreenAction::CloseContainer(ui.request.container_id))
            }
            // 源 `Screen::keyPressed(ESC)` → `setScreen(NULL)`；`level == NULL` → StartMenu。
            WindowScreen::SelectWorld(_) | WindowScreen::ChooseMode(_) => {
                Some(ScreenAction::BackToStartMenu)
            }
            WindowScreen::Confirm(ui) => ui.key_pressed(key),
        }
    }

    pub fn render(&self, font: &Font, textures: &Textures, now_ms: u64) -> Vec<HudBatch> {
        match self {
            WindowScreen::StartMenu(ui) => ui.render(font, textures),
            WindowScreen::JoinGame(ui) => ui.render(font, now_ms),
            WindowScreen::Progress(ui) => ui.render(font, now_ms),
            WindowScreen::InBed(ui) => ui.render(font),
            WindowScreen::Container(ui) => ui.render(font),
            WindowScreen::SelectWorld(ui) => ui.render(font),
            WindowScreen::ChooseMode(ui) => ui.render(font),
            WindowScreen::Confirm(ui) => ui.render(font),
        }
    }

    pub fn resize(&mut self, mc_width: i32, mc_height: i32, font: &Font) {
        match self {
            WindowScreen::StartMenu(ui) => ui.resize(mc_width, mc_height, font),
            WindowScreen::JoinGame(ui) => ui.resize(mc_width, mc_height),
            WindowScreen::Progress(ui) => ui.base.resize(mc_width, mc_height),
            WindowScreen::InBed(ui) => ui.resize(mc_width, mc_height),
            WindowScreen::Container(ui) => ui.base.resize(mc_width, mc_height),
            WindowScreen::SelectWorld(ui) => ui.resize(mc_width, mc_height),
            WindowScreen::ChooseMode(ui) => ui.resize(mc_width, mc_height),
            WindowScreen::Confirm(ui) => ui.resize(mc_width, mc_height),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mc_net::raknet_instance::{SystemAddress, APP_IDENTIFIER};

    fn server(name: &str, ip: [u8; 4], port: u16) -> PingedCompatibleServer {
        PingedCompatibleServer {
            name: name.to_string(),
            address: SystemAddress {
                binary_address: u32::from_le_bytes(ip),
                port,
            },
            ping_time: 0,
            is_special: false,
        }
    }

    fn push_server(ui: &mut JoinGameUi, name: &str, idx: u32) {
        let addr = SystemAddress {
            binary_address: u32::from_le_bytes([10, 0, (idx / 250) as u8, (idx % 250) as u8]),
            port: 19132,
        };
        ui.discovery.instance.handle_unconnected_pong(
            &format!("MCCPP;Demo;{name}"),
            addr,
            idx as u64,
            APP_IDENTIFIER,
            false,
        );
    }

    fn test_font() -> Font {
        let textures = Textures::load_default();
        crate::play::load_font(&textures)
    }

    #[test]
    fn join_game_layout_matches_source() {
        let ui = JoinGameUi::new(1024, 640, 2002, "Steve", 0);
        // 源 width/height = (int)(width * InvGuiScale)（现有 Rust HUD 同用 1/3）
        assert_eq!(ui.base.width, 341);
        assert_eq!(ui.base.height, 213);
        assert_eq!(ui.base.mc_width, 1024);
        assert_eq!(ui.base.mc_height, 640);
        // 源 JoinGameScreen::setupPositions：yBase = height - 26；width = 120；
        // bJoin.x = width/2 - 4 - 120；bBack.x = width/2 + 4
        let join = &ui.base.buttons[0];
        let back = &ui.base.buttons[1];
        assert_eq!((join.id, join.elem.x, join.elem.y), (2, 46, 187));
        assert_eq!((join.elem.width, join.elem.height), (120, 24));
        assert_eq!((back.id, back.elem.x, back.elem.y), (3, 174, 187));
        assert_eq!((back.elem.width, back.elem.height), (120, 24));
        assert!(!join.elem.active);
        assert!(back.elem.active);
        // AvailableGamesList(minecraft, width, height, 24, height - 30, 28)
        assert_eq!(ui.list.y0, 24.0);
        assert_eq!(ui.list.y1, 183.0);
        assert_eq!(ui.list.item_height, 28);
    }

    #[test]
    fn join_game_tick_refreshes_list_and_join_active() {
        let mut ui = JoinGameUi::new(1024, 640, 2002, "Steve", 0);
        push_server(&mut ui, "A", 1);
        push_server(&mut ui, "B", 2);
        ui.tick(100);
        assert_eq!(ui.model.copied_server_list.len(), 2);
        assert_eq!(ui.list.num_items, 2);
        assert!(!ui.base.buttons[0].elem.active);
        ui.model.select_item(1);
        ui.tick(120);
        assert!(ui.model.join_active);
        assert!(ui.base.buttons[0].elem.active);
        // 第二轮 tick 保持选择与刷新名称（同 PORT-NET-120 模型语义）
        ui.tick(140);
        assert_eq!(ui.model.selected_item, 1);
    }

    #[test]
    fn join_game_button_click_join_and_back() {
        let mut ui = JoinGameUi::new(1024, 640, 2002, "Steve", 0);
        push_server(&mut ui, "A", 1);
        push_server(&mut ui, "B", 2);
        ui.tick(100);
        ui.model.select_item(0);
        ui.tick(120);
        // 点击 bJoin（中心）
        let (cx, cy) = (
            ui.base.buttons[0].elem.x + 60,
            ui.base.buttons[0].elem.y + 12,
        );
        // GUI → 物理坐标（x * mc_width / width, (y + 1) * mc_height / height）
        let px = cx as f32 * 1024.0 / 341.0;
        let py = (cy + 1) as f32 * 640.0 / 213.0;
        ui.mouse_moved(px, py);
        let (id, action) = ui.mouse_button(true);
        assert!(id.is_none());
        assert_eq!(action, ScreenAction::None);
        let (id, action) = ui.mouse_button(false);
        assert_eq!(id, Some(2));
        match &action {
            ScreenAction::JoinServer(s) => {
                assert_eq!(s.name, "A");
                assert_eq!(s.address, server("A", [10, 0, 0, 1], 19132).address);
            }
            other => panic!("应返回 JoinServer，实际 {other:?}"),
        }
        assert!(!ui.model.join_active);
        assert!(!ui.base.buttons[0].elem.active);
        assert!(!ui.base.buttons[1].elem.active);
        // Back 按钮
        let mut ui2 = JoinGameUi::new(1024, 640, 2002, "Steve", 0);
        let (bx, by) = (
            ui2.base.buttons[1].elem.x + 60,
            ui2.base.buttons[1].elem.y + 12,
        );
        let px = bx as f32 * 1024.0 / 341.0;
        let py = (by + 1) as f32 * 640.0 / 213.0;
        ui2.mouse_moved(px, py);
        ui2.mouse_button(true);
        let (id, action) = ui2.mouse_button(false);
        assert_eq!(id, Some(3));
        assert_eq!(action, ScreenAction::BackToStartMenu);
    }

    #[test]
    fn join_game_list_drag_scrolls_and_caps() {
        let mut ui = JoinGameUi::new(1024, 640, 2002, "Steve", 0);
        for i in 0..10 {
            push_server(&mut ui, &format!("S{i}"), i + 1);
        }
        ui.tick(100);
        assert_eq!(ui.list.num_items, 10);
        let x_phys = 170.0 * 1024.0 / 341.0;
        let y_phys = |gui_y: i32| (gui_y + 1) as f32 * 640.0 / 213.0;
        // 源 dragState 初值 DRAG_OUTSIDE(-2)：首次按住不拖动，首次释放后回到 NO_DRAG（-1）。
        ui.mouse_moved(x_phys, y_phys(100));
        ui.mouse_button(true);
        ui.frame(100);
        assert_eq!(ui.list.drag_state, crate::selection_list::DRAG_OUTSIDE);
        ui.mouse_button(false);
        ui.frame(120);
        assert_eq!(ui.list.drag_state, crate::selection_list::NO_DRAG);
        // 每轮：在 y=100 按住（首帧 NO_DRAG→DRAG_SKIP，次帧记录），再移到 y=40 拖动（yo += 60）。
        let mut t = 1000i64;
        for _ in 0..2 {
            ui.mouse_moved(x_phys, y_phys(100));
            ui.mouse_button(true);
            ui.frame(t as u64);
            ui.frame((t + 10) as u64);
            ui.mouse_moved(x_phys, y_phys(40));
            ui.frame((t + 20) as u64);
            ui.mouse_button(false);
            ui.frame((t + 30) as u64);
            t += 100;
        }
        // capYPosition 上限 = 10*28 - (183-24-4) = 125
        let max = ui.list.get_max_position() as f32 - (ui.list.y1 - ui.list.y0 - 4.0);
        assert_eq!(ui.list.yo, max);
        // 释放不 panic；dragState 回到 NO_DRAG
        assert_eq!(ui.list.drag_state, crate::selection_list::NO_DRAG);
    }

    #[test]
    fn join_game_render_batches_cover_textures_and_text() {
        let font = test_font();
        let mut ui = JoinGameUi::new(1024, 640, 2002, "Steve", 0);
        push_server(&mut ui, "Alpha", 1);
        push_server(&mut ui, "Beta", 2);
        ui.tick(100);
        ui.model.select_item(0);
        ui.tick(120);
        let batches = ui.render(&font, 1500);
        let names: Vec<&str> = batches.iter().map(|b| b.texture).collect();
        // 顺序：背景 DIRT（首）→ 列表 DIRT → 选中行 WHITE → 行文字 FONT → 洞背景 DIRT → 渐隐 WHITE → 按钮 GUI/FONT → 状态文本 FONT
        assert_eq!(names.first(), Some(&tex_name::DIRT));
        assert!(names.contains(&tex_name::GUI));
        assert!(names.contains(&tex_name::WHITE));
        assert!(names.contains(&tex_name::FONT));
        assert!(batches.iter().all(|b| !b.verts.is_empty()));
        // 按钮背景批次顶点为白色（GuiComponent::blit 不设色，由 UI 层补白）
        let gui_batch = batches.iter().find(|b| b.texture == tex_name::GUI).unwrap();
        assert!(gui_batch.verts.iter().all(|v| v.color == 0xffff_ffff));
    }

    #[test]
    fn start_menu_layout_and_actions() {
        let font = test_font();
        let ui = StartMenuUi::new(1024, 640, &font);
        assert_eq!(ui.base.width, 341);
        assert_eq!(ui.base.height, 213);
        // 按钮顺序：host(2), join(3), options(4)
        let ids: Vec<i32> = ui.base.buttons.iter().map(|b| b.id).collect();
        assert_eq!(ids, vec![2, 3, 4]);
        assert!(ui.base.buttons.iter().all(|b| b.elem.active));
        assert_eq!(ui.button_action(3), ScreenAction::OpenJoinGame);
        assert_eq!(ui.button_action(2), ScreenAction::OpenSelectWorld);
        assert_eq!(ui.button_action(4), ScreenAction::None);
        // 源布局：yBase = height/2 + 25；host.y = yBase - 28；join.y = yBase；options.y = yBase + 30
        let y_base = 213 / 2 + 25;
        assert_eq!(ui.menu.host.y, y_base - 28);
        assert_eq!(ui.menu.join.y, y_base);
        assert_eq!(ui.menu.options.y, y_base + 28 + 2);
        assert_eq!(ui.menu.host.x, (341 - 160) / 2);
    }

    #[test]
    fn start_menu_render_includes_title_and_text() {
        let font = test_font();
        let textures = Textures::load_default();
        let ui = StartMenuUi::new(1024, 640, &font);
        let batches = ui.render(&font, &textures);
        let names: Vec<&str> = batches.iter().map(|b| b.texture).collect();
        assert_eq!(names.first(), Some(&tex_name::DIRT));
        assert!(names.contains(&tex_name::TITLE));
        assert!(names.contains(&tex_name::GUI));
        assert!(names.contains(&tex_name::FONT));
        assert!(batches.iter().all(|b| !b.verts.is_empty()));
    }

    #[test]
    fn progress_render_and_spinner() {
        let font = test_font();
        let ui = ProgressUi::new(1024, 640);
        let batches = ui.render(&font, 500);
        let names: Vec<&str> = batches.iter().map(|b| b.texture).collect();
        assert_eq!(names.first(), Some(&tex_name::DIRT));
        assert!(names.contains(&tex_name::WHITE));
        assert!(names.contains(&tex_name::FONT));
        assert!(batches.iter().all(|b| !b.verts.is_empty()));
        // spinner 相位：((int)(5.5 * t)) % 4
        assert_eq!(spinner_index(0), 0);
        assert_eq!(spinner_index(500), 2); // 5.5*0.5 = 2.75 → 2
        assert_eq!(spinner_index(1000), 1); // 5.5 → 5 % 4 = 1
    }

    #[test]
    fn gui_coordinate_conversion_matches_screen() {
        let base = ScreenBase::new(1024, 640);
        assert_eq!(base.to_gui_coordinate(0, 0), (0, -1));
        // xm = x * 341 / 1024; ym = y * 213 / 640 - 1
        assert_eq!(base.to_gui_coordinate(512, 320), (170, 105));
        assert_eq!(base.to_gui_coordinate(1024, 640), (341, 212));
    }

    #[test]
    fn escape_returns_close_screen_for_all_screens() {
        let mut screen = WindowScreen::Progress(ProgressUi::new(1024, 640));
        assert_eq!(
            screen.key_pressed(mc_platform::window::key::ESCAPE),
            Some(ScreenAction::CloseScreen)
        );
        assert_eq!(screen.key_pressed(b'A' as i32), None);
    }

    #[test]
    fn in_bed_screen_layout_and_actions() {
        let mut ui = InBedUi::new(1024, 640);
        assert_eq!(ui.base.width, 341);
        assert_eq!(ui.base.height, 213);
        let b = &ui.base.buttons[0];
        // 源 InBedScreen::setupPositions：width=width/2；height=(int)(height*0.2)；
        // y = height - (int)(height*1.5)；x = width/2 - width/2
        assert_eq!(b.elem.width, 170);
        assert_eq!(b.elem.height, 42);
        assert_eq!(b.elem.y, 150);
        assert_eq!(b.elem.x, 85);
        let cx = b.elem.x + b.elem.width / 2;
        let cy = b.elem.y + b.elem.height / 2;
        let px = cx as f32 * 1024.0 / 341.0;
        let py = (cy + 1) as f32 * 640.0 / 213.0;
        ui.mouse_moved(px, py);
        ui.mouse_button(true);
        let (id, action) = ui.mouse_button(false);
        assert_eq!(id, Some(1));
        assert_eq!(action, ScreenAction::LeaveBed);
        let mut screen = WindowScreen::InBed(ui);
        assert!(screen.renders_world_behind());
        assert_eq!(
            screen.key_pressed(mc_platform::window::key::ESCAPE),
            Some(ScreenAction::CloseInGameScreen)
        );
    }

    fn world_summary(id: &str, name: &str, last_played: i32, game_type: i32) -> WorldSummary {
        WorldSummary {
            dir: format!("root/{id}"),
            id: id.to_string(),
            name: name.to_string(),
            last_played,
            game_type,
        }
    }

    #[test]
    fn select_world_layout_and_actions() {
        let mut ui = SelectWorldUi::new(1024, 640);
        assert_eq!(ui.base.width, 341);
        assert_eq!(ui.base.height, 213);
        // 源 `init` 的按钮顺序：Delete(1) / Create new(2) / Back(3)。
        let ids: Vec<i32> = ui.base.buttons.iter().map(|b| b.id).collect();
        assert_eq!(ids, vec![1, 2, 3]);
        assert!(!ui.base.buttons[0].elem.active, "初始无选中 → Delete 禁用");
        // 源 setupPositions（SelectWorldScreen.cpp:401-417）：yBase = height - 28，宽 84。
        assert_eq!(ui.base.buttons[0].elem.y, 213 - 28);
        assert_eq!(ui.base.buttons[1].elem.y, 213 - 28);
        assert_eq!(ui.base.buttons[2].elem.y, 213 - 28);
        assert_eq!(ui.base.buttons[0].elem.width, 84);
        assert_eq!(ui.base.buttons[1].elem.width, 84);
        assert_eq!(ui.base.buttons[2].elem.width, 84);
        assert_eq!(ui.base.buttons[0].elem.x, 341 / 2 - 4 - 84 - 42);
        assert_eq!(ui.base.buttons[1].elem.x, 341 / 2 - 42);
        assert_eq!(ui.base.buttons[2].elem.x, 341 / 2 + 4 + 84 - 42);
        // Back → StartMenu；无选中时 Delete 无动作。
        assert_eq!(ui.button_action(3), ScreenAction::BackToStartMenu);
        assert_eq!(ui.button_action(1), ScreenAction::None);
    }

    #[test]
    fn select_world_reload_filters_temp_and_builds_rows() {
        let mut ui = SelectWorldUi::new(1024, 640);
        ui.reload(vec![
            world_summary("w2", "Two", 300, 1),
            world_summary("w1", "One", 100, 2),
            world_summary("_LastJoinedServer", "Temp", 999, 1),
        ]);
        assert_eq!(ui.summaries.len(), 2, "源 loadLevelSource 过滤 TempLevelId");
        assert_eq!(ui.list.base.num_items, 2);
        assert_eq!(ui.entries.len(), 2);
        // 源 commit：预览图名恒 gui/default_world.png；四行 = name/date/id/gameType。
        assert_eq!(ui.entries[0].image_name, "gui/default_world.png");
        assert_eq!(ui.entries[0].name, "Two");
        assert_eq!(ui.entries[0].date, "300 s (UTC)");
        assert_eq!(ui.entries[0].id, "w2");
        assert_eq!(ui.entries[0].game_type, "Survival");
        assert_eq!(ui.entries[1].game_type, "Creative");
        assert_eq!(ui.entries[1].date, "100 s (UTC)");
        assert!(ui.base.buttons[0].elem.active, "有选中 → Delete 启用");
    }

    #[test]
    fn select_world_create_and_delete_actions() {
        let mut ui = SelectWorldUi::new(1024, 640);
        ui.reload(vec![world_summary("perf", "Existing", 1, 1)]);
        // 源 `tick` WIN32：`getUniqueLevelName("perf")` → "perf-"。
        assert_eq!(
            ui.button_action(2),
            ScreenAction::OpenCreateWorld {
                level_id: "perf-".to_string()
            }
        );
        // 源 `buttonClicked` bDelete → DeleteWorldScreen。
        assert_eq!(
            ui.button_action(1),
            ScreenAction::OpenDeleteWorld {
                dir: "root/perf".to_string(),
                name: "Existing".to_string(),
            }
        );
    }

    #[test]
    fn select_world_render_batches_contain_dirt_preview_and_title() {
        let font = test_font();
        let mut ui = SelectWorldUi::new(1024, 640);
        ui.reload(vec![world_summary("w1", "One", 100, 1)]);
        let batches = ui.render(&font);
        let names: Vec<&str> = batches.iter().map(|b| b.texture).collect();
        assert_eq!(names.first(), Some(&tex_name::DIRT));
        assert!(names.contains(&tex_name::DEFAULT_WORLD));
        assert!(names.contains(&tex_name::FONT));
        assert!(names.contains(&tex_name::GUI));
    }

    #[test]
    fn delete_confirm_layout_and_results() {
        let mut ui = ConfirmUi::new(
            1024,
            640,
            "Are you sure you want to delete this world?",
            "'W' will be lost forever!",
            ConfirmParent::DeleteWorld {
                dir: "root/w".to_string(),
            },
        );
        // 源 ConfirmScreen::setupPositions（:49-58）：120×24，y = height/6 + 72。
        assert_eq!(ui.base.buttons.len(), 2);
        assert_eq!(ui.base.buttons[0].elem.width, 120);
        assert_eq!(ui.base.buttons[0].elem.height, 24);
        assert_eq!(ui.base.buttons[0].elem.x, 341 / 2 - 124);
        assert_eq!(ui.base.buttons[1].elem.x, 341 / 2 + 4);
        assert_eq!(ui.base.buttons[0].elem.y, 213 / 6 + 72);
        assert_eq!(ui.base.buttons[0].id, 0);
        assert_eq!(ui.base.buttons[1].id, 1);
        // 源 `buttonClicked`：id==0 → postResult(true)。
        let (id, action) = ui.mouse_button(false);
        assert!(id.is_none());
        assert_eq!(action, ScreenAction::None);
        let b = ui.base.buttons[0].elem;
        let px = (b.x + b.width / 2) as f32 * 1024.0 / 341.0;
        let py = (b.y + b.height / 2 + 1) as f32 * 640.0 / 213.0;
        ui.mouse_moved(px, py);
        ui.mouse_button(true);
        let (id, action) = ui.mouse_button(false);
        assert_eq!(id, Some(0));
        assert_eq!(
            action,
            ScreenAction::ConfirmDeleteWorld {
                dir: "root/w".to_string()
            }
        );
        // ESC → postResult(false)
        assert_eq!(
            ui.key_pressed(mc_platform::window::key::ESCAPE),
            Some(ScreenAction::ReloadSelectWorld)
        );
    }

    #[test]
    fn choose_mode_layout_and_actions() {
        let mut ui = ChooseModeUi::new(1024, 640, "perf".to_string());
        ui.setup_positions();
        assert_eq!(ui.base.buttons.len(), 3);
        // 源 SimpleChooseLevelScreen::setupPositions（:45-54）：
        //   creative.y = h/3 - 40; survival.y = 2h/3 - 40; back.x = survival.x; back.y = h - 40。
        assert_eq!(ui.base.buttons[0].elem.x, (341 - 120) / 2);
        assert_eq!(ui.base.buttons[0].elem.y, 213 / 3 - 40);
        assert_eq!(ui.base.buttons[1].elem.y, 2 * 213 / 3 - 40);
        assert_eq!(ui.base.buttons[2].elem.x, (341 - 120) / 2);
        assert_eq!(ui.base.buttons[2].elem.y, 213 - 40);
        assert_eq!(
            ui.base.buttons.iter().map(|b| b.id).collect::<Vec<i32>>(),
            vec![1, 2, 3]
        );
        // Creative(1) → CreateWorld(game_type=2)
        let b = ui.base.buttons[0].elem;
        let px = (b.x + b.width / 2) as f32 * 1024.0 / 341.0;
        let py = (b.y + b.height / 2 + 1) as f32 * 640.0 / 213.0;
        ui.mouse_moved(px, py);
        ui.mouse_button(true);
        let (id, action) = ui.mouse_button(false);
        assert_eq!(id, Some(1));
        assert_eq!(
            action,
            ScreenAction::CreateWorld {
                level_id: "perf".to_string(),
                game_type: 2
            }
        );
    }

    #[test]
    fn choose_mode_ignores_repeat_choice_but_back_still_works() {
        let mut ui = ChooseModeUi::new(1024, 640, "perf".to_string());
        ui.setup_positions();
        let click = |ui: &mut ChooseModeUi, idx: usize| {
            let b = ui.base.buttons[idx].elem;
            let px = (b.x + b.width / 2) as f32 * 1024.0 / 341.0;
            let py = (b.y + b.height / 2 + 1) as f32 * 640.0 / 213.0;
            ui.mouse_moved(px, py);
            ui.mouse_button(true);
            ui.mouse_button(false)
        };
        let (_, first) = click(&mut ui, 0);
        assert!(matches!(
            first,
            ScreenAction::CreateWorld { game_type: 2, .. }
        ));
        assert!(ui.has_chosen);
        // 源 `buttonClicked`（:74-75）：`if (hasChosen) return;` → 再次选模式不再触发。
        let (id, second) = click(&mut ui, 1);
        assert_eq!(id, Some(2));
        assert_eq!(second, ScreenAction::None);
        // bBack 判断在 hasChosen 之前（:70-73）→ 仍回 StartMenu。
        let (_, back) = click(&mut ui, 2);
        assert_eq!(back, ScreenAction::BackToStartMenu);
    }

    #[test]
    fn container_screen_esc_closes_with_id() {
        let request = ContainerOpenRequest {
            container_id: 7,
            type_: 0,
            size: 27,
            title: "Chest".to_string(),
            pos: None,
        };
        let mut screen = WindowScreen::Container(ContainerUi::new(1024, 640, request));
        let font = test_font();
        let batches = match &screen {
            WindowScreen::Container(ui) => ui.render(&font),
            _ => unreachable!(),
        };
        assert_eq!(batches.first().map(|b| b.texture), Some(tex_name::DIRT));
        assert!(batches.iter().any(|b| b.texture == tex_name::FONT));
        // 源 ChestScreen::renderGameBehind() == false → 容器屏不渲染世界
        assert!(!screen.renders_world_behind());
        assert_eq!(
            screen.key_pressed(mc_platform::window::key::ESCAPE),
            Some(ScreenAction::CloseContainer(7))
        );
    }

    /// PORT-CLIENT-137：容器屏槽位命中、点击动作与物品/数量渲染。
    #[test]
    fn container_slot_hit_test_and_item_render() {
        let request = ContainerOpenRequest {
            container_id: 0,
            type_: 0,
            size: 27,
            title: "Chest".to_string(),
            pos: Some((2, 70, 2)),
        };
        let mut ui = ContainerUi::new(1024, 640, request);
        ui.set_items(
            vec![Some(ItemInstance::new(1, 10, 0))],
            vec![Some(ItemInstance::new(3, 5, 0))],
        );
        let layout = crate::chest_screen::setup_layout(ui.base.width, ui.base.height);
        let inv0 = (layout.inventory_pane.x + 16, layout.inventory_pane.y + 16);
        let chest0 = (layout.chest_pane.x + 16, layout.chest_pane.y + 16);
        assert_eq!(ui.slot_at(inv0.0, inv0.1), Some((0, 0)), "背包面板槽 0");
        assert_eq!(ui.slot_at(chest0.0, chest0.1), Some((1, 0)), "箱子面板槽 0");
        assert_eq!(ui.slot_at(0, 0), None, "标题区域不命中槽位");
        // 左键按下命中背包槽 → ContainerSlot 动作（整组搬运）。
        ui.base.xm = inv0.0;
        ui.base.ym = inv0.1;
        let (id, action) = ui.mouse_button(true);
        assert_eq!(id, None);
        assert_eq!(action, ScreenAction::ContainerSlot { side: 0, index: 0 });
        // 渲染：dirt 背景 + 槽位 gui + 物品图标 gui_blocks + 数量文本 font。
        let font = test_font();
        let batches = ui.render(&font);
        assert_eq!(batches.first().map(|b| b.texture), Some(tex_name::DIRT));
        assert!(
            batches.iter().any(|b| b.texture == tex_name::GUI),
            "槽位背景"
        );
        assert!(
            batches.iter().any(|b| b.texture == tex_name::GUI_BLOCKS),
            "物品图标"
        );
        assert!(
            batches.iter().any(|b| b.texture == tex_name::FONT),
            "数量文本"
        );
    }
}
