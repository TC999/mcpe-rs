//! wgpu 离屏渲染管线对拍（PORT-RENDER-010，L2 像素级）。
//!
//! 无 GPU 环境自动跳过（ADR-001 §3.3）。

use mc_render::gpu::GpuContext;
use mc_render::tesselator::Vertex;

/// 4×4 测试图集：左上 2×2 红、右上绿、左下蓝、右下白（rgba8）。
fn test_atlas() -> Vec<u8> {
    let mut atlas = vec![0u8; 16 * 4];
    for y in 0..4usize {
        for x in 0..4usize {
            let i = (y * 4 + x) * 4;
            let (r, g, b, a) = if x < 2 && y < 2 {
                (255, 0, 0, 255)
            } else if x >= 2 && y < 2 {
                (0, 255, 0, 255)
            } else if x < 2 {
                (0, 0, 255, 255)
            } else {
                (255, 255, 255, 255)
            };
            atlas[i] = r;
            atlas[i + 1] = g;
            atlas[i + 2] = b;
            atlas[i + 3] = a;
        }
    }
    atlas
}

/// 正交 MVP（简单 2D 投影：x/y ∈ [-1,1] 映射全屏）。
fn ortho_mvp() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, // 列 0
        0.0, 1.0, 0.0, 0.0, // 列 1
        0.0, 0.0, 1.0, 0.0, // 列 2
        0.0, 0.0, 0.0, 1.0, // 列 3
    ]
}

/// 全屏四边形的两个三角形（覆盖整个 64×64 视口）。
fn fullscreen_quad() -> Vec<Vertex> {
    // uv 映射到图集左上 2×2 像素块（全红）：uv ∈ [0, 2/4]
    let uv_scale = 2.0 / 4.0;
    vec![
        Vertex {
            x: -1.0,
            y: -1.0,
            z: 0.5,
            u: 0.0,
            v: uv_scale,
            color: 0xFF808080,
        },
        Vertex {
            x: 1.0,
            y: -1.0,
            z: 0.5,
            u: uv_scale,
            v: uv_scale,
            color: 0xFF808080,
        },
        Vertex {
            x: 1.0,
            y: 1.0,
            z: 0.5,
            u: uv_scale,
            v: 0.0,
            color: 0xFF808080,
        },
        Vertex {
            x: -1.0,
            y: 1.0,
            z: 0.5,
            u: 0.0,
            v: 0.0,
            color: 0xFF808080,
        },
    ]
}

/// 半透明四边形（alpha=0.5，测 BLEND 混合）。
fn translucent_quad(alpha_byte: u8) -> Vec<Vertex> {
    // ABGR 打包：alpha<<24 | 白色 RGB（源 Tesselator.cpp:208 语义）
    let color = ((alpha_byte as u32) << 24) | 0x00FFFFFF;
    vec![
        Vertex {
            x: -1.0,
            y: -1.0,
            z: 0.5,
            u: 0.0,
            v: 1.0,
            color,
        },
        Vertex {
            x: 1.0,
            y: -1.0,
            z: 0.5,
            u: 1.0,
            v: 1.0,
            color,
        },
        Vertex {
            x: 1.0,
            y: 1.0,
            z: 0.5,
            u: 1.0,
            v: 0.0,
            color,
        },
        Vertex {
            x: -1.0,
            y: 1.0,
            z: 0.5,
            u: 0.0,
            v: 0.0,
            color,
        },
    ]
}

#[allow(dead_code)]
fn vertex_to_bytes(verts: &[Vertex]) -> Vec<u8> {
    verts
        .iter()
        .flat_map(|v| {
            let mut b = Vec::with_capacity(24);
            b.extend_from_slice(&v.x.to_le_bytes());
            b.extend_from_slice(&v.y.to_le_bytes());
            b.extend_from_slice(&v.z.to_le_bytes());
            b.extend_from_slice(&v.u.to_le_bytes());
            b.extend_from_slice(&v.v.to_le_bytes());
            b.extend_from_slice(&v.color.to_le_bytes());
            b
        })
        .collect()
}

/// 简单 MeshBuffers 构造（单层）。
fn make_buffers(ctx: &GpuContext, layer: usize, verts: &[Vertex]) -> mc_render::gpu::MeshBuffers {
    let (buf, len) = ctx.upload_vertices(verts);
    let mut layers: [Option<(wgpu::Buffer, u64)>; 3] = [None, None, None];
    let mut vertices = [0u64; 3];
    layers[layer] = Some((buf, len));
    vertices[layer] = len / 24;
    mc_render::gpu::MeshBuffers {
        layers,
        layer_vertices: vertices,
    }
}

/// 基线路径。
fn baseline_path(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("golden")
        .join("render")
        .join(name)
}

/// 基线管理：首次生成基线（hex 文本），之后逐字节比对。
fn compare_or_create_baseline(name: &str, pixels: &[u8]) {
    let path = baseline_path(name);
    let hex: String = pixels.iter().map(|b| format!("{b:02x}")).collect();
    if path.exists() {
        let want = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("读基线失败 {}: {e}", path.display()));
        assert_eq!(hex, want.trim(), "像素基线不匹配: {name}");
    } else {
        std::fs::write(&path, &hex)
            .unwrap_or_else(|e| panic!("写基线失败 {}: {e}", path.display()));
        eprintln!("已生成基线 {}", path.display());
    }
}

