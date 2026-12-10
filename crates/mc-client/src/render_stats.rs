//! 渲染统计报告与天空色（源 client/renderer/LevelRenderer.cpp 的 gatherStats1/2、renderSky）。
//! 对应 PORT-CLIENT-106：统计字符串格式、天空 anaglyph 重算与蓝通道钳制。

/// 区块渲染统计。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChunkStats {
    pub rendered_chunks: i32,
    pub total_chunks: i32,
    pub offscreen_chunks: i32,
    pub occluded_chunks: i32,
    pub empty_chunks: i32,
}

/// 源 gatherStats1 的格式：C: rendered/total. F: offscreen, O: occluded, E: empty（末尾换行）。
pub fn gather_stats1(s: &ChunkStats) -> String {
    format!(
        "C: {}/{}. F: {}, O: {}, E: {}\n",
        s.rendered_chunks, s.total_chunks, s.offscreen_chunks, s.occluded_chunks, s.empty_chunks
    )
}

/// 实体渲染统计。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EntityStats {
    pub rendered_entities: i32,
    pub total_entities: i32,
    pub culled_entities: i32,
}

/// 源 gatherStats2（源码中已注释，保留格式）：E: rendered/total. B: culled, I: rest。
pub fn gather_stats2(s: &EntityStats) -> String {
    let invisible = (s.total_entities - s.culled_entities) - s.rendered_entities;
    format!(
        "E: {}/{}. B: {}, I: {}",
        s.rendered_entities, s.total_entities, s.culled_entities, invisible
    )
}

/// 源 renderSky 的 anaglyph 重算（与雾色同系数）。
pub fn sky_anaglyph(color: (f32, f32, f32)) -> (f32, f32, f32) {
    let (sr, sg, sb) = color;
    let srr = (sr * 30.0 + sg * 59.0 + sb * 11.0) / 100.0;
    let sgg = (sr * 30.0 + sg * 70.0) / 100.0;
    let sbb = (sr * 30.0 + sb * 70.0) / 100.0;
    (srr, sgg, sbb)
}

/// 源 glColor4f2(sr, sg, Mth::Min(1.0f, sb), 1)：蓝通道钳制到 1。
pub fn clamp_blue(color: (f32, f32, f32)) -> (f32, f32, f32) {
    (color.0, color.1, color.2.min(1.0))
}
