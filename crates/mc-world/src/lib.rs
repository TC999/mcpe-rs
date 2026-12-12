//! 世界层：Level / Chunk / Tile / Entity / levelgen / 物理 / 物品容器。
//! 对应源 `cpp/handheld/src/world`。

pub mod biome;
pub mod biome_source;
pub mod chunk;
pub mod collision;
pub mod data_layer;
pub mod entity;
pub mod entity_move;
pub mod feature;
pub mod filling_container;
pub mod game_mode;
pub mod hit_result;
pub mod inventory;
pub mod item_instance;
pub mod item_table;
pub mod level_data;
pub mod level_source;
pub mod material;
pub mod pathfinder;
pub mod phys;
pub mod recipes;
pub mod recipes_table;
pub mod storage;
pub mod synth;
pub mod tile_entity;
pub mod tile_table;
