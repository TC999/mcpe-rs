//! 可玩窗口应用：winit + wgpu 交换链（PORT-WORLD-044 / 章程 S1）。
//!
//! 源 main.cpp 的 win32 消息循环 + EGL 交换链 + Minecraft::tick/render 编排。
//! 本模块负责 GPU 与窗口的生命周期；游戏逻辑全在 play::PlayApp。

use crate::multiplayer::MultiplayerSession;
use crate::play::{ortho_matrix, Camera, PlayApp, Renderer};
use mc_platform::window::{InputEvent, PlatformApp};
use mc_render::gpu::{GpuContext, MeshBuffers};
use mc_render::transform::mul;
use std::sync::Arc;
use winit::window::Window;

/// wgpu 上下文（surface 版）。
pub struct SurfaceContext {
    pub gpu: GpuContext,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
}

impl SurfaceContext {
    /// 初始化 surface + device（源 EglContext::create）。
    pub fn new(window: Arc<Window>) -> Option<Self> {
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone()).ok()?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))?;

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("mc-client"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        ))
        .ok()?;

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        Some(SurfaceContext {
            gpu: GpuContext { device, queue },
            surface,
            config,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.gpu.device, &self.config);
    }
}

/// 可玩窗口应用。
pub struct WindowApp {
    app: PlayApp,
    ctx: Option<SurfaceContext>,
    renderer: Option<Renderer>,
    uploaded: Vec<(i32, i32, MeshBuffers)>,
    pending_close: bool,
    /// 音频后端（源 `SoundEngine` 的平台播放层；ADR-006 / PORT-PLAT-001）。
    audio: Option<mc_platform::audio::AudioBackend>,
}

impl WindowApp {
    pub fn new(seed: i64) -> Self {
        Self::from_play_app(PlayApp::new(seed))
    }

    /// 以已构造的 `PlayApp`（单机或联机 `PlayApp::new_remote`）创建窗口应用。
    pub fn from_play_app(app: PlayApp) -> Self {
        WindowApp {
            app,
            ctx: None,
            renderer: None,
            uploaded: Vec::new(),
            pending_close: false,
            audio: mc_platform::audio::AudioBackend::new(),
        }
    }

    /// 上传/更新 GPU 区块缓冲（PORT-NET-133）：全量重建时清空重传；否则只重传 `rebuilt_chunks`。
    fn upload_meshes(&mut self) {
        let Some(ctx) = &self.ctx else {
            return;
        };
        if self.app.full_rebuild {
            self.app.full_rebuild = false;
            self.app.rebuilt_chunks.clear();
            self.uploaded.clear();
            for e in &self.app.meshes {
                let buffers = ctx.gpu.upload_chunk_mesh(&e.mesh);
                self.uploaded.push((e.cx, e.cz, buffers));
            }
            return;
        }
        let changed = std::mem::take(&mut self.app.rebuilt_chunks);
        for (cx, cz) in changed {
            self.uploaded.retain(|(x, z, _)| !(*x == cx && *z == cz));
            if let Some(e) = self.app.meshes.iter().find(|m| m.cx == cx && m.cz == cz) {
                let buffers = ctx.gpu.upload_chunk_mesh(&e.mesh);
                self.uploaded.push((cx, cz, buffers));
            }
        }
    }

    fn render_frame(&mut self, window: &Arc<Window>) {
        let Some(ctx) = &mut self.ctx else {
            return;
        };
        let Some(renderer) = &self.renderer else {
            return;
        };
        let frame = match ctx.surface.get_current_texture() {
            Ok(f) => f,
            Err(_) => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let cam: Camera = self.app.camera();
        let aspect =
            window.inner_size().width.max(1) as f32 / window.inner_size().height.max(1) as f32;
        let proj = cam.projection(aspect);
        let view_m = cam.view();
        let mvp = mul(&proj, &view_m);
        ctx.gpu.set_mvp(&mvp, &renderer.pipeline);

        let mut encoder = ctx
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mc-frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mc-main-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.53,
                            g: 0.70,
                            b: 1.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &renderer.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &renderer.bind_group, &[]);
            // 三层顺序：OPAQUE → ALPHATEST → BLEND（源 GameRenderer.cpp:303-321）
            for layer in 0..3usize {
                let pipeline = match layer {
                    1 => &renderer.pipeline.alpha_test,
                    2 => &renderer.pipeline.blend,
                    _ => &renderer.pipeline.opaque,
                };
                pass.set_pipeline(pipeline);
                for (_, _, buffers) in &self.uploaded {
                    if let Some((buf, _len)) = &buffers.layers[layer] {
                        if buffers.layer_vertices[layer] == 0 {
                            continue;
                        }
                        pass.set_vertex_buffer(0, buf.slice(..));
                        pass.draw(0..buffers.layer_vertices[layer] as u32, 0..1);
                    }
                }
            }
        }
        // 先提交 3D 主通道：MVP uniform 的写入必须排在主通道提交之后，
        // 否则正交矩阵会覆盖主通道的透视 MVP（S1 实机验收发现）。
        ctx.gpu.queue.submit(Some(encoder.finish()));

