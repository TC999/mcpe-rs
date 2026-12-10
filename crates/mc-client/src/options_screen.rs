//! 选项屏幕（源 `client/gui/screens/OptionsScreen.cpp` + `OptionsPane`）。
//!
//! 对应 PORT-CLIENT-021：头部/关闭/四个分类按钮的装配、`setupPositions` 的布局链、
//! `selectCategory` 的选中状态，以及面板与分组的两级布局顺序。

use crate::options_ui::{ItemChild, OptionsGroup, OptionsItem};

/// 源 `OptionsPane`（`OptionsPane.cpp`）：容器 + 分组。
#[derive(Debug, Clone)]
pub struct OptionsPane {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub groups: Vec<OptionsGroup>,
}

impl Default for OptionsPane {
    fn default() -> Self {
        Self::new()
    }
}

impl OptionsPane {
    /// 源 `GuiElementContainer` 默认尺寸 24×24（`OptionsGroup` 构造时未改）。
    pub fn new() -> Self {
        OptionsPane {
            x: 0,
            y: 0,
            width: 24,
            height: 24,
            groups: Vec::new(),
        }
    }

    /// 源 `createOptionsGroup`：只压入容器，不做布局。
    pub fn create_group(&mut self) -> &mut OptionsGroup {
        self.groups.push(OptionsGroup::new(0, 0, 24));
        self.groups.last_mut().expect("刚压入")
    }

    /// 源 `OptionsGroup::createProgressSlider`/`createToggle` 末尾都会调用 `setupPositions()`。
    pub fn add_item_to_group(&mut self, index: usize, child_width: i32, child_height: i32) {
        let g = &mut self.groups[index];
        g.items.push(OptionsItem::new(ItemChild {
            width: child_width,
            height: child_height,
            x: 0,
            y: 0,
        }));
        g.setup_positions();
    }

    /// 源 `OptionsPane::setupPositions`：先用**布局前**的分组高度累加，再让分组各自布局。
    pub fn setup_positions(&mut self) {
        let mut current_height = self.y + 1;
        for g in self.groups.iter_mut() {
            g.width = self.width;
            g.y = current_height;
            g.x = self.x;
            current_height += g.height + 1;
        }
        self.height = current_height;
        for g in self.groups.iter_mut() {
            g.setup_positions();
        }
    }
}

/// 源 `OptionsScreen` 的按钮（只保留布局相关字段）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenButton {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub selected: bool,
}

/// 源 `OptionsScreen::buttonClicked` 的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsClick {
    Close,
    Category(usize),
    None,
}

/// 源 `OptionsScreen` 的可测状态。
#[derive(Debug, Clone)]
pub struct OptionsScreen {
    pub width: i32,
    pub height: i32,
    pub header: ScreenButton,
    pub close: ScreenButton,
    pub categories: Vec<ScreenButton>,
    pub panes: Vec<OptionsPane>,
    pub current_pane: Option<usize>,
}

impl OptionsScreen {
    /// 源 `init`（`OptionsScreen.cpp:39-63`）的装配部分。
    pub fn new(width: i32, height: i32) -> Self {
        let mut screen = OptionsScreen {
            width,
            height,
            // Touch::THeader 默认 66×26，消息 "Options"
            header: ScreenButton {
                id: 0,
                x: 0,
                y: 0,
                width: 66,
                height: 26,
                selected: false,
            },
            // ImageButton(1, "") 配 ImageDef 34×26
            close: ScreenButton {
                id: 1,
                x: 0,
                y: 0,
                width: 34,
                height: 26,
                selected: false,
            },
            categories: Vec::new(),
            panes: Vec::new(),
            current_pane: None,
        };
        for (i, _label) in ["Login", "Game", "Controls", "Graphics"].iter().enumerate() {
            screen.categories.push(ScreenButton {
                id: 2 + i as i32,
                x: 0,
                y: 0,
                width: 66,
                height: 26,
                selected: false,
            });
        }
        for _ in 0..4 {
            screen.panes.push(OptionsPane::new());
        }
        // 仅第一个面板有内容：1 个分组 + 1 个灵敏度滑条（100×20）
        screen.panes[0].create_group();
        screen.panes[0].add_item_to_group(0, 100, 20);
        screen
    }

    /// 源 `setupPositions`（`OptionsScreen.cpp:64-89`）。
    pub fn setup_positions(&mut self) {
        let button_height = self.close.height;
        self.close.x = self.width - self.close.width;
        self.close.y = 0;

        for (i, c) in self.categories.iter_mut().enumerate() {
            c.x = 0;
            c.y = (i as i32 + 1) * button_height;
            c.selected = false;
        }

        self.header.x = 0;
        self.header.y = 0;
        self.header.width = self.width - self.close.width;
        self.header.height = self.close.height;

        let cat0_width = self.categories[0].width;
        let header_height = self.header.height;
        for pane in self.panes.iter_mut() {
            pane.x = cat0_width;
            pane.y = header_height;
            pane.width = self.width - cat0_width;
            pane.setup_positions();
        }

        self.select_category(0);
    }

    /// 源 `selectCategory`（`OptionsScreen.cpp:117-131`）。
    pub fn select_category(&mut self, index: usize) {
        for (i, c) in self.categories.iter_mut().enumerate() {
            c.selected = i == index;
        }
        if index < self.panes.len() {
            self.current_pane = Some(index);
        }
    }

    /// 源 `buttonClicked`（`OptionsScreen.cpp:104-115`）。
    pub fn button_clicked(&self, id: i32) -> OptionsClick {
        if id == self.close.id {
            OptionsClick::Close
        } else if id > 1 && id < 7 {
            OptionsClick::Category((id - self.categories[0].id) as usize)
        } else {
            OptionsClick::None
        }
    }
}
