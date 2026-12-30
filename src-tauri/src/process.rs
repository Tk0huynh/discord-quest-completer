use crate::executable::{
    current_exe_dir, game_folder_for, is_app_bundle, normalize_relative_executable,
    split_relative_executable, validate_app_id,
};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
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

/// Number of dummy processes currently tracked as running.
pub fn running_count() -> usize {
    running().lock().map(|map| map.len()).unwrap_or(0)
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
            drop(map);
            crate::gamepad::reconcile_and_wait(&handle);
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
    crate::gamepad::reconcile_and_wait(&handle);

    // Reap the child and let the UI know when it exits on its own.
    let handle_for_thread = handle.clone();
    let key_for_thread = key.clone();
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|status| status.code());
        let mut removed = false;
        if let Ok(mut map) = running().lock() {
            if map.get(&key_for_thread).and_then(|p| p.pid) == Some(pid) {
                map.remove(&key_for_thread);
                removed = true;
            }
        }
        if removed {
            crate::gamepad::reconcile(&handle_for_thread);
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
pub async fn stop_game_process(handle: AppHandle, key: String) -> Result<(), String> {
    let entry = {
        let mut map = running().lock().map_err(|_| "Process state is poisoned".to_string())?;
        map.remove(&key)
    };
    if entry.is_some() {
        crate::gamepad::reconcile_and_wait(&handle);
    }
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

// ---- Discord client detection ----------------------------------------------

#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
pub struct DiscordClientStatus {
    pub official_running: bool,
    pub other_clients: Vec<String>,
    pub error: Option<String>,
}

/// Executable stems (lowercase, `.exe` stripped) used by the official Discord
/// desktop app. Discord only credits "play a game" quests from its own client.
const OFFICIAL_STEMS: &[&str] = &["discord", "discordptb", "discordcanary"];

/// Process name fragments of popular third-party clients. They can show Rich
/// Presence (for example through arRPC), but Discord does not credit play
/// quests from them.
const OTHER_CLIENTS: &[(&str, &str)] = &[
    ("legcord", "Legcord"),
    ("vesktop", "Vesktop"),
    ("armcord", "ArmCord"),
    ("equibop", "Equibop"),
    ("webcord", "WebCord"),
    ("dorion", "Dorion"),
];

fn basename_lower(raw: &str) -> String {
    let normalized = raw.trim().trim_matches('"').replace('\\', "/");
    normalized
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Classifies process names (image names on Windows, executable names or paths
/// on Unix) into whether the official Discord desktop client is running and
/// which known third-party clients are running instead.
pub fn classify_processes<I, S>(names: I) -> (bool, Vec<String>)
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut official = false;
    let mut others = BTreeSet::new();

    for raw in names {
        let base = basename_lower(raw.as_ref());
        if base.is_empty() {
            continue;
        }
        let stem = base.strip_suffix(".exe").unwrap_or(&base);
        if OFFICIAL_STEMS.contains(&stem) || base.starts_with("discord helper") {
            official = true;
            continue;
        }
        for (marker, label) in OTHER_CLIENTS {
            if base.contains(marker) {
                others.insert((*label).to_string());
            }
        }
    }

    (official, others.into_iter().collect())
}

#[cfg(target_os = "windows")]
fn list_process_names() -> Result<Vec<String>, String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Could not run tasklist: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "tasklist failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout
        .lines()
        .filter_map(|line| line.split(',').next())
        .map(|field| field.trim().trim_matches('"').to_string())
        .filter(|name| !name.is_empty() && !name.starts_with("INFO:"))
        .collect())
}

#[cfg(not(target_os = "windows"))]
fn list_process_names() -> Result<Vec<String>, String> {
    let output = Command::new("ps")
        .args(["-eo", "comm="])
        .output()
        .map_err(|e| format!("Could not run ps: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "ps failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect())
}

pub fn find_discord_clients() -> DiscordClientStatus {
    match list_process_names() {
        Ok(names) => {
            let (official_running, other_clients) = classify_processes(names);
            DiscordClientStatus {
                official_running,
                other_clients,
                error: None,
            }
        }
        Err(error) => DiscordClientStatus {
            official_running: false,
            other_clients: Vec::new(),
            error: Some(error),
        },
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn detect_discord_clients() -> DiscordClientStatus {
    find_discord_clients()
}

// ---- Official Discord launcher ---------------------------------------------

pub const OFFICIAL_DISCORD_DOWNLOAD_URL: &str = "https://discord.com/download";

/// Looks for the official Discord installer/updater inside a `%LOCALAPPDATA%`
/// style directory. The same layout is used on every platform so it can be
/// unit-tested everywhere; only Windows calls it with a real path.
fn find_official_discord_launcher_in(local_app_data: &Path) -> Option<PathBuf> {
    for folder in ["Discord", "DiscordPTB", "DiscordCanary"] {
        let update = local_app_data.join(folder).join("Update.exe");
        if update.is_file() {
            return Some(update);
        }
    }
    None
}

fn official_discord_process_name(launcher: &Path) -> &'static str {
    match launcher
        .parent()
        .and_then(|parent| parent.file_name())
        .and_then(|name| name.to_str())
    {
        Some("DiscordPTB") => "DiscordPTB.exe",
        Some("DiscordCanary") => "DiscordCanary.exe",
        _ => "Discord.exe",
    }
}

#[cfg(target_os = "windows")]
fn launch_installed_official_discord() -> Result<bool, String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        return Ok(false);
    };
    let Some(updater) = find_official_discord_launcher_in(Path::new(&local_app_data)) else {
        return Ok(false);
    };
    Command::new(&updater)
        .args(["--processStart", official_discord_process_name(&updater)])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Could not launch the installed Discord app: {}", e))?;
    Ok(true)
}

#[cfg(target_os = "macos")]
fn launch_installed_official_discord() -> Result<bool, String> {
    for app in ["Discord", "Discord PTB", "Discord Canary"] {
        if Path::new(&format!("/Applications/{}.app", app)).exists() {
            Command::new("open")
                .args(["-a", app])
                .spawn()
                .map_err(|e| format!("Could not launch {}: {}", app, e))?;
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn launch_installed_official_discord() -> Result<bool, String> {
    Ok(false)
}

/// Opens the official Discord desktop client if it is installed, otherwise
/// opens the official download page. Returns `running`, `launched` or
/// `download` so the UI can explain what happened.
#[tauri::command(rename_all = "snake_case")]
pub fn open_official_discord(app: AppHandle) -> Result<String, String> {
    if find_discord_clients().official_running {
        return Ok("running".to_string());
    }
    if launch_installed_official_discord()? {
        return Ok("launched".to_string());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(OFFICIAL_DISCORD_DOWNLOAD_URL, None::<&str>)
        .map_err(|e| format!("Could not open the Discord download page: {}", e))?;
    Ok("download".to_string())
}

#[cfg(test)]
mod discord_client_tests {
    use super::*;

    #[test]
    fn recognises_official_clients() {
        let (official, others) = classify_processes([
            "Discord.exe",
            "DiscordPTB.exe",
            "DiscordCanary.exe",
            "Discord Helper (Renderer).exe",
            "explorer.exe",
            "discord-quest-completer.exe",
        ]);
        assert!(official);
        assert!(others.is_empty());
    }

    #[test]
    fn reports_third_party_clients_without_official() {
        let (official, others) =
            classify_processes(["Legcord.exe", "Legcord.exe", "chrome.exe", "WebView2.exe"]);
        assert!(!official);
        assert_eq!(others, vec!["Legcord".to_string()]);
    }

    #[test]
    fn official_and_third_party_can_coexist() {
        let (official, others) =
            classify_processes(["Discord.exe", "Vesktop.exe", "Dorion.exe"]);
        assert!(official);
        assert_eq!(others, vec!["Dorion".to_string(), "Vesktop".to_string()]);
    }

    #[test]
    fn handles_unix_paths() {
        let (official, others) = classify_processes([
            "/Applications/Vesktop.app/Contents/MacOS/Vesktop",
            "/opt/discord/Discord",
        ]);
        assert!(official);
        assert_eq!(others, vec!["Vesktop".to_string()]);
    }

    #[test]
    fn ignores_own_process_and_unrelated_names() {
        let (official, others) = classify_processes([
            "discord-quest-completer.exe",
            "Teams.exe",
            "slack.exe",
            "",
        ]);
        assert!(!official);
        assert!(others.is_empty());
    }

    #[test]
    fn finds_installed_official_discord_updater() {
        let root = std::env::temp_dir().join(format!("dqc-discord-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert!(find_official_discord_launcher_in(&root).is_none());

        let ptb = root.join("DiscordPTB");
        std::fs::create_dir_all(&ptb).unwrap();
        std::fs::write(ptb.join("Update.exe"), b"stub").unwrap();
        let launcher = find_official_discord_launcher_in(&root).expect("PTB launcher");
        assert_eq!(launcher, ptb.join("Update.exe"));
        assert_eq!(official_discord_process_name(&launcher), "DiscordPTB.exe");

        let stable = root.join("Discord");
        std::fs::create_dir_all(&stable).unwrap();
        std::fs::write(stable.join("Update.exe"), b"stub").unwrap();
        let launcher = find_official_discord_launcher_in(&root).expect("stable launcher");
        assert_eq!(launcher, stable.join("Update.exe"));
        assert_eq!(official_discord_process_name(&launcher), "Discord.exe");

        let _ = std::fs::remove_dir_all(&root);
    }
}
