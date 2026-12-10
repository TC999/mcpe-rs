//! 选项数据层（源 `client/Options.cpp` 的表、解析与 `update` 的键值应用）。
//!
//! 对应 PORT-CLIENT-019。`sensitivity` 的 `pow` 映射（`Options.cpp:209`）暂不实现，见 OPEN-Q-1。

/// 源 `Options::Option` 的一项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionDef {
    pub ordinal: i32,
    pub caption: &'static str,
    pub is_progress: bool,
    pub is_boolean: bool,
}

impl OptionDef {
    /// 源 `isInt()`：既非进度也非布尔。
    pub fn is_int(&self) -> bool {
        !self.is_boolean && !self.is_progress
    }
}

/// 源 20 项 `Option` 常量（`Options.cpp:145-167`）。
pub static OPTIONS: [OptionDef; 20] = [
    OptionDef {
        ordinal: 0,
        caption: "options.music",
        is_progress: true,
        is_boolean: false,
    },
    OptionDef {
        ordinal: 1,
        caption: "options.sound",
        is_progress: true,
        is_boolean: false,
    },
    OptionDef {
        ordinal: 2,
        caption: "options.invertMouse",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 3,
        caption: "options.sensitivity",
        is_progress: true,
        is_boolean: false,
    },
    OptionDef {
        ordinal: 4,
        caption: "options.renderDistance",
        is_progress: false,
        is_boolean: false,
    },
    OptionDef {
        ordinal: 5,
        caption: "options.viewBobbing",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 6,
        caption: "options.anaglyph",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 7,
        caption: "options.limitFramerate",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 8,
        caption: "options.difficulty",
        is_progress: false,
        is_boolean: false,
    },
    OptionDef {
        ordinal: 9,
        caption: "options.graphics",
        is_progress: false,
        is_boolean: false,
    },
    OptionDef {
        ordinal: 10,
        caption: "options.ao",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 11,
        caption: "options.guiScale",
        is_progress: false,
        is_boolean: false,
    },
    OptionDef {
        ordinal: 12,
        caption: "options.thirdperson",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 13,
        caption: "options.hidegui",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 14,
        caption: "options.servervisible",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 15,
        caption: "options.lefthanded",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 16,
        caption: "options.usetouchscreen",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 17,
        caption: "options.usetouchpad",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 18,
        caption: "options.destroyvibration",
        is_progress: false,
        is_boolean: true,
    },
    OptionDef {
        ordinal: 19,
        caption: "options.pixelspermilimeter",
        is_progress: true,
        is_boolean: false,
    },
];

/// 源 `Options::readBool`（`Options.cpp:443-448`）：注意 `s` 被 trim 但比较用的是原串。
pub fn read_bool(s: &str) -> Option<bool> {
    if s == "true" || s == "1" || s == "YES" {
        Some(true)
    } else if s == "false" || s == "0" || s == "NO" {
        Some(false)
    } else {
        None
    }
}

/// 源 `Options::readInt`（`Options.cpp:429-441`）：布尔别名 + `sscanf("%d")` 前缀解析。
pub fn read_int(s: &str) -> Option<i32> {
    if s == "true" || s == "YES" {
        return Some(1);
    }
    if s == "false" || s == "NO" {
        return Some(0);
    }
    parse_int_prefix(s)
}

/// 源 `Options::readFloat`（`Options.cpp:415-427`）：同上，`sscanf("%f")`。
pub fn read_float(s: &str) -> Option<f32> {
    if s == "true" || s == "YES" {
        return Some(1.0);
    }
    if s == "false" || s == "NO" {
        return Some(0.0);
    }
    parse_float_prefix(s)
}

fn parse_int_prefix(s: &str) -> Option<i32> {
    let t = s.trim_start();
    let bytes = t.as_bytes();
    let mut i = 0usize;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let start_digits = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start_digits {
        return None;
    }
    t[..i].parse::<i32>().ok()
}

