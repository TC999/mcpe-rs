//! 纹理图集（PORT-RENDER-011）。
//!
//! # 范围
//!
//! 复刻 `Textures.cpp:45-141`：PNG 解码 → RGBA、按名缓存语义、
//! 纹理参数（MIPMAP=false 默认 → **NEAREST + REPEAT**，`:91-105`）、
//! 16×16 tile 图集 UV 查询。PVRTC/DynamicTexture/HttpTexture 不在本卡。

use image::ImageError;

/// 解码后的纹理图集。
#[derive(Debug, Clone)]
pub struct TextureAtlas {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// PNG 解码（源经 AppPlatform::loadTexture 读文件后 GL_RGBA 上传；
/// Rust 侧直接解码为 rgba8）。
pub fn decode_png(bytes: &[u8]) -> Result<TextureAtlas, ImageError> {
    let img = image::load_from_memory(bytes)?;
    let rgba = img.to_rgba8();
    Ok(TextureAtlas {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// 图集 tile UV（源 Tile::getTexture 索引语义；002 卡已对拍 UV 公式）。
///
/// 索引低 4 位 = 列、高 4 位 = 行；tile 16×16，图集 256×256。
/// 返回 [u0, v0, u1, v1]。
pub fn atlas_tile_uv(idx: i32) -> [f32; 4] {
    let col = (idx & 0xF) as f32;
    let row = ((idx >> 4) & 0xF) as f32;
    let t = 16.0 / 256.0;
    [col * t, row * t, col * t + t, row * t + t]
}

#[cfg(feature = "gpu")]
pub mod gpu {
    //! GPU 纹理上传（NEAREST + REPEAT，源 Textures.cpp:91-105）。

    use super::TextureAtlas;

    impl super::super::gpu::GpuContext {
        /// 上传图集纹理并返回视图。参数复刻：NEAREST + REPEAT（MIPMAP=false）。
        pub fn load_texture(&self, atlas: &TextureAtlas) -> wgpu::TextureView {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("mc-render-texture"),
                size: wgpu::Extent3d {
                    width: atlas.width,
                    height: atlas.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &atlas.rgba,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(atlas.width * 4),
                    rows_per_image: Some(atlas.height),
                },
                wgpu::Extent3d {
                    width: atlas.width,
                    height: atlas.height,
                    depth_or_array_layers: 1,
                },
            );
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        }

        /// 复刻源 :91-105 的采样器参数：NEAREST + REPEAT。
        pub fn create_texture_sampler(&self) -> wgpu::Sampler {
            self.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("mc-render-texture-sampler"),
                mag_filter: wgpu::FilterMode::Nearest,
                min_filter: wgpu::FilterMode::Nearest,
                mipmap_filter: wgpu::FilterMode::Nearest,
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                ..Default::default()
            })
        }
    }
}
