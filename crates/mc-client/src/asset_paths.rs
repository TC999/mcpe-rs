//! 资源定位（源 `AppPlatform::loadTexture` / `Textures::loadTexture` 的文件查找）。
//!
//! # 为什么需要它
//!
//! 源程序把 `assets/` 打包进 app 包，用相对路径直接读。Rust 侧进程的
//! 当前目录不一定是仓库根（IDE、cargo test、双击 exe 都不同），所以这里给出
//! 一条**确定的查找顺序**，并让 `build.rs` 把运行期需要的资源复制到
//! 可执行文件同目录的 `assets/`（用户提示：assets 目录复制到程序同目录下）。
//!
//! 查找顺序：
//! 1. 环境变量 `MCPE_ASSETS`（显式指定，便于实机验证指向别处）
//! 2. 可执行文件同目录的 `assets/`（build.rs 复制产物 / 手工部署）
//! 3. 编译期记录的仓库根 `assets/`（`cargo run` / `cargo test` 直接可用）
//!
//! 找不到时返回 `None`：调用方回退到程序化占位图（差异登记 D-3 保留）。

use std::path::{Path, PathBuf};

/// 编译期记录的仓库根（`crates/mc-client` 上溯两级）。
pub fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// 可执行文件所在目录（`target/<profile>`）；无 exe 时回退到当前目录。
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 返回 `assets` 根目录（查找顺序见模块文档）。
pub fn assets_root() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("MCPE_ASSETS") {
        let p = PathBuf::from(p);
        if p.is_dir() {
            return Some(p);
        }
    }
    let beside_exe = exe_dir().join("assets");
    if beside_exe.is_dir() {
        return Some(beside_exe);
    }
    let in_repo = workspace_root().join("assets");
    if in_repo.is_dir() {
        return Some(in_repo);
    }
    None
}

/// 读取 `assets/<relative>`（源 `loadTexture("gui/icons.png")` 语义）。
pub fn read_asset(relative: &str) -> Option<Vec<u8>> {
    let root = assets_root()?;
    std::fs::read(root.join(relative)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_root_points_at_repo() {
        let root = workspace_root();
        assert!(root.join("Cargo.toml").is_file(), "仓库根应含 Cargo.toml");
    }

    #[test]
    fn exe_dir_is_absolute() {
        let dir = exe_dir();
        assert!(dir.is_absolute() || dir.as_os_str() == ".");
    }

    #[test]
    fn read_asset_reports_missing_as_none() {
        // 不存在的相对路径必须返回 None（调用方据此回退占位图）。
        assert!(read_asset("images/__no_such_file__.png").is_none());
    }
}
