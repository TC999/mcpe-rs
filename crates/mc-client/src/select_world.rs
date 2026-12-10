//! 选择世界屏幕的逻辑层（源 `client/gui/screens/SelectWorldScreen.cpp`）。
//!
//! 对应 PORT-CLIENT-023：按钮布局与集合顺序、世界名清洗/唯一化、种子解析、
//! 创建请求构造、选中/删除可用性、按钮与返回键动作。文件 IO 与列表渲染另行成卡。

/// 源 `LevelSummary` 的可测子集。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelSummary {
    pub id: String,
    pub name: String,
}

/// 源 `LevelStorageSource::TempLevelId`。
pub const TEMP_LEVEL_ID: &str = "_tmp";

/// 选择世界屏上的按钮。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwButton {
    pub id: i32,
    pub msg: &'static str,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub active: bool,
    pub selected: bool,
}

/// 源 `buttonClicked` 的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwClick {
    /// 打开创建世界输入框（受 `_state`/`_hasStartedLevel` 守卫）。
    Create,
    Delete,
    Back,
    /// 选中列表中间项。
    WorldView,
    None,
}

/// 源 `tick` 里创建关卡时构造的请求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameType {
    Creative,
    Survival,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateRequest {
    pub level_id: String,
    pub level_name: String,
    pub seed: i32,
    pub game_type: GameType,
}

/// `ILLEGAL_FILE_CHARACTERS`（`SelectWorldScreen.cpp:293-295`）。
pub const ILLEGAL_FILE_CHARACTERS: [u8; 15] = [
    b'/', b'\n', b'\r', b'\t', 0, 0x0c, b'`', b'?', b'*', b'\\', b'<', b'>', b'|', b'"', b':',
];

/// 源 `Util::hashCode`（Java 风格，`s[i]` 为**有符号** char）。
pub fn hash_code(s: &str) -> i32 {
    let mut hash: i32 = 0;
    for b in s.as_bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(*b as i8 as i32);
    }
    hash
}

/// 源 `Util::stringTrim`（去掉两端空白）。
pub fn string_trim(s: &str) -> String {
    s.trim_matches([' ', '\t', '\n', '\r']).to_string()
}

/// 源 `SelectWorldScreen` 的可测状态。
#[derive(Debug, Clone)]
pub struct SelectWorldScreen {
    pub width: i32,
    pub height: i32,
    pub delete: SwButton,
    pub create: SwButton,
    pub back: SwButton,
    pub world_view: SwButton,
    pub levels: Vec<LevelSummary>,
    pub selected_item: i32,
    pub has_picked_level: bool,
    pub picked_level: Option<LevelSummary>,
    pub state: i32,
    pub has_started_level: bool,
}

pub const STATE_DEFAULT: i32 = 0;
pub const STATE_CREATEWORLD: i32 = 1;

