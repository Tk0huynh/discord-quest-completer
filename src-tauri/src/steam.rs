use crate::config::{
    find_steam_entry, load_app_config, save_app_config, AppConfig, SteamEntry,
};
use crate::executable::{
    create_dummy_executable, is_app_bundle, normalize_relative_executable,
    resolve_runner_template, split_relative_executable, validate_app_id, validate_folder_name,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

/// Marker written into every generated appmanifest so cleanup can verify that
/// the file is still the dummy created by this app (and not a real Steam
/// manifest that replaced it later).
pub const ACF_MARKER_KEY: &str = "DQCDummy";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SteamLibrary {
    pub steamapps_path: String,
    pub steam_root: String,
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateSteamEntryParams {
    pub app_id: String,
    pub steam_app_id: String,
    pub game_name: String,
    pub install_dir: String,
    pub executable_name: String,
    pub steamapps_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoveSteamEntryResult {
    pub config: AppConfig,
    pub warnings: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum VdfToken {
    Str(String),
    Open,
    Close,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn validate_steam_app_id(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Steam AppID cannot be empty".to_string());
    }
    if trimmed.len() > 10 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("Invalid Steam AppID: {}", input));
    }
    if trimmed.chars().all(|c| c == '0') {
        return Err("Invalid Steam AppID: 0".to_string());
    }
    Ok(trimmed.to_string())
}

fn clean_game_name(input: &str) -> Result<String, String> {
    let cleaned: String = input
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return Err("Game name cannot be empty".to_string());
    }
    if cleaned.chars().count() > 200 {
        return Err("Game name is too long (max 200 characters)".to_string());
    }
    Ok(cleaned)
}

fn vdf_escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn build_acf(
    steam_app_id: &str,
    name: &str,
    install_dir: &str,
    size_on_disk: u64,
    last_updated: u64,
) -> String {
    format!(
        r#""AppState"
{{
	"appid"		"{appid}"
	"Universe"		"1"
	"LauncherPath"		"steam.exe"
	"name"		"{name}"
	"StateFlags"		"4"
	"installdir"		"{installdir}"
	"LastUpdated"		"{last_updated}"
	"SizeOnDisk"		"{size_on_disk}"
	"StagingSize"		"0"
	"buildid"		"0"
	"LastOwner"		"0"
	"UpdateResult"		"0"
	"BytesToDownload"		"0"
	"BytesDownloaded"		"0"
	"BytesToStage"		"0"
	"BytesStaged"		"0"
	"TargetBuildID"		"0"
	"AutoUpdateBehavior"		"0"
	"AllowOtherDownloadsWhileRunning"		"0"
	"ScheduledAutoUpdate"		"0"
	"{marker}"		"1"
}}
"#,
        appid = vdf_escape(steam_app_id),
        name = vdf_escape(name),
        installdir = vdf_escape(install_dir),
        last_updated = last_updated,
        size_on_disk = size_on_disk,
        marker = ACF_MARKER_KEY,
    )
}

fn tokenize_vdf(content: &str) -> Vec<VdfToken> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = content.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '{' {
            tokens.push(VdfToken::Open);
            i += 1;
        } else if c == '}' {
            tokens.push(VdfToken::Close);
            i += 1;
        } else if c == '"' {
            let mut value = String::new();
            i += 1;
            while i < chars.len() {
                let ch = chars[i];
                if ch == '\\' && i + 1 < chars.len() {
                    match chars[i + 1] {
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        'n' => value.push('\n'),
                        't' => value.push('\t'),
                        other => value.push(other),
                    }
                    i += 2;
                } else if ch == '"' {
                    i += 1;
                    break;
                } else {
                    value.push(ch);
                    i += 1;
                }
            }
            tokens.push(VdfToken::Str(value));
        } else {
            i += 1;
        }
    }
    tokens
}

/// Extracts every `"path" "..."` entry from a Steam `libraryfolders.vdf`.
pub fn parse_library_folders_vdf(content: &str) -> Vec<String> {
    let tokens = tokenize_vdf(content);
    let mut paths = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i] {
            VdfToken::Open => {
                depth += 1;
                i += 1;
            }
            VdfToken::Close => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            VdfToken::Str(key) => {
                if let Some(VdfToken::Str(value)) = tokens.get(i + 1) {
                    if depth == 2 && key.eq_ignore_ascii_case("path") && !value.trim().is_empty() {
                        paths.push(value.trim().to_string());
                    }
                    i += 2;
                } else {
                    i += 1;
                }
            }
        }
    }
    paths
}

