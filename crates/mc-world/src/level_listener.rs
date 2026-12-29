//! 源 `world/level/LevelListener.h` 的多播监听接口（PORT-NET-139）。
//!
//! C++ `Level::_listeners` 为 `std::vector<LevelListener*>`，事件方法遍历逐个调用。
//! Rust 用 `Level::listeners: Vec<Box<dyn LevelListener + Send>>` 等价：
//! - 事件参数中的 `Entity*`/`TileEntity*`/`Player*` 以实体 id / 坐标代替指针（Rust 实体分表存储）；
//! - `+ Send` 保持 `Level` 可跨线程（PORT-NET-138 线程化世界准备把 Level 交回主线程）；
//! - 客户端渲染路径既有的队列（`client_tile_changes`/`pending_tile_changes`/`pending_tile_events`）保留不变，
//!   本注册表提供源语义的多播通知（监听者按注册顺序收到事件）。

/// 源 `LevelListener`（LevelListener.h:12-48）。
pub trait LevelListener: Send {
    /// 源 `setTilesDirty(int x0, int y0, int z0, int x1, int y1, int z1)`。
    fn set_tiles_dirty(&mut self, _x0: i32, _y0: i32, _z0: i32, _x1: i32, _y1: i32, _z1: i32) {}
    /// 源 `tileChanged(int x, int y, int z)`。
    fn tile_changed(&mut self, _x: i32, _y: i32, _z: i32) {}
    /// 源 `tileBrightnessChanged`：默认转调 `tileChanged`（LevelListener.h:16）。
    fn tile_brightness_changed(&mut self, x: i32, y: i32, z: i32) {
        self.tile_changed(x, y, z);
    }
    /// 源 `skyColorChanged()`。
    fn sky_color_changed(&mut self) {}
    /// 源 `allChanged()`。
    fn all_changed(&mut self) {}
    /// 源 `takePicture(TripodCamera*, Entity*)`（相机/实体以 id 表达）。
    fn take_picture(&mut self, _camera_id: i32, _entity_id: i32) {}
    /// 源 `addParticle(const std::string& name, x,y,z, xa,ya,za, data)`。
    #[allow(clippy::too_many_arguments)]
    fn add_particle(
        &mut self,
        _name: &str,
        _x: f32,
        _y: f32,
        _z: f32,
        _xa: f32,
        _ya: f32,
        _za: f32,
        _data: i32,
    ) {
    }
    /// 源 `playSound(const std::string& name, x,y,z, volume, pitch)`。
    fn play_sound(&mut self, _name: &str, _x: f32, _y: f32, _z: f32, _volume: f32, _pitch: f32) {}
    /// 源 `playMusic(name, x, y, z, songOffset)`。
    fn play_music(&mut self, _name: &str, _x: f32, _y: f32, _z: f32, _song_offset: f32) {}
    /// 源 `playStreamingMusic(name, x, y, z)`。
    fn play_streaming_music(&mut self, _name: &str, _x: i32, _y: i32, _z: i32) {}
    /// 源 `entityAdded(Entity*)`（以 entityId 表达）。
    fn entity_added(&mut self, _entity_id: i32) {}
    /// 源 `entityRemoved(Entity*)`（以 entityId 表达）。
    fn entity_removed(&mut self, _entity_id: i32) {}
    /// 源 `levelEvent(Player* source, int type, x,y,z, data)`（source 以 entityId 表达）。
    fn level_event(
        &mut self,
        _source_id: Option<i32>,
        _type_: i32,
        _x: i32,
        _y: i32,
        _z: i32,
        _data: i32,
    ) {
    }
    /// 源 `tileEvent(x, y, z, b0, b1)`。
    fn tile_event(&mut self, _x: i32, _y: i32, _z: i32, _b0: i32, _b1: i32) {}
    /// 源 `tileEntityChanged(x, y, z, TileEntity*)`（TileEntity 以坐标表达）。
    fn tile_entity_changed(&mut self, _x: i32, _y: i32, _z: i32) {}
}
