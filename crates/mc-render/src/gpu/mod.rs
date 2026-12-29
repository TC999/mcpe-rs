//! wgpu 后端：顶点缓冲上传链路（PORT-RENDER-009）。
//!
//! # 范围
//!
//! headless 设备初始化（无 surface）→ `Vec<Vertex>` 上传 → 读回逐位验证。
//! 渲染管线（pipeline/shader/纹理）与窗口表面由后续卡处理（ADR-001 §后果）。
//!
//! # 等价性锚点
//!
//! 源 `VertexDeclPTC`（`VertecDecl.h:4-10`）：6 × f32/u32 = 24 字节，
//! `color` 为 ABGR 打包（源 `Tesselator.cpp:208`）。上传到 GPU 后读回必须
//! 与 CPU 侧位模式一致（04-verification §5.3 几何对拍的缓冲层基础）。

use crate::tesselator::Vertex;

/// GPU 上下文（headless：无 surface，仅 Device/Queue）。
pub struct GpuContext {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// ChunkMesh 三层的缓冲句柄（源 `Chunk::renderChunk[NumLayers]` 语义）。
pub struct MeshBuffers {
    /// [OPAQUE, ALPHATEST, BLEND]
    pub layers: [Option<(wgpu::Buffer, u64)>; 3],
    /// 各层顶点数（buffer 字节数 / 24）
    pub layer_vertices: [u64; 3],
}

impl GpuContext {
    /// headless 初始化：请求适配器（无 surface）。
    ///
    /// 适配器不可得（CI 无 GPU、驱动缺失）→ `None`，调用方跳过测试（ADR-001 §3.3）。
    pub async fn new_headless() -> Option<Self> {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await?;

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("mc-render-headless"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await
            .ok()?;

        Some(GpuContext { device, queue })
    }

    /// 上传顶点数组。返回 (顶点缓冲, 字节数)。
    ///
    /// 布局：`VertexDeclPTC` = 24 字节/顶点（6 字段，见模块文档）。
    pub fn upload_vertices(&self, verts: &[Vertex]) -> (wgpu::Buffer, u64) {
        let byte_len = std::mem::size_of_val(verts) as u64;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mc-render-vertices"),
            size: byte_len.max(1), // wgpu 不允许 size=0
            usage: wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !verts.is_empty() {
            // Vertex 是 #[repr(C)] 的 6 字段 POD（tesselator.rs:18），按位转字节
            let bytes = unsafe {
                std::slice::from_raw_parts(
                    verts.as_ptr() as *const u8,
                    std::mem::size_of_val(verts),
                )
            };
            self.queue.write_buffer(&buffer, 0, bytes);
        }
        (buffer, byte_len)
    }

    /// 读回缓冲内容（stage buffer + MAP_READ）。
    pub fn read_back(&self, buffer: &wgpu::Buffer, byte_len: u64) -> Vec<u8> {
        if byte_len == 0 {
            return Vec::new();
        }
        let stage = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mc-render-readback"),
            size: byte_len,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mc-render-copy"),
            });
        encoder.copy_buffer_to_buffer(buffer, 0, &stage, 0, byte_len);
        self.queue.submit(Some(encoder.finish()));

