//! Used by both native hosts after payload integrity verification.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
const CAPABILITY: &str = "CW_CONFIG_SYNC_PROTOCOL_V1";
const LIMIT: usize = 1024 * 1024 + 16 * 1024;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_bridge_retains_exact_gesture_coordinates() {
        let values = [
            0.22698412698412698_f64,
            0.40476190476190477,
            0.43015873015873013,
        ];
        let bytes = serde_json::to_vec(&values).unwrap();
        let decoded: Vec<f64> = serde_json::from_slice(&bytes).unwrap();
        for (expected, actual) in values.iter().zip(decoded.iter()) {
            assert_eq!(expected.to_bits(), actual.to_bits());
        }
    }

    #[test]
    fn cancellation_before_validation_never_starts_a_process() {
        let result = request_cancellable(
            PathBuf::from("missing-config-sync-helper"),
            PathBuf::new(),
            json!({"action":"status"}),
            || true,
        )
        .unwrap();
        assert_eq!(result["error"]["code"], "unavailable");
    }

    #[test]
    fn cancellable_bridge_child_fixture() {
        // Invoked only by the cancellation test below. Keeping stdin unread
        // also proves that cancellation releases a blocked request writer.
        if std::env::var_os("CW_SYNC_CANCEL_FIXTURE").is_some() {
            std::thread::sleep(Duration::from_secs(60));
        }
    }

    #[test]
    fn cancelling_active_request_reaps_child_and_preserves_uncertain_write() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                "config_sync_bridge::tests::cancellable_bridge_child_fixture",
            ])
            .env("CW_SYNC_CANCEL_FIXTURE", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn().unwrap();
        let polls = AtomicUsize::new(0);
        let started = Instant::now();
        let result = run_child(&mut child, vec![b' '; LIMIT], || {
            polls.fetch_add(1, Ordering::SeqCst) > 0
        })
        .unwrap();
        assert_eq!(result["error"]["code"], "writeUncertain");
        assert!(child.try_wait().unwrap().is_some(), "child must be reaped");
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}
fn failure(code: &str) -> Value {
    json!({"ok":false,"version":1,"capability":CAPABILITY,"error":{"code":code}})
}
pub fn verify_helper(helper: &std::path::Path) -> Result<(), String> {
    let dir = helper.parent().ok_or("needsHelper")?;
    let manifest = if dir.join("payload-manifest.json").is_file() {
        dir.join("payload-manifest.json")
    } else {
        dir.parent()
            .ok_or("needsHelper")?
            .join("runtime-assets.json")
    };
    let raw = std::fs::read(manifest).map_err(|_| "needsHelper")?;
    if raw.len() > 16 * 1024 {
        return Err("needsHelper".into());
    }
    let manifest: Value = serde_json::from_slice(&raw).map_err(|_| "needsHelper")?;
    let version = manifest
        .get("helperVersion")
        .or_else(|| manifest.get("version"))
        .and_then(Value::as_str);
    if version != Some(env!("CARGO_PKG_VERSION")) {
        return Err("needsHelper".into());
    }
    let files = manifest["files"]
        .as_array()
        .filter(|a| a.len() >= 3 && a.len() <= 8)
        .ok_or("needsHelper")?;
    let mut names = std::collections::HashSet::new();
    for file in files {
        let name = file["name"].as_str().ok_or("needsHelper")?;
        if name.is_empty() || name.contains(['/', '\\', ':']) || !names.insert(name) {
            return Err("needsHelper".into());
        }
        let p = dir.join(name);
        let m = std::fs::symlink_metadata(&p).map_err(|_| "needsHelper")?;
        if !m.is_file() || m.len() > 32 * 1024 * 1024 || Some(m.len()) != file["bytes"].as_u64() {
            return Err("needsHelper".into());
        }
        let bytes = std::fs::read(p).map_err(|_| "needsHelper")?;
        if Some(format!("{:x}", Sha256::digest(&bytes)).as_str()) != file["sha256"].as_str() {
            return Err("needsHelper".into());
        }
        if name == "magic-corners-helper.exe"
            && !bytes
                .windows(CAPABILITY.len())
                .any(|s| s == CAPABILITY.as_bytes())
        {
            return Err("needsHelper".into());
        }
    }
    if !names.contains("magic-corners-helper.exe")
        || !names.contains("libunwind.dll")
        || !names
            .iter()
            .any(|n| n.starts_with("std-") && n.ends_with(".dll"))
    {
        return Err("needsHelper".into());
    }
    Ok(())
}
pub fn request(helper: PathBuf, profile: PathBuf, request: Value) -> Result<Value, String> {
    request_cancellable(helper, profile, request, || false)
}

/// Cancellation after spawn does not prove that a remote write was undone.
/// Preserve the existing uncertain-write result and reap the short-lived child.
pub fn request_cancellable(
    helper: PathBuf,
    profile: PathBuf,
    request: Value,
    is_cancelled: impl Fn() -> bool,
) -> Result<Value, String> {
    if is_cancelled() {
        return Ok(failure("unavailable"));
    }
    let input = serde_json::to_vec(&request).map_err(|_| "invalidRequest")?;
    if input.len() > LIMIT {
        return Ok(failure("tooLarge"));
    }
    if verify_helper(&helper).is_err() {
        return Ok(failure("needsHelper"));
    }
    if is_cancelled() {
        return Ok(failure("unavailable"));
    }
    let mut command = Command::new(helper);
    command
        .arg("--config-sync")
        .env("CW_CONFIG_SYNC_DIR", profile)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(_) => return Ok(failure("unavailable")),
    };
    run_child(&mut child, input, is_cancelled)
}

fn run_child(
    child: &mut Child,
    input: Vec<u8>,
    is_cancelled: impl Fn() -> bool,
) -> Result<Value, String> {
    // Bind the short process before sending any request. Closing the host's
    // handles (including a forced host exit) must not leave remote IO running.
    #[cfg(windows)]
    let _job = match crate::windows_lifecycle::ChildJob::assign(child) {
        Ok(job) => job,
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(failure("unavailable"));
        }
    };
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Ok(failure("unavailable"));
    };
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let reader = std::thread::spawn(move || {
        let mut b = Vec::new();
        stdout
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut b)
            .map(|_| b)
    });
    let start = Instant::now();
    let status = loop {
        if is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = writer.join();
            let _ = reader.join();
            return Ok(failure("writeUncertain"));
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < Duration::from_secs(55) => {
                std::thread::sleep(Duration::from_millis(15))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = writer.join();
                let _ = reader.join();
                return Ok(failure("writeUncertain"));
            }
        }
    };
    let written = writer.join().ok().and_then(Result::ok).is_some();
    let output = reader.join().ok().and_then(Result::ok);
    if !written || !status.success() {
        return Ok(failure("unavailable"));
    }
    match output
        .filter(|b| b.len() <= LIMIT)
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    {
        Some(v) if v["version"] == 1 && v["capability"] == CAPABILITY && v["ok"].is_boolean() => {
            Ok(v)
        }
        _ => Ok(failure("invalidResponse")),
    }
}
