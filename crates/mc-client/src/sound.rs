//! 音效引擎（源 client/sound/SoundEngine.cpp + SoundRepository.h）。
//!
//! # 范围
//!
//! 源的音频后端是平台相关的（Windows 走 `SoundSystem`，iOS 走 OpenAL，
//! Android 走 OpenSL）。这里移植**可验证的部分**：
//!
//! 1. 名字 → 音效文件列表的仓库（源 `SoundRepository`），
//! 2. 播放条件与音量衰减（源 `SoundEngine::play/playUI/_getVolumeMult`），
//! 3. 每帧的听者位置更新（源 `SoundEngine::update`）。
//!
//! 实际发声由平台后端完成（`mc_platform::audio::AudioBackend`，kira + AAC/M4A
//! 解码，见 ADR-006 / PORT-PLAT-001）；本模块只输出「要播哪个文件、多大声、
//! 什么音调」的指令，因此可以逐位对拍。
//!
//! # 与源的关键差异
//!
//! - 源 `SoundRepository::get` 用 `Mth::random(size)` 随机挑一个变体；这里把
//!   `Random` 显式注入（差异登记 D-7）。
//! - 源音效文件是 AAC（`assets/sound/aac/**/*.m4a`），解码在平台层。

use mc_core::random::Random;

/// 源 `SoundEngine::SOUND_DISTANCE`（SoundEngine.h:22）。
pub const SOUND_DISTANCE: f32 = 16.0;

/// 一个音效变体（源 `SoundDesc`）：名字 + 资源路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundDesc {
    /// 源 `SoundDesc::name`（如 `step.grass`）。
    pub name: String,
    /// 资源相对路径（如 `sound/aac/step/grass1.m4a`）。
    pub path: String,
}

/// 源 `SoundRepository`（SoundRepository.h:10-57）。
#[derive(Debug, Clone, Default)]
pub struct SoundRepository {
    map: Vec<(String, Vec<SoundDesc>)>,
}

impl SoundRepository {
    pub fn new() -> Self {
        SoundRepository { map: Vec::new() }
    }

    /// 源 `add`（:37-53）：同名的多个文件进入同一列表。
    pub fn add(&mut self, name: &str, path: &str) {
        let desc = SoundDesc {
            name: name.to_string(),
            path: path.to_string(),
        };
        match self.map.iter_mut().find(|(k, _)| k == name) {
            Some((_, list)) => list.push(desc),
            None => self.map.push((name.to_string(), vec![desc])),
        }
    }

    /// 源 `get`（:27-35）：随机取一个变体；缺失返回 None（源打日志后返回 false）。
    pub fn get(&self, name: &str, random: &mut Random) -> Option<SoundDesc> {
        let list = self.map.iter().find(|(k, _)| k == name).map(|(_, l)| l)?;
        if list.is_empty() {
            return None;
        }
        // 源 Mth::random(size) → _rand.nextInt(size)
        let idx = random.next_int_bounded(list.len() as i32) as usize;
        Some(list[idx].clone())
    }

    /// 已注册的音效名数量。
    pub fn name_count(&self) -> usize {
        self.map.len()
    }

    /// 某名字下的变体数。
    pub fn variants(&self, name: &str) -> usize {
        self.map
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, l)| l.len())
            .unwrap_or(0)
    }

    /// 按源 `SoundEngine::init` 的顺序注册全部音效（SoundEngine.cpp:34-144）。
    ///
    /// 源只注册 `#if !defined(PRE_ANDROID23) && !defined(__APPLE__) && !defined(RPI)`
    /// 的桌面分支；Windows 走这条路径。
    pub fn load_default() -> Self {
        let mut r = SoundRepository::new();
        for (name, files) in DEFAULT_SOUNDS {
            for f in *files {
                r.add(name, &format!("sound/aac/{f}.m4a"));
            }
        }
        r
    }
}