        let slice = stage.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        // wgpu 22 的 map_async 回调在 poll 内驱动；用通道传递结果
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        let _ = self.device.poll(wgpu::Maintain::Wait);
        match rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => panic!("map_async 失败: {e}"),
            Err(e) => panic!("map_async 回调丢失: {e}"),
        }
        let data = slice.get_mapped_range().to_vec();
        stage.unmap();
        data
    }

    /// ChunkMesh 三层批量上传。
    pub fn upload_chunk_mesh(&self, mesh: &crate::chunk_mesh::ChunkMesh) -> MeshBuffers {
        use crate::chunk_mesh::MeshLayer;
        let mut buffers = [None, None, None];
        let mut vertices = [0u64; 3];
        for (i, layer) in [MeshLayer::Opaque, MeshLayer::AlphaTest, MeshLayer::Blend]
            .iter()
            .enumerate()
        {
            let layer_verts = mesh.layer(*layer);
            let (buf, len) = self.upload_vertices(layer_verts);
            vertices[i] = len / 24;
            buffers[i] = Some((buf, len));
        }
        MeshBuffers {
            layers: buffers,
            layer_vertices: vertices,
        }
    }

    /// 源 `Chunk::render`（`Chunk.cpp:66`）的 `glTranslatef(x, y, z)`：
    /// `Chunk::rebuild` 已用 `offset(-x,-y,-z)` 把顶点归一化为区块**局部坐标**
    /// （`chunk_mesh.rs` 的对拍语义），而渲染管线共用一套世界 MVP，
    /// 所以上传 GPU 前必须把区块原点加回顶点。`upload_chunk_mesh` 保留局部语义。
    pub fn upload_chunk_mesh_at(
        &self,
        mesh: &crate::chunk_mesh::ChunkMesh,
        origin: (f32, f32, f32),
    ) -> MeshBuffers {
        use crate::chunk_mesh::MeshLayer;
        let mut buffers = [None, None, None];
        let mut vertices = [0u64; 3];
        for (i, layer) in [MeshLayer::Opaque, MeshLayer::AlphaTest, MeshLayer::Blend]
            .iter()
            .enumerate()
        {
            let layer_verts = translate_vertices(mesh.layer(*layer), origin);
            let (buf, len) = self.upload_vertices(&layer_verts);
            vertices[i] = len / 24;
            buffers[i] = Some((buf, len));
        }
        MeshBuffers {
            layers: buffers,
            layer_vertices: vertices,
        }
    }
}

/// 把区块局部坐标顶点平移到世界坐标（源 `Chunk::render` 的 `glTranslatef`）。
pub fn translate_vertices(
    verts: &[crate::tesselator::Vertex],
    origin: (f32, f32, f32),
) -> Vec<crate::tesselator::Vertex> {
    verts
        .iter()
        .map(|v| crate::tesselator::Vertex {
            x: v.x + origin.0,
            y: v.y + origin.1,
            z: v.z + origin.2,
            ..*v
        })
        .collect()
}

// ═══════════════════════════════════════════════════════════════════════════════
// 渲染管线（PORT-RENDER-010）
// 复刻 GLES1.1 固定管线：GL_MODULATE（纹理×顶点色）+ 三层状态
//   OPAQUE: alpha_test=off, blend=off, cull=on（GameRenderer.cpp:303-307）
//   ALPHATEST: alpha_test=on（:310），BLEND: SRC_ALPHA/ONE_MINUS（:321），cull=off，depth_write=off
// ═══════════════════════════════════════════════════════════════════════════════

/// 渲染管线的 WGSL 源（编译期嵌入）。
pub const SHADER_WGSL: &str = include_str!("shader.wgsl");

/// MVP 矩阵 uniform（4x4 f32）。
pub struct MvpBuffer(pub wgpu::Buffer);