fn parse_float_prefix(s: &str) -> Option<f32> {
    let t = s.trim_start();
    let bytes = t.as_bytes();
    let mut i = 0usize;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut digits = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    // 指数部分
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let save = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let ed = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == ed {
            i = save;
        }
    }
    t[..i].parse::<f32>().ok()
}

/// 源 `Options` 的字段（只保留可测子集）。
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub difficulty: i32,
    pub hide_gui: bool,
    pub third_person_view: bool,
    pub render_debug: bool,
    pub is_flying: bool,
    pub smooth_camera: bool,
    pub fixed_camera: bool,
    pub fly_speed: i32,
    pub camera_speed: i32,
    pub gui_scale: i32,
    pub use_mouse_for_digging: bool,
    pub destroy_vibration: bool,
    pub is_left_handed: bool,
    pub is_joy_touch_area: bool,
    pub music: f32,
    pub sound: f32,
    pub sensitivity: f32,
    pub invert_y_mouse: bool,
    pub view_distance: i32,
    pub bob_view: bool,
    pub anaglyph3d: bool,
    pub limit_framerate: bool,
    pub fancy_graphics: bool,
    pub ambient_occlusion: bool,
    pub use_touch_screen: bool,
    pub pixels_per_millimeter: f32,
    pub username: String,
    pub server_visible: bool,
}

/// 困难度常量（`Difficulty`）。
pub const DIFFICULTY_PEACEFUL: i32 = 0;
pub const DIFFICULTY_NORMAL: i32 = 2;

/// 源 `Options::initDefaultValues`（`Options.cpp:11-183`）的可测部分。
pub fn init_default_values(touch_support: bool, pixels_per_mm: f32) -> Options {
    Options {
        difficulty: DIFFICULTY_NORMAL,
        hide_gui: false,
        third_person_view: false,
        render_debug: false,
        is_flying: false,
        smooth_camera: true,
        fixed_camera: false,
        fly_speed: 1,
        camera_speed: 1,
        gui_scale: 0,
        use_mouse_for_digging: false,
        destroy_vibration: true,
        is_left_handed: false,
        is_joy_touch_area: false,
        music: 1.0,
        sound: 1.0,
        sensitivity: 0.5,
        invert_y_mouse: false,
        view_distance: 2,
        bob_view: true,
        anaglyph3d: false,
        limit_framerate: false,
        fancy_graphics: true,
        ambient_occlusion: false,
        use_touch_screen: !touch_support,
        pixels_per_millimeter: pixels_per_mm,
        username: "Steve".to_string(),
        server_visible: true,
    }
}

/// `update` 中某个键的处理结果（用于对拍）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    Username,
    ServerVisible,
    Sensitivity,
    InvertMouse,
    LeftHanded,
    TouchJoypad,
    FeedbackVibration,
    Fancy,
    LowQuality,
    Difficulty,
    Unknown,
}

impl Options {
    /// 源 `Options::update`（`Options.cpp:186-254`）的单键应用；返回命中的分支。
    pub fn apply_option(&mut self, key: &str, value: &str, touchscreen: bool) -> Applied {
        match key {
            "mp_username" => {
                self.username = value.to_string();
                Applied::Username
            }
            "mp_server_visible_default" => {
                if let Some(v) = read_bool(value) {
                    self.server_visible = v;
                }
                Applied::ServerVisible
            }
            "ctrl_sensitivity" => Applied::Sensitivity,
            "ctrl_invertmouse" => {
                if let Some(v) = read_bool(value) {
                    self.invert_y_mouse = v;
                }
                Applied::InvertMouse
            }
            "ctrl_islefthanded" => {
                if let Some(v) = read_bool(value) {
                    self.is_left_handed = v;
                }
                Applied::LeftHanded
            }
            "ctrl_usetouchjoypad" => {
                if let Some(v) = read_bool(value) {
                    self.is_joy_touch_area = v;
                }
                if !touchscreen {
                    self.is_joy_touch_area = false;
                }
                Applied::TouchJoypad
            }
            "feedback_vibration" => {
                if let Some(v) = read_bool(value) {
                    self.destroy_vibration = v;
                }
                Applied::FeedbackVibration
            }
            "gfx_fancygraphics" => {
                if let Some(v) = read_bool(value) {
                    self.fancy_graphics = v;
                }
                Applied::Fancy
            }
            "gfx_lowquality" => {
                let is_low = read_bool(value).unwrap_or(false);
                if is_low {
                    self.view_distance = 3;
                    self.fancy_graphics = false;
                }
                Applied::LowQuality
            }
            "game_difficulty" => {
                if let Some(v) = read_int(value) {
                    self.difficulty = v;
                }
                if self.difficulty != DIFFICULTY_PEACEFUL && self.difficulty != DIFFICULTY_NORMAL {
                    self.difficulty = DIFFICULTY_NORMAL;
                }
                Applied::Difficulty
            }
            _ => Applied::Unknown,
        }
    }
}