        // ---- HUD + 粒子（源 GameRenderer.cpp:317-318 → Gui::render）----
        //
        // 源按 `loadAndBindTexture` 分批：粒子 3 桶 → HUD（icons/gui/gui_blocks/font）。
        // 这里同样按纹理分组，每组一次 draw call，正交 MVP 只写一次。
        self.app.update_particle_camera();
        let particle_batches = self.app.particle_batches();
        let hud_batches = self
            .app
            .hud_batches(renderer.width as i32, renderer.height as i32);
        let inv_gui = 1.0 / 3.0;
        let ortho = ortho_matrix(
            renderer.width as f32 * inv_gui,
            renderer.height as f32 * inv_gui,
        );
        if !particle_batches.is_empty() || !hud_batches.is_empty() {
            ctx.gpu.set_mvp(&ortho, &renderer.hud_pipeline);
            let mut hud_encoder =
                ctx.gpu
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("mc-hud-encoder"),
                    });
            let mut pass = hud_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mc-hud-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &renderer.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&renderer.hud_pipeline.opaque);
            for batch in particle_batches.iter().chain(hud_batches.iter()) {
                if batch.verts.is_empty() {
                    continue;
                }
                let (buf, len) = ctx.gpu.upload_vertices(&batch.verts);
                pass.set_bind_group(0, renderer.hud_bind_group_for(batch.texture), &[]);
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..(len / 24) as u32, 0..1);
            }
            drop(pass);
            ctx.gpu.queue.submit(Some(hud_encoder.finish()));
        }

        // ---- 音效（源 SoundEngine::play）----
        // 平台播放后端：kira（ADR-006）。assets 缺失或无音频设备时静默跳过。
        let sounds = self.app.game_mut().drain_sounds();
        if !sounds.is_empty() {
            let root = crate::asset_paths::assets_root();
            if let (Some(audio), Some(root)) = (self.audio.as_mut(), root) {
                for (sound, volume, pitch) in sounds {
                    audio.play_file(&root.join(&sound.path), volume, pitch);
                }
            }
        }
        frame.present();
    }
}

impl PlatformApp for WindowApp {
    fn on_window_created(&mut self, window: &Arc<Window>) {
        let Some(ctx) = SurfaceContext::new(window.clone()) else {
            eprintln!("无法初始化 GPU（无适配器或驱动缺失）");
            self.pending_close = true;
            return;
        };
        let size = window.inner_size();
        let renderer = Renderer::new(
            &ctx.gpu,
            size.width.max(1),
            size.height.max(1),
            ctx.config.format,
            &self.app.textures,
        );
        self.renderer = Some(renderer);
        self.ctx = Some(ctx);
        self.app.dirty = true;
    }

    fn on_input(&mut self, event: InputEvent) {
        match &event {
            InputEvent::Resize { width, height } => {
                if let Some(ctx) = &mut self.ctx {
                    ctx.resize(*width, *height);
                    if let Some(r) = &mut self.renderer {
                        r.resize(&ctx.gpu, *width, *height);
                    }
                }
            }
            InputEvent::CloseRequested => {
                self.pending_close = true;
            }
            InputEvent::Redraw => {
                self.app.update();
                // 源 LevelRenderer：只有脏区块才重建/重传；几何未变时复用 GPU 缓冲
                if self.app.rebuilt {
                    self.app.rebuilt = false;
                    self.upload_meshes();
                }
            }
            _ => {
                if self.app.game.handle_input(&event) {
                    self.app.dirty = true;
                }
            }
        }
    }

    fn on_redraw(&mut self, window: &Arc<Window>) {
        if self.pending_close {
            std::process::exit(0);
        }
        if self.ctx.is_none() {
            return;
        }
        if self.app.meshes.is_empty() {
            self.app.update();
            self.upload_meshes();
        }
        self.render_frame(window);
    }
}

/// 程序入口（联机窗口模式，PORT-NET-121/122）：`mcpe-rs --connect <host:port> [--name NAME] [--guid N]`。
/// 复用 `PlayApp`/`WindowApp` 的 HUD/粒子/音效/输入/渲染（源 `Minecraft` 主循环）。
pub fn run_session(session: MultiplayerSession) -> Result<(), winit::error::EventLoopError> {
    let app = WindowApp::from_play_app(PlayApp::new_remote(session));
    mc_platform::window::WindowRunner::new(app).run()
}

/// 程序入口（源 main.cpp）。
pub fn run(seed: Option<i64>) -> Result<(), winit::error::EventLoopError> {
    let app = WindowApp::new(seed.unwrap_or(12345));
    mc_platform::window::WindowRunner::new(app).run()
}
