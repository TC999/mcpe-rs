//! 客户端入口（对应源 `cpp/handheld/src/main.cpp`）。
//!
//! PORT-WORLD-044（章程 S1）：启动窗口 + wgpu + 世界主循环。
//! 无图形环境时退化为 headless 冒烟运行（跑 N tick 后退出）。
//! PORT-NET-117（阶段 4c）：`--connect` 联机入口；PORT-NET-121：默认窗口联机模式（`--headless` 时 headless）。

use std::process::ExitCode;

fn next_arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

/// 源 `RakPeer` 的运行时生成 GUID（`GetMyGUID`）；Rust 无随机 RakPeer → 以时间/进程/计数器生成（PORT-NET-126）。
fn default_guid() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    nanos ^ ((std::process::id() as u64) << 32) ^ NEXT.fetch_add(1, Ordering::Relaxed)
}

/// `--guid N` 显式指定；否则用 `default_guid()`（不再固定 2002）。
fn guid_arg(args: &[String]) -> u64 {
    next_arg(args, "--guid")
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(default_guid)
}

/// 解析 `--connect <host:port>`（缺省/格式错误返回 None）。
fn connect_target(args: &[String]) -> Option<(String, u16)> {
    let addr = next_arg(args, "--connect")?;
    let (host, port_str) = addr.rsplit_once(':')?;
    let port = port_str.parse::<u16>().ok()?;
    Some((host.to_string(), port))
}

/// `--connect <host:port> [--name NAME] [--guid N] [--ticks N]`：headless 联机入口（PORT-NET-117）。
/// 每轮 `session.tick` 驱动 `peer.update` → `run_events` → flush；`--ticks` 为轮数（缺省无限）。
fn run_connect(args: &[String]) -> ExitCode {
    let Some((host, port)) = connect_target(args) else {
        eprintln!("--connect requires host:port");
        return ExitCode::from(2);
    };
    let name = next_arg(args, "--name").unwrap_or("Steve").to_string();
    let guid = guid_arg(args);
    let max_ticks: u64 = next_arg(args, "--ticks")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let Some(mut session) =
        mc_client::multiplayer::MultiplayerSession::connect(&host, port, guid, &name)
    else {
        eprintln!("failed to start connection to {host}:{port}");
        return ExitCode::FAILURE;
    };
    let start = std::time::Instant::now();
    let mut ticks = 0u64;
    loop {
        let now_ms = start.elapsed().as_millis() as u64;
        session.tick(now_ms);
        ticks += 1;
        if max_ticks > 0 && ticks >= max_ticks {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let seed = session.level().map(|l| l.seed);
    let chunks = session.level().map(|l| l.chunks.len()).unwrap_or(0);
    let player = session.level().and_then(|l| {
        let id = session.client.local_player_entity_id?;
        l.entities
            .iter()
            .find(|p| p.mob.entity.entity_id == id)
            .map(|p| (p.mob.entity.x, p.mob.entity.y, p.mob.entity.z))
    });
    println!(
        "multiplayer ok: ticks={} logged_in={} seed={:?} chunks={} all_chunks={} player={:?}",
        ticks,
        session.is_logged_in(),
        seed,
        chunks,
        session.client.handler.are_all_chunks_loaded(),
        player
    );
    session.disconnect();
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    mc_core::mth::init_mth();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--connect") {
        if args.iter().any(|a| a == "--headless") {
            return run_connect(&args);
        }
        // PORT-NET-121：窗口联机入口（源 Minecraft 主循环 + winit/wgpu）。
        let Some((host, port)) = connect_target(&args) else {
            eprintln!("--connect requires host:port");
            return ExitCode::from(2);
        };
        let name = next_arg(&args, "--name").unwrap_or("Steve").to_string();
        let guid = guid_arg(&args);
        let Some(session) =
            mc_client::multiplayer::MultiplayerSession::connect(&host, port, guid, &name)
        else {
            eprintln!("failed to start connection to {host}:{port}");
            return ExitCode::FAILURE;
        };
        return match mc_client::play_window::run_session(session) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("窗口启动失败：{e}（可用 --connect ... --headless 运行无窗口模式）");
                ExitCode::FAILURE
            }
        };
    }

    // --headless [ticks]：无窗口跑主循环（CI/验收用）
    if args.iter().any(|a| a == "--headless") {
        let ticks: u32 = args
            .iter()
            .position(|a| a == "--headless")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(200);
        let mut game = mc_client::play::Game::new(12345);
        for _ in 0..ticks {
            game.tick();
        }
        let p = game.player();
        println!(
            "headless ok: ticks={} pos=({:.2},{:.2},{:.2}) day={} chunks={}",
            game.tick,
            p.mob.entity.x,
            p.mob.entity.y,
            p.mob.entity.z,
            game.level.is_day(),
            game.level.chunks.len()
        );
        return ExitCode::SUCCESS;
    }

    // --world <dir> [--seed N]：加载/保存单机世界（源 selectLevel + ExternalFileLevelStorage；PORT-NET-138）
    if let Some(dir) = next_arg(&args, "--world") {
        let dir = dir.to_string();
        let seed = next_arg(&args, "--seed").and_then(|s| s.parse().ok());
        return match mc_client::play_window::run_world(&dir, seed) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("窗口启动失败：{e}");
                ExitCode::FAILURE
            }
        };
    }

    // --join：窗口从 JoinGameScreen 启动（PORT-NET-134；源 StartMenu → Join Game 的屏幕状态）
    if args.iter().any(|a| a == "--join") {
        let name = next_arg(&args, "--name").unwrap_or("Steve").to_string();
        let guid = guid_arg(&args);
        return match mc_client::play_window::run_join(None, guid, &name) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("窗口启动失败：{e}");
                ExitCode::FAILURE
            }
        };
    }

    match mc_client::play_window::run(None) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("窗口启动失败：{e}（可用 --headless 运行无窗口模式）");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_guid_differs_between_calls() {
        let a = default_guid();
        let b = default_guid();
        assert_ne!(a, b);
        assert_ne!(a, 0);
    }

    #[test]
    fn guid_arg_prefers_explicit_value() {
        let args: Vec<String> = vec!["prog".into(), "--guid".into(), "2002".into()];
        assert_eq!(guid_arg(&args), 2002);
        let args2: Vec<String> = vec!["prog".into()];
        assert_ne!(guid_arg(&args2), 0);
    }
}
