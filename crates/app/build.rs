//! Embed the Pungkas icon and version info into the Windows executable.
//!
//! The resource compiler depends on the toolchain:
//! - `llvm-rc` when cross-compiling with cargo-xwin or a plain LLVM setup,
//! - `rc.exe` from the Windows SDK for a normal MSVC build,
//! - `windres` for a GNU build.
//!
//! If none is available the build still succeeds, just without a file icon.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed=assets/pungkas.rc");
    println!("cargo:rerun-if-changed=assets/pungkas.ico");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let is_gnu = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    // GNU ld takes a COFF object; lld-link and MSVC link take a .res container.
    let resource = out_dir.join(if is_gnu { "pungkas.o" } else { "pungkas.res" });
    let resource_arg = resource.to_string_lossy().into_owned();
    let script = "assets/pungkas.rc";

    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let compiled = if is_gnu {
        let prefixed = if arch == "x86" {
            "i686-w64-mingw32-windres"
        } else {
            "x86_64-w64-mingw32-windres"
        };
        // The target flag matters when only the unprefixed windres exists.
        let fallback: &[&str] = if arch == "x86" {
            &[
                "--target=pe-i386",
                "-O",
                "coff",
                "-i",
                script,
                "-o",
                &resource_arg,
            ]
        } else {
            &["-O", "coff", "-i", script, "-o", &resource_arg]
        };
        run(prefixed, &["-O", "coff", "-i", script, "-o", &resource_arg])
            || run("windres", fallback)
    } else {
        run("llvm-rc", &["/fo", &resource_arg, script])
            || run("rc.exe", &["/fo", &resource_arg, script])
            || run("rc", &["/fo", &resource_arg, script])
            || run("windres", &["-i", script, "-o", &resource_arg])
    };

    if !compiled {
        println!("cargo:warning=no resource compiler found; the exe will use the default icon");
        return;
    }

    println!("cargo:rustc-link-arg={resource_arg}");
}

fn run(tool: &str, args: &[&str]) -> bool {
    match Command::new(tool).args(args).status() {
        Ok(status) => status.success(),
        Err(_) => false,
    }
}
