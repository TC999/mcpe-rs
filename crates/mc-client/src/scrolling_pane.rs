//! 滚动网格面板的几何与滚动条（源 `client/gui/components/ScrollingPane.cpp`）。
//!
//! 对应 PORT-CLIENT-028：构造时的列/行推导与滚动条初值、`getItemForPos`（含 Wrap）、
//! `getGridItemFor_slow` 的可视判定、`adjustContentSize`、横向/纵向滚动条几何、
//! 滚动条淡入淡出与选中语义。触摸拖拽物理与渲染不在本卡。

pub const SF_LOCK_X: i32 = 1 << 0;
pub const SF_LOCK_Y: i32 = 1 << 1;
pub const SF_WRAP_X: i32 = 1 << 2;
pub const SF_WRAP_Y: i32 = 1 << 3;
pub const SF_HARD_LIMITS: i32 = 1 << 4;
pub const SF_MULTI_SELECT: i32 = 1 << 5;
pub const SF_SHOW_SCROLLBAR: i32 = 1 << 9;
pub const SF_NO_HOLD_SELECT: i32 = 1 << 10;

const PK_SCROLL_INDICATOR_END_SIZE: f32 = 3.0;
const PK_SCROLL_INDICATOR_THICKNESS: f32 = 7.0 / 3.0;
const K_MIN_INDICATOR_LENGTH: f32 = 34.0 / 3.0;

/// 源 `IntRectangle`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IntRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// 源 `GridItem`。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GridItem {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub xf: f32,
    pub yf: f32,
}

/// 源 `ScrollBar`。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollBar {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub alpha: f32,
    pub fading: i32,
}

/// 源 `ScrollingPane` 的几何子集。
#[derive(Debug, Clone)]
pub struct ScrollingPane {
    pub flags: i32,
    pub bbox: IntRect,
    pub size: IntRect,
    pub item_rect: IntRect,
    pub item_bbox: IntRect,
    pub columns: i32,
    pub rows: i32,
    pub num_items: i32,
    pub fpx: f32,
    pub fpy: f32,
    pub v_scroll: ScrollBar,
    pub h_scroll: ScrollBar,
    pub adjusted_content_size: IntRect,
    pub content_offset: (f32, f32),
    pub selected: Vec<bool>,
    pub selected_id: i32,

    // 拖拽/减速物理状态（PORT-CLIENT-030）
    pub tracking: bool,
    pub dragging: bool,
    pub first_drag: bool,
    pub touches_have_moved: bool,
    pub start_position: (f32, f32),
    pub start_touch_position: (f32, f32),
    pub start_time: f32,
    pub start_time_position: (f32, f32),
    pub content_offset_before_decel: (f32, f32),
    pub deceleration_velocity: (f32, f32),
    pub min_point: (f32, f32),
    pub min_deceleration_point: (f32, f32),
    pub max_deceleration_point: (f32, f32),
    pub penetration_deceleration: f32,
    pub penetration_acceleration: f32,
    pub decelerating: bool,
    pub paging_enabled: bool,
    pub last_frame: i32,
    pub highlight_id: i32,
    pub last_event_time: i32,
}

impl ScrollingPane {
    /// 源构造器（`ScrollingPane.cpp:26-104`）。
    pub fn new(
        flags: i32,
        bbox: IntRect,
        item_rect: IntRect,
        columns: i32,
        num_items: i32,
        item_bounding_rect: IntRect,
    ) -> Self {
        let item_bbox = if item_bounding_rect.w > 0 {
            item_bounding_rect
        } else {
            item_rect
        };
        let mut cols = if columns > 0 {
            columns
        } else {
            bbox.w / item_bbox.w
        };
        if cols <= 0 {
            cols = 1;
        }
        let rows = 1 + (num_items - 1) / cols;

        let mut v_scroll = ScrollBar::default();
        v_scroll.w = PK_SCROLL_INDICATOR_THICKNESS;
        v_scroll.h = PK_SCROLL_INDICATOR_THICKNESS;
        v_scroll.x = (bbox.x + bbox.w) as f32 - v_scroll.w;
        v_scroll.y = 0.0;

        let mut h_scroll = ScrollBar::default();
        h_scroll.w = PK_SCROLL_INDICATOR_THICKNESS;
        h_scroll.h = PK_SCROLL_INDICATOR_THICKNESS;
        h_scroll.x = 0.0;
        h_scroll.y = (bbox.y + bbox.h) as f32 - h_scroll.h;

        ScrollingPane {
            flags,
            bbox,
            size: bbox,
            item_rect,
            item_bbox,
            columns: cols,
            rows,
            num_items,
            fpx: 0.0,
            fpy: 0.0,
            v_scroll,
            h_scroll,
            adjusted_content_size: IntRect::default(),
            content_offset: (0.0, 0.0),
            selected: vec![false; num_items.max(0) as usize],
            selected_id: -1,
            tracking: false,
            dragging: false,
            first_drag: false,
            touches_have_moved: false,
            start_position: (0.0, 0.0),
            start_touch_position: (0.0, 0.0),
            start_time: 0.0,
            start_time_position: (0.0, 0.0),
            content_offset_before_decel: (0.0, 0.0),
            deceleration_velocity: (0.0, 0.0),
            min_point: (0.0, 0.0),
            min_deceleration_point: (0.0, 0.0),
            max_deceleration_point: (0.0, 0.0),
            penetration_deceleration: 0.03,
            penetration_acceleration: 0.08,
            decelerating: false,
            paging_enabled: false,
            last_frame: 0,
            highlight_id: -1,
            last_event_time: 0,
        }
    }

