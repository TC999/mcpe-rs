//! PORT-NET-139：LevelListener 多播注册表测试（源 Level::_listeners 事件广播）。

use std::sync::{Arc, Mutex};

use mc_core::random::Random;
use mc_world::entity::mob::NoMobLevel;
use mc_world::level::Level;
use mc_world::level_listener::LevelListener;

struct Recorder {
    name: &'static str,
    log: Arc<Mutex<Vec<String>>>,
}

impl Recorder {
    fn push(&mut self, s: String) {
        self.log
            .lock()
            .unwrap()
            .push(format!("{}:{}", self.name, s));
    }
}

impl LevelListener for Recorder {
    fn set_tiles_dirty(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        self.push(format!("set_tiles_dirty {x0},{y0},{z0}..{x1},{y1},{z1}"));
    }
    fn tile_changed(&mut self, x: i32, y: i32, z: i32) {
        self.push(format!("tile_changed {x},{y},{z}"));
    }
    fn sky_color_changed(&mut self) {
        self.push("sky_color_changed".to_string());
    }
    #[allow(clippy::too_many_arguments)]
    fn add_particle(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        data: i32,
    ) {
        self.push(format!("particle {name} {x},{y},{z} {xa},{ya},{za} {data}"));
    }
    fn play_sound(&mut self, name: &str, x: f32, y: f32, z: f32, volume: f32, pitch: f32) {
        self.push(format!("sound {name} {x},{y},{z} {volume},{pitch}"));
    }
    fn entity_added(&mut self, entity_id: i32) {
        self.push(format!("entity_added {entity_id}"));
    }
    fn entity_removed(&mut self, entity_id: i32) {
        self.push(format!("entity_removed {entity_id}"));
    }
    fn level_event(
        &mut self,
        source_id: Option<i32>,
        type_: i32,
        x: i32,
        y: i32,
        z: i32,
        data: i32,
    ) {
        self.push(format!(
            "level_event {source_id:?} {type_} {x},{y},{z} {data}"
        ));
    }
    fn tile_event(&mut self, x: i32, y: i32, z: i32, b0: i32, b1: i32) {
        self.push(format!("tile_event {x},{y},{z} {b0},{b1}"));
    }
    fn tile_entity_changed(&mut self, x: i32, y: i32, z: i32) {
        self.push(format!("tile_entity_changed {x},{y},{z}"));
    }
}

fn registered() -> (Level, Arc<Mutex<Vec<String>>>) {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let log = Arc::new(Mutex::new(Vec::new()));
    for name in ["A", "B"] {
        level.add_listener(Box::new(Recorder {
            name,
            log: log.clone(),
        }));
    }
    (level, log)
}

fn drain(log: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    std::mem::take(&mut *log.lock().unwrap())
}

#[test]
fn tile_events_multicast_in_registration_order() {
    let (mut level, log) = registered();
    // set_tile：`Level::tileUpdated` → 监听者 `tileChanged`（tile_updated_neighbors 之后无关）
    assert!(level.set_tile(4, 64, 4, 1));
    assert_eq!(
        drain(&log),
        vec!["A:tile_changed 4,64,4", "B:tile_changed 4,64,4"]
    );
    // set_data：源 `Level::setData`（Level.cpp:607-622）→ tileUpdated → 监听者
    assert!(level.set_data(4, 64, 4, 3));
    let got = drain(&log);
    assert!(got.contains(&"A:tile_changed 4,64,4".to_string()));
    assert!(got.contains(&"B:tile_changed 4,64,4".to_string()));
    // set_tile_and_data → tileUpdated
    assert!(level.set_tile_and_data(5, 64, 5, 2, 1));
    assert_eq!(
        drain(&log),
        vec!["A:tile_changed 5,64,5", "B:tile_changed 5,64,5"]
    );
    // set_tiles_dirty / set_tile_dirty / light_column_changed（y0>y1 交换）
    level.set_tiles_dirty(1, 2, 3, 4, 5, 6);
    level.set_tile_dirty(7, 8, 9);
    level.light_column_changed(2, 9, 70, 60);
    assert_eq!(
        drain(&log),
        vec![
            "A:set_tiles_dirty 1,2,3..4,5,6",
            "B:set_tiles_dirty 1,2,3..4,5,6",
            "A:set_tiles_dirty 7,8,9..7,8,9",
            "B:set_tiles_dirty 7,8,9..7,8,9",
            "A:set_tiles_dirty 2,60,9..2,70,9",
            "B:set_tiles_dirty 2,60,9..2,70,9",
        ]
    );
    // destroy：listener remove
    let removed = level.remove_listener(0);
    assert!(removed.is_some());
    assert_eq!(level.listener_count(), 1);
    assert!(level.set_tile(6, 64, 6, 1));
    assert_eq!(drain(&log), vec!["B:tile_changed 6,64,6"]);
}

#[test]
fn sound_particle_level_event_and_tile_event_multicast() {
    let (mut level, log) = registered();
    level.play_sound("random.pop", 1.0, 2.0, 3.0, 0.5, 1.2);
    level.add_particle("smoke", 1.0, 2.0, 3.0, 0.1, 0.2, 0.3, 7);
    level.level_event(Some(42), 2001, 10, 20, 30, 1);
    level.tile_event(4, 64, 4, 1, 2);
    level.tile_entity_changed(4, 64, 4);
    assert_eq!(
        drain(&log),
        vec![
            "A:sound random.pop 1,2,3 0.5,1.2",
            "B:sound random.pop 1,2,3 0.5,1.2",
            "A:particle smoke 1,2,3 0.1,0.2,0.3 7",
            "B:particle smoke 1,2,3 0.1,0.2,0.3 7",
            "A:level_event Some(42) 2001 10,20,30 1",
            "B:level_event Some(42) 2001 10,20,30 1",
            "A:tile_event 4,64,4 1,2",
            "B:tile_event 4,64,4 1,2",
            "A:tile_entity_changed 4,64,4",
            "B:tile_entity_changed 4,64,4",
        ]
    );
    // 源 `Level::setData` 的 `tileBrightnessChanged` 默认转调 `tileChanged`（LevelListener.h:16）
    level.listeners[0].tile_brightness_changed(9, 9, 9);
    assert_eq!(drain(&log), vec!["A:tile_changed 9,9,9"]);
}

#[test]
fn entity_added_and_removed_multicast() {
    let (mut level, log) = registered();
    let mut random = Random::new(1);
    let idx = level.spawn_item(4.5, 64.0, 4.5, 1, 1, 0, &mut random);
    let id = level.item_entities[idx].entity.entity_id;
    assert_eq!(
        drain(&log),
        vec![
            format!("A:entity_added {id}"),
            format!("B:entity_added {id}")
        ]
    );
    // 源 `Level::tickEntities` 清理 removed 实体时 entityRemoved（Level.cpp:1367-1375）
    assert!(level.remove_entity(id));
    assert!(
        drain(&log).is_empty(),
        "removeEntity 本身不广播 entityRemoved"
    );
    level.tick_entities(&mut random, &mut NoMobLevel);
    assert_eq!(
        drain(&log),
        vec![
            format!("A:entity_removed {id}"),
            format!("B:entity_removed {id}")
        ]
    );
}

#[test]
fn sky_color_changed_on_darken_change() {
    let (mut level, log) = registered();
    level.time = 18000; // 夜晚
    level.update_sky_darken();
    let got = drain(&log);
    assert_eq!(got, vec!["A:sky_color_changed", "B:sky_color_changed"]);
}
