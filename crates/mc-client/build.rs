//! 构建期资源复制：把仓库根的 `assets/` 复制到可执行文件同目录。
//!
//! 源程序把 `assets/` 随 app 包发布；Rust 侧 `cargo run` / `cargo build` 的
//! 产物在 `target/<profile>/`，进程当前目录不可控，因此构建时把运行期需要的
//! 资源（纹理 + 字体 + 声音清单）复制一份到 exe 旁边（用户提示：
//! 「考虑把 assets 目录复制到程序同目录下」）。
//!
//! 只复制**运行期实际读取**的子集，避免把整个 assets（含 iOS 启动图等）搬进 target：
//! - `images/terrain.png`、`images/particles.png`
//! - `images/gui/gui.png`、`images/gui/icons.png`、`images/gui/items.png`、
//!   `images/gui/gui_blocks.png`、`images/gui/background.png`
//! - `images/mob/*.png`（生物贴图，供实体渲染使用）
//! - `font/default.png`
//! - `sound/aac/**`（音效文件，运行时按名查找）
//!
//! 任何一步失败都只打印 `cargo:warning`，不 panic：assets 在仓库里被
//! `.gitignore` 忽略，缺失时程序仍可用程序化占位图启动。

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets");

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| manifest_dir.clone());
    let src_assets = repo_root.join("assets");
    let out_dir = match std::env::var("OUT_DIR") {
        Ok(v) => PathBuf::from(v),
        Err(_) => return,
    };
    // OUT_DIR = target/<profile>/build/<pkg>-<hash>/out → 上溯三级 = target/<profile>
    let exe_dir = match out_dir.ancestors().nth(3) {
        Some(p) => p.to_path_buf(),
        None => return,
    };
    let dst_assets = exe_dir.join("assets");

    if !src_assets.is_dir() {
        println!(
            "cargo:warning=assets/ 不存在（{}），运行时将回退程序化占位纹理",
            src_assets.display()
        );
        return;
    }

    let files = [
        "images/terrain.png",
        "images/particles.png",
        "images/gui/gui.png",
        "images/gui/icons.png",
        "images/gui/items.png",
        "images/gui/gui_blocks.png",
        "images/gui/background.png",
        "images/gui/title.png",
        "images/gui/touchgui.png",
        "images/gui/default_world.png",
        "font/default.png",
        "lang/en_US.lang",
    ];
    let dirs = ["images/mob", "sound/aac"];

    let mut copied = 0usize;
    let mut failed = 0usize;
    for rel in files {
        if copy_file(&src_assets, &dst_assets, rel).is_err() {
            failed += 1;
        } else {
            copied += 1;
        }
    }
    for rel in dirs {
        copied += copy_dir(&src_assets.join(rel), &dst_assets.join(rel));
    }

    if failed > 0 {
        println!("cargo:warning={failed} 个资源文件复制失败（见上方 stderr）");
    }
    println!(
        "cargo:warning=已复制 {copied} 个资源文件到 {}",
        dst_assets.display()
    );
}

fn copy_file(src_root: &Path, dst_root: &Path, rel: &str) -> std::io::Result<()> {
    let from = src_root.join(rel);
    let to = dst_root.join(rel);
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(&from, &to)?;
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> usize {
    let mut n = 0usize;
    let Ok(entries) = std::fs::read_dir(from) else {
        return 0;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let dst = to.join(entry.file_name());
        if path.is_dir() {
            n += copy_dir(&path, &dst);
        } else {
            if let Some(parent) = dst.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::copy(&path, &dst).is_ok() {
                n += 1;
            }
        }
    }
    n
}