impl Options {
    /// 源 Options::set(const Option*, float)（Options.h:197-210）。
    pub fn set_float(&mut self, index: usize, value: f32) -> bool {
        match index {
            0 => {
                self.music = value;
                true
            }
            1 => {
                self.sound = value;
                true
            }
            3 => {
                self.sensitivity = value;
                true
            }
            19 => {
                self.pixels_per_millimeter = value;
                true
            }
            _ => false,
        }
    }

    /// 源 Options::set(const Option*, int)（Options.h:211-216）。
    pub fn set_int(&mut self, index: usize, value: i32) -> bool {
        if index == 8 {
            self.difficulty = value;
            return true;
        }
        false
    }

    /// 源 Options::toggle(option, dir)（Options.h:218-246）。
    pub fn toggle(&mut self, index: usize, dir: i32) -> bool {
        match index {
            2 => self.invert_y_mouse = !self.invert_y_mouse,
            4 => self.view_distance = (self.view_distance + dir) & 3,
            11 => self.gui_scale = (self.gui_scale + dir) & 3,
            5 => self.bob_view = !self.bob_view,
            12 => self.third_person_view = !self.third_person_view,
            13 => self.hide_gui = !self.hide_gui,
            14 => self.server_visible = !self.server_visible,
            15 => self.is_left_handed = !self.is_left_handed,
            16 => self.use_touch_screen = !self.use_touch_screen,
            17 => self.is_joy_touch_area = !self.is_joy_touch_area,
            18 => self.destroy_vibration = !self.destroy_vibration,
            6 => self.anaglyph3d = !self.anaglyph3d,
            7 => self.limit_framerate = !self.limit_framerate,
            8 => self.difficulty = (self.difficulty + dir) & 3,
            9 => self.fancy_graphics = !self.fancy_graphics,
            10 => self.ambient_occlusion = !self.ambient_occlusion,
            _ => return false,
        }
        true
    }

    /// 源 getIntValue（Options.h:248-251）。
    pub fn get_int_value(&self, index: usize) -> i32 {
        if index == 8 {
            self.difficulty
        } else {
            0
        }
    }

    /// 源 getProgressValue（Options.h:253-259）。
    pub fn get_progress_value(&self, index: usize) -> f32 {
        match index {
            0 => self.music,
            1 => self.sound,
            3 => self.sensitivity,
            19 => self.pixels_per_millimeter,
            _ => 0.0,
        }
    }

    /// 源 getBooleanValue（Options.h:261-289）。
    pub fn get_boolean_value(&self, index: usize) -> bool {
        match index {
            2 => self.invert_y_mouse,
            5 => self.bob_view,
            6 => self.anaglyph3d,
            7 => self.limit_framerate,
            10 => self.ambient_occlusion,
            12 => self.third_person_view,
            13 => self.hide_gui,
            14 => self.server_visible,
            15 => self.is_left_handed,
            16 => self.use_touch_screen,
            17 => self.is_joy_touch_area,
            18 => self.destroy_vibration,
            _ => false,
        }
    }
}
