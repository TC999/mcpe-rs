//! 单人客户端世界生成入口（源 `world/level/levelgen/RandomLevelSource.cpp`）。
//!
//! PORT-NET-104：实现已下沉到 `mc_world::worldgen`（客户端与服务端 dedicated 共用），
//! 本模块只做 re-export，公共 API 不变。

pub use mc_world::worldgen::{generate_chunks, generate_chunks_with_progress, surface_y};
