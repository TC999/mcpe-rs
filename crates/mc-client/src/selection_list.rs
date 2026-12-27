//! 可滚动选择列表（源 `client/gui/components/ScrolledSelectionList.cpp`）。
//!
//! 对应 PORT-CLIENT-016：滚动位置上限、命中测试、拖拽/惯性状态机、可见行筛选、
//! 选中行与上下渐隐条的几何。`renderItem` 等子类回调不在本卡。

use mc_render::tesselator::{Tesselator, Vertex};

pub const NO_DRAG: i32 = -1;
pub const DRAG_OUTSIDE: i32 = -2;
pub const DRAG_NORMAL: i32 = 0;
pub const DRAG_SKIP: i32 = 1;

/// 源 `ScrolledSelectionList` 的状态与纯几何。
#[derive(Debug, Clone)]
pub struct SelectionList {
    pub width: i32,
    pub height: i32,
    pub y0: f32,
    pub y1: f32,
    pub item_height: i32,
    pub x0: f32,
    pub x1: f32,
    pub num_items: i32,
    pub ignore_y: i32,
    pub drag_state: i32,
    pub y_drag: f32,
    pub yo: f32,
    pub y_inertia: f32,
    pub selection_y: i32,
    pub last_selection_time: i64,
    pub render_selection: bool,
    pub do_render_header: bool,
    pub header_height: i32,
}

impl SelectionList {
    /// 源构造器（`ScrolledSelectionList.cpp:14-32`）。
    pub fn new(
        width: i32,
        height: i32,
        y0: i32,
        y1: i32,
        item_height: i32,
        num_items: i32,
    ) -> Self {
        SelectionList {
            width,
            height,
            y0: y0 as f32,
            y1: y1 as f32,
            item_height,
            x0: 0.0,
            x1: width as f32,
            num_items,
            ignore_y: 0,
            drag_state: DRAG_OUTSIDE,
            y_drag: 0.0,
            yo: 0.0,
            y_inertia: 0.0,
            selection_y: -1,
            last_selection_time: 0,
            render_selection: true,
            do_render_header: false,
            header_height: 0,
        }
    }

    /// 源 `setRenderHeader`：关闭时 `headerHeight` 归零。
    pub fn set_render_header(&mut self, render: bool, header_height: i32) {
        self.do_render_header = render;
        self.header_height = header_height;
        if !self.do_render_header {
            self.header_height = 0;
        }
    }

    /// 源 `getMaxPosition`（`:48-51`）。
    pub fn get_max_position(&self) -> i32 {
        self.num_items * self.item_height + self.header_height
    }

    /// 源 `getItemAtPosition`（`:53-64`）。
    pub fn get_item_at_position(&self, x: i32, y: i32) -> i32 {
        let x0 = self.width / 2 - (92 + 16 + 2);
        let x1 = self.width / 2 + (92 + 16 + 2);

        let click_slot_pos =
            (y as f32 - self.y0 - self.header_height as f32 + (self.yo as i32) as f32 - 4.0) as i32;
        let slot = click_slot_pos / self.item_height;
        if x >= x0 && x <= x1 && slot >= 0 && click_slot_pos >= 0 && slot < self.num_items {
            slot
        } else {
            -1
        }
    }

    /// 源 `capYPosition`（`:66-72`）。
    pub fn cap_y_position(&mut self) {
        let mut max = self.get_max_position() as f32 - (self.y1 - self.y0 - 4.0);
        if max < 0.0 {
            max /= 2.0;
        }
        if self.yo < 0.0 {
            self.yo = 0.0;
        }
        if self.yo > max {
            self.yo = max;
        }
    }

    /// 源 `render` 的鼠标分支（`:74-147`）：返回被选择的槽位（双击/单击判定）。
    pub fn handle_mouse(&mut self, is_down: bool, ym: i32, now_ms: i64) -> Option<i32> {
        let mut selected = None;
        if is_down {
            if ym as f32 >= self.y0 && ym as f32 <= self.y1 && ym != self.ignore_y {
                if self.drag_state == NO_DRAG {
                    self.drag_state = DRAG_SKIP;
                } else if self.drag_state >= 0 {
                    if self.drag_state == DRAG_SKIP {
                        self.last_selection_time = now_ms;
                        self.selection_y = ym;
                    } else if self.drag_state == DRAG_NORMAL {
                        self.yo -= (ym - self.y_drag as i32) as f32;
                        self.y_inertia += (ym - self.y_drag as i32) as f32;
                    }
                    self.drag_state = DRAG_NORMAL;
                }
                self.ignore_y = -1;
            }
        } else {
            if self.drag_state >= 0 && self.y_inertia.abs() < 2.0 {
                self.y_inertia = 0.0;
            }
            if self.drag_state >= 0 && now_ms - self.last_selection_time < 300 {
                let click_slot_pos = (ym as f32 - self.y0 - self.header_height as f32
                    + (self.yo as i32) as f32
                    - 4.0) as i32;
                let slot = click_slot_pos / self.item_height;
                if slot >= 0 && (self.selection_y - ym).abs() < self.item_height {
                    selected = Some(slot);
                    self.y_inertia = 0.0;
                }
            }
            self.drag_state = NO_DRAG;
            self.yo -= self.y_inertia;
        }
        self.y_inertia *= 0.75;
        self.y_drag = ym as f32;
        self.cap_y_position();
        selected
    }

    /// 源 `render` 的行基线（`:155-156`）。
    pub fn row_base_y(&self) -> i32 {
        (self.y0 + 4.0 - self.yo as i32 as f32) as i32
    }

