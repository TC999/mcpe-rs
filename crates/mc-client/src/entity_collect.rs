//! 实体渲染筛选与插值（源 client/renderer/LevelRenderer.cpp 的 renderEntities）。
//! 对应 PORT-CLIENT-105：帧抑制、三轴插值、四条筛选条件、渲染器 id 排序。

/// 源 EntityRenderDispatcher 的插值偏移：old + (new - old) * a。
pub fn interpolate(old: f32, new: f32, a: f32) -> f32 {
    old + (new - old) * a
}

/// 源 noEntityRenderFrames 抑制：>0 时递减并跳过本帧。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityFrameSuppress {
    pub frames: i32,
}

impl EntityFrameSuppress {
    pub fn new(frames: i32) -> Self {
        EntityFrameSuppress { frames }
    }
    /// 返回 true 表示本帧跳过渲染。
    pub fn skip_this_frame(&mut self) -> bool {
        if self.frames > 0 {
            self.frames -= 1;
            return true;
        }
        false
    }
}

/// 待筛选实体的视图。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityView {
    pub is_camera_target: bool,
    pub is_player: bool,
    pub is_sleeping: bool,
    pub should_render: bool,
    pub culler_visible: bool,
    pub has_chunk: bool,
    pub renderer_id: i32,
}

/// 源筛选链：返回 true 表示进入待渲染列表。
pub fn should_collect(entity: &EntityView, third_person_view: i32) -> bool {
    if !(entity.should_render && entity.culler_visible) {
        return false;
    }
    if entity.is_camera_target && third_person_view == 0 && entity.is_player && !entity.is_sleeping
    {
        return false;
    }
    if entity.is_camera_target && third_person_view == 0 {
        return false;
    }
    if !entity.has_chunk {
        return false;
    }
    true
}
