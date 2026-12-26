//! 可玩窗口应用：winit + wgpu 交换链（PORT-WORLD-044 / 章程 S1）。
//!
//! 源 main.cpp 的 win32 消息循环 + EGL 交换链 + Minecraft::tick/render 编排。
//! 本模块负责 GPU 与窗口的生命周期；游戏逻辑全在 play::PlayApp。

use crate::multiplayer::MultiplayerSession;
use crate::play::{
    build_remote_meshes, ortho_matrix, Camera, ChunkMeshEntry, FrameClock, PlayApp, Renderer,
};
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
        WindowApp {
            app: PlayApp::new(seed),
            ctx: None,
            renderer: None,
            uploaded: Vec::new(),
            pending_close: false,
            audio: mc_platform::audio::AudioBackend::new(),
        }
    }

    fn upload_meshes(&mut self) {
        let Some(ctx) = &self.ctx else {
            return;
        };
        self.uploaded.clear();
        let entries: Vec<ChunkMeshEntry> = std::mem::take(&mut self.app.meshes);
        for e in &entries {
            let buffers = ctx.gpu.upload_chunk_mesh(&e.mesh);
            self.uploaded.push((e.cx, e.cz, buffers));
        }
        self.app.meshes = entries;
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

        let cam: Camera = self.app.game.camera();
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

/// 联机窗口应用（PORT-NET-121）：源 `Minecraft` 主循环的窗口入口 —— 每帧 `runEvents` + 20Hz 世界 tick + 区块渲染。
///
/// 差异：本入口复用 `Renderer` 3D 主通道绘制已加载区块（无 HUD/粒子/音效/输入转发；源窗口模式后续补齐）。
pub struct RemoteWindowApp {
    session: MultiplayerSession,
    ctx: Option<SurfaceContext>,
    renderer: Option<Renderer>,
    uploaded: Vec<(i32, i32, MeshBuffers)>,
    pending_close: bool,
    textures: crate::textures::Textures,
    clock: FrameClock,
    start: std::time::Instant,
    last_chunk: Option<(i32, i32)>,
    rebuild_ticks: u32,
}

impl RemoteWindowApp {
    /// 用已启动连接的联机会话构造窗口应用。
    pub fn new(session: MultiplayerSession) -> Self {
        RemoteWindowApp {
            session,
            ctx: None,
            renderer: None,
            uploaded: Vec::new(),
            pending_close: false,
            textures: crate::textures::Textures::load_default(),
            clock: FrameClock::new(),
            start: std::time::Instant::now(),
            last_chunk: None,
            rebuild_ticks: 0,
        }
    }

    fn local_player_pos(&self) -> Option<(f32, f32, f32)> {
        let level = self.session.level()?;
        let id = self.session.client.local_player_entity_id?;
        level
            .entities
            .iter()
            .find(|p| p.mob.entity.entity_id == id)
            .map(|p| (p.mob.entity.x, p.mob.entity.y, p.mob.entity.z))
    }

    /// 一帧：源 `Minecraft::update` 的每帧 `raknetInstance->runEvents(netCallback)` + 20Hz 世界 tick；
    /// 玩家跨区块或每 20 tick 重建已加载区块网格（源 LevelRenderer 的脏区块重建；本入口以周期近似 ChunkData 到达）。
    fn update(&mut self) {
        let now_ms = self.start.elapsed().as_millis() as u64;
        self.session.tick(now_ms);
        let ticks = self.clock.poll_ticks();
        for _ in 0..ticks {
            self.session.tick_level();
        }
        let Some((px, _py, pz)) = self.local_player_pos() else {
            return;
        };
        let pcx = mc_core::mth::floor(px) >> 4;
        let pcz = mc_core::mth::floor(pz) >> 4;
        self.rebuild_ticks = self.rebuild_ticks.saturating_add(ticks);
        let moved = self.last_chunk != Some((pcx, pcz));
        let periodic = self.rebuild_ticks >= 20;
        if !moved && !periodic && !self.uploaded.is_empty() {
            return;
        }
        self.last_chunk = Some((pcx, pcz));
        self.rebuild_ticks = 0;
        let Some(ctx) = &self.ctx else {
            return;
        };
        let Some(level) = self.session.level() else {
            return;
        };
        let meshes = build_remote_meshes(level, pcx, pcz);
        self.uploaded.clear();
        for e in &meshes {
            let buffers = ctx.gpu.upload_chunk_mesh(&e.mesh);
            self.uploaded.push((e.cx, e.cz, buffers));
        }
    }

    fn render_frame(&mut self, window: &Arc<Window>) {
        // 相机取本地玩家（源 `_levelGenerated` 的 `cameraTargetPlayer = player`）
        let cam = self.session.level().and_then(|level| {
            let id = self.session.client.local_player_entity_id?;
            level
                .entities
                .iter()
                .find(|p| p.mob.entity.entity_id == id)
                .map(Camera::from_player)
        });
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
        if let Some(cam) = cam {
            let aspect =
                window.inner_size().width.max(1) as f32 / window.inner_size().height.max(1) as f32;
            let proj = cam.projection(aspect);
            let view_m = cam.view();
            let mvp = mul(&proj, &view_m);
            ctx.gpu.set_mvp(&mvp, &renderer.pipeline);
        }
        let mut encoder = ctx
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mc-remote-frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mc-remote-main-pass"),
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
        ctx.gpu.queue.submit(Some(encoder.finish()));
        frame.present();
    }
}

impl PlatformApp for RemoteWindowApp {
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
            &self.textures,
        );
        self.ctx = Some(ctx);
        self.renderer = Some(renderer);
        self.last_chunk = None;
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
                self.update();
            }
            _ => {}
        }
    }

    fn on_redraw(&mut self, window: &Arc<Window>) {
        if self.pending_close {
            std::process::exit(0);
        }
        if self.ctx.is_none() {
            return;
        }
        self.render_frame(window);
    }
}

/// 程序入口（联机窗口模式，PORT-NET-121）：`mcpe-rs --connect <host:port> [--name NAME] [--guid N]`。
pub fn run_session(session: MultiplayerSession) -> Result<(), winit::error::EventLoopError> {
    let app = RemoteWindowApp::new(session);
    mc_platform::window::WindowRunner::new(app).run()
}
/// 程序入口（源 main.cpp）。
pub fn run(seed: Option<i64>) -> Result<(), winit::error::EventLoopError> {
    let app = WindowApp::new(seed.unwrap_or(12345));
    mc_platform::window::WindowRunner::new(app).run()
}