    fn is_set(&self, flag: i32) -> bool {
        self.flags & flag != 0
    }

    /// 源 `getItemForPos`（`:201-223`）。
    pub fn get_item_for_pos(&self, x: f32, y: f32, is_screen_pos: bool) -> GridItem {
        let mut x = x;
        let mut y = y;
        if is_screen_pos {
            x -= self.bbox.x as f32;
            y -= self.bbox.y as f32;
        }
        x += self.fpx;
        y += self.fpy;
        if self.is_set(SF_WRAP_X) {
            x %= (self.item_bbox.w * self.columns) as f32;
        }
        if self.is_set(SF_WRAP_Y) {
            y %= (self.item_bbox.h * self.rows) as f32;
        }
        let xf = x / self.item_bbox.w as f32;
        let yf = y / self.item_bbox.h as f32;
        let xi = xf as i32;
        let yi = yf as i32;
        GridItem {
            id: yi * self.columns + xi,
            x: xi,
            y: yi,
            xf,
            yf,
        }
    }

    /// 源 `getGridItemFor_slow`（`:119-137`）。
    pub fn get_grid_item_for_slow(&self, item_index: i32) -> (GridItem, bool) {
        let nw = self.get_item_for_pos(0.0, 0.0, false);
        let se = self.get_item_for_pos((self.bbox.w - 1) as f32, (self.bbox.h - 1) as f32, false);
        let bxx = self.bbox.x as f32 - self.fpx + (nw.xf - nw.x as f32);
        let byy = self.bbox.y as f32 - self.fpy + (nw.yf - nw.y as f32);

        let y = item_index / self.columns;
        let x = item_index - y * self.columns;

        let out = GridItem {
            id: item_index,
            xf: bxx + (x * self.item_bbox.w) as f32,
            yf: byy + (y * self.item_bbox.h) as f32,
            x,
            y,
        };
        let visible = x >= nw.x && x <= se.x && y >= nw.y && y <= se.y;
        (out, visible)
    }

    /// 源 `adjustContentSize`（`:600-604`）。
    pub fn adjust_content_size(&mut self) {
        self.adjusted_content_size.w = (self.item_bbox.w * self.columns).max(self.bbox.w);
        self.adjusted_content_size.h = (self.item_bbox.h * self.rows).max(self.bbox.h);
    }

    /// 源 `updateHorizontalScrollIndicator`（`:620-639`）。
    pub fn update_horizontal_scroll_indicator(&mut self) {
        let c = if !self.is_set(SF_LOCK_X) && self.is_set(SF_SHOW_SCROLLBAR) {
            PK_SCROLL_INDICATOR_END_SIZE * 2.0
        } else {
            1.0
        };
        let mut d = K_MIN_INDICATOR_LENGTH.max(
            (0.5 + (self.size.w as f32 / self.adjusted_content_size.w as f32)
                * (self.size.w as f32 - c))
                .floor(),
        );
        let mut a = (-self.content_offset.0 / (self.adjusted_content_size.w - self.size.w) as f32)
            * (self.size.w as f32 - c - d);
        if self.content_offset.0 > 0.0 {
            d = (0.5 + (d - self.content_offset.0).max(PK_SCROLL_INDICATOR_THICKNESS)).floor();
            a = 1.0;
        } else if self.content_offset.0 < -((self.adjusted_content_size.w - self.size.w) as f32) {
            d = (0.5
                + (d + (self.adjusted_content_size.w - self.size.w) as f32
                    + self.content_offset.0)
                    .max(PK_SCROLL_INDICATOR_THICKNESS))
            .floor();
            a = self.size.w as f32 - d - c;
        }
        self.h_scroll.x = a + self.bbox.x as f32;
        self.h_scroll.w = d;
    }