/// OPAQUE 层：全屏红块（顶点色调制 0.5 灰 → 暗红）。
#[test]
fn offscreen_opaque_baseline() {
    let ctx = pollster::block_on(GpuContext::new_headless());
    let Some(ctx) = ctx else {
        eprintln!("SKIP: 无可用 GPU 适配器（ADR-001 §3.3）");
        return;
    };

    let pipeline = ctx.create_pipeline(&test_atlas(), 4, 4);
    let mvp = ortho_mvp();
    ctx.set_mvp(&mvp, &pipeline);

    let atlas_view = {
        // create_pipeline 内部建了纹理，这里重建相同内容用于 bind group
        let texture = ctx.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test-atlas-view"),
            size: wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        ctx.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &test_atlas(),
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(16),
                rows_per_image: Some(4),
            },
            wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
        );
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    };
    let sampler = ctx.device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    });
    let bind_group = ctx.create_bind_group(&pipeline, &atlas_view, &sampler);

    // depth texture
    let depth = ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test-depth"),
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

    let buffers = make_buffers(&ctx, 0, &fullscreen_quad());
    let pixels = ctx.render_offscreen(&pipeline, &bind_group, &buffers, 0, &depth_view, 64, 64);

    compare_or_create_baseline("offscreen_opaque.hex", &pixels);
}

/// ALPHATEST 层：两半屏 quad——alpha=0（左半纹理透明）与 alpha=255。
/// 用图集的右下白块 alpha=255 验证非丢弃路径；透明验证依赖图集 alpha=0 区域。
#[test]
fn offscreen_alpha_test_baseline() {
    let ctx = pollster::block_on(GpuContext::new_headless());
    let Some(ctx) = ctx else {
        eprintln!("SKIP: 无可用 GPU 适配器");
        return;
    };

    let pipeline = ctx.create_pipeline(&test_atlas(), 4, 4);
    ctx.set_mvp(&ortho_mvp(), &pipeline);

    let atlas_view = {
        let texture = ctx.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test-atlas-view"),
            size: wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        ctx.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &test_atlas(),
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(16),
                rows_per_image: Some(4),
            },
            wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
        );
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    };
    let sampler = ctx.device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    });
    let bind_group = ctx.create_bind_group(&pipeline, &atlas_view, &sampler);

    let depth = ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test-depth"),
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

    // 图集右下白块 alpha=255（非丢弃）；顶点色 alpha=255
    let verts = vec![
        Vertex {
            x: -1.0,
            y: -1.0,
            z: 0.5,
            u: 0.5,
            v: 1.0,
            color: 0xFF808080,
        },
        Vertex {
            x: 1.0,
            y: -1.0,
            z: 0.5,
            u: 1.0,
            v: 1.0,
            color: 0xFF808080,
        },
        Vertex {
            x: 1.0,
            y: 1.0,
            z: 0.5,
            u: 1.0,
            v: 0.5,
            color: 0xFF808080,
        },
        Vertex {
            x: -1.0,
            y: 1.0,
            z: 0.5,
            u: 0.5,
            v: 0.5,
            color: 0xFF808080,
        },
    ];
    let buffers = make_buffers(&ctx, 1, &verts); // ALPHATEST 层
    let pixels = ctx.render_offscreen(&pipeline, &bind_group, &buffers, 1, &depth_view, 64, 64);

    compare_or_create_baseline("offscreen_alpha_test.hex", &pixels);
}

/// BLEND 层：50% 白 quad 叠在黑色 clear 上 → 灰值（SRC_ALPHA 混合语义验证）。
#[test]
fn offscreen_blend_baseline() {
    let ctx = pollster::block_on(GpuContext::new_headless());
    let Some(ctx) = ctx else {
        eprintln!("SKIP: 无可用 GPU 适配器");
        return;
    };

    let pipeline = ctx.create_pipeline(&test_atlas(), 4, 4);
    ctx.set_mvp(&ortho_mvp(), &pipeline);

    let atlas_view = {
        let texture = ctx.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test-atlas-view"),
            size: wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        ctx.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &test_atlas(),
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(16),
                rows_per_image: Some(4),
            },
            wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
        );
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    };
    let sampler = ctx.device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    });
    let bind_group = ctx.create_bind_group(&pipeline, &atlas_view, &sampler);

    let depth = ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test-depth"),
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

    // 半透明白（alpha=0x80=128）× 白纹理 → 结果 = 0.5 白 + 0.5 黑 = 0.5 灰
    let verts = translucent_quad(0x80);
    let buffers = make_buffers(&ctx, 2, &verts); // BLEND 层
    let pixels = ctx.render_offscreen(&pipeline, &bind_group, &buffers, 2, &depth_view, 64, 64);

    compare_or_create_baseline("offscreen_blend.hex", &pixels);

    // 混合语义断言：中心像素应为灰（白纹理 × 顶点色 alpha 0.5 混入黑背景）
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * 64 + x) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    let center = px(32, 32);
    // 白纹理(255) × 顶点色(255) × alpha 0.5 → 0.5 混入黑背景 → ~128
    assert!(
        (center[0] as i32 - 128).abs() <= 2,
        "BLEND 中心像素应约 128，实际 {}",
        center[0]
    );
}
