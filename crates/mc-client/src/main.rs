//! 客户端入口（对应源 `cpp/handheld/src/main.cpp`）。
//!
//! PORT-WORLD-044（章程 S1）：启动窗口 + wgpu + 世界主循环。
//! 无图形环境时退化为 headless 冒烟运行（跑 N tick 后退出）。

use std::process::ExitCode;

fn main() -> ExitCode {
    mc_core::mth::init_mth();

    // --headless [ticks]：无窗口跑主循环（CI/验收用）
    let args: Vec<String> = std::env::args().collect();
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

    match mc_client::play_window::run(None) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("窗口启动失败：{e}（可用 --headless 运行无窗口模式）");
            ExitCode::FAILURE
        }
    }
}
