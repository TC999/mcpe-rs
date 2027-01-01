//! 可玩窗口应用：winit + wgpu 交换链（PORT-WORLD-044 / 章程 S1）。
//!
//! 源 main.cpp 的 win32 消息循环 + EGL 交换链 + Minecraft::tick/render 编排。
//! 本模块负责 GPU 与窗口的生命周期与屏幕栈；游戏逻辑全在 play::PlayApp。

use crate::hud_render::HudBatch;
use crate::multiplayer::MultiplayerSession;
use crate::play::{ortho_matrix, Camera, LevelPrepare, PlayApp, Renderer};
use crate::window_ui::{
    runtime_guid, ChooseModeUi, ConfirmParent, ConfirmUi, ContainerUi, InBedUi, JoinGameUi,
    ProgressUi, ScreenAction, SelectWorldUi, StartMenuUi, WindowScreen,
};
use mc_platform::window::{InputEvent, PlatformApp};
use mc_render::gpu::{GpuContext, MeshBuffers};
use mc_render::transform::mul;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use winit::window::Window;

/// wgpu 上下文（surface 版）。
pub struct SurfaceContext {
    pub gpu: GpuContext,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
}

/// 选择窗口 surface 格式（PORT-CLIENT-135）。
///
/// 源 GLES1.1 固定管线不做 gamma 转换（EGL 配置无 EGL_SRGB，`main_win32.h`），
/// 纹理/顶点色/清屏值直接按 sRGB 字节值写入并混合。若交换链选 sRGB 格式，
/// GPU 会把已是 sRGB 的值再编码一次（linear→sRGB），整个画面偏白。
/// 因此优先选非 sRGB 格式；只有适配器不给非 sRGB 时才回退。
fn choose_surface_format(formats: &[wgpu::TextureFormat]) -> wgpu::TextureFormat {
    formats
        .iter()
        .copied()
        .find(|f| !f.is_srgb())
        .unwrap_or(formats[0])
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
        let format = choose_surface_format(&caps.formats);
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
    /// 已上传的 16³ 子块 GPU 缓冲 `(cx, cy, cz, buffers)`（PORT-NET-144）。
    uploaded: Vec<(i32, i32, i32, MeshBuffers)>,
    /// 源 `LevelRenderer::cullStep`（每帧 +1；`!visible || ((i+cullStep)&15)==0` 时才重算可见性；PORT-NET-151）。
    cull_step: u32,
    pending_close: bool,
    /// 音频后端（源 `SoundEngine` 的平台播放层；ADR-006 / PORT-PLAT-001）。
    audio: Option<mc_platform::audio::AudioBackend>,
    /// 源 `Minecraft::screen`：None = 游戏内无屏幕；屏幕栈（PORT-NET-134）。
    screen: Option<WindowScreen>,
    /// 服务器发现/加入使用的本地 GUID 与用户名（源 `rakPeer->GetMyGUID()` / `Minecraft::user`）。
    guid: u64,
    user_name: String,
    /// `now_ms` 计时起点（源 `getTimeMs()` / `getTimeS()` 基准）。
    start: Instant,
    /// 最近鼠标位置（物理像素，源 `Mouse::getX/Y`）。
    cursor: (f32, f32),
    /// 线程化世界准备（源 `Minecraft::setLevel` 的 generateLevelThread；PORT-NET-138）。
    prepare: Option<LevelPrepare>,
    /// 存档目录（源 `ExternalFileLevelStorage` 的世界目录；`--world <dir>`；PORT-NET-138）。
    save_dir: Option<String>,
    /// 单机世界种子（Start Game 后启动 prepareLevel 用）。
    seed: i64,
    /// 当前无世界（源 `level == NULL`）：标题/加入菜单期间只跑屏幕 tick，不 tick 占位 Level。
    no_level: bool,
    /// 存档根（源 `ExternalFileLevelStorageSource` 的 `external/games/com.mojang/minecraftWorlds`）。
    worlds_root: String,
    /// 新建世界的显示名与模式（源 `LevelSettings`，准备完成后写入 `Game`；PORT-CLIENT-126）。
    pending_world: Option<(String, bool)>,
}

impl WindowApp {
    pub fn new(seed: i64) -> Self {
        let mut app = Self::from_play_app(PlayApp::new(seed));
        app.seed = seed;
        app
    }

    /// 以已构造的 `PlayApp`（单机或联机 `PlayApp::new_remote`）创建窗口应用。
    pub fn from_play_app(app: PlayApp) -> Self {
        WindowApp {
            app,
            ctx: None,
            renderer: None,
            uploaded: Vec::new(),
            cull_step: 0,
            pending_close: false,
            audio: mc_platform::audio::AudioBackend::new(),
            screen: None,
            guid: runtime_guid(),
            user_name: "Steve".to_string(),
            start: Instant::now(),
            cursor: (0.0, 0.0),
            prepare: None,
            save_dir: None,
            seed: 12345,
            no_level: false,
            worlds_root: crate::world_storage::default_worlds_root(),
            pending_world: None,
        }
    }

    /// 记录存档目录（`--world <dir>`；PORT-NET-138）。
    pub fn with_save_dir(mut self, dir: &str) -> Self {
        self.save_dir = Some(dir.to_string());
        self
    }