    /// 源 `updateVerticalScrollIndicator`（`:641-659`）。
    pub fn update_vertical_scroll_indicator(&mut self) {
        let c = if !self.is_set(SF_LOCK_Y) && self.is_set(SF_SHOW_SCROLLBAR) {
            PK_SCROLL_INDICATOR_END_SIZE * 2.0
        } else {
            1.0
        };
        let mut d = K_MIN_INDICATOR_LENGTH.max(
            (0.5 + (self.size.h as f32 / self.adjusted_content_size.h as f32)
                * (self.size.h as f32 - c))
                .floor(),
        );
        let mut b = (-self.content_offset.1 / (self.adjusted_content_size.h - self.size.h) as f32)
            * (self.size.h as f32 - c - d);
        if self.content_offset.1 > 0.0 {
            d = (0.5 + (d - self.content_offset.1).max(PK_SCROLL_INDICATOR_THICKNESS)).floor();
            b = 1.0;
        } else if self.content_offset.1 < -((self.adjusted_content_size.h - self.size.h) as f32) {
            d = (0.5
                + (d + (self.adjusted_content_size.h - self.size.h) as f32
                    + self.content_offset.1)
                    .max(PK_SCROLL_INDICATOR_THICKNESS))
            .floor();
            b = self.size.h as f32 - d - c;
        }
        self.v_scroll.y = b + self.bbox.y as f32;
        self.v_scroll.h = d;
    }

    /// 源 `updateScrollFade`（`:676-685`）。
    pub fn update_scroll_fade(sb: &mut ScrollBar) {
        if sb.fading == 1 {
            sb.alpha += 0.33;
            if sb.alpha >= 1.0 {
                sb.alpha = 1.0;
                sb.fading = -1;
            }
        }
        if sb.fading == 0 {
            sb.alpha -= 0.10;
            if sb.alpha <= 0.0 {
                sb.alpha = 0.0;
                sb.fading = -1;
            }
        }
    }

    /// 源 `_onSelect`（`:661-674`）：返回 (是否多选, 新 selectedId)。
    pub fn on_select_internal(&mut self, id: i32, on_select_result: bool) -> i32 {
        if self.is_set(SF_MULTI_SELECT) {
            let idx = id as usize;
            if idx < self.selected.len() {
                self.selected[idx] = on_select_result;
            }
        } else if on_select_result && id != self.selected_id {
            self.selected_id = id;
        }
        self.selected_id
    }

    /// 源 `setSelected`（`:687-696`）。
    pub fn set_selected(&mut self, id: i32, selected: bool) {
        if self.is_set(SF_MULTI_SELECT) {
            if let Some(s) = self.selected.get_mut(id as usize) {
                *s = selected;
            }
        } else if selected {
            self.selected_id = if selected { id } else { -1 };
        } else if id == self.selected_id {
            self.selected_id = -1;
        }
    }

    // ---------- 拖拽与减速物理（PORT-CLIENT-030）----------

    /// 源 setContentOffset：同步 offset 与 fpx/fpy，并按需更新指示器。
    pub fn set_content_offset(&mut self, x: f32, y: f32) {
        self.content_offset = (x, y);
        self.fpx = -x;
        self.fpy = -y;
        if self.is_set(SF_SHOW_SCROLLBAR) {
            if !self.is_set(SF_LOCK_X) {
                self.update_horizontal_scroll_indicator();
            }
            if !self.is_set(SF_LOCK_Y) {
                self.update_vertical_scroll_indicator();
            }
        }
    }

    /// 源 beginTracking。
    pub fn begin_tracking(&mut self, x: f32, y: f32, t: f32) {
        if self.tracking {
            return;
        }
        self.decelerating = false;
        self.adjust_content_size();
        self.min_point = (
            (self.size.w - self.adjusted_content_size.w) as f32,
            (self.size.h - self.adjusted_content_size.h) as f32,
        );
        self.snap_content_offset_to_bounds(false);
        self.start_position = self.content_offset;
        self.start_touch_position = (x, y);
        self.start_time = t;
        self.start_time_position = self.content_offset;
        self.tracking = true;
        self.dragging = false;
        self.touches_have_moved = false;
    }