/// 源 `SoundEngine::init` 的音效表（名字 → 变体文件名，不含扩展名）。
pub static DEFAULT_SOUNDS: &[(&str, &[&str])] = &[
    (
        "step.cloth",
        &["step/cloth1", "step/cloth2", "step/cloth3", "step/cloth4"],
    ),
    (
        "step.grass",
        &["step/grass1", "step/grass2", "step/grass3", "step/grass4"],
    ),
    (
        "step.gravel",
        &[
            "step/gravel1",
            "step/gravel2",
            "step/gravel3",
            "step/gravel4",
        ],
    ),
    (
        "step.sand",
        &["step/sand1", "step/sand2", "step/sand3", "step/sand4"],
    ),
    (
        "step.stone",
        &["step/stone1", "step/stone2", "step/stone3", "step/stone4"],
    ),
    (
        "step.wood",
        &["step/wood1", "step/wood2", "step/wood3", "step/wood4"],
    ),
    ("random.splash", &["random/splash"]),
    ("random.explode", &["random/explode"]),
    ("random.click", &["random/click"]),
    ("random.door_open", &["random/door_open"]),
    ("random.door_close", &["random/door_close"]),
    ("random.pop", &["random/pop"]),
    ("random.pop2", &["random/pop2"]),
    ("random.hurt", &["random/hurt"]),
    (
        "random.glass",
        &["random/glass1", "random/glass2", "random/glass3"],
    ),
    ("mob.sheep", &["mob/sheep1", "mob/sheep2", "mob/sheep3"]),
    ("mob.pig", &["mob/pig1", "mob/pig2", "mob/pig3"]),
    ("mob.pigdeath", &["mob/pigdeath"]),
    ("mob.cow", &["mob/cow1", "mob/cow2", "mob/cow3", "mob/cow4"]),
    (
        "mob.cowhurt",
        &["mob/cowhurt1", "mob/cowhurt2", "mob/cowhurt3"],
    ),
    ("mob.chicken", &["mob/chicken2", "mob/chicken3"]),
    ("mob.chickenhurt", &["mob/chickenhurt1", "mob/chickenhurt2"]),
    ("mob.zombie", &["mob/zombie1", "mob/zombie2", "mob/zombie3"]),
    ("mob.zombiedeath", &["mob/zombiedeath"]),
    ("mob.zombiehurt", &["mob/zombiehurt1", "mob/zombiehurt2"]),
    (
        "mob.skeleton",
        &["mob/skeleton1", "mob/skeleton2", "mob/skeleton3"],
    ),
    (
        "mob.skeletonhurt",
        &[
            "mob/skeletonhurt1",
            "mob/skeletonhurt2",
            "mob/skeletonhurt3",
            "mob/skeletonhurt4",
        ],
    ),
    (
        "mob.spider",
        &["mob/spider1", "mob/spider2", "mob/spider3", "mob/spider4"],
    ),
    ("mob.spiderdeath", &["mob/spiderdeath"]),
    (
        "mob.zombiepig.zpig",
        &["mob/zpig1", "mob/zpig2", "mob/zpig3", "mob/zpig4"],
    ),
    (
        "mob.zombiepig.zpigangry",
        &[
            "mob/zpigangry1",
            "mob/zpigangry2",
            "mob/zpigangry3",
            "mob/zpigangry4",
        ],
    ),
    ("mob.zombiepig.zpigdeath", &["mob/zpigdeath"]),
    (
        "mob.zombiepig.zpighurt",
        &["mob/zpighurt1", "mob/zpighurt2"],
    ),
    ("damage.fallbig", &["damage/fallbig1", "damage/fallbig2"]),
    ("damage.fallsmall", &["damage/fallsmall"]),
    ("random.bow", &["random/bow"]),
    (
        "random.bowhit",
        &[
            "random/bowhit1",
            "random/bowhit2",
            "random/bowhit3",
            "random/bowhit4",
        ],
    ),
    (
        "mob.creeper",
        &[
            "mob/creeper1",
            "mob/creeper2",
            "mob/creeper3",
            "mob/creeper4",
        ],
    ),
    ("mob.creeperdeath", &["mob/creeperdeath"]),
    ("random.eat", &["random/eat1", "random/eat2", "random/eat3"]),
    ("random.fuse", &["random/fuse"]),
];

/// 源 `SoundEngine`（SoundEngine.h:20-66）。
#[derive(Debug, Clone)]
pub struct SoundEngine {
    pub sounds: SoundRepository,
    /// 源 `options->sound`（0 = 静音）。
    pub sound_option: i32,
    /// 源 `_x/_y/_z`（听者插值位置）。
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// 源 `_yRot`。
    pub y_rot: f32,
    /// 源 `_invMaxDistance` = 1/maxDistance。
    pub inv_max_distance: f32,
    /// 源 `SoundEngine::random`。
    pub random: Random,
}

impl SoundEngine {
    /// 源构造（SoundEngine.cpp:7-17）：`_invMaxDistance = 1/maxDistance`。
    pub fn new(max_distance: f32) -> Self {
        SoundEngine {
            sounds: SoundRepository::new(),
            sound_option: 1,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            y_rot: 0.0,
            inv_max_distance: 1.0 / max_distance,
            random: Random::new(0),
        }
    }

