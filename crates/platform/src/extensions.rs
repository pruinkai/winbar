//! Discovery and sandboxed background execution of Winbar user extensions.
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use winbar_core::extensions::{Manifest, Payload};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

const MAX_STDOUT: u64 = 1024 * 1024;

/// `%LOCALAPPDATA%\Winbar\extensions` (or `$WINBAR_HOME\extensions`).
pub fn dir() -> PathBuf {
    crate::util::data_dir().join("extensions")
}

#[derive(Clone, Debug)]
pub struct Discovered {
    pub id: String,
    pub dir: PathBuf,
    pub manifest: Manifest,
}

/// Scan the user's extensions directory for valid `manifest.toml` entries.
pub fn scan() -> Vec<Discovered> {
    let root = dir();
    let Ok(entries) = std::fs::read_dir(&root) else {
        return vec![];
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest_path = path.join("manifest.toml");
        if !manifest_path.is_file() {
            continue;
        }
        let folder = entry.file_name().to_string_lossy().into_owned();
        let Ok(text) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        if let Ok(manifest) = Manifest::parse(&text, &folder) {
            found.push(Discovered { id: manifest.id.clone(), dir: path, manifest });
        }
    }
    found.sort_by(|a, b| a.manifest.name.to_lowercase().cmp(&b.manifest.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    found
}

fn build_command(ext: &Discovered, action: Option<&str>, value: Option<&str>) -> Command {
    let raw = ext.manifest.command.as_str();
    let candidate = ext.dir.join(raw);
    let resolved = if candidate.is_file() { candidate } else { PathBuf::from(raw) };
    let ext_lower = resolved.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();

    let mut cmd = match ext_lower.as_str() {
        "ps1" => {
            let mut c = Command::new("powershell.exe");
            c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&resolved);
            c
        }
        "py" => {
            let mut c = Command::new("python");
            c.arg(&resolved);
            c
        }
        "js" | "mjs" => {
            let mut c = Command::new("node");
            c.arg(&resolved);
            c
        }
        "cmd" | "bat" => {
            let mut c = Command::new("cmd.exe");
            c.arg("/C").arg(&resolved);
            c
        }
        _ => Command::new(&resolved),
    };

    for a in &ext.manifest.args {
        cmd.arg(a);
    }
    if let Some(act) = action {
        cmd.args(["--action", act]);
    }
    if let Some(val) = value {
        cmd.args(["--value", val]);
    }

    let data_dir = ext.dir.join("data");
    let _ = std::fs::create_dir_all(&data_dir);

    cmd.current_dir(&ext.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW.0)
        .env("WINBAR_EXT_ID", &ext.id)
        .env("WINBAR_EXT_DIR", &ext.dir)
        .env("WINBAR_EXT_DATA", &data_dir);
    if let Some(act) = action {
        cmd.env("WINBAR_ACTION", act);
    }
    if let Some(val) = value {
        cmd.env("WINBAR_VALUE", val);
    }
    cmd
}

/// Execute an extension with timeout protection and parse its JSON stdout into a [`Payload`].
pub fn run(ext: &Discovered, action: Option<&str>, value: Option<&str>) -> Result<Payload, String> {
    let mut cmd = build_command(ext, action, value);
    let mut child = cmd.spawn().map_err(|e| format!("Failed to start '{}': {e}", ext.manifest.command))?;
    let timeout = Duration::from_secs(ext.manifest.timeout_seconds.clamp(1, 30));
    let started = Instant::now();

    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("Timed out after {}s", timeout.as_secs()));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(format!("Wait failed: {e}")),
        }
    };

    let mut stdout = String::new();
    if let Some(out) = child.stdout.take() {
        let mut buf = Vec::new();
        let _ = out.take(MAX_STDOUT).read_to_end(&mut buf);
        stdout = String::from_utf8_lossy(&buf).into_owned();
    }
    let mut stderr = String::new();
    if let Some(err) = child.stderr.take() {
        let mut buf = Vec::new();
        let _ = err.take(64 * 1024).read_to_end(&mut buf);
        stderr = String::from_utf8_lossy(&buf).trim().to_string();
    }

    if !status.success() {
        return Err(if stderr.is_empty() {
            format!("Exited with status {}", status.code().unwrap_or(-1))
        } else {
            stderr.chars().take(280).collect()
        });
    }

    Payload::parse(&stdout)
}

/// Open the extensions folder in Explorer (creating it if needed).
pub fn open_dir() -> Result<(), String> {
    let root = dir();
    std::fs::create_dir_all(&root).map_err(|e| format!("Could not create extensions folder: {e}"))?;
    let _ = Path::new(&root);
    crate::util::run(&crate::util::explorer(), &format!("\"{}\"", root.display()), false);
    Ok(())
}
