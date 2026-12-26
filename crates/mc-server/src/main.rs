//! dedicated server 入口（对应源 `cpp/handheld/src/main_dedicated.cpp`）。
//!
//! M0 阶段仅验证「无渲染构建」链路：本 crate 不依赖 mc-render（02 §1.3）。
//! PORT-NET-103（ADR-002 阶段 4a）：`server` feature 下以 `--port/--name/--ticks/--creative`
//! 启动 `NetServer` 网络主循环（5ms 轮询；`--ticks 0` = 无限运行）。
//! PORT-NET-104（阶段 4b-1）：`--seed <i64>` 指定世界 seed（源 `getEpochTimeS()`，headless 默认 0），
//! `--survival` 覆盖 dedicated 默认的 creative 游戏模式；启动即生成 16×16 世界与初始出生点。

use std::process::ExitCode;
use std::time::{Duration, Instant};

use mc_server::net_server::{NetServer, NetServerConfig};

/// 主循环轮询间隔（源主循环按帧驱动；headless 以 5ms 睡眠降低 CPU）。
const TICK_INTERVAL: Duration = Duration::from_millis(5);

fn next_value<'a>(args: &'a [String], index: &mut usize) -> Option<&'a str> {
    *index += 1;
    args.get(*index).map(String::as_str)
}

fn main() -> ExitCode {
    if mc_core::consts::STORAGE_VERSION <= 0 {
        return ExitCode::FAILURE;
    }
    let mut config = NetServerConfig::new(1);
    let mut max_ticks: u64 = 0;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => match next_value(&args, &mut i).and_then(|v| v.parse::<u16>().ok()) {
                Some(port) => config.port = port,
                None => {
                    eprintln!("--port requires a u16 value");
                    return ExitCode::from(2);
                }
            },
            "--name" => match next_value(&args, &mut i) {
                Some(name) => config.server_name = name.to_string(),
                None => {
                    eprintln!("--name requires a value");
                    return ExitCode::from(2);
                }
            },
            "--ticks" => match next_value(&args, &mut i).and_then(|v| v.parse::<u64>().ok()) {
                Some(ticks) => max_ticks = ticks,
                None => {
                    eprintln!("--ticks requires a u64 value");
                    return ExitCode::from(2);
                }
            },
            "--creative" => config.is_creative = true,
            "--survival" => config.is_creative = false,
            "--seed" => match next_value(&args, &mut i).and_then(|v| v.parse::<i64>().ok()) {
                Some(seed) => config.seed = seed,
                None => {
                    eprintln!("--seed requires an i64 value");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("unknown argument: {other}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    let Some(mut server) = NetServer::start(config) else {
        eprintln!("failed to bind UDP server socket");
        return ExitCode::FAILURE;
    };
    eprintln!(
        "[mc-server] listening on UDP 0.0.0.0:{} (name={:?}, ticks={})",
        server.local_port().unwrap_or(0),
        server.config.server_name,
        if max_ticks == 0 {
            "unlimited".to_string()
        } else {
            max_ticks.to_string()
        }
    );
    let start = Instant::now();
    loop {
        let now_ms = start.elapsed().as_millis() as u64;
        server.tick(now_ms);
        if max_ticks > 0 && server.ticks >= max_ticks {
            break;
        }
        std::thread::sleep(TICK_INTERVAL);
    }
    server.shutdown();
    ExitCode::SUCCESS
}
