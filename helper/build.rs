use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=native/taskbar-appearance.cpp");
    println!("cargo:rerun-if-changed=native/taskbar-appearance-policy.h");
    println!("cargo:rerun-if-changed=native/taskbar-shared-security.h");
    println!("cargo:rerun-if-changed=native/build.ps1");
    println!("cargo:rerun-if-changed=native/taskbar-appearance.def");
    println!("cargo:rerun-if-env-changed=VSINSTALLDIR");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("x86_64") {
        return;
    }
    // Schannel and the file-lock crate link Windows system import libraries.
    // Reuse the Windows SDK already required by our native taskbar build.
    println!("cargo:rerun-if-env-changed=WindowsSdkDir");
    println!("cargo:rerun-if-env-changed=WindowsSDKVersion");
    if env::var("TARGET").is_ok_and(|t| t.ends_with("gnullvm")) {
        let sdk = env::var_os("WindowsSdkDir")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env::var_os("ProgramFiles(x86)").expect("Windows SDK location"))
                    .join("Windows Kits/10")
            });
        let lib = sdk.join("Lib");
        let version = env::var("WindowsSDKVersion")
            .ok()
            .map(|v| v.trim_end_matches(['\\', '/']).to_owned())
            .or_else(|| {
                std::fs::read_dir(&lib)
                    .ok()?
                    .filter_map(Result::ok)
                    .filter(|e| e.path().join("um/x64/advapi32.lib").is_file())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .max()
            })
            .expect("Windows SDK import libraries are required for WebDAV TLS");
        println!(
            "cargo:rustc-link-search=native={}",
            lib.join(version).join("um/x64").display()
        );
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let status = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            "native/build.ps1",
            "-OutputDir",
        ])
        .arg(&out)
        .status()
        .expect("run native taskbar compiler");
    assert!(status.success(), "Native taskbar component failed to compile; install VS C++ Build Tools and Windows SDK or set VSINSTALLDIR");
    let dll = out.join("taskbar-appearance.dll");
    println!(
        "cargo:rustc-env=CW_TASKBAR_APPEARANCE_DLL={}",
        dll.display()
    );
}
