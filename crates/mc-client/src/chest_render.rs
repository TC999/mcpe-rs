//! 箱子渲染（源 client/renderer/tileentity/ChestRenderer.cpp）。
//! 对应 PORT-CLIENT-108：朝向旋转、双箱平移、开合插值与盖子角曲线。

/// 源 data → 绕 Y 旋转角（度）。
pub fn chest_rotation(data: i32) -> f32 {
    match data {
        2 => 180.0,
        3 => 0.0,
        4 => 90.0,
        5 => -90.0,
        _ => 0.0,
    }
}

/// 源双箱附加平移：data==2 且东侧有箱 → (1,0,0)；data==5 且南侧有箱 → (0,0,-1)。
pub fn chest_extra_translate(data: i32, has_east: bool, has_south: bool) -> (f32, f32, f32) {
    if data == 2 && has_east {
        return (1.0, 0.0, 0.0);
    }
    if data == 5 && has_south {
        return (0.0, 0.0, -1.0);
    }
    (0.0, 0.0, 0.0)
}

/// 源开合插值：本体 oOpenness + (openness - oOpenness)·a，再与 n/w 邻居取最大值。
pub fn chest_openness(
    openness: f32,
    o_openness: f32,
    a: f32,
    n: Option<(f32, f32)>,
    w: Option<(f32, f32)>,
) -> f32 {
    let mut open = o_openness + (openness - o_openness) * a;
    if let Some((no, noo)) = n {
        let open2 = noo + (no - noo) * a;
        if open2 > open {
            open = open2;
        }
    }
    if let Some((wo, woo)) = w {
        let open2 = woo + (wo - woo) * a;
        if open2 > open {
            open = open2;
        }
    }
    open
}

/// 源盖子角：open = 1-open；open = 1-open³；xRot = -(open·π/2)。
pub fn chest_lid_angle(open: f32) -> f32 {
    let o = 1.0 - open;
    let o = 1.0 - o * o * o;
    -(o * std::f32::consts::PI / 2.0)
}
