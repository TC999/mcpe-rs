//! dedicated server 入口（对应源 `cpp/handheld/src/main_dedicated.cpp`）。
//!
//! M0 阶段仅验证「无渲染构建」链路：本 crate 不依赖 mc-render（02 §1.3）。

use std::process::ExitCode;

fn main() -> ExitCode {
    if mc_core::consts::STORAGE_VERSION <= 0 {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