    /// 线程化 `setLevel` / `prepareLevel`（PORT-NET-138）：占位应用 + ProgressScreen（Building terrain）
    /// + 后台生成线程（源 `Minecraft::setLevel` 的 threadedLevelCreation 分支）。
    pub fn new_prepared(seed: i64) -> Self {
        let mut app = Self::from_play_app(PlayApp::new_placeholder());
        let (w, h) = app.mc_size();
        let mut progress = ProgressUi::new(w, h);
        progress.status_id = 1; // "Building terrain"
        progress.progress = 0;
        app.screen = Some(WindowScreen::Progress(progress));
        app.prepare = Some(LevelPrepare::start(seed, crate::play::VIEW_CHUNKS));
        app
    }

    /// 启动标题界面（源 `NinecraftApp.cpp:112`：`screenChooser.setScreen(SCREEN_STARTMENU)`）。
    ///
    /// 无世界（源 `level == NULL`）→ 只渲染 StartMenuScreen；点击 Start Game 后才线程化生成世界。
    pub fn new_title(seed: i64) -> Self {
        let mut app = Self::from_play_app(PlayApp::new_placeholder());
        app.seed = seed;
        app.no_level = true;
        let (w, h) = app.mc_size();
        let ui = StartMenuUi::new(w, h, &app.app.font);
        app.screen = Some(WindowScreen::StartMenu(ui));
        app
    }

    /// `--join`（PORT-NET-134）：从 `JoinGameScreen` 窗口 UI 启动（源 StartMenu → Join Game）。
    pub fn new_join(seed: i64, guid: u64, name: &str) -> Self {
        let mut app = Self::from_play_app(PlayApp::new(seed));
        app.guid = guid;
        app.user_name = name.to_string();
        app.open_join_game();
        app
    }

    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// 当前物理尺寸（源 `minecraft->width/height`）。
    fn mc_size(&self) -> (i32, i32) {
        match &self.renderer {
            Some(r) => (r.width as i32, r.height as i32),
            None => (
                mc_platform::window::DEFAULT_WIDTH as i32,
                mc_platform::window::DEFAULT_HEIGHT as i32,
            ),
        }
    }

    /// 源 `Minecraft::isLevelGenerated()`：窗口内仅当无屏幕且关卡已生成（单机或联机会话已同步）为真。
    fn level_generated(&self) -> bool {
        let remote_ok = !(self.app.game.remote.is_some() && !self.app.game.is_remote_synced());
        match &self.screen {
            // 源 `GameRenderer`：screen 存在时 level 是否渲染由 `screen->renderGameBehind()` 决定；
            // InBedScreen=true（世界/HUD 在背后）；ChestScreen=false（只渲染容器屏）。
            Some(screen) => screen.renders_world_behind() && remote_ok,
            None => remote_ok,
        }
    }

    /// 源 `Minecraft::update`（每帧）：游戏 tick + 活跃屏幕 tick（每游戏 tick）+ 每帧屏幕滚动状态机。
    fn frame_update(&mut self) {
        // 源 `Minecraft::tick`（Minecraft.cpp:537-545）：`if (isGeneratingLevel) return;` → 后台线程完成后
        // 结算 `_levelGenerated()`。准备期间只有 ProgressScreen（status=1 Building terrain + 进度条；PORT-NET-138）。
        if self.prepare.is_some() {
            let progress = self.prepare.as_ref().map(|p| p.progress()).unwrap_or(0);
            if let Some(WindowScreen::Progress(ui)) = &mut self.screen {
                ui.status_id = 1;
                ui.progress = progress;
            }
            let finished = self
                .prepare
                .as_mut()
                .and_then(|p| p.try_finish().map(|level| (p.seed, level)));
            if let Some((seed, level)) = finished {
                self.prepare = None;
                // 源 `_levelGenerated`（Minecraft.cpp:1337-1384）+ ProgressScreen::render 的 isLevelGenerated→setScreen(NULL)
                self.app = PlayApp::new_prepared(level, seed);
                // 源 `LevelSettings`（name + gameType）在 `selectLevel` 时传入（PORT-CLIENT-126）。
                if let Some((name, creative)) = self.pending_world.take() {
                    // 源 `Minecraft::selectLevel`（:265）`setIsCreativeMode` → `initAbilities`：
                    // 名称/模式/spawnMobs/abilities 一并落地（`Game::apply_level_settings`）。
                    self.app.game_mut().apply_level_settings(name, creative);
                }
                self.no_level = false;
                self.uploaded.clear();
                self.screen = None;
                self.app.dirty = true;
                // 源 `prepareLevel` 新世界分支（Minecraft.cpp:408-412）：`saveLevelData(); saveAll(false); saveGame();`
                if let Some(dir) = &self.save_dir {
                    let _ = self.app.game_ref().save_world(dir);
                }
            }
            return;
        }
        if self.no_level {
            // 源 `Minecraft::tick` 在 `level == NULL` 时只 tick 屏幕（不 tick 关卡/粒子）：
            // 标题/加入菜单期间不推进占位 Level（Minecraft.cpp:550-573）。
            let now_ms = self.now_ms();
            let ticks = self.app.clock.poll_ticks();
            let mut action = ScreenAction::None;
            if let Some(screen) = &mut self.screen {
                for _ in 0..ticks {
                    screen.tick(now_ms);
                }
                action = screen.frame(now_ms);
            }
            if action != ScreenAction::None {
                self.apply_screen_action(action);
            }
            return;
        }
        let before = self.app.game.tick;
        self.app.update();
        let ticks = self.app.game.tick.wrapping_sub(before) as u32;
        let now_ms = self.now_ms();
        let mut action = ScreenAction::None;
        if let Some(screen) = &mut self.screen {
            for _ in 0..ticks {
                screen.tick(now_ms);
            }
            action = screen.frame(now_ms);
        }
        if action != ScreenAction::None {
            self.apply_screen_action(action);
        }
        // 容器屏快照刷新（PORT-CLIENT-137）：源 ChestScreen 持有容器/背包指针，每帧读取最新物品。
        if let Some(WindowScreen::Container(ui)) = &mut self.screen {
            if let Some((container, inventory)) = self.app.game.container_snapshot() {
                ui.set_items(container, inventory);
            }
        }
        // 源 `LocalPlayer::startSleepInBed`（LocalPlayer.cpp:479-486）→ `setScreen(new InBedScreen())`（PORT-NET-137）。
        if self.app.game.take_in_bed_screen() && self.screen.is_none() {
            let (w, h) = self.mc_size();
            self.screen = Some(WindowScreen::InBed(InBedUi::new(w, h)));
        }
        // 容器界面请求：单机 `Tile::use`（openContainer/openFurnace/...）/ 联机 `ContainerOpenPacket`。
        if let Some(request) = self.app.game.take_container_screen() {
            let (w, h) = self.mc_size();
            self.screen = Some(WindowScreen::Container(ContainerUi::new(w, h, request)));
        }
        // 源 `handle(ContainerClosePacket*)` → `player->closeContainer()`（发回包 + setScreen(NULL)）。
        if self.app.game.take_server_container_close() {
            self.close_container_screen();
        }
        // 源 `ProgressScreen::render`（ProgressScreen.cpp:17-20）：`isLevelGenerated()` → setScreen(NULL)
        if matches!(self.screen, Some(WindowScreen::Progress(_)))
            && self.app.game.is_remote_synced()
        {
            self.screen = None;
        }
    }