/// 三层渲染管线。
pub struct RenderPipeline {
    pub opaque: wgpu::RenderPipeline,
    pub alpha_test: wgpu::RenderPipeline,
    pub blend: wgpu::RenderPipeline,
    /// 受伤/死亡红色 overlay（`GL_EQUAL` 深度 + `SRC_ALPHA/ONE_MINUS` 混合，PORT-RENDER-025）。
    pub overlay: wgpu::RenderPipeline,
    pub mvp_buffer: MvpBuffer,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub texture_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl GpuContext {
    /// 创建渲染管线（离屏默认格式：Rgba8Unorm + Depth24Plus）。
    /// 窗口交换链必须用 [`Self::create_pipeline_for`] 指定实际格式。
    pub fn create_pipeline(
        &self,
        atlas_pixels: &[u8],
        atlas_width: u32,
        atlas_height: u32,
    ) -> RenderPipeline {
        self.create_pipeline_for(
            atlas_pixels,
            atlas_width,
            atlas_height,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Depth24Plus,
        )
    }

    /// 创建渲染管线（显式指定颜色/深度附件格式）。
    ///
    /// 窗口路径必须与 `SurfaceConfiguration.format` 一致，否则 RenderPass 与
    /// pipeline 的附件格式不兼容（wgpu 校验失败，PORT-WORLD-044 实机验收发现）。
    pub fn create_pipeline_for(
        &self,
        atlas_pixels: &[u8],
        atlas_width: u32,
        atlas_height: u32,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> RenderPipeline {
        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("mc-render-shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER_WGSL)),
            });

        let mvp_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mc-render-mvp"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("mc-render-atlas"),
            size: wgpu::Extent3d {
                width: atlas_width,
                height: atlas_height,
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
            atlas_pixels,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(atlas_width * 4),
                rows_per_image: Some(atlas_height),
            },
            wgpu::Extent3d {
                width: atlas_width,
                height: atlas_height,
                depth_or_array_layers: 1,
            },
        );
        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mc-render-sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            // 源 Textures::assignTexture 默认 clamp=false → GL_REPEAT（Textures.cpp:99-105）；
            // 屏幕/列表的 gui/background.png 平铺 UV（width/32、height/32）依赖重复采样（PORT-NET-134）。
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..Default::default()
        });

        let bind_group_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("mc-render-bgl"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });

        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: 24,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 12,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Uint32,
                    offset: 20,
                    shader_location: 2,
                },
            ],
        };

        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("mc-render-pl"),
                bind_group_layouts: &[&bind_group_layout],
                push_constant_ranges: &[],
            });

        #[allow(clippy::redundant_clone)]
        // alpha_mode: cull 面；blend：混合状态；depth_cmp：深度比较；depth_write：是否写深度；entry：片元入口。
        let make_pipeline = |cull_mode: Option<wgpu::Face>,
                             blend: Option<wgpu::BlendState>,
                             depth_cmp: wgpu::CompareFunction,
                             depth_write: bool,
                             shader_entry: &'static str| {
            let fragment = wgpu::FragmentState {
                module: &shader,
                entry_point: shader_entry,
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            };
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(shader_entry),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: "vs_main",
                        compilation_options: Default::default(),
                        buffers: std::slice::from_ref(&vertex_layout),
                    },
                    fragment: Some(fragment),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        cull_mode,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: depth_format,
                        depth_write_enabled: depth_write,
                        depth_compare: depth_cmp,
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    multiview: None,
                    cache: None,
                })
        };

        let opaque = make_pipeline(
            Some(wgpu::Face::Back),
            None,
            wgpu::CompareFunction::Less,
            true,
            "fs_main",
        );
        let alpha_test = make_pipeline(
            Some(wgpu::Face::Back),
            None,
            wgpu::CompareFunction::Less,
            true,
            "fs_main_alpha_test",
        );
        let blend = make_pipeline(
            Some(wgpu::Face::Back),
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            wgpu::CompareFunction::Less,
            false,
            "fs_main",
        );
        // 受伤/死亡红色 overlay：`GL_EQUAL` 深度 + `SRC_ALPHA/ONE_MINUS_SRC_ALPHA` 混合，
        // 关 cull、不写深度；片元纯色（`fs_overlay`，源 `MobRenderer.cpp:92-131`）。
        let overlay = make_pipeline(
            None,
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            wgpu::CompareFunction::Equal,
            false,
            "fs_overlay",
        );

        RenderPipeline {
            opaque,
            alpha_test,
            blend,
            overlay,
            mvp_buffer: MvpBuffer(mvp_buffer),
            bind_group_layout,
            texture_view,
            sampler,
        }
    }

    /// 创建 **2D 覆盖层**（HUD / GUI / 粒子）专用管线。
    ///
    /// 与 3D 管线的差别，逐条对应源 `GameRenderer::setupGuiScreen` + `Gui::render`：
    ///
    /// - `depth_compare: Always` + `depth_write: false`：源 GUI 阶段 `glDisable(GL_DEPTH_TEST)`
    ///   且 `glDepthMask(false)`，2D 元素按绘制顺序覆盖，不参与深度竞争；
    /// - `cull_mode: None`：源 GUI 关闭 `GL_CULL_FACE`（四边形两个方向都可见）；
    /// - 混合固定为 SRC_ALPHA / ONE_MINUS_SRC_ALPHA（源 `glBlendFunc` 的默认）。
    ///
    /// 若复用 3D 管线，HUD 的 `blitOffset = -90` 会与透视 MVP 的深度范围冲突，
    /// 且同 z 的多个批次会被 `Less` 拒绝（S1 实机验收发现）。
    pub fn create_hud_pipeline_for(
        &self,
        atlas_pixels: &[u8],
        atlas_width: u32,
        atlas_height: u32,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> RenderPipeline {
        let base = self.create_pipeline_for(
            atlas_pixels,
            atlas_width,
            atlas_height,
            color_format,
            depth_format,
        );
        // 复用已建好的纹理/绑定布局，只重建管线对象。
        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("mc-hud-shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER_WGSL)),
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("mc-hud-pl"),
                bind_group_layouts: &[&base.bind_group_layout],
                push_constant_ranges: &[],
            });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: 24,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 12,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Uint32,
                    offset: 20,
                    shader_location: 2,
                },
            ],
        };
        let make = |entry: &'static str| {
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: "vs_main",
                        compilation_options: Default::default(),
                        buffers: std::slice::from_ref(&vertex_layout),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: entry,
                        targets: &[Some(wgpu::ColorTargetState {
                            format: color_format,
                            blend: Some(wgpu::BlendState {
                                color: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::SrcAlpha,
                                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                    operation: wgpu::BlendOperation::Add,
                                },
                                alpha: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::SrcAlpha,
                                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                    operation: wgpu::BlendOperation::Add,
                                },
                            }),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: depth_format,
                        depth_write_enabled: false,
                        depth_compare: wgpu::CompareFunction::Always,
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    multiview: None,
                    cache: None,
                })
        };
        RenderPipeline {
            opaque: make("fs_main"),
            alpha_test: make("fs_main_alpha_test"),
            blend: make("fs_main"),
            // HUD 不使用 overlay；填一个同构管线满足结构体字段。
            overlay: make("fs_overlay"),
            mvp_buffer: base.mvp_buffer,
            bind_group_layout: base.bind_group_layout,
            texture_view: base.texture_view,
            sampler: base.sampler,
        }
    }

    /// 更新 MVP uniform。
    pub fn set_mvp(&self, mvp: &[f32; 16], pipeline: &RenderPipeline) {
        self.queue
            .write_buffer(&pipeline.mvp_buffer.0, 0, bytemuck_bytes(mvp));
    }

    /// 用给定纹理图集创建绑定组（源 `loadAndBindTexture` 的 GPU 等价物）。
    ///
    /// 管线持有自己的 MVP uniform 与采样器，这里只换纹理视图，
    /// 因此同一管线的不同批次可以各自绑定不同的 `assets/images/*.png`。
    pub fn create_bind_group_with_atlas(
        &self,
        pipeline: &RenderPipeline,
        atlas: &crate::texture::TextureAtlas,
    ) -> wgpu::BindGroup {
        let view = self.load_texture(atlas);
        self.create_bind_group(pipeline, &view, &pipeline.sampler)
    }

    /// 创建绑定组。
    pub fn create_bind_group(
        &self,
        pipeline: &RenderPipeline,
        texture_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mc-render-bg"),
            layout: &pipeline.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: pipeline.mvp_buffer.0.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// headless 离屏渲染：渲染到 rgba8unorm 纹理并读回像素。
    #[allow(clippy::too_many_arguments)]
    pub fn render_offscreen(
        &self,
        pipeline: &RenderPipeline,
        bind_group: &wgpu::BindGroup,
        buffers: &MeshBuffers,
        select: usize,
        depth_view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> Vec<u8> {
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("mc-render-offscreen"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());

        let render_pipeline = match select {
            1 => &pipeline.alpha_test,
            2 => &pipeline.blend,
            _ => &pipeline.opaque,
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mc-render-offscreen-encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mc-render-offscreen-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(render_pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            if let Some((buf, _len)) = &buffers.layers[select.min(2)] {
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..buffers.layer_vertices[select.min(2)] as u32, 0..1);
            }
        }

        let bytes_per_row = ((width * 4).div_ceil(256) * 256) as u64;
        let read_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mc-render-pixel-readback"),
            size: bytes_per_row * height as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::ImageCopyTexture {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::ImageCopyBuffer {
                buffer: &read_buf,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row as u32),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = read_buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        let _ = self.device.poll(wgpu::Maintain::Wait);
        match rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => panic!("像素 map_async 失败: {e}"),
            Err(e) => panic!("像素 map_async 回调丢失: {e}"),
        }
        let mapped = slice.get_mapped_range().to_vec();
        read_buf.unmap();

        let row_bytes = (width * 4) as usize;
        let mut out = Vec::with_capacity(row_bytes * height as usize);
        for row in 0..height as usize {
            let start = row * bytes_per_row as usize;
            out.extend_from_slice(&mapped[start..start + row_bytes]);
        }
        out
    }
}

/// `[f32; 16]` 按字节直传的辅助（避免引入 bytemuck——白名单外）。
pub fn bytemuck_bytes(data: &[f32; 16]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, 64) }
}