    /// 源 touchesBegan 的高亮槽位部分。
    pub fn touches_began(&mut self, x: f32, y: f32, t: f32) {
        self.begin_tracking(x, y, t);
        let gi = self.get_item_for_pos(x, y, true);
        let inside = x >= self.bbox.x as f32
            && y >= self.bbox.y as f32
            && x < (self.bbox.x + self.bbox.w) as f32
            && y < (self.bbox.y + self.bbox.h) as f32;
        if gi.id >= 0 && gi.id < self.num_items && inside {
            self.highlight_id = gi.id;
        } else {
            self.highlight_id = -1;
        }
    }

    /// 源 touchesMoved：返回是否更新了内容偏移。
    pub fn touches_moved(&mut self, x: f32, y: f32, t: i32) -> bool {
        self.touches_have_moved = true;
        let b = x - self.start_touch_position.0;
        let c = y - self.start_touch_position.1;
        if !self.dragging {
            let k = 5.0f32;
            if (b.abs() >= k && !self.is_set(SF_LOCK_X))
                || (c.abs() >= k && !self.is_set(SF_LOCK_Y))
            {
                self.dragging = true;
                self.first_drag = true;
                if self.is_set(SF_SHOW_SCROLLBAR) {
                    if !self.is_set(SF_LOCK_X) && self.adjusted_content_size.w > self.size.w {
                        self.h_scroll.fading = 1;
                    }
                    if !self.is_set(SF_LOCK_Y) && self.adjusted_content_size.h > self.size.h {
                        self.v_scroll.fading = 1;
                    }
                }
            }
        }
        if self.dragging {
            let mut f = if !self.is_set(SF_LOCK_X) {
                self.start_position.0 + b
            } else {
                self.content_offset.0
            };
            let mut a = if !self.is_set(SF_LOCK_Y) {
                self.start_position.1 + c
            } else {
                self.content_offset.1
            };
            if !self.is_set(SF_HARD_LIMITS) {
                f -= if f < self.min_point.0 {
                    f - self.min_point.0
                } else if f > 0.0 {
                    f
                } else {
                    0.0
                } / 2.0;
                a -= if a < self.min_point.1 {
                    a - self.min_point.1
                } else if a > 0.0 {
                    a
                } else {
                    0.0
                } / 2.0;
            } else {
                f = f.max(self.min_point.0).min(0.0);
                a = a.max(self.min_point.1).min(0.0);
            }
            if self.first_drag {
                self.first_drag = false;
                self.start_touch_position = (x, y);
                return false;
            }
            self.set_content_offset(f, a);
            self.last_event_time = t;
            return true;
        }
        false
    }

    /// 源 startDecelerationAnimation：now_ms 代替 getTimeMs()。
    pub fn start_deceleration(&mut self, force: bool, now_ms: f32) -> bool {
        let ax = self.content_offset.0 - self.start_time_position.0;
        let ay = self.content_offset.1 - self.start_time_position.1;
        let b = (now_ms - self.start_time) / 15.0;
        self.deceleration_velocity = (ax / b, ay / b);
        self.min_deceleration_point = self.min_point;
        self.max_deceleration_point = (0.0, 0.0);
        if self.paging_enabled {
            self.min_deceleration_point.0 = self.min_point.0.max(
                (self.content_offset_before_decel.0 / self.size.w as f32).floor()
                    * self.size.w as f32,
            );
            self.min_deceleration_point.1 = self.min_point.1.max(
                (self.content_offset_before_decel.1 / self.size.h as f32).floor()
                    * self.size.h as f32,
            );
            self.max_deceleration_point.0 = 0.0f32.min(
                (self.content_offset_before_decel.0 / self.size.w as f32).ceil()
                    * self.size.w as f32,
            );
            self.max_deceleration_point.1 = 0.0f32.min(
                (self.content_offset_before_decel.1 / self.size.h as f32).ceil()
                    * self.size.h as f32,
            );
        }
        self.penetration_deceleration = 0.03;
        self.penetration_acceleration = 0.08;
        if self.paging_enabled {
            self.penetration_deceleration *= 5.0;
        }
        let c = if self.paging_enabled {
            4.0 / 3.0
        } else {
            1.0 / 3.0
        };
        if force || self.deceleration_velocity.0.abs() > c || self.deceleration_velocity.1.abs() > c
        {
            self.decelerating = true;
            self.last_frame = now_ms as i32;
            return true;
        }
        false
    }