    /// 源 `render` 的可见行区间与每行 y/h（`:166-175`）。
    pub fn visible_rows(&self) -> Vec<(i32, f32, f32)> {
        let row_base_y = self.row_base_y();
        let mut out = Vec::new();
        for i in 0..self.num_items {
            let y = (row_base_y + i * self.item_height + self.header_height) as f32;
            let h = self.item_height as f32 - 4.0;
            if y > self.y1 || (y + h) < self.y0 {
                continue;
            }
            out.push((i, y, h));
        }
        out
    }

    /// 源 `render` 的选中行高亮（`:177-194`）：外 0x808080、内 0x000000。
    pub fn selected_row_quad(&self, y: f32, h: f32, t: &mut Tesselator) -> Vec<Vertex> {
        let x0 = self.width as f32 / 2.0 - (92.0 + 16.0 + 2.0);
        let x1 = self.width as f32 / 2.0 + (92.0 + 16.0 + 2.0);
        t.begin_quads();
        t.color_rgb_packed(0x808080);
        t.vertex_uv(x0, y + h + 2.0, 0.0, 0.0, 1.0);
        t.vertex_uv(x1, y + h + 2.0, 0.0, 1.0, 1.0);
        t.vertex_uv(x1, y - 2.0, 0.0, 1.0, 0.0);
        t.vertex_uv(x0, y - 2.0, 0.0, 0.0, 0.0);
        t.color_rgb_packed(0x000000);
        t.vertex_uv(x0 + 1.0, y + h + 1.0, 0.0, 0.0, 1.0);
        t.vertex_uv(x1 - 1.0, y + h + 1.0, 0.0, 1.0, 1.0);
        t.vertex_uv(x1 - 1.0, y - 1.0, 0.0, 1.0, 0.0);
        t.vertex_uv(x0 + 1.0, y - 1.0, 0.0, 0.0, 0.0);
        t.end()
    }

    /// 源 `render` 的上下渐隐条（`:209-227`），`d=4`。
    pub fn fade_quads(&self, t: &mut Tesselator) -> Vec<Vertex> {
        let d = 4.0f32;
        let (x0, x1) = (self.x0, self.x1);
        t.begin_quads();
        t.color_rgba(0, 0, 0, 0);
        t.vertex_uv(x0, self.y0 + d, 0.0, 0.0, 1.0);
        t.vertex_uv(x1, self.y0 + d, 0.0, 1.0, 1.0);
        t.color_rgba(0, 0, 0, 255);
        t.vertex_uv(x1, self.y0, 0.0, 1.0, 0.0);
        t.vertex_uv(x0, self.y0, 0.0, 0.0, 0.0);
        let mut out = t.end();

        t.begin_quads();
        t.color_rgba(0, 0, 0, 255);
        t.vertex_uv(x0, self.y1, 0.0, 0.0, 1.0);
        t.vertex_uv(x1, self.y1, 0.0, 1.0, 1.0);
        t.color_rgba(0, 0, 0, 0);
        t.vertex_uv(x1, self.y1 - d, 0.0, 1.0, 0.0);
        t.vertex_uv(x0, self.y1 - d, 0.0, 0.0, 0.0);
        out.extend(t.end());
        out
    }

    /// 源 `ScrolledSelectionList::renderDirtBackground`（`:283-296`）：列表区滚动泥土底。
    pub fn dirt_background_quad(&self, t: &mut Tesselator) -> Vec<Vertex> {
        let s = 32.0f32;
        // 源 UV 的 v 用 `(y + (int)yo) / s`（yo 先截断成 int）
        let yo = self.yo as i32 as f32;
        t.begin_quads();
        t.color_rgb_packed(0x202020);
        t.vertex_uv(self.x0, self.y1, 0.0, self.x0 / s, (self.y1 + yo) / s);
        t.vertex_uv(self.x1, self.y1, 0.0, self.x1 / s, (self.y1 + yo) / s);
        t.vertex_uv(self.x1, self.y0, 0.0, self.x1 / s, (self.y0 + yo) / s);
        t.vertex_uv(self.x0, self.y0, 0.0, self.x0 / s, (self.y0 + yo) / s);
        t.end()
    }

    /// 源 `ScrolledSelectionList::renderHoleBackground`（`:267-281`）的上下两块洞背景：
    /// `render(0, y0, 255, 255)` 与 `render(y1, height, 255, 255)`（列表渲染末尾调用）。
    pub fn hole_background_quads(&self, t: &mut Tesselator) -> Vec<Vertex> {
        let s = 32.0f32;
        let w = self.width as f32;
        let h = self.height as f32;
        let mut out = Vec::new();
        // 上段 (0, y0)
        t.begin_quads();
        t.color_rgb_packed_alpha(0x505050, 255);
        t.vertex_uv(0.0, self.y0, 0.0, 0.0, self.y0 / s);
        t.vertex_uv(w, self.y0, 0.0, w / s, self.y0 / s);
        t.color_rgb_packed_alpha(0x505050, 255);
        t.vertex_uv(w, 0.0, 0.0, w / s, 0.0);
        t.vertex_uv(0.0, 0.0, 0.0, 0.0, 0.0);
        out.extend(t.end());
        // 下段 (y1, height)
        t.begin_quads();
        t.color_rgb_packed_alpha(0x505050, 255);
        t.vertex_uv(0.0, h, 0.0, 0.0, h / s);
        t.vertex_uv(w, h, 0.0, w / s, h / s);
        t.color_rgb_packed_alpha(0x505050, 255);
        t.vertex_uv(w, self.y1, 0.0, w / s, self.y1 / s);
        t.vertex_uv(0.0, self.y1, 0.0, 0.0, self.y1 / s);
        out.extend(t.end());
        out
    }
}