    /// 源 `SoundEngine::init`（:24-147）：注册全部音效。
    pub fn init(&mut self) {
        self.sounds = SoundRepository::load_default();
    }

    /// 源 `SoundEngine::update`（:166-178）：更新听者位置与朝向。
    pub fn update(&mut self, x: f32, y: f32, z: f32, y_rot: f32) {
        if self.sound_option == 0 {
            return;
        }
        self.x = x;
        self.y = y;
        self.z = z;
        self.y_rot = y_rot;
    }

    /// 源 `SoundEngine::_getVolumeMult`（:180-188）：`clamp(1.1 - dist*inv, -1, 1)`。
    pub fn volume_mult(&self, x: f32, y: f32, z: f32) -> f32 {
        let dx = x - self.x;
        let dy = y - self.y;
        let dz = z - self.z;
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        let out = 1.1 - dist * self.inv_max_distance;
        out.clamp(-1.0, 1.0)
    }

    /// 源 `SoundEngine::play`（:230-242，桌面分支）。
    ///
    /// 返回 `(音效, 音量, 音调)`；不满足播放条件时返回 None。
    pub fn play(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        z: f32,
        volume: f32,
        pitch: f32,
    ) -> Option<(SoundDesc, f32, f32)> {
        let volume = volume * self.sound_option as f32;
        if volume <= 0.0 {
            return None;
        }
        let volume = (volume * self.volume_mult(x, y, z)).clamp(0.0, 1.0);
        if self.sound_option == 0 || volume <= 0.0 {
            return None;
        }
        let sound = self.sounds.get(name, &mut self.random)?;
        Some((sound, volume, pitch))
    }

    /// 源 `SoundEngine::playUI`（:243-253，桌面分支）。
    pub fn play_ui(
        &mut self,
        name: &str,
        volume: f32,
        pitch: f32,
    ) -> Option<(SoundDesc, f32, f32)> {
        let volume = volume * self.sound_option as f32;
        if volume <= 0.0 {
            return None;
        }
        let volume = volume.clamp(0.0, 1.0);
        if self.sound_option == 0 || volume <= 0.0 {
            return None;
        }
        let sound = self.sounds.get(name, &mut self.random)?;
        Some((sound, volume, pitch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_mult_falls_off_with_distance() {
        let mut e = SoundEngine::new(SOUND_DISTANCE);
        e.sound_option = 1;
        e.x = 0.0;
        e.y = 0.0;
        e.z = 0.0;
        // 距离 0 → 1.1 夹到 1.0
        assert_eq!(e.volume_mult(0.0, 0.0, 0.0), 1.0);
        // 距离 16 → 1.1 - 1 = 0.1
        assert!((e.volume_mult(16.0, 0.0, 0.0) - 0.1).abs() < 1e-6);
        // 距离 32 → 1.1 - 2 = -0.9
        assert!((e.volume_mult(32.0, 0.0, 0.0) + 0.9).abs() < 1e-6);
    }

    #[test]
    fn play_returns_none_when_muted() {
        let mut e = SoundEngine::new(SOUND_DISTANCE);
        e.init();
        e.sound_option = 0;
        assert!(e.play("random.click", 0.0, 0.0, 0.0, 1.0, 1.0).is_none());
    }

    #[test]
    fn play_returns_none_for_unknown_sound() {
        let mut e = SoundEngine::new(SOUND_DISTANCE);
        e.init();
        assert!(e.play("no.such.sound", 0.0, 0.0, 0.0, 1.0, 1.0).is_none());
    }

    #[test]
    fn repository_registers_all_source_names() {
        let r = SoundRepository::load_default();
        assert_eq!(r.name_count(), DEFAULT_SOUNDS.len());
        assert_eq!(r.variants("step.grass"), 4);
        assert_eq!(r.variants("random.click"), 1);
        assert_eq!(r.variants("mob.skeletonhurt"), 4);
    }

    #[test]
    fn play_ui_ignores_listener_distance() {
        let mut e = SoundEngine::new(SOUND_DISTANCE);
        e.init();
        e.x = 1000.0;
        e.y = 1000.0;
        e.z = 1000.0;
        let r = e.play_ui("random.click", 1.0, 1.0);
        assert!(r.is_some(), "playUI 不做距离衰减");
        assert_eq!(r.unwrap().1, 1.0);
    }
}