    /// 源 snapContentOffsetToBounds：返回是否发生吸附。
    pub fn snap_content_offset_to_bounds(&mut self, animate: bool) -> bool {
        let (mut x, mut y) = (0.0f32, 0.0f32);
        let mut clamped = false;
        if self.paging_enabled {
            x = (0.5 + self.content_offset.0 / self.size.w as f32).floor() * self.size.w as f32;
            y = (0.5 + self.content_offset.1 / self.size.h as f32).floor() * self.size.h as f32;
            clamped = true;
        } else if !self.is_set(SF_HARD_LIMITS) {
            x = self.content_offset.0.max(self.min_point.0).min(0.0);
            y = self.content_offset.1.max(self.min_point.1).min(0.0);
            clamped = x != self.content_offset.0 || y != self.content_offset.1;
        }
        if clamped {
            self.content_offset = (x, y);
            self.fpx = -x;
            self.fpy = -y;
            if !animate && self.is_set(SF_SHOW_SCROLLBAR) {
                if !self.is_set(SF_LOCK_X) {
                    self.update_horizontal_scroll_indicator();
                }
                if !self.is_set(SF_LOCK_Y) {
                    self.update_vertical_scroll_indicator();
                }
            }
        }
        clamped
    }

    /// 源 stepThroughDecelerationAnimation：elapsed_ms 代替时间差。
    pub fn step_deceleration(&mut self, elapsed_ms: i32, no_animation: bool) {
        if !self.decelerating {
            return;
        }
        let l = if no_animation {
            0
        } else {
            (0.5 + (elapsed_ms as f32 / (1000.0 / 60.0)) - 1.0).floor() as i32
        };
        for _ in 0..l {
            self.step_deceleration(1, true);
        }

        let mut g = self.content_offset.0 + self.deceleration_velocity.0;
        let mut h = self.content_offset.1 + self.deceleration_velocity.1;
        if self.is_set(SF_HARD_LIMITS) {
            let a = g.max(self.min_point.0).min(0.0);
            if a != g {
                g = a;
                self.deceleration_velocity.0 = 0.0;
            }
            let c = h.max(self.min_point.1).min(0.0);
            if c != h {
                h = c;
                self.deceleration_velocity.1 = 0.0;
            }
        }
        if no_animation {
            self.content_offset = (g, h);
            self.fpx = -g;
            self.fpy = -h;
        } else {
            self.set_content_offset(g, h);
        }
        if !self.paging_enabled {
            self.deceleration_velocity.0 *= 0.95;
            self.deceleration_velocity.1 *= 0.95;
        }
        let b = self.deceleration_velocity.0.abs();
        let i = self.deceleration_velocity.1.abs();
        if !no_animation && b <= 0.05 && i <= 0.05 {
            self.h_scroll.fading = 0;
            self.v_scroll.fading = 0;
            if b <= 0.01 && i <= 0.01 {
                self.decelerating = false;
                return;
            }
        }
        if !self.is_set(SF_HARD_LIMITS) {
            let mut ex = 0.0f32;
            let mut ey = 0.0f32;
            if g < self.min_deceleration_point.0 {
                ex = self.min_deceleration_point.0 - g;
            } else if g > self.max_deceleration_point.0 {
                ex = self.max_deceleration_point.0 - g;
            }
            if h < self.min_deceleration_point.1 {
                ey = self.min_deceleration_point.1 - h;
            } else if h > self.max_deceleration_point.1 {
                ey = self.max_deceleration_point.1 - h;
            }
            if ex != 0.0 {
                if ex * self.deceleration_velocity.0 <= 0.0 {
                    self.deceleration_velocity.0 += ex * self.penetration_deceleration;
                } else {
                    self.deceleration_velocity.0 = ex * self.penetration_acceleration;
                }
            }
            if ey != 0.0 {
                if ey * self.deceleration_velocity.1 <= 0.0 {
                    self.deceleration_velocity.1 += ey * self.penetration_deceleration;
                } else {
                    self.deceleration_velocity.1 = ey * self.penetration_acceleration;
                }
            }
        }
        if !no_animation {
            self.last_frame = elapsed_ms;
        }
    }

    /// 源 touchesEnded 的选中判定（距离平方 <= 36）。
    pub fn touches_ended_select(&mut self, x: f32, y: f32) -> Option<i32> {
        let dx = x - self.start_touch_position.0;
        let dy = y - self.start_touch_position.1;
        if dx * dx + dy * dy <= 36.0 && self.highlight_id >= 0 {
            Some(self.highlight_id)
        } else {
            None
        }
    }
}
