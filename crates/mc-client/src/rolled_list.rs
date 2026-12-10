//! 横向滚动选择列表（源 `client/gui/components/RolledSelectionListH.cpp`）。
//!
//! 对应 PORT-CLIENT-024：位置上限/命中、`capXPosition`、`tick` 的惯性采样、
//! `getPos(alpha)` 与鼠标拖拽/点击选择状态机。

pub const NO_DRAG: i32 = -1;
pub const DRAG_OUTSIDE: i32 = -2;
pub const DRAG_NORMAL: i32 = 0;

/// 源 `RolledSelectionListH` 的状态与纯几何。
#[derive(Debug, Clone)]
pub struct RolledListH {
    pub width: i32,
    pub height: i32,
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
    pub item_width: i32,
    pub num_items: i32,
    pub header_width: i32,
    pub render_selection: bool,
    pub component_selected: bool,
    pub render_top_border: bool,
    pub render_bottom_border: bool,
    pub drag_state: i32,
    pub x_drag: f32,
    pub xo: f32,
    pub xoo: f32,
    pub x_inertia: f32,
    pub xinertia: f32,
    pub last_xoo: f32,
    pub selection_x: i32,
    pub last_selection: i32,
    pub last_selection_time: i64,
}

impl RolledListH {
    /// 源构造器：`xo = xoo = (itemWidth - width) * 0.5`、`dragState = DRAG_OUTSIDE`。
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        width: i32,
        height: i32,
        x0: i32,
        x1: i32,
        y0: i32,
        y1: i32,
        item_width: i32,
        num_items: i32,
    ) -> Self {
        let xo = (item_width - width) as f32 * 0.5;
        RolledListH {
            width,
            height,
            x0: x0 as f32,
            x1: x1 as f32,
            y0: y0 as f32,
            y1: y1 as f32,
            item_width,
            num_items,
            header_width: 0,
            render_selection: true,
            component_selected: false,
            render_top_border: true,
            render_bottom_border: true,
            drag_state: DRAG_OUTSIDE,
            x_drag: 0.0,
            xo,
            xoo: xo,
            x_inertia: 0.0,
            xinertia: 0.0,
            last_xoo: xo,
            selection_x: -1,
            last_selection: -1,
            last_selection_time: 0,
        }
    }

    /// 源 `setRenderHeader`：关闭时 `headerWidth` 归零。
    pub fn set_render_header(&mut self, render: bool, header_width: i32) {
        self.header_width = header_width;
        if !render {
            self.header_width = 0;
        }
    }

    /// 源 `getMaxPosition`。
    pub fn get_max_position(&self) -> i32 {
        self.num_items * self.item_width + self.header_width
    }

    /// 源 `getItemAtXPositionRaw`。
    pub fn get_item_at_x_position_raw(&self, x: i32) -> i32 {
        let slot = x / self.item_width;
        if slot >= 0 && x >= 0 && slot < self.num_items {
            slot
        } else {
            -1
        }
    }

    /// 源 `getItemAtPosition`。
    pub fn get_item_at_position(&self, x: i32, y: i32) -> i32 {
        let click_slot_pos =
            (x as f32 - self.x0 - self.header_width as f32 + self.xo as i32 as f32 - 4.0) as i32;
        let inside_y = y as f32 >= self.y0 && y as f32 <= self.y1;
        if inside_y {
            self.get_item_at_x_position_raw(click_slot_pos)
        } else {
            -1
        }
    }

    /// 源 `capXPosition`：越界即夹紧并清零惯性，返回是否发生夹紧。
    pub fn cap_x_position(&mut self) -> bool {
        let min_x = (self.item_width - self.width) as f32 / 2.0;
        let max_x = min_x + (self.num_items - 1) as f32 * self.item_width as f32;
        if self.xo < min_x {
            self.xo = min_x;
            self.x_inertia = 0.0;
            return true;
        }
        if self.xo > max_x {
            self.xo = max_x;
            self.x_inertia = 0.0;
            return true;
        }
        false
    }

    /// 源 `tick`：采样上一帧位移并推进 `xoo`。
    pub fn tick(&mut self) {
        self.xinertia = self.last_xoo - self.xoo;
        self.last_xoo = self.xoo;
        self.xoo = self.xo - self.x_inertia;
    }

    /// 源 `getPos(alpha)`。
    pub fn get_pos(&self, alpha: f32) -> f32 {
        self.xoo - self.x_inertia * alpha
    }

    /// 源 `render` 的鼠标分支；返回 (选中槽位, 是否取消)。
    /// 判定用 `ym ∈ [y0, y1]`，命中的 x 用 `xm`（源里 y 判定、x 取样）。
    pub fn handle_mouse(
        &mut self,
        xm: i32,
        ym: i32,
        is_down: bool,
        now_ms: i64,
        a: f32,
    ) -> (Option<i32>, bool) {
        let mut selected = None;
        let mut cancelled = false;
        if is_down {
            if ym as f32 >= self.y0 && ym as f32 <= self.y1 {
                if self.drag_state == NO_DRAG {
                    self.last_selection_time = now_ms;
                    self.last_selection = self.get_item_at_position(xm, self.height / 2);
                    self.selection_x = xm;
                } else if self.drag_state >= 0 {
                    self.xo -= xm as f32 - self.x_drag;
                    self.xoo = self.xo;
                }
                self.drag_state = DRAG_NORMAL;
            }
        } else {
            if self.drag_state >= 0 {
                self.x_inertia = if self.xinertia < 0.0 {
                    self.xinertia.max(-20.0)
                } else {
                    self.xinertia.min(20.0)
                };
                if self.x_inertia.abs() <= 2.0001 {
                    self.x_inertia = 0.0;
                }
                if self.x_inertia.abs() <= 10.0 && now_ms - self.last_selection_time < 300 {
                    let slot = self.get_item_at_position(xm, self.height / 2);
                    if slot >= 0
                        && slot == self.last_selection
                        && (self.selection_x - xm).abs() < 10
                    {
                        selected = Some(slot);
                    } else {
                        cancelled = true;
                    }
                } else {
                    cancelled = true;
                }
            }
            self.drag_state = NO_DRAG;
            self.xo = self.get_pos(a);
        }
        self.x_drag = xm as f32;
        self.cap_x_position();
        (selected, cancelled)
    }
}
