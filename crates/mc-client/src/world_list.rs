//! 世界选择列表的 Tween 吸附（源 `WorldSelectionList`，`SelectWorldScreen.cpp:18-226`）。
//!
//! 对应 PORT-CLIENT-026：`quadraticInOut` 缓动、`tweenInited` 的惯性反推、
//! `tick` 的吸附状态机（速度阈值 → 最近槽 → Tween）、`getPos` 覆盖、
//! `stepLeft/stepRight` 与 `commit` 的条目描述构造。

use crate::rolled_list::RolledListH;

/// 源 `TweenData`。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TweenData {
    pub cur: f32,
    pub dur: f32,
    pub start: f32,
    pub stop: f32,
}

/// 源 `quadraticInOut`（`SelectWorldScreen.cpp:135-140`）。
pub fn quadratic_in_out(t: f32, dur: f32, start: f32, stop: f32) -> f32 {
    let delta = stop - start;
    let tt = (t / dur) * 2.0;
    if tt < 1.0 {
        0.5 * delta * tt * tt + start
    } else {
        -0.5 * delta * ((tt - 1.0) * (tt - 3.0) - 1.0) + start
    }
}

/// 源 `WorldSelectionList` 的可测状态（组合 `RolledSelectionListH`）。
#[derive(Debug, Clone)]
pub struct WorldList {
    pub base: RolledListH,
    pub td: TweenData,
    pub mode: i32,
    pub selected_item: i32,
    pub current_tick: i32,
    pub mouse_down: bool,
}

/// 源 `commit` 产生的一条条目描述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldEntry {
    pub image_name: String,
    pub name: String,
    pub date: String,
    pub id: String,
    pub game_type: String,
}

impl WorldList {
    /// 源构造器：`mode=0`、`selectedItem` 未初始化（由 `commit` 置 0）。
    pub fn new(width: i32, height: i32) -> Self {
        // RolledSelectionListH(minecraft, width, height, 0, width, 26, height-32, 120)
        let base = RolledListH::new(width, height, 0, width, 26, height - 32, 120, 0);
        WorldList {
            base,
            td: TweenData::default(),
            mode: 0,
            selected_item: -1,
            current_tick: 0,
            mouse_down: false,
        }
    }

    /// 源 `commit`（`:110-133`）：构造预览图名与四行描述；`selectedItem = 0`（在循环内）。
    pub fn commit(&mut self, entries: &[(String, String, String, String)]) -> Vec<WorldEntry> {
        let mut out = Vec::new();
        for (name, date, id, game_type) in entries {
            // 源中预览图纹理加载被禁用 → 恒为默认图
            out.push(WorldEntry {
                image_name: "gui/default_world.png".to_string(),
                name: name.clone(),
                date: date.clone(),
                id: id.clone(),
                game_type: game_type.clone(),
            });
            self.selected_item = 0;
        }
        out
    }

    /// 源 `tweenInited`：`xInertia = x0 - x1`（`getPos` 的反推）。
    pub fn tween_inited(&mut self) {
        let x0 = quadratic_in_out(self.td.cur, self.td.dur, self.td.start, self.td.stop);
        let x1 = quadratic_in_out(self.td.cur + 1.0, self.td.dur, self.td.start, self.td.stop);
        self.base.x_inertia = x0 - x1;
    }

    /// 源 `getPos`（mode==1 时用 Tween 插值）。
    pub fn get_pos(&self, alpha: f32) -> f32 {
        if self.mode != 1 {
            return self.base.get_pos(alpha);
        }
        let x0 = quadratic_in_out(self.td.cur, self.td.dur, self.td.start, self.td.stop);
        let x1 = quadratic_in_out(self.td.cur + 1.0, self.td.dur, self.td.start, self.td.stop);
        x0 + (x1 - x0) * alpha
    }

    /// 源 `capXPosition` 覆盖：夹紧时退出 Tween 模式。
    pub fn cap_x_position(&mut self) -> bool {
        let capped = self.base.cap_x_position();
        if capped {
            self.mode = 0;
        }
        capped
    }

    /// 源 `stepLeft` / `stepRight`（`delta = -1` / `+1`）。
    pub fn step(&mut self, delta: i32) -> bool {
        if delta < 0 {
            if self.selected_item <= 0 {
                return false;
            }
        } else if self.selected_item < 0 || self.selected_item >= self.base.num_items - 1 {
            return false;
        }
        self.td.start = self.base.xo;
        self.td.stop = self.base.xo + delta as f32 * self.base.item_width as f32;
        self.td.cur = 0.0;
        self.td.dur = 8.0;
        self.mode = 1;
        self.tween_inited();
        true
    }

    /// 源 `tick`（`:142-201`）：返回本 tick 是否更新了 `selectedItem`。
    pub fn tick(&mut self) -> bool {
        self.base.tick();
        self.current_tick += 1;

        if self.mouse_down || self.base.drag_state == 0 {
            return false;
        }

        self.selected_item = -1;
        if self.mode == 1 {
            self.td.cur += 1.0;
            if self.td.cur == self.td.dur {
                self.mode = 0;
                self.base.x_inertia = 0.0;
                self.base.xoo = self.td.stop;
                self.base.xo = self.td.stop;
                self.selected_item = self
                    .base
                    .get_item_at_position(self.base.width / 2, self.base.height / 2);
                return true;
            }
            self.tween_inited();
            return false;
        }

        let speed = self.base.x_inertia.abs();
        if speed >= 5.0 {
            self.base.x_inertia *= 0.9;
            return false;
        }

        self.base.x_inertia *= 0.8;

        if speed < 1.0 && self.base.drag_state < 0 {
            let offset_x = (self.base.width - self.base.item_width) / 2;
            let pxo = self.base.xo + offset_x as f32;
            let index = self
                .base
                .get_item_at_x_position_raw((pxo - 10.0 * self.base.x_inertia) as i32);
            let mut diff = (index * self.base.item_width) as f32 - pxo;
            if diff < -(self.base.item_width as f32) / 2.0 {
                diff += self.base.item_width as f32;
            }
            if diff.abs() < 1.0 && speed < 0.1 {
                self.selected_item = self
                    .base
                    .get_item_at_position(self.base.width / 2, self.base.height / 2);
                return true;
            }

            self.td.start = self.base.xo;
            self.td.stop = self.base.xo + diff;
            self.td.cur = 0.0;
            self.td.dur = 7.0f32.min(1.0 + (diff.abs() * 0.25) as i32 as f32);
            self.mode = 1;
            self.tween_inited();
        }
        false
    }
}
