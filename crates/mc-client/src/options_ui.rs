//! 选项 UI 组件（源 `OptionsGroup` / `OptionsItem` / `Slider`）。
//!
//! 对应 PORT-CLIENT-020：组与行的布局链、开关按钮尺寸、滑条的几何与拖拽/步进语义。

use mc_render::tesselator::{Tesselator, Vertex};

/// 源 `OptionsItem` 的子元素（真实是 OptionButton/Slider）。
#[derive(Debug, Clone, PartialEq)]
pub struct ItemChild {
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
}

/// 源 `OptionsItem`（`OptionsItem.cpp`）。
#[derive(Debug, Clone, PartialEq)]
pub struct OptionsItem {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub children: Vec<ItemChild>,
}

impl OptionsItem {
    pub fn new(child: ItemChild) -> Self {
        OptionsItem {
            x: 0,
            y: 0,
            width: 24,
            height: 12,
            children: vec![child],
        }
    }

    /// 源 `OptionsItem::setupPositions`。
    pub fn setup_positions(&mut self) {
        let mut current_height = 0;
        for c in self.children.iter_mut() {
            c.x = self.x + self.width - c.width - 15;
            c.y = self.y + current_height;
            current_height += c.height;
        }
        self.height = current_height;
    }

    /// 源 `OptionsItem::render` 的标签 y 偏移。
    pub fn label_y_offset(&self) -> i32 {
        (self.height - 8) / 2
    }
}

/// 源 `OptionsGroup`（`OptionsGroup.cpp`）。
#[derive(Debug, Clone, PartialEq)]
pub struct OptionsGroup {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub items: Vec<OptionsItem>,
}

impl OptionsGroup {
    pub fn new(x: i32, y: i32, width: i32) -> Self {
        OptionsGroup {
            x,
            y,
            width,
            height: 0,
            items: Vec::new(),
        }
    }

    /// 源 `OptionsGroup::setupPositions`。
    pub fn setup_positions(&mut self) {
        let mut cur_y = self.y + 10;
        for item in self.items.iter_mut() {
            item.width = self.width - 5;
            item.y = cur_y;
            item.x = self.x + 10;
            item.setup_positions();
            cur_y += item.height + 3;
        }
        self.height = cur_y;
    }
}

/// 源 `createToggle` 的 `ImageDef` 尺寸：`39*0.7`、`20*0.7` 截断。
pub fn toggle_image_size() -> (i32, i32) {
    ((39.0f32 * 0.7) as i32, (20.0f32 * 0.7) as i32)
}

/// 滑条类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderType {
    Progress,
    Step,
}

/// 源 `Slider`（`Slider.cpp`）。
#[derive(Debug, Clone)]
pub struct Slider {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub slider_type: SliderType,
    pub percentage: f32,
    pub num_steps: i32,
    pub cur_step: i32,
    pub cur_step_value: i32,
    pub progress_min: f32,
    pub progress_max: f32,
    pub mouse_down_on_element: bool,
    pub steps: Vec<i32>,
}

impl Slider {
    /// 源 `Slider(minecraft, option, min, max)`：`percentage = (value-min)/(max-min)`。
    pub fn new_progress(
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        value: f32,
        min: f32,
        max: f32,
    ) -> Self {
        Slider {
            x,
            y,
            width,
            height,
            slider_type: SliderType::Progress,
            percentage: (value - min) / (max - min),
            num_steps: 0,
            cur_step: 0,
            cur_step_value: 0,
            progress_min: min,
            progress_max: max,
            mouse_down_on_element: false,
            steps: Vec::new(),
        }
    }

    /// 源 `Slider(minecraft, option, stepVec)`：按当前值定位步号。
    pub fn new_steps(x: i32, y: i32, width: i32, height: i32, steps: Vec<i32>, value: i32) -> Self {
        let mut cur_step = 0;
        if let Some(pos) = steps.iter().position(|v| *v == value) {
            cur_step = pos as i32;
        }
        Slider {
            x,
            y,
            width,
            height,
            slider_type: SliderType::Step,
            percentage: 0.0,
            num_steps: steps.len() as i32,
            cur_step,
            cur_step_value: value,
            progress_min: 0.0,
            progress_max: 1.0,
            mouse_down_on_element: false,
            steps,
        }
    }

    /// 源 `Slider::render`（`Slider.cpp:37-58`）：返回 (bar, 刻度, handleX)。
    pub fn render(&self, t: &mut Tesselator) -> (Vec<Vertex>, Vec<Vertex>, i32) {
        let x_start = self.x + 5;
        let x_end = self.x + self.width - 5;
        let y_start = self.y + 6;
        let y_end = self.y + 9;
        let handle_size_x = 9;
        let bar_width = x_end - x_start;

        let bar = fill(t, x_start, y_start, x_end, y_end, 0xff60_6060u32 as i32);

        let mut ticks = Vec::new();
        if self.slider_type == SliderType::Step {
            let step_distance = bar_width / (self.num_steps - 1);
            for a in 0..self.num_steps {
                let px = x_start + a * step_distance + 1;
                ticks.extend(fill(
                    t,
                    px - 1,
                    y_start - 2,
                    px + 1,
                    y_end + 2,
                    0xff60_6060u32 as i32,
                ));
            }
        }
        let handle_x = x_start + (self.percentage * bar_width as f32) as i32 - handle_size_x / 2;
        (bar, ticks, handle_x)
    }

    /// 源 `Slider::mouseClicked`。
    pub fn mouse_clicked(&mut self, x: i32, y: i32) {
        if x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height {
            self.mouse_down_on_element = true;
        }
    }

    /// 源 `Slider::mouseReleased`：步进模式取最近步（`floor(p*(n-1)+0.5)`）。
    /// 返回被选中的步值（用于 setOption）。
    pub fn mouse_released(&mut self) -> Option<i32> {
        self.mouse_down_on_element = false;
        if self.slider_type == SliderType::Step {
            let cur = (self.percentage * (self.num_steps - 1) as f32 + 0.5) as i32;
            self.cur_step = cur;
            let idx = cur.min(self.num_steps - 1).max(0) as usize;
            self.cur_step_value = self.steps[idx];
            self.percentage = cur as f32 / (self.num_steps - 1) as f32;
            Some(self.cur_step_value)
        } else {
            None
        }
    }

    /// 源 `Slider::tick`：按下时 `percentage = clamp((xm-x)/width, 0, 1)`。
    /// 返回新百分比（用于 setOption）。
    pub fn drag_to(&mut self, xm: i32) -> Option<f32> {
        if self.mouse_down_on_element {
            let p = ((xm - self.x) as f32 / self.width as f32).clamp(0.0, 1.0);
            self.percentage = p;
            Some(p)
        } else {
            None
        }
    }

    /// 源 `setOption` 的进度模式目标值：`percentage*(max-min)+min`。
    pub fn progress_value(&self) -> f32 {
        self.percentage * (self.progress_max - self.progress_min) + self.progress_min
    }
}

fn fill(t: &mut Tesselator, x0: i32, y0: i32, x1: i32, y1: i32, c: i32) -> Vec<Vertex> {
    t.begin_quads();
    t.color_rgb_packed(c);
    t.vertex(x0 as f32, y0 as f32, 0.0);
    t.vertex(x0 as f32, y1 as f32, 0.0);
    t.vertex(x1 as f32, y1 as f32, 0.0);
    t.vertex(x1 as f32, y0 as f32, 0.0);
    t.end()
}
