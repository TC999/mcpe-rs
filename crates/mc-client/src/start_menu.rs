//! 开始菜单屏幕（源 `client/gui/screens/StartMenuScreen.cpp`）。
//!
//! 对应 PORT-CLIENT-013：按钮布局、许可证状态机、点击动作、标题/版本/版权渲染。
//! 纹理与 `Minecraft` 状态作为输入。

use crate::font::Font;
use mc_render::tesselator::{Tesselator, Vertex};

/// 源 `Button` 在菜单中的最小视图。
#[derive(Debug, Clone, PartialEq)]
pub struct MenuButton {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub msg: &'static str,
    pub active: bool,
}

/// 源 `StartMenuScreen::buttonClicked` 的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuClick {
    SelectWorld,
    JoinGame,
    OptionsScreen,
    BuyGame,
    None,
}

/// 源 `_updateLicense` 的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenseAction {
    /// 许可证未就绪 → 按钮全部禁用。
    Disable,
    /// 许可证正常 → 按钮启用。
    Enable,
    /// 许可证无效 → 打开 InvalidLicenseScreen。
    OpenInvalid,
}

/// 源 `StartMenuScreen` 的可测状态。
#[derive(Debug, Clone)]
pub struct StartMenu {
    pub width: i32,
    pub height: i32,
    pub host: MenuButton,
    pub join: MenuButton,
    pub options: MenuButton,
    pub buy: MenuButton,
    pub test: MenuButton,
    /// 源 `copyright = "\xffMojang AB"`（首字节 0xFF）。
    pub copyright: Vec<u8>,
    pub version: String,
    pub copyright_pos_x: i32,
    pub version_pos_x: i32,
    pub blit_offset: f32,
}

impl StartMenu {
    /// 源构造器（`StartMenuScreen.cpp:29-36`）。
    pub fn new(width: i32, height: i32) -> Self {
        let mk = |id: i32, w: i32, h: i32, msg: &'static str| MenuButton {
            id,
            x: 0,
            y: 0,
            width: w,
            height: h,
            msg,
            active: true,
        };
        StartMenu {
            width,
            height,
            host: mk(2, 160, 24, "Start Game"),
            join: mk(3, 160, 24, "Join Game"),
            options: mk(4, 78, 22, "Options"),
            buy: mk(5, 78, 22, "Buy"),
            test: mk(999, 78, 22, "Create"),
            copyright: b"\xffMojang AB".to_vec(),
            version: String::new(),
            copyright_pos_x: 0,
            version_pos_x: 0,
            blit_offset: 0.0,
        }
    }

    /// 源 `StartMenuScreen::init`（`:46-96`）：版本串、默认禁用按钮。
    pub fn init(&mut self, version_string: &str) {
        self.version = version_string.to_string();
        self.join.active = false;
        self.host.active = false;
        self.options.active = false;
    }

    /// 源 `StartMenuScreen::setupPositions`（`:98-121`）。
    pub fn setup_positions(&mut self, font: &Font) {
        let y_base = self.height / 2 + 25;

        self.host.y = y_base - 28;
        self.join.y = y_base;
        self.options.y = y_base + 28 + 2;
        self.test.y = self.options.y;
        self.buy.y = self.options.y;

        self.host.x = (self.width - self.host.width) / 2;
        self.join.x = (self.width - self.join.width) / 2;
        // 源用 bJoin.width（而非 bOptions.width）
        self.options.x = (self.width - self.join.width) / 2;
        self.test.x = self.options.x + self.options.width + 4;
        self.buy.x = self.test.x;

        self.copyright_pos_x = self.width - font.width_bytes(&self.copyright) - 1;
        self.version_pos_x = (self.width - font.width(&self.version)) / 2;
    }

    /// 源 `StartMenuScreen::_updateLicense`（`:176-193`）。
    pub fn license_update(&mut self, ready: bool, ok: bool) -> LicenseAction {
        if ready {
            if ok {
                self.host.active = true;
                self.join.active = true;
                self.options.active = true;
                LicenseAction::Enable
            } else {
                LicenseAction::OpenInvalid
            }
        } else {
            self.host.active = false;
            self.join.active = false;
            self.options.active = false;
            LicenseAction::Disable
        }
    }

    /// 源 `StartMenuScreen::buttonClicked`（`:124-152`）。
    pub fn button_clicked(&self, id: i32) -> MenuClick {
        if id == self.host.id {
            MenuClick::SelectWorld
        } else if id == self.join.id {
            MenuClick::JoinGame
        } else if id == self.options.id {
            MenuClick::OptionsScreen
        } else if id == self.test.id {
            MenuClick::None
        } else if id == self.buy.id {
            MenuClick::BuyGame
        } else {
            MenuClick::None
        }
    }

    /// 源 `render` 的标题四边形（`data` 为标题纹理尺寸）。
    pub fn title_quad(&self, t: &mut Tesselator, tex_w: i32, tex_h: i32) -> Vec<Vertex> {
        let x = self.width as f32 / 2.0;
        let y = 4.0f32;
        let wh = (self.width as f32 / 2.0).min(tex_w as f32 / 2.0);
        let scale = 2.0f32 * wh / tex_w as f32;
        let h = scale * tex_h as f32;

        t.begin_quads();
        t.color_rgba(255, 255, 255, 255);
        t.vertex_uv(x - wh, y + h, self.blit_offset, 0.0, 1.0);
        t.vertex_uv(x + wh, y + h, self.blit_offset, 1.0, 1.0);
        t.vertex_uv(x + wh, y, self.blit_offset, 1.0, 0.0);
        t.vertex_uv(x - wh, y, self.blit_offset, 0.0, 0.0);
        t.end()
    }
}