impl SelectWorldScreen {
    /// 源构造器（`SelectWorldScreen.cpp:227-237`）。
    pub fn new(width: i32, height: i32) -> Self {
        let mk = |id: i32, msg: &'static str| SwButton {
            id,
            msg,
            x: 0,
            y: 0,
            width: 200,
            height: 24,
            active: true,
            selected: false,
        };
        let mut s = SelectWorldScreen {
            width,
            height,
            delete: mk(1, "Delete"),
            create: mk(2, "Create new"),
            back: mk(3, "Back"),
            world_view: mk(4, ""),
            levels: Vec::new(),
            selected_item: 0,
            has_picked_level: false,
            picked_level: None,
            state: STATE_DEFAULT,
            has_started_level: false,
        };
        s.delete.active = false;
        s
    }

    /// 源 `setupPositions`（`SelectWorldScreen.cpp:401-417`）。
    pub fn setup_positions(&mut self) {
        let y_base = self.height - 28;
        self.create.y = y_base;
        self.back.y = y_base;
        self.delete.y = y_base;

        self.back.width = 84;
        self.delete.width = 84;
        self.create.width = 84;

        self.delete.x = self.width / 2 - 4 - self.delete.width - self.delete.width / 2;
        self.create.x = self.width / 2 - self.create.width / 2;
        self.back.x = self.width / 2 + 4 + self.create.width - self.back.width / 2;
    }

    /// 源 `loadLevelSource`：过滤临时关卡（排序由调用方保证，见 OPEN-Q-1）。
    pub fn load_levels(&mut self, levels: Vec<LevelSummary>) {
        self.levels = levels
            .into_iter()
            .filter(|l| l.id != TEMP_LEVEL_ID)
            .collect();
    }

    /// 源 `getUniqueLevelName`：与已有 id 冲突时不断追加 `-`。
    pub fn unique_level_name(&self, level: &str) -> String {
        let mut s = level.to_string();
        while self.levels.iter().any(|l| l.id == s) {
            s.push('-');
        }
        s
    }

    /// 源 `tick` 的创建流程解析（`SelectWorldScreen.cpp:320-350`）。
    pub fn parse_create_request(&self, input: &[String], epoch: i32) -> CreateRequest {
        let level_name = string_trim(input.first().map(|s| s.as_str()).unwrap_or(""));
        let mut level_id = level_name.clone();
        for c in ILLEGAL_FILE_CHARACTERS {
            level_id = level_id.replace(c as char, "");
        }
        if level_id.is_empty() {
            level_id = "no_name".to_string();
        }
        level_id = self.unique_level_name(&level_id);

        let mut seed = epoch;
        if input.len() >= 2 {
            let seed_string = string_trim(&input[1]);
            if !seed_string.is_empty() {
                match read_int_prefix(&seed_string) {
                    Some(v) => seed = v,
                    None => seed = hash_code(&seed_string),
                }
            }
        }

        let mut game_type = GameType::Creative;
        if input.len() >= 3 && input[2] == "survival" {
            game_type = GameType::Survival;
        }

        CreateRequest {
            level_id,
            level_name,
            seed,
            game_type,
        }
    }

    /// 源 `tick` 的选中检查：返回被双击/选中的关卡。
    pub fn take_picked_level(&mut self) -> Option<LevelSummary> {
        if self.has_picked_level {
            self.has_picked_level = false;
            self.picked_level.clone()
        } else {
            None
        }
    }

    /// 源 `tick` 末尾：`bDelete.active = isIndexValid(selectedItem)`。
    pub fn is_index_valid(&self, index: i32) -> bool {
        index >= 0 && (index as usize) < self.levels.len()
    }

    pub fn update_delete_active(&mut self) {
        self.delete.active = self.is_index_valid(self.selected_item);
    }

    /// 源 `buttonClicked`（`SelectWorldScreen.cpp:244-274`）。
    pub fn button_clicked(&mut self, id: i32) -> SwClick {
        if id == self.create.id {
            if self.state == STATE_DEFAULT && !self.has_started_level {
                self.state = STATE_CREATEWORLD;
                return SwClick::Create;
            }
            SwClick::None
        } else if id == self.delete.id {
            if self.is_index_valid(self.selected_item) {
                SwClick::Delete
            } else {
                SwClick::None
            }
        } else if id == self.back.id {
            SwClick::Back
        } else if id == self.world_view.id {
            SwClick::WorldView
        } else {
            SwClick::None
        }
    }

    /// 源 `handleBackEvent`：抬起时返回动作（函数恒返回 true）。
    pub fn handle_back_event(&self, is_down: bool) -> (bool, bool) {
        (true, !is_down)
    }

    /// 源 `keyPressed`：列表选中时左右键步进。
    pub fn key_pressed(&self, event_key: i32, key_left: i32, key_right: i32) -> i32 {
        if self.world_view.selected {
            if event_key == key_left {
                return -1;
            }
            if event_key == key_right {
                return 1;
            }
        }
        0
    }
}

/// `sscanf("%d")` 的前缀整数解析。
fn read_int_prefix(s: &str) -> Option<i32> {
    let t = s.trim_start();
    let bytes = t.as_bytes();
    let mut i = 0usize;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    t[..i].parse::<i32>().ok()
}