    /// 源 `StartMenuScreen::buttonClicked` bJoin / `Minecraft::locateMultiplayer` + SCREEN_JOINGAME。
    fn open_join_game(&mut self) {
        let (w, h) = self.mc_size();
        let now_ms = self.now_ms();
        let ui = JoinGameUi::new(w, h, self.guid, &self.user_name, now_ms);
        self.screen = Some(WindowScreen::JoinGame(Box::new(ui)));
        self.app.dirty = true;
    }

    fn open_start_menu(&mut self) {
        let (w, h) = self.mc_size();
        let ui = StartMenuUi::new(w, h, &self.app.font);
        self.screen = Some(WindowScreen::StartMenu(ui));
        self.app.dirty = true;
    }

    /// 源 `screenChooser.setScreen(SCREEN_SELECTWORLD)`（`SelectWorldScreen.cpp:383-399`）：扫描存档并建屏。
    fn open_select_world(&mut self) {
        let (w, h) = self.mc_size();
        let mut ui = SelectWorldUi::new(w, h);
        ui.reload(crate::world_storage::list_worlds(&self.worlds_root));
        self.screen = Some(WindowScreen::SelectWorld(Box::new(ui)));
        self.app.dirty = true;
    }

    /// 源 `LocalPlayer::closeContainer`（LocalPlayer.cpp:220-227）：发 ContainerClosePacket + setScreen(NULL)。
    fn close_container_screen(&mut self) {
        let id = match &self.screen {
            Some(WindowScreen::Container(ui)) => Some(ui.request.container_id),
            _ => None,
        };
        if let Some(id) = id {
            self.app.game_mut().close_container(id as i32);
        }
        self.screen = None;
        self.app.dirty = true;
    }

