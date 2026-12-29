use crate::executable::{
    current_exe_dir, game_folder_for, is_app_bundle, normalize_relative_executable,
    split_relative_executable, validate_app_id,
};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone)]
struct RunningProcess {
    pid: Option<u32>,
    kill_pattern: Option<String>,
}

static RUNNING: OnceLock<Mutex<HashMap<String, RunningProcess>>> = OnceLock::new();

fn running() -> &'static Mutex<HashMap<String, RunningProcess>> {
    RUNNING.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Clone, Serialize)]
struct ProcessExitedPayload {
    key: String,
    code: Option<i32>,
}

#[cfg(target_os = "macos")]
fn launch_macos_app_bundle(app_bundle_path: &Path, title: &str) -> Result<(), String> {
    let mut command = Command::new("open");
    command
        .arg("-n")
        .arg("-g")
        .arg("-a")
        .arg(app_bundle_path)
        .arg("--args")
        .arg("--title")
        .arg(title);
    command
        .spawn()
        .map_err(|e| format!("Failed to launch app bundle with open: {}", e))?;
    Ok(())
}

fn kill_pid(pid: u32) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let pid_str = pid.to_string();
        let output = Command::new("taskkill")
            .args(["/F", "/T", "/PID", pid_str.as_str()])
            .output()
            .map_err(|e| format!("Failed to execute taskkill: {}", e))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Failed to stop process {}: {}",
                pid,
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        // The process was spawned as its own process group leader (pgid == pid),
        // so signalling -pid stops the runner and anything it started.
        let target = format!("-{}", pid);
        let output = Command::new("kill")
            .args(["-TERM", target.as_str()])
            .output()
            .map_err(|e| format!("Failed to execute kill: {}", e))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Failed to stop process {}: {}",
                pid,
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

/// Starts a dummy runner for the given game.
///
/// When `working_dir` is provided (Steam mode) the executable is launched from
/// that folder; otherwise it is resolved inside the app's `games/<app_id>/`
/// folder. Returns the spawned PID (or `None` for macOS `.app` bundles).
#[tauri::command(rename_all = "snake_case")]
pub async fn start_game_process(
    handle: AppHandle,
    key: String,
    title: String,
    app_id: String,
    executable_name: String,
    working_dir: Option<String>,
) -> Result<Option<u32>, String> {
    validate_app_id(&app_id)?;
    let normalized = normalize_relative_executable(&executable_name)?;
    let (_, filename) = split_relative_executable(&normalized);

    // For Steam entries `working_dir` is the game root (`common/<install_dir>`)
    // and the executable may live in a sub-folder. For normal/manual entries the
    // folder is derived from the app directory and already includes sub-folders.
    let (working_folder, executable_path): (PathBuf, PathBuf) = match working_dir {
        Some(dir) if !dir.trim().is_empty() => {
            let base = PathBuf::from(dir.trim());
            let (parent, _) = split_relative_executable(&normalized);
            let exe_path = if parent.is_empty() {
                base.join(&filename)
            } else {
                base.join(&parent).join(&filename)
            };
            (base, exe_path)
        }
        _ => {
            let exe_dir = current_exe_dir()?;
            let folder = game_folder_for(&exe_dir, app_id.trim(), &normalized);
            let exe_path = folder.join(&filename);
            (folder, exe_path)
        }
    };

    if !executable_path.is_file() {
        return Err(format!(
            "Executable not found: {}. Recreate the dummy game first.",
            executable_path.display()
        ));
    }

    {
        let map = running().lock().map_err(|_| "Process state is poisoned".to_string())?;
        if let Some(existing) = map.get(&key) {
            return Ok(existing.pid);
        }
    }

    if is_app_bundle(&filename) {
        #[cfg(target_os = "macos")]
        {
            let bundle_path = executable_path.clone();
            launch_macos_app_bundle(&bundle_path, &title)?;
            let pattern = format!("{}/Contents/MacOS", bundle_path.display());
            let mut map = running().lock().map_err(|_| "Process state is poisoned".to_string())?;
            map.insert(
                key,
                RunningProcess {
                    pid: None,
                    kill_pattern: Some(pattern),
                },
            );
            return Ok(None);
        }
        #[cfg(not(target_os = "macos"))]
        {
            return Err("App bundle launches are only supported on macOS".to_string());
        }
    }

    let mut cmd = Command::new(&executable_path);
    cmd.args(["--title", title.as_str()]).current_dir(&working_folder);

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start process {}: {}", executable_path.display(), e))?;
    let pid = child.id();

    {
        let mut map = running().lock().map_err(|_| "Process state is poisoned".to_string())?;
        map.insert(
            key.clone(),
            RunningProcess {
                pid: Some(pid),
                kill_pattern: None,
            },
        );
    }

    // Reap the child and let the UI know when it exits on its own.
    let handle_for_thread = handle.clone();
    let key_for_thread = key.clone();
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|status| status.code());
        if let Ok(mut map) = running().lock() {
            if map.get(&key_for_thread).and_then(|p| p.pid) == Some(pid) {
                map.remove(&key_for_thread);
            }
        }
        let _ = handle_for_thread.emit(
            "game-process-exited",
            ProcessExitedPayload {
                key: key_for_thread,
                code,
            },
        );
    });

    Ok(Some(pid))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn stop_game_process(key: String) -> Result<(), String> {
    let entry = {
        let mut map = running().lock().map_err(|_| "Process state is poisoned".to_string())?;
        map.remove(&key)
    };
    let Some(entry) = entry else {
        // Nothing tracked (already exited or never started): treat as stopped.
        return Ok(());
    };

    if let Some(pid) = entry.pid {
        return kill_pid(pid);
    }

    if let Some(pattern) = entry.kill_pattern {
        #[cfg(target_os = "macos")]
        {
            let output = Command::new("pkill")
                .args(["-f", &pattern])
                .output()
                .map_err(|e| format!("Failed to execute pkill: {}", e))?;
            if output.status.success() || output.status.code() == Some(1) {
                return Ok(());
            }
            return Err(format!(
                "Failed to stop process: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        #[cfg(not(target_os = "macos"))]
        let _ = pattern;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_nothing_for_unknown_keys() {
        // Sanity check for the shared map initialization used by stop/start.
        assert!(running().lock().unwrap().is_empty());
    }
}