pub fn parse_reg_query_output(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if !trimmed.to_ascii_lowercase().starts_with("steampath") {
            continue;
        }
        if let Some(idx) = trimmed.find("REG_SZ") {
            let value = trimmed[idx + "REG_SZ".len()..].trim();
            if !value.is_empty() {
                return Some(value.replace('/', "\\"));
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn candidate_steam_roots() -> Vec<(PathBuf, String)> {
    let mut roots: Vec<(PathBuf, String)> = Vec::new();

    let reg_output = std::process::Command::new("reg")
        .args([
            "query",
            "HKCU\\Software\\Valve\\Steam",
            "/v",
            "SteamPath",
        ])
        .output();
    if let Ok(output) = reg_output {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(path) = parse_reg_query_output(&text) {
                roots.push((PathBuf::from(path), "registry".to_string()));
            }
        }
    }

    for env_key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(base) = std::env::var(env_key) {
            roots.push((PathBuf::from(base).join("Steam"), "default".to_string()));
        }
    }
    roots.push((PathBuf::from(r"C:\Program Files (x86)\Steam"), "default".to_string()));

    roots
}

#[cfg(not(target_os = "windows"))]
fn candidate_steam_roots() -> Vec<(PathBuf, String)> {
    let mut roots = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        let home = PathBuf::from(home);
        roots.push((home.join(".steam/steam"), "default".to_string()));
        roots.push((home.join(".local/share/Steam"), "default".to_string()));
        roots.push((
            home.join("Library/Application Support/Steam"),
            "default".to_string(),
        ));
    }
    roots
}

fn push_library(
    libraries: &mut Vec<SteamLibrary>,
    seen: &mut HashSet<String>,
    steamapps: PathBuf,
    steam_root: &Path,
    source: &str,
) {
    if !steamapps.is_dir() {
        return;
    }
    let key = steamapps
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    if !seen.insert(key) {
        return;
    }
    libraries.push(SteamLibrary {
        steamapps_path: steamapps.to_string_lossy().to_string(),
        steam_root: steam_root.to_string_lossy().to_string(),
        source: source.to_string(),
    });
}

#[tauri::command(rename_all = "snake_case")]
pub fn detect_steam_libraries() -> Vec<SteamLibrary> {
    find_steam_libraries()
}

#[tauri::command(rename_all = "snake_case")]
pub fn remember_steam_library(app: AppHandle, path: String) -> Result<AppConfig, String> {
    let steamapps = validate_steamapps_dir(&path)?;
    let mut config = load_app_config(&app)?;
    config.steam_library = Some(steamapps.to_string_lossy().to_string());
    save_app_config(&app, &config)?;
    Ok(config)
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_steam_dummy(
    app: AppHandle,
    params: CreateSteamEntryParams,
) -> Result<SteamEntry, String> {
    create_steam_entry(&app, &params)
}

#[tauri::command(rename_all = "snake_case")]
pub fn remove_steam_dummy(
    app: AppHandle,
    app_id: String,
) -> Result<RemoveSteamEntryResult, String> {
    remove_steam_entry(&app, &app_id)
}

/// Detects Steam libraries from the registry (Windows), the default install
/// locations and `libraryfolders.vdf`. Returns only folders that exist.
pub fn find_steam_libraries() -> Vec<SteamLibrary> {
    let mut libraries = Vec::new();
    let mut seen = HashSet::new();

    for (root, source) in candidate_steam_roots() {
        let default_steamapps = root.join("steamapps");
        push_library(&mut libraries, &mut seen, default_steamapps.clone(), &root, &source);

        let vdf_path = default_steamapps.join("libraryfolders.vdf");
        if let Ok(content) = fs::read_to_string(&vdf_path) {
            for lib_path in parse_library_folders_vdf(&content) {
                let lib_root = PathBuf::from(&lib_path);
                let is_steamapps = lib_root
                    .file_name()
                    .map(|n| n.to_string_lossy().eq_ignore_ascii_case("steamapps"))
                    .unwrap_or(false);
                let steamapps = if is_steamapps {
                    lib_root.clone()
                } else {
                    lib_root.join("steamapps")
                };
                push_library(
                    &mut libraries,
                    &mut seen,
                    steamapps,
                    &lib_root,
                    "libraryfolders.vdf",
                );
            }
        }
    }

    libraries
}

pub fn validate_steamapps_dir(path: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Steam library path cannot be empty".to_string());
    }
    let path = PathBuf::from(trimmed);
    if !path.is_dir() {
        return Err(format!(
            "Steam library folder does not exist: {}",
            path.display()
        ));
    }
    let is_steamapps = path
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case("steamapps"))
        .unwrap_or(false);
    if !is_steamapps {
        return Err(
            "The selected folder must be a Steam 'steamapps' folder (for example .../Steam/steamapps)"
                .to_string(),
        );
    }
    Ok(path)
}