    /// 执行屏幕动作（源 `buttonClicked` / `setScreen` 的副作用）。
    fn apply_screen_action(&mut self, action: ScreenAction) {
        match action {
            ScreenAction::None => {}
            ScreenAction::OpenJoinGame => self.open_join_game(),
            ScreenAction::JoinServer(server) => {
                // 源 JoinGameScreen::buttonClicked bJoin：`joinMultiplayer(selectedServer)` →
                // `bJoin.active=false; bBack.active=false; setScreen(new ProgressScreen())`。
                let joined = match self.screen.as_mut() {
                    Some(WindowScreen::JoinGame(ui)) => {
                        ui.discovery.join(&server, self.guid, &self.user_name)
                    }
                    _ => None,
                };
                if let Some(session) = joined {
                    // 复用既有运行期纹理（Renderer 的绑定组按名字建自旧 PlayApp.textures；内容相同）
                    let mut remote_app = PlayApp::new_remote(session);
                    remote_app.textures = std::mem::take(&mut self.app.textures);
                    self.app = remote_app;
                    self.no_level = false;
                    self.uploaded.clear();
                    let (w, h) = self.mc_size();
                    self.screen = Some(WindowScreen::Progress(ProgressUi::new(w, h)));
                    self.app.dirty = true;
                }
            }
            ScreenAction::BackToStartMenu => {
                // 源 `Minecraft::cancelLocateMultiplayer()` + `setScreen(SCREEN_STARTMENU)`
                if let Some(WindowScreen::JoinGame(ui)) = &mut self.screen {
                    ui.discovery.cancel();
                }
                self.open_start_menu();
            }
            ScreenAction::OpenSelectWorld => self.open_select_world(),
            ScreenAction::LoadWorld { dir } => {
                // 源 `SelectWorldScreen::tick`：`hasPickedLevel` → `selectLevel(id, name, LevelSettings::None())`
                // → `hostMultiplayer()` → ProgressScreen；`_levelGenerated` 后进入世界（已有存档直接加载）。
                match crate::play::Game::load_world(&dir) {
                    Some(game) => {
                        // 复用既有运行期纹理（Renderer 的 HUD 绑定组按名字建自旧 PlayApp.textures）。
                        let mut loaded = PlayApp::from_game(game);
                        loaded.textures = std::mem::take(&mut self.app.textures);
                        self.app = loaded;
                        self.save_dir = Some(dir);
                        self.no_level = false;
                        self.uploaded.clear();
                        self.screen = None;
                        self.app.dirty = true;
                    }
                    None => self.open_select_world(),
                }
            }
            ScreenAction::OpenCreateWorld { level_id } => {
                // 源 WIN32 分支：`setScreen(new SimpleChooseLevelScreen(getUniqueLevelName("perf")))`。
                let (w, h) = self.mc_size();
                let mut ui = ChooseModeUi::new(w, h, level_id);
                ui.setup_positions();
                self.screen = Some(WindowScreen::ChooseMode(Box::new(ui)));
                self.app.dirty = true;
            }
            ScreenAction::CreateWorld {
                level_id,
                game_type,
            } => {
                // 源 `SimpleChooseLevelScreen::buttonClicked`：`LevelSettings(getEpochTimeS(), gameType)`
                // → `selectLevel(levelId, levelId, settings)` + `hostMultiplayer()` + ProgressScreen。
                let seed = epoch_seconds();
                let dir = format!("{}/{}", self.worlds_root, level_id);
                self.save_dir = Some(dir);
                self.pending_world = Some((level_id, game_type == 2));
                self.seed = seed;
                let (w, h) = self.mc_size();
                let mut progress = ProgressUi::new(w, h);
                progress.status_id = 1; // "Building terrain"
                progress.progress = 0;
                self.screen = Some(WindowScreen::Progress(progress));
                self.prepare = Some(LevelPrepare::start(seed, crate::play::VIEW_CHUNKS));
                self.app.dirty = true;
            }
            ScreenAction::OpenDeleteWorld { dir, name } => {
                // 源 `DeleteWorldScreen`（SelectWorldScreen.cpp:491-507）：ConfirmScreen 子类。
                let (w, h) = self.mc_size();
                let ui = ConfirmUi::new(
                    w,
                    h,
                    "Are you sure you want to delete this world?",
                    &format!("'{}' will be lost forever!", name),
                    ConfirmParent::DeleteWorld { dir },
                );
                self.screen = Some(WindowScreen::Confirm(Box::new(ui)));
                self.app.dirty = true;
            }
            ScreenAction::ConfirmDeleteWorld { dir } => {
                // 源 `DeleteWorldScreen::postResult(true)`：`storageSource->deleteLevel(id)` → SCREEN_SELECTWORLD。
                crate::world_storage::delete_world(&dir);
                self.open_select_world();
            }
            ScreenAction::ReloadSelectWorld => self.open_select_world(),
            ScreenAction::CloseScreen => {
                // 源 `Screen::keyPressed(ESC)` → `setScreen(NULL)`；level == NULL → StartMenu。
                // Progress 屏（联机会话进行中）暂不处理 ESC（差异登记）。
                match self.screen {
                    Some(WindowScreen::Progress(_)) => {}
                    _ => self.open_start_menu(),
                }
            }
            ScreenAction::LeaveBed => {
                // 源 InBedScreen::buttonClicked（InBedScreen.cpp:40-45）：`player->stopSleepInBed(true,true,true)`
                // → LocalPlayer::stopSleepInBed 发 PlayerAction(STOP_SLEEPING) + `setScreen(NULL)`（PORT-NET-137）。
                self.app.game_mut().stop_sleeping(true, true, true);
                self.screen = None;
                self.app.dirty = true;
            }
            ScreenAction::CloseContainer(id) => {
                // 源 BaseContainerScreen::keyPressed(ESC)（BaseContainerScreen.h:33-38）→ `player->closeContainer()`
                self.app.game_mut().close_container(id as i32);
                self.screen = None;
                self.app.dirty = true;
            }
            ScreenAction::ContainerSlot { side, index } => {
                // 源 `ChestScreen::addItem` → `handleAddItem`（PORT-CLIENT-137）：整组搬运到另一侧。
                self.app.game_mut().container_click(side, index);
            }
            ScreenAction::CloseInGameScreen => {
                // 源 `Screen::keyPressed(ESC)` → `setScreen(NULL)`：InBedScreen 直接关屏（玩家仍睡，世界继续）
                self.screen = None;
                self.app.dirty = true;
            }
        }
    }

