//! 纹理图集对拍（PORT-RENDER-011）。

use mc_render::texture::{atlas_tile_uv, decode_png};
use std::path::PathBuf;

fn terrain_path() -> PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("terrain.png")
}

fn fnv1a64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xCBF29CE484222325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001B3);
    }
    h
}

/// terrain.png 解码哈希锁定（PNG 解码确定性，L1）。
/// 金标准值记录在 tests/golden/render/texture_atlas.json。
#[test]
fn terrain_decode_hash_matches_golden() {
    let path = terrain_path();
    if !path.exists() {
        eprintln!("SKIP: terrain.png 不存在");
        return;
    }
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("读 terrain.png 失败: {e}"));
    let atlas = decode_png(&bytes).unwrap_or_else(|e| panic!("PNG 解码失败: {e}"));

    // 源图集为 256×256
    assert_eq!(atlas.width, 256, "图集宽度应为 256");
    assert_eq!(atlas.height, 256, "图集高度应为 256");
    assert_eq!(atlas.rgba.len(), 256 * 256 * 4);

    // 像素哈希
    let hash = fnv1a64(&atlas.rgba);
    let golden = read_golden_hash();
    assert_eq!(format!("{hash:016x}"), golden, "terrain.png 像素哈希不匹配");
}

fn read_golden_hash() -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("golden")
        .join("render")
        .join("texture_atlas.json");
    let json = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("读 golden 失败: {e}"));
    // 提取 "fnv1a64": "xxxx" 的引号内容
    let pat: &str = "\"fnv1a64\": \"";
    let start = json
        .find(pat)
        .unwrap_or_else(|| panic!("golden 缺 fnv1a64"))
        + pat.len();
    let rest = &json[start..];
    let end = rest
        .find('"')
        .unwrap_or_else(|| panic!("golden fnv1a64 未闭合"));
    rest[..end].to_string()
}

/// atlas_tile_uv 边界：idx 0/37/255 的 UV 与源渲染公式 ((idx&0xf)<<4)/256 一致。
#[test]
fn atlas_tile_uv_boundaries() {
    // idx 0 → (0,0,1/16,1/16)
    let uv = atlas_tile_uv(0);
    assert_eq!(uv, [0.0, 0.0, 0.0625, 0.0625]);

    // idx 37 → 列 5、行 2（002 golden 的 tex=37 用例同源）
    let uv = atlas_tile_uv(37);
    assert!((uv[0] - 5.0 / 16.0).abs() < 1e-6);
    assert!((uv[1] - 2.0 / 16.0).abs() < 1e-6);
    assert!((uv[2] - 6.0 / 16.0).abs() < 1e-6);
    assert!((uv[3] - 3.0 / 16.0).abs() < 1e-6);

    // idx 255 → 列 15、行 15（最后一格）
    let uv = atlas_tile_uv(255);
    assert!((uv[0] - 15.0 / 16.0).abs() < 1e-6);
    assert!((uv[3] - 1.0).abs() < 1e-6);
}

/// GPU 集成：terrain.png 上传 → 离屏渲染采样 tile 0（无 GPU 跳过）。
#[test]
fn gpu_terrain_sample_baseline() {
    let path = terrain_path();
    if !path.exists() {
        eprintln!("SKIP: terrain.png 不存在");
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let atlas = decode_png(&bytes).unwrap();

    let ctx = pollster::block_on(mc_render::gpu::GpuContext::new_headless());
    let Some(ctx) = ctx else {
        eprintln!("SKIP: 无可用 GPU 适配器");
        return;
    };

    // 上传真实图集
    let view = ctx.load_texture(&atlas);
    let sampler = ctx.create_texture_sampler();

    // tile 0（左上石块）的一个面
    let uv = atlas_tile_uv(0);
    let verts = vec![
        v(-1.0, -1.0, uv[0], uv[3]),
        v(1.0, -1.0, uv[2], uv[3]),
        v(1.0, 1.0, uv[2], uv[1]),
        v(-1.0, 1.0, uv[0], uv[1]),
    ];

    let pipeline = ctx.create_pipeline(&[0; 16], 1, 1); // 占位图集（真实图集经 load_texture）
    ctx.set_mvp(&ortho(), &pipeline);
    let bind_group = ctx.create_bind_group(&pipeline, &view, &sampler);

    let depth = ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth24Plus,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());

    let (buf, len) = ctx.upload_vertices(&verts);
    let buffers = mc_render::gpu::MeshBuffers {
        layers: [Some((buf, len)), None, None],
        layer_vertices: [len / 24, 0, 0],
    };

    let pixels = ctx.render_offscreen(&pipeline, &bind_group, &buffers, 0, &depth_view, 64, 64);

    // 基线：tile 0（石块）的 NEAREST 采样输出
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("golden")
        .join("render")
        .join("offscreen_terrain_tile0.hex");
    let hex: String = pixels.iter().map(|b| format!("{b:02x}")).collect();
    if path.exists() {
        let want = std::fs::read_to_string(&path).unwrap();
        assert_eq!(hex, want.trim(), "terrain tile0 采样基线不匹配");
    } else {
        std::fs::write(&path, &hex).unwrap();
        eprintln!("已生成基线 {}", path.display());
    }
}

fn v(x: f32, y: f32, u: f32, v_: f32) -> mc_render::tesselator::Vertex {
    mc_render::tesselator::Vertex {
        x,
        y,
        z: 0.5,
        u,
        v: v_,
        color: 0xFFFFFFFF,
    }
}

fn ortho() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}
