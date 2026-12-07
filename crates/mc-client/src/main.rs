//! 客户端入口（对应源 `cpp/handheld/src/main.cpp`）。
//!
//! M0 阶段仅验证 crate 边界成立；主循环、Screen 栈与输入在 PORT-CLIENT-* 中移植。

use std::process::ExitCode;

fn main() -> ExitCode {
    if mc_core::consts::NETWORK_PROTOCOL_VERSION <= 0 {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