    /// 源 `Screen::mouseReleased` 的 `soundEngine->playUI("random.click", 1, 1)`。
    fn play_click_sound(&mut self) {
        self.app.game.play_ui_sound("random.click", 1.0, 1.0);
    }

    /// 屏幕渲染批次（源 `screen->render(xMouse, yMouse, a)`）。
    fn screen_render_batches(&self, now_ms: u64) -> Vec<HudBatch> {
        match &self.screen {
            Some(s) => s.render(&self.app.font, &self.app.textures, now_ms),
            None => Vec::new(),
        }
    }

    /// 上传/更新 GPU 区块缓冲（PORT-NET-133）：全量重建时清空重传；否则只重传 `rebuilt_chunks`，
    /// 并把 `uploaded` 重排到 `meshes` 的绘制顺序（每帧调用；PORT-CLIENT-138）。
    fn upload_meshes(&mut self) {
        let Some(ctx) = &self.ctx else {
            return;
        };
        if self.app.full_rebuild {
            self.app.full_rebuild = false;
            self.app.rebuilt_chunks.clear();
            self.uploaded.clear();
            for e in &self.app.meshes {
                // 源 `Chunk::isEmpty` 子块不绘制（PORT-NET-145）：空子块不上传 GPU 缓冲。
                if e.mesh.all_empty() {
                    continue;
                }
                let buffers = ctx.gpu.upload_chunk_mesh_at(
                    &e.mesh,
                    ((e.cx * 16) as f32, (e.cy * 16) as f32, (e.cz * 16) as f32),
                );
                self.uploaded.push((e.cx, e.cy, e.cz, buffers));
            }
            self.app.rebuilt = false;
            return;
        }
        let changed = std::mem::take(&mut self.app.rebuilt_chunks);
        for (cx, cy, cz) in changed {
            // 子块级脏标记 → 仅重传该 16³ 子块（PORT-NET-145）。
            self.uploaded
                .retain(|(x, y, z, _)| !(*x == cx && *y == cy && *z == cz));
            if let Some(e) = self
                .app
                .meshes
                .iter()
                .find(|m| m.cx == cx && m.cy == cy && m.cz == cz)
            {
                if !e.mesh.all_empty() {
                    let buffers = ctx.gpu.upload_chunk_mesh_at(
                        &e.mesh,
                        ((e.cx * 16) as f32, (e.cy * 16) as f32, (e.cz * 16) as f32),
                    );
                    self.uploaded.push((e.cx, e.cy, e.cz, buffers));
                }
            }
        }
        // 源 `LevelRenderer::renderChunks` 按 `sortedChunks` 顺序绘制（PORT-NET-140/144/145）：
        // `uploaded` 每帧重排到 `app.meshes` 的距离序，保证窗口剔除数组（按 meshes 下标）与
        // 绘制缓冲一一对应；缺失的子块在这里补上传（PORT-CLIENT-138）。
        let mut slots: Vec<Option<(i32, i32, i32, MeshBuffers)>> =
            std::mem::take(&mut self.uploaded)
                .into_iter()
                .map(Some)
                .collect();
        let mut index: HashMap<(i32, i32, i32), usize> = HashMap::with_capacity(slots.len());
        for (i, slot) in slots.iter().enumerate() {
            if let Some((x, y, z, _)) = slot {
                index.insert((*x, *y, *z), i);
            }
        }
        let mut ordered = Vec::with_capacity(self.app.meshes.len());
        for e in &self.app.meshes {
            if e.mesh.all_empty() {
                continue;
            }
            let key = (e.cx, e.cy, e.cz);
            match index.get(&key) {
                Some(&i) => ordered.push(slots[i].take().expect("uploaded key is unique")),
                None => {
                    let buffers = ctx.gpu.upload_chunk_mesh_at(
                        &e.mesh,
                        ((e.cx * 16) as f32, (e.cy * 16) as f32, (e.cz * 16) as f32),
                    );
                    ordered.push((e.cx, e.cy, e.cz, buffers));
                }
            }
        }
        self.uploaded = ordered;
        self.app.rebuilt = false;
    }

