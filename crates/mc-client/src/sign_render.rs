//! 告示牌渲染（源 client/renderer/tileentity/SignRenderer.cpp）。
//! 对应 PORT-CLIENT-109：尺寸、站立/贴墙两种变换、文字行排版。

/// 告示牌行数。
pub const NUM_LINES: usize = 4;
/// 源模型尺寸 16/24。
pub const SIGN_SIZE: f32 = 16.0 / 24.0;

/// 站立牌（贴在方块中心）的旋转角（度，已取负）。
pub fn sign_standing_rotation(data: i32) -> f32 {
    let rot = data as f32 * 360.0 / 16.0;
    -rot
}

/// 贴墙牌的旋转角（度，已取负）。
pub fn sign_wall_rotation(face: i32) -> f32 {
    let rot = match face {
        2 => 180.0,
        4 => 90.0,
        5 => -90.0,
        _ => 0.0,
    };
    -rot
}

/// 站立牌的变换：translate(x+0.5, y+0.75*size, z+0.5) 后按 data 旋转，无额外平移。
pub fn sign_standing_transform(x: f32, y: f32, z: f32, data: i32) -> ((f32, f32, f32), f32) {
    let t = (x + 0.5, y + 0.75 * SIGN_SIZE, z + 0.5);
    (t, sign_standing_rotation(data))
}

/// 贴墙牌的变换：先平移旋转，再额外 translate(0, -5/16, -7/16)。
pub fn sign_wall_transform(
    x: f32,
    y: f32,
    z: f32,
    face: i32,
) -> ((f32, f32, f32), f32, (f32, f32, f32)) {
    let t = (x + 0.5, y + 0.75 * SIGN_SIZE, z + 0.5);
    (t, sign_wall_rotation(face), (0.0, -5.0 / 16.0, -7.0 / 16.0))
}

/// 文字层的缩放与平移：s = 1/60 * size；translate(0, 0.5*size, 0.07*size)。
pub fn sign_text_layer() -> (f32, (f32, f32, f32)) {
    let s = 1.0 / 60.0 * SIGN_SIZE;
    (s, (0.0, 0.5 * SIGN_SIZE, 0.07 * SIGN_SIZE))
}

/// 每行的 y 偏移：从 NUM_LINES * -5 起，每行 +10。
pub fn sign_line_offsets() -> Vec<f32> {
    let mut out = Vec::with_capacity(NUM_LINES);
    let mut yy = (NUM_LINES as f32) * -5.0;
    for _ in 0..NUM_LINES {
        out.push(yy);
        yy += 10.0;
    }
    out
}

/// 选中行的文本包装：前后各加尖括号标记；未选中则原样。
pub fn sign_line_text(msg: &str, is_selected: bool) -> String {
    if is_selected {
        format!("> {msg} <")
    } else {
        msg.to_string()
    }
}