pub fn create_steam_entry(
    app: &AppHandle,
    params: &CreateSteamEntryParams,
) -> Result<SteamEntry, String> {
    let app_id = params.app_id.trim();
    validate_app_id(app_id)?;
    let steam_app_id = validate_steam_app_id(&params.steam_app_id)?;
    let install_dir = validate_folder_name(&params.install_dir)?;
    if install_dir.eq_ignore_ascii_case("common") {
        return Err("Install folder cannot be named 'common'".to_string());
    }
    let normalized_exe = normalize_relative_executable(&params.executable_name)?;
    let (exe_parent, exe_filename) = split_relative_executable(&normalized_exe);
    if is_app_bundle(&exe_filename) {
        return Err("macOS .app bundles are not supported in Steam mode".to_string());
    }
    let game_name = clean_game_name(&params.game_name)?;
    let steamapps = validate_steamapps_dir(&params.steamapps_path)?;

    let mut config = load_app_config(app)?;
    if find_steam_entry(&config, app_id).is_some() {
        return Err(
            "This game already has a Steam dummy configured. Remove it before creating a new one."
                .to_string(),
        );
    }
    if let Some(existing) = config
        .steam_entries
        .iter()
        .find(|entry| entry.steam_app_id == steam_app_id)
    {
        return Err(format!(
            "Steam AppID {} is already used by the configured entry for '{}'.",
            steam_app_id, existing.game_name
        ));
    }

    let game_dir = steamapps.join("common").join(&install_dir);
    let acf_path = steamapps.join(format!("appmanifest_{}.acf", steam_app_id));
    if acf_path.exists() {
        return Err(format!(
            "{} already exists. Refusing to overwrite an existing Steam manifest.",
            acf_path.display()
        ));
    }
    if game_dir.exists() {
        return Err(format!(
            "Folder {} already exists. Refusing to touch an existing game folder.",
            game_dir.display()
        ));
    }

    // `game_dir` is the game root (`common/<install_dir>`); when the executable
    // lives in a sub-folder the runner is copied there, mirroring the layout
    // the cleanup routine expects.
    let exe_dir = if exe_parent.is_empty() {
        game_dir.clone()
    } else {
        game_dir.join(&exe_parent)
    };
    let runner_template = resolve_runner_template(app)?;
    let executable_path = match create_dummy_executable(
        &exe_dir,
        &exe_filename,
        Some(&game_name),
        &runner_template,
    ) {
        Ok(path) => path,
        Err(e) => {
            let _ = fs::remove_dir_all(&game_dir);
            return Err(e);
        }
    };

    let size_on_disk = fs::metadata(&executable_path)
        .map(|meta| meta.len())
        .unwrap_or(0);
    let now = now_unix();
    let acf = build_acf(&steam_app_id, &game_name, &install_dir, size_on_disk, now);

    let write_result = (|| -> Result<(), String> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&acf_path)
            .map_err(|e| format!("Failed to create {}: {}", acf_path.display(), e))?;
        file.write_all(acf.as_bytes())
            .map_err(|e| format!("Failed to write {}: {}", acf_path.display(), e))
    })();
    if let Err(e) = write_result {
        let _ = fs::remove_file(&acf_path);
        let _ = fs::remove_dir_all(&game_dir);
        return Err(e);
    }

    let entry = SteamEntry {
        app_id: app_id.to_string(),
        steam_app_id,
        game_name,
        install_dir,
        executable_name: normalized_exe,
        steamapps_path: steamapps.to_string_lossy().to_string(),
        game_dir: game_dir.to_string_lossy().to_string(),
        executable_path: executable_path.to_string_lossy().to_string(),
        acf_path: acf_path.to_string_lossy().to_string(),
        created_at: now,
    };
    config.steam_entries.push(entry.clone());
    config.steam_library = Some(steamapps.to_string_lossy().to_string());
    if let Err(e) = save_app_config(app, &config) {
        let _ = fs::remove_file(&acf_path);
        let _ = fs::remove_dir_all(&game_dir);
        return Err(e);
    }
    Ok(entry)
}