    fn render_frame(&mut self, window: &Arc<Window>) {
        // 源 `GameRenderer::render`（GameRenderer.cpp:124-151）：每帧先读鼠标增量并转头（PORT-CLIENT-138）。
        let a = self.app.clock.alpha();
        self.app.game.frame_rotation(a, self.screen.is_none());
        let now_ms = self.now_ms();
        let level_generated = self.level_generated();
        let screen_batches = self.screen_render_batches(now_ms);
        if level_generated {
            self.app.update_particle_camera();
        }
        let particle_batches = if level_generated {
            self.app.particle_batches()
        } else {
            Vec::new()
        };
        let hud_batches = if level_generated {
            let (rw, rh) = match &self.renderer {
                Some(r) => (r.width as i32, r.height as i32),
                None => return,
            };
            self.app.hud_batches(rw, rh)
        } else {
            Vec::new()
        };
        // 源 `LevelRenderer::renderEntities`（`LevelRenderer.cpp:911-963`）：地形之后画实体。
        // PORT-CLIENT-128：剔除 + 排序接在 `PlayApp::entity_batches` 内。
        let entity_aspect =
            window.inner_size().width.max(1) as f32 / window.inner_size().height.max(1) as f32;
        let entity_batches = if level_generated {
            self.app.entity_batches(entity_aspect)
        } else {
            Vec::new()
        };
        let mvp = if level_generated {
            let cam: Camera = self.app.camera();
            let aspect =
                window.inner_size().width.max(1) as f32 / window.inner_size().height.max(1) as f32;
            let proj = cam.projection(aspect);
            let view_m = cam.view();
            Some(mul(&proj, &view_m))
        } else {
            None
        };
        // 源 `LevelRenderer::cull`（PORT-NET-150/151）：`if (!empty && (!visible || ((i+cullStep)&15)==0)) chunk.cull(culler)`；
        // `i = (zz*yChunks + cy)*xChunks + xx`（源 `getLinearCoord`；xx/zz 为视距环坐标；xChunks=zChunks=2*VIEW_CHUNKS+1、yChunks=8）。
        let chunk_visible: Vec<bool> = if let Some(m) = &mvp {
            let p = self.app.game.player().mob.entity.clone();
            let pcx = mc_core::mth::floor(p.x) >> 4;
            let pcz = mc_core::mth::floor(p.z) >> 4;
            let cull_step = self.cull_step;
            for e in self.app.meshes.iter_mut() {
                if e.mesh.all_empty() {
                    continue;
                }
                let i = crate::play::section_linear_index(e.cx, e.cy, e.cz, pcx, pcz);
                if crate::play::should_cull_subchunk(e.visible, i, cull_step) {
                    e.visible = crate::play::section_visible(m, e.cx, e.cy, e.cz);
                }
            }
            self.cull_step = cull_step.wrapping_add(1);
            self.app
                .meshes
                .iter()
                .filter(|e| !e.mesh.all_empty())
                .map(|e| e.visible)
                .collect()
        } else {
            Vec::new()
        };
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

        if let Some(m) = &mvp {
            ctx.gpu.set_mvp(m, &renderer.pipeline);
        }

        let mut encoder = ctx
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mc-frame"),
            });
        {
            let clear = if level_generated {
                wgpu::Color {
                    r: 0.53,
                    g: 0.70,
                    b: 1.0,
                    a: 1.0,
                }
            } else {
                // 源 `GameRenderer::render` else 分支：`setupGuiScreen(true)` 清颜色缓冲（无世界）
                wgpu::Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                }
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mc-main-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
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
            if level_generated {
                pass.set_bind_group(0, &renderer.bind_group, &[]);
                // 三层顺序：OPAQUE → ALPHATEST → BLEND（源 GameRenderer.cpp:303-321）
                for layer in 0..3usize {
                    let pipeline = match layer {
                        1 => &renderer.pipeline.alpha_test,
                        2 => &renderer.pipeline.blend,
                        _ => &renderer.pipeline.opaque,
                    };
                    pass.set_pipeline(pipeline);
                    for (i, (_, _, _, buffers)) in self.uploaded.iter().enumerate() {
                        if !chunk_visible.get(i).copied().unwrap_or(true) {
                            continue;
                        }
                        if let Some((buf, _len)) = &buffers.layers[layer] {
                            if buffers.layer_vertices[layer] == 0 {
                                continue;
                            }
                            pass.set_vertex_buffer(0, buf.slice(..));
                            pass.draw(0..buffers.layer_vertices[layer] as u32, 0..1);
                        }
                    }
                }
                // 源 `GameRenderer.cpp:314-315`：地形之后 `renderEntities`（ALPHA_TEST 开）。
                // 实体顶点已烘焙到世界空间，直接复用同一 MVP 与深度缓冲。
                for batch in &entity_batches {
                    if batch.verts.is_empty() {
                        continue;
                    }
                    let (buf, len) = ctx.gpu.upload_vertices(&batch.verts);
                    // PORT-CLIENT-130：受伤/死亡 overlay 用 `GL_EQUAL` 深度 + 混合管线（`fs_overlay` 纯色）。
                    let pipeline = if batch.overlay {
                        &renderer.pipeline.overlay
                    } else {
                        &renderer.pipeline.alpha_test
                    };
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, renderer.world_bind_group_for(batch.texture), &[]);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..(len / 24) as u32, 0..1);
                }
            }
        }
        // 先提交 3D 主通道：MVP uniform 的写入必须排在主通道提交之后，
        // 否则正交矩阵会覆盖主通道的透视 MVP（S1 实机验收发现）。
        ctx.gpu.queue.submit(Some(encoder.finish()));

        // ---- HUD + 粒子 + 屏幕（源 GameRenderer.cpp:124-222 → Gui::render → screen->render）----
        //
        // 源按 `loadAndBindTexture` 分批：粒子 3 桶 → HUD（icons/gui/gui_blocks/font）→ 屏幕。
        // 这里同样按纹理分组，每组一次 draw call，正交 MVP 只写一次。
        let inv_gui = 1.0 / 3.0;
        let ortho = ortho_matrix(
            renderer.width as f32 * inv_gui,
            renderer.height as f32 * inv_gui,
        );
        if !particle_batches.is_empty() || !hud_batches.is_empty() || !screen_batches.is_empty() {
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
            for batch in particle_batches
                .iter()
                .chain(hud_batches.iter())
                .chain(screen_batches.iter())
            {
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
        // 屏幕在窗口创建前可能已打开（--join）：按真实物理尺寸重排（源 Minecraft::setSize）
        if let Some(screen) = &mut self.screen {
            screen.resize(size.width as i32, size.height as i32, &self.app.font);
        }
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
                if let Some(screen) = &mut self.screen {
                    screen.resize(*width as i32, *height as i32, &self.app.font);
                }
            }
            InputEvent::CloseRequested => {
                // 源离开世界/退出时的保存（ExternalFileLevelStorage；PORT-NET-138）
                if self.prepare.is_none() && self.level_generated() {
                    if let Some(dir) = &self.save_dir {
                        let _ = self.app.game_ref().save_world(dir);
                    }
                }
                self.pending_close = true;
            }
            InputEvent::Redraw => {
                self.frame_update();
            }
            InputEvent::CursorMoved { x, y } => {
                self.cursor = (*x, *y);
                if let Some(screen) = &mut self.screen {
                    screen.mouse_moved(*x, *y);
                }
            }
            InputEvent::MouseButton { button, pressed } => {
                if self.screen.is_some() {
                    // 源 `Screen::updateEvents`：屏幕覆盖时游戏不接收鼠标事件（`screenCovering`）
                    if *button == 0 {
                        let (id, action) =
                            { self.screen.as_mut().expect("screen").mouse_button(*pressed) };
                        if id.is_some() {
                            self.play_click_sound();
                        }
                        if action != ScreenAction::None {
                            self.apply_screen_action(action);
                        }
                    }
                } else {
                    // 输入只改玩家/选择状态，不改变世界几何：不再置 `dirty`（PORT-CLIENT-138）。
                    self.app.game.handle_input(&event);
                }
            }
            InputEvent::Key { key, pressed } => {
                if self.screen.is_some() {
                    if *pressed {
                        let action = self.screen.as_mut().and_then(|s| s.key_pressed(*key));
                        if let Some(action) = action {
                            self.apply_screen_action(action);
                        }
                    }
                } else {
                    self.app.game.handle_input(&event);
                }
            }
            _ => {
                if self.screen.is_none() {
                    self.app.game.handle_input(&event);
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
        if self.app.meshes.is_empty() && self.screen.is_none() {
            self.frame_update();
        }
        // 每帧把 uploaded 重排到 meshes 距离序，并补传新进入视距/重建过的子块
        // （源 LevelRenderer 的 sortedChunks 顺序；PORT-CLIENT-138）。
        self.upload_meshes();
        self.render_frame(window);
    }

    /// 源 `Minecraft::grabMouse` / `releaseMouse`：屏幕覆盖时显示光标并释放抓取。
    fn wants_cursor_visible(&self) -> bool {
        self.screen.is_some()
    }

    fn wants_cursor_grab(&self) -> bool {
        self.screen.is_none()
    }
}

/// 源 `getEpochTimeS()`（`platform/time.h`）：Unix 秒。
fn epoch_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 程序入口（联机窗口模式，PORT-NET-121/122）：`mcpe-rs --connect <host:port> [--name NAME] [--guid N]`。
/// 复用 `PlayApp`/`WindowApp` 的 HUD/粒子/音效/输入/渲染（源 `Minecraft` 主循环）。
/// 源点击 Join 后显示 `ProgressScreen`，StartGame → `isLevelGenerated()` → setScreen(NULL)（PORT-NET-134）。
pub fn run_session(session: MultiplayerSession) -> Result<(), winit::error::EventLoopError> {
    let mut app = WindowApp::from_play_app(PlayApp::new_remote(session));
    let (w, h) = app.mc_size();
    app.screen = Some(WindowScreen::Progress(ProgressUi::new(w, h)));
    mc_platform::window::WindowRunner::new(app).run()
}

/// 程序入口（源 NinecraftApp 的屏幕入口；PORT-NET-134）：`mcpe-rs --join [--name NAME] [--guid N]`。
/// 窗口从 `JoinGameScreen` 启动（源 StartMenuScreen 的 Join Game 按钮后状态）。
pub fn run_join(
    seed: Option<i64>,
    guid: u64,
    name: &str,
) -> Result<(), winit::error::EventLoopError> {
    let app = WindowApp::new_join(seed.unwrap_or(12345), guid, name);
    mc_platform::window::WindowRunner::new(app).run()
}

/// 程序入口（源 `Minecraft::selectLevel`；`--world <dir>`；PORT-NET-138）：
/// 已有存档 → 读取（level.dat/chunks.dat/loadedPlayerTag）；否则后台线程准备新世界并在完成后保存。
pub fn run_world(dir: &str, seed: Option<i64>) -> Result<(), winit::error::EventLoopError> {
    let app = match crate::play::Game::load_world(dir) {
        Some(game) => {
            let mut app = WindowApp::from_play_app(PlayApp::from_game(game));
            app.save_dir = Some(dir.to_string());
            app
        }
        None => WindowApp::new_prepared(seed.unwrap_or(12345)).with_save_dir(dir),
    };
    mc_platform::window::WindowRunner::new(app).run()
}

/// 程序入口（源 main.cpp / `Minecraft::selectLevel` → 线程化 `setLevel`）。PORT-NET-138：
/// 先显示 ProgressScreen（Building terrain + 进度），后台 `prepareLevel` 线程生成世界。
pub fn run(seed: Option<i64>) -> Result<(), winit::error::EventLoopError> {
    // 源 `NinecraftApp` 构造末尾 `screenChooser.setScreen(SCREEN_STARTMENU)`（NinecraftApp.cpp:112）：
    // 启动先进入标题界面，而不是直接生成世界。
    let app = WindowApp::new_title(seed.unwrap_or(12345));
    mc_platform::window::WindowRunner::new(app).run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_opens_title_screen_without_level() {
        let app = WindowApp::new_title(7);
        assert!(matches!(app.screen, Some(WindowScreen::StartMenu(_))));
        assert!(app.prepare.is_none());
        assert!(app.no_level);
        assert_eq!(app.seed, 7);
    }

    #[test]
    fn start_game_opens_select_world_then_create_prepares() {
        let mut app = WindowApp::new_title(7);
        // 源 StartMenuScreen bHost → `screenChooser.setScreen(SCREEN_SELECTWORLD)`（PORT-CLIENT-126）。
        app.apply_screen_action(ScreenAction::OpenSelectWorld);
        assert!(
            matches!(app.screen, Some(WindowScreen::SelectWorld(_))),
            "Start Game 应进入选世界屏"
        );
        assert!(app.prepare.is_none());
        // Create new → SimpleChooseLevelScreen（WIN32 分支）。
        app.apply_screen_action(ScreenAction::OpenCreateWorld {
            level_id: "perf".to_string(),
        });
        assert!(matches!(app.screen, Some(WindowScreen::ChooseMode(_))));
        // Creative → LevelSettings(epoch, Creative) + 后台 prepareLevel。
        app.apply_screen_action(ScreenAction::CreateWorld {
            level_id: "perf".to_string(),
            game_type: 2,
        });
        match &app.screen {
            Some(WindowScreen::Progress(ui)) => {
                assert_eq!(ui.status_id, 1);
                assert_eq!(ui.progress, 0);
            }
            _ => panic!("新建世界后应进入 Building terrain 准备屏"),
        }
        assert!(app.prepare.is_some());
        assert_eq!(
            app.save_dir.as_deref().map(|s| s.ends_with("/perf")),
            Some(true)
        );
        assert_eq!(app.pending_world, Some(("perf".to_string(), true)));
    }

    #[test]
    fn create_world_survival_records_mode() {
        let mut app = WindowApp::new_title(7);
        app.apply_screen_action(ScreenAction::OpenSelectWorld);
        app.apply_screen_action(ScreenAction::OpenCreateWorld {
            level_id: "perf".to_string(),
        });
        // Survival(2) → `LevelSettings(epoch, GameType::Survival)`。
        app.apply_screen_action(ScreenAction::CreateWorld {
            level_id: "perf".to_string(),
            game_type: 1,
        });
        assert!(matches!(app.screen, Some(WindowScreen::Progress(_))));
        assert!(app.prepare.is_some());
        assert_eq!(app.pending_world, Some(("perf".to_string(), false)));
        assert!(app
            .save_dir
            .as_deref()
            .is_some_and(|s| s.ends_with("/perf")));
    }

    #[test]
    fn section_vertices_translate_to_world_coordinates() {
        use mc_render::tesselator::Vertex;
        let local = Vertex {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            u: 0.25,
            v: 0.75,
            color: 0xff00_0000,
        };
        let world = mc_render::gpu::translate_vertices(&[local], (16.0, 64.0, 32.0));
        assert_eq!((world[0].x, world[0].y, world[0].z), (17.0, 66.0, 35.0));
        assert_eq!((world[0].u, world[0].v), (0.25, 0.75));
        assert_eq!(world[0].color, 0xff00_0000);
    }

    #[test]
    fn title_screen_texture_is_packaged_non_empty() {
        let textures = crate::textures::Textures::load_default();
        let title = textures
            .get(crate::textures::name::TITLE)
            .expect("title texture");
        assert!(
            title.rgba.iter().any(|&b| b != 0),
            "标题纹理不应为全透明（build.rs 需复制 gui/title.png）"
        );
    }

    #[test]
    fn surface_format_prefers_non_srgb() {
        use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb};
        // sRGB 交换链会把 sRGB 字节值二次编码 → 画面偏白；必须优先非 sRGB。
        assert_eq!(
            choose_surface_format(&[Bgra8UnormSrgb, Bgra8Unorm]),
            Bgra8Unorm
        );
        assert_eq!(
            choose_surface_format(&[Rgba8UnormSrgb, Rgba8Unorm]),
            Rgba8Unorm
        );
        // 只有 sRGB 格式时回退到首个格式。
        assert_eq!(
            choose_surface_format(&[Bgra8UnormSrgb, Rgba8UnormSrgb]),
            Bgra8UnormSrgb
        );
    }
}
