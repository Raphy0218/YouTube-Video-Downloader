//! Build script.
//!
//! Stages the embedded PNG assets (window icon + social icons) into
//! OUT_DIR so the crate also builds from a source tree where the binary
//! icon files are absent (e.g. a text-only repository snapshot): missing
//! assets are replaced with a 1x1 transparent PNG placeholder. When the
//! real assets are present they are copied verbatim, so delivered
//! binaries are unchanged.
//!
//! On Windows it also embeds the .ico resource when available.

use std::path::{Path, PathBuf};

/// 1x1 transparent PNG.
const PLACEHOLDER_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn stage_asset(out_dir: &Path, src: &str, dest_name: &str) {
    println!("cargo:rerun-if-changed={src}");
    let dest: PathBuf = out_dir.join(dest_name);
    let src_path = Path::new(src);
    if src_path.exists() {
        if let Err(e) = std::fs::copy(src_path, &dest) {
            println!("cargo:warning=failed to stage {src}: {e}; using placeholder");
            let _ = std::fs::write(&dest, PLACEHOLDER_PNG);
        }
    } else {
        println!("cargo:warning={src} not found; using placeholder image");
        let _ = std::fs::write(&dest, PLACEHOLDER_PNG);
    }
}

fn main() {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR set by cargo"));
    stage_asset(&out_dir, "assets/icon.png", "icon.png");
    stage_asset(
        &out_dir,
        "assets/social/social-github.png",
        "social-github.png",
    );
    stage_asset(
        &out_dir,
        "assets/social/social-huggingface.png",
        "social-huggingface.png",
    );
    stage_asset(&out_dir, "assets/social/social-kofi.png", "social-kofi.png");

    #[cfg(windows)]
    {
        let icon = Path::new("assets/icon.ico");
        if icon.exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon.ico");
            res.set("ProductName", "YouTube Video Downloader");
            res.set("FileDescription", "YouTube Video Downloader");
            if let Err(e) = res.compile() {
                println!("cargo:warning=winresource failed: {e}");
            }
        }
        println!("cargo:rerun-if-changed=assets/icon.ico");
    }
}
