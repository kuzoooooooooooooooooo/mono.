fn main() {
    println!("cargo:rerun-if-changed=assets/mono-notepad.rc");
    println!("cargo:rerun-if-changed=assets/mono-notepad.ico");

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        embed_windows_icon();
    }
}

#[cfg(windows)]
fn embed_windows_icon() {
    use std::{env, path::PathBuf, process::Command};

    let arch =
        env::var("CARGO_CFG_TARGET_ARCH").expect("Cargo must supply the target architecture");
    let output =
        PathBuf::from(env::var_os("OUT_DIR").expect("Cargo must supply OUT_DIR")).join("icon.res");
    let compiler = find_msvc_tools::find_windows_sdk(&arch)
        .and_then(|sdk| {
            sdk.path()
                .map(|path| path.join("rc.exe"))
                .find(|path| path.is_file())
        })
        .unwrap_or_else(|| PathBuf::from("rc.exe"));
    let status = Command::new(compiler)
        .current_dir("assets")
        .arg("/nologo")
        .arg("/fo")
        .arg(&output)
        .arg("mono-notepad.rc")
        .status()
        .expect("The Windows SDK resource compiler (rc.exe) is required");
    assert!(status.success(), "Windows icon resource compilation failed");
    println!("cargo:rustc-link-arg-bin=mono-notepad={}", output.display());
}
