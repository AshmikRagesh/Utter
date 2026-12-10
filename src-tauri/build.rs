fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_notchkit();
        check_llama_server();
    }
    tauri_build::build()
}

/// Compiles the native notch widget (notchkit/, Swift + SwiftUI) into a static
/// library and links it with the Swift runtime that ships with macOS.
fn build_notchkit() {
    use std::path::PathBuf;
    use std::process::Command;

    let run = |cmd: &str, args: &[&str]| -> String {
        let out = Command::new(cmd).args(args).output().expect("xcrun not found");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    let sdk = std::env::var("SDKROOT").unwrap_or_else(|_| run("xcrun", &["--sdk", "macosx", "--show-sdk-path"]));
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x86_64",
        _ => "arm64",
    };
    let target = format!("{arch}-apple-macos14.0");

    let dir = PathBuf::from("notchkit/Sources/NotchKit");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-env-changed=SDKROOT");
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("notchkit sources missing")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "swift"))
        .collect();
    sources.sort();
    for s in &sources {
        println!("cargo:rerun-if-changed={}", s.display());
    }

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let lib = out.join("libNotchKit.a");
    let status = Command::new("swiftc")
        .args(["-parse-as-library", "-emit-library", "-static", "-module-name", "NotchKit", "-O"])
        .args(["-sdk", &sdk, "-target", &target])
        .args(&sources)
        .arg("-o")
        .arg(&lib)
        .status()
        .expect("swiftc not found");
    assert!(status.success(), "Compiling the Swift notch widget failed");

    let swiftc = run("xcrun", &["--find", "swiftc"]);
    let toolchain_lib = PathBuf::from(swiftc).parent().unwrap().join("../lib/swift/macosx");

    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=NotchKit");
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    println!("cargo:rustc-link-search=native={}", toolchain_lib.display());
    for framework in ["AppKit", "SwiftUI", "AVFoundation", "ApplicationServices", "CoreGraphics", "Combine", "Carbon", "CoreAudio", "AudioToolbox"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    // Only on macOS 26 and later; weak, so Utter still opens on 14 and 15.
    println!("cargo:rustc-link-arg=-Wl,-weak_framework,FoundationModels");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");

    // whisper.cpp's Metal code checks the macOS version at runtime
    // (@available), which needs clang's runtime library. rustc links with
    // -nodefaultlibs, so add it explicitly.
    if let Ok(out) = Command::new("xcrun").args(["clang", "--print-file-name=libclang_rt.osx.a"]).output() {
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if std::path::Path::new(&path).is_file() {
            println!("cargo:rustc-link-arg={path}");
        }
    }
}

/// Smart formatting runs llama.cpp's llama-server, which Tauri copies into the
/// app (`externalBin` in tauri.conf.json). It's built from source once, by a
/// script, rather than here: that takes a few minutes and downloads llama.cpp.
fn check_llama_server() {
    let triple = std::env::var("TARGET").unwrap();
    let path = format!("binaries/llama-server-{triple}");
    println!("cargo:rerun-if-changed={path}");
    assert!(
        std::path::Path::new(&path).is_file(),
        "llama-server is missing. Build it once with scripts/build-llama-server.sh (see README)"
    );
}
