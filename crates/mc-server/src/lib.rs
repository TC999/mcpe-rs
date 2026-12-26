//! dedicated server：ServerLevel / ServerPlayer / 命令行入口（无渲染）。
//! 对应源 `cpp/handheld/src/server` 与 `main_dedicated.cpp`。
//!
//! PORT-NET-103（ADR-002 阶段 4a）：`net_server` 提供可周期驱动的网络主循环 `NetServer`；
//! 世界生成 / ServerPlayer 生命周期在阶段 4b，客户端联机接入在阶段 4c。

pub mod net_server;
