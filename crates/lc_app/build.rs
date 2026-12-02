//! Embeds the shared Windows Common Controls v6 application manifest into
//! `lc_app` binaries and tests so `comctl32.dll` v6 exports resolve at runtime.

use std::env;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        "cargo:rerun-if-changed=../lc_shell/windows/app.manifest"
    );
    let _ = writeln!(out, "cargo:rerun-if-changed=../lc_shell/windows/app.rc");
    let _ = writeln!(
        out,
        "cargo:rerun-if-changed=../lc_shell/windows/no-default-manifest.specs"
    );

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        return;
    };
    let win_dir = manifest_dir.join("../lc_shell/windows");
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "msvc" {
        let manifest_path = win_dir.join("app.manifest");
        let _ = writeln!(out, "cargo:rustc-link-arg=/MANIFEST:EMBED");
        let _ = writeln!(
            out,
            "cargo:rustc-link-arg=/MANIFESTINPUT:{}",
            manifest_path.display()
        );
        return;
    }

    if target_env != "gnu" {
        return;
    }

    let Ok(out_dir) = env::var("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    let rc_path = win_dir.join("app.rc");
    let res_obj = out_dir.join("lc_manifest.res.o");

    let windres_ok = Command::new("windres")
        .arg(&rc_path)
        .args(["-I", &win_dir.to_string_lossy()])
        .args(["-O", "coff", "-o"])
        .arg(&res_obj)
        .status()
        .is_ok_and(|s| s.success());

    if !windres_ok {
        let _ = writeln!(
            out,
            "cargo:warning=windres failed or not found; Windows binary may miss ComCtl32 v6 manifest"
        );
        return;
    }

    if let Ok(specs) = Command::new("gcc").arg("-dumpspecs").output() {
        let text = String::from_utf8_lossy(&specs.stdout);
        if text.contains("default-manifest.o") {
            let specs_path = win_dir.join("no-default-manifest.specs");
            let _ = writeln!(out, "cargo:rustc-link-arg=-specs={}", specs_path.display());
        }
    }

    let _ = writeln!(out, "cargo:rustc-link-arg={}", res_obj.display());
}