/// Deletes only the files created by `create_steam_entry`: the generated
/// appmanifest (only if it still contains our marker) and the dummy
/// executable inside the tracked game folder. Empty folders are removed;
/// anything else is left untouched and reported as a warning.
pub fn remove_steam_entry(app: &AppHandle, app_id: &str) -> Result<RemoveSteamEntryResult, String> {
    validate_app_id(app_id)?;
    let mut config = load_app_config(app)?;
    let entry = find_steam_entry(&config, app_id)
        .cloned()
        .ok_or_else(|| "No Steam dummy is configured for this game".to_string())?;

    let steamapps = PathBuf::from(&entry.steamapps_path);
    if !steamapps.is_dir() {
        return Err(format!(
            "Steam library folder was not found: {}. Nothing was deleted.",
            steamapps.display()
        ));
    }

    let acf_path = steamapps.join(format!("appmanifest_{}.acf", entry.steam_app_id));
    let mut acf_is_ours = false;
    if acf_path.exists() {
        let content = fs::read_to_string(&acf_path)
            .map_err(|e| format!("Failed to read {}: {}", acf_path.display(), e))?;
        if !content.contains(ACF_MARKER_KEY) {
            return Err(
                "The Steam manifest no longer looks like the dummy created by this app. Nothing was deleted."
                    .to_string(),
            );
        }
        acf_is_ours = true;
    }

    let install_dir = validate_folder_name(&entry.install_dir)?;
    let normalized_exe = normalize_relative_executable(&entry.executable_name)?;
    let game_dir = steamapps.join("common").join(&install_dir);
    let (parent_rel, filename) = split_relative_executable(&normalized_exe);
    let exe_path = if parent_rel.is_empty() {
        game_dir.join(&filename)
    } else {
        game_dir.join(&parent_rel).join(&filename)
    };
    if !exe_path.starts_with(&game_dir) {
        return Err("Refusing to delete a file outside the tracked game folder".to_string());
    }

    let mut warnings = Vec::new();
    if exe_path.exists() {
        fs::remove_file(&exe_path).map_err(|e| {
            format!(
                "Failed to delete dummy executable {}: {}",
                exe_path.display(),
                e
            )
        })?;
    }

    // Remove now-empty folders from the executable's folder up to game_dir.
    let mut current = exe_path.parent().map(|p| p.to_path_buf());
    while let Some(dir) = current {
        if !dir.starts_with(&game_dir) {
            break;
        }
        if fs::remove_dir(&dir).is_err() {
            break; // not empty or already gone
        }
        if dir == game_dir {
            break;
        }
        current = dir.parent().map(|p| p.to_path_buf());
    }
    if game_dir.exists() {
        warnings.push(format!(
            "Folder still contains other files and was left in place: {}",
            game_dir.display()
        ));
    }

    if acf_is_ours {
        fs::remove_file(&acf_path)
            .map_err(|e| format!("Failed to delete {}: {}", acf_path.display(), e))?;
    }

    config.steam_entries.retain(|e| e.app_id != entry.app_id);
    save_app_config(app, &config)?;
    Ok(RemoveSteamEntryResult { config, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_library_folders_vdf() {
        let vdf = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"contentid"		"123456789"
		"totalsize"		"0"
		"apps"
		{
			"228980"		"123"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"apps"
		{
		}
	}
	// a comment with "path" "E:\\Fake"
}
"#;
        assert_eq!(
            parse_library_folders_vdf(vdf),
            vec![
                "C:\\Program Files (x86)\\Steam".to_string(),
                "D:\\SteamLibrary".to_string()
            ]
        );
        assert!(parse_library_folders_vdf("").is_empty());
        assert!(parse_library_folders_vdf("not a vdf").is_empty());
    }

    #[test]
    fn parses_reg_query_output() {
        let output = "\r\nHKEY_CURRENT_USER\\Software\\Valve\\Steam\r\n    SteamPath    REG_SZ    c:/program files (x86)/steam\r\n    SteamExe    REG_SZ    C:/Program Files (x86)/Steam/steam.exe\r\n\r\n";
        assert_eq!(
            parse_reg_query_output(output).as_deref(),
            Some("c:\\program files (x86)\\steam")
        );
        assert_eq!(parse_reg_query_output("no keys here"), None);
    }

    #[test]
    fn validates_steam_app_ids() {
        assert_eq!(validate_steam_app_id(" 1671210 ").unwrap(), "1671210");
        assert!(validate_steam_app_id("").is_err());
        assert!(validate_steam_app_id("0").is_err());
        assert!(validate_steam_app_id("12a").is_err());
        assert!(validate_steam_app_id("12345678901").is_err());
    }

    #[test]
    fn builds_acf_with_marker_and_escaped_values() {
        let acf = build_acf("1671210", "Shift \"At\" Midnight", "Shift At Midnight", 1024, 1900000000);
        assert!(acf.starts_with("\"AppState\"\n{\n"));
        assert!(acf.contains("\"appid\"\t\t\"1671210\""));
        assert!(acf.contains("\"name\"\t\t\"Shift \\\"At\\\" Midnight\""));
        assert!(acf.contains("\"installdir\"\t\t\"Shift At Midnight\""));
        assert!(acf.contains("\"StateFlags\"\t\t\"4\""));
        assert!(acf.contains("\"DQCDummy\"\t\t\"1\""));
        assert!(acf.contains("\"SizeOnDisk\"\t\t\"1024\""));
    }
}
