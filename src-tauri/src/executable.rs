use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{path::BaseDirectory, AppHandle, Manager};

const INVALID_PATH_CHARS: &[char] = &['<', '>', ':', '"', '|', '?', '*'];

pub fn runner_resource_name() -> &'static str {
    #[cfg(target_os = "windows")]
    let runner_name = "data/src-win.exe";

    #[cfg(target_os = "linux")]
    let runner_name = "data/src-linux";

    #[cfg(target_os = "macos")]
    let runner_name = "data/src-darwin";

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    let runner_name = "data/src-linux";

    runner_name
}

pub fn is_app_bundle(executable_name: &str) -> bool {
    cfg!(target_os = "macos") && executable_name.ends_with(".app")
}

pub fn bundle_binary_name(app_name: &str) -> String {
    app_name
        .strip_suffix(".app")
        .unwrap_or(app_name)
        .to_string()
}

pub fn resolve_runner_template(handle: &AppHandle) -> Result<PathBuf, String> {
    handle
        .path()
        .resolve(runner_resource_name(), BaseDirectory::Resource)
        .map_err(|e| format!("Failed to resolve runner template: {}", e))
}

pub fn current_exe_dir() -> Result<PathBuf, String> {
    let exe_path = env::current_exe().map_err(|e| format!("Failed to locate current executable: {}", e))?;
    let parent = exe_path
        .parent()
        .ok_or_else(|| "Failed to determine application directory".to_string())?;
    Ok(parent.to_path_buf())
}

pub fn validate_app_id(app_id: &str) -> Result<(), String> {
    let trimmed = app_id.trim();
    if trimmed.is_empty() {
        return Err("Application ID cannot be empty".to_string());
    }
    if trimmed.len() > 25 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("Invalid application ID: {}", app_id));
    }
    Ok(())
}

fn is_reserved_windows_name(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or(segment)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = stem.as_bytes();
    if bytes.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) {
        return bytes[3].is_ascii_digit() && bytes[3] != b'0';
    }
    false
}

fn validate_path_segment(raw: &str) -> Result<String, String> {
    let segment = raw.trim();
    if segment.is_empty() {
        return Err("Executable path contains an empty folder or file name".to_string());
    }
    if segment == "." || segment == ".." {
        return Err("Executable path cannot contain '.' or '..'".to_string());
    }
    if segment
        .chars()
        .any(|c| c.is_control() || INVALID_PATH_CHARS.contains(&c))
    {
        return Err(format!(
            "Path segment contains characters that are not allowed: {}",
            segment
        ));
    }
    if segment.ends_with(' ') || segment.ends_with('.') {
        return Err(format!(
            "Path segment cannot end with a space or a dot: {}",
            segment
        ));
    }
    if is_reserved_windows_name(segment) {
        return Err(format!("Path segment uses a reserved name: {}", segment));
    }
    Ok(segment.to_string())
}

/// Validates a single folder name (no separators, no traversal, no reserved names).
pub fn validate_folder_name(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.contains('/') || trimmed.contains('\\') {
        return Err("Folder name cannot contain path separators".to_string());
    }
    if trimmed.len() > 100 {
        return Err("Folder name is too long (max 100 characters)".to_string());
    }
    validate_path_segment(trimmed)
}

/// Validates a path relative to the dummy game folder and returns it with `/`
/// separators. Rejects absolute paths, `..`, drive letters and characters that
/// are invalid on Windows.
pub fn normalize_relative_executable(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Executable path cannot be empty".to_string());
    }
    if trimmed.len() > 240 {
        return Err("Executable path is too long (max 240 characters)".to_string());
    }
    let unified = trimmed.replace('\\', "/");
    if unified.starts_with('/') {
        return Err("Executable path must be relative to the game folder".to_string());
    }
    let mut segments = Vec::new();
    for raw in unified.split('/') {
        segments.push(validate_path_segment(raw)?);
    }
    Ok(segments.join("/"))
}

/// Splits a normalized relative executable into (`parent/folders`, `file name`).
pub fn split_relative_executable(normalized: &str) -> (String, String) {
    match normalized.rsplit_once('/') {
        Some((parent, file)) => (parent.to_string(), file.to_string()),
        None => (String::new(), normalized.to_string()),
    }
}

pub fn game_folder_for(exe_dir: &Path, app_id: &str, normalized: &str) -> PathBuf {
    let (parent, _) = split_relative_executable(normalized);
    let base = exe_dir.join("games").join(app_id);
    if parent.is_empty() {
        base
    } else {
        base.join(parent)
    }
}

pub fn game_executable_path(exe_dir: &Path, app_id: &str, normalized: &str) -> PathBuf {
    let (_, file) = split_relative_executable(normalized);
    game_folder_for(exe_dir, app_id, normalized).join(file)
}

#[cfg(target_os = "macos")]
fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(target_os = "macos")]
fn make_macos_app_bundle(
    app_bundle_path: &Path,
    app_name: &str,
    display_name: &str,
    runner_template: &Path,
) -> Result<PathBuf, String> {
    let binary_name = bundle_binary_name(app_name);
    let macos_dir = app_bundle_path.join("Contents/MacOS");
    fs::create_dir_all(&macos_dir)
        .map_err(|e| format!("Failed to create app bundle directories: {}", e))?;

    let target_executable_path = macos_dir.join(&binary_name);
    fs::copy(runner_template, &target_executable_path)
        .map_err(|e| format!("Failed to copy dummy executable: {}", e))?;

    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&target_executable_path)
            .map_err(|e| format!("Failed to read executable permissions: {}", e))?
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&target_executable_path, permissions)
            .map_err(|e| format!("Failed to set executable permissions: {}", e))?;
    }

    let info_plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key>
    <string>{display_name}</string>
    <key>CFBundleExecutable</key>
    <string>{binary_name}</string>
    <key>CFBundleIdentifier</key>
    <string>me.markterence.discordquestcompleter.dummy</string>
    <key>CFBundleName</key>
    <string>{display_name}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
</dict>
</plist>
"#,
        display_name = xml_escape(display_name),
        binary_name = xml_escape(&binary_name),
    );

    fs::write(app_bundle_path.join("Contents/Info.plist"), info_plist)
        .map_err(|e| format!("Failed to write Info.plist: {}", e))?;

    Ok(target_executable_path)
}

fn make_executable_on_unix(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)
            .map_err(|e| format!("Failed to get file metadata: {}", e))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms)
            .map_err(|e| format!("Failed to set executable permissions: {}", e))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Copies the dummy runner into `game_dir`, creating folders as needed.
/// Returns the path of the file that should be launched.
pub fn create_dummy_executable(
    game_dir: &Path,
    normalized: &str,
    display_name: Option<&str>,
    runner_template: &Path,
) -> Result<PathBuf, String> {
    let (_, filename) = split_relative_executable(normalized);
    fs::create_dir_all(game_dir)
        .map_err(|e| format!("Failed to create game folder {}: {}", game_dir.display(), e))?;

    #[cfg(target_os = "macos")]
    if is_app_bundle(&filename) {
        let app_bundle_path = game_dir.join(&filename);
        let bundle_display_name = display_name
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| bundle_binary_name(&filename));
        return make_macos_app_bundle(
            &app_bundle_path,
            &filename,
            bundle_display_name,
            runner_template,
        );
    }

    #[cfg(not(target_os = "macos"))]
    let _ = display_name;

    let target_executable_path = game_dir.join(&filename);
    fs::copy(runner_template, &target_executable_path).map_err(|e| {
        format!(
            "Failed to copy dummy executable to {}: {}",
            target_executable_path.display(),
            e
        )
    })?;
    make_executable_on_unix(&target_executable_path)?;
    Ok(target_executable_path)
}

/// Creates `games/<app_id>/<executable path>` next to the app binary and copies
/// the platform runner there. Returns the path of the created executable.
pub fn create_fake_game(
    handle: &AppHandle,
    app_id: &str,
    executable_name: &str,
    display_name: Option<&str>,
) -> Result<String, String> {
    validate_app_id(app_id)?;
    let normalized = normalize_relative_executable(executable_name)?;
    let exe_dir = current_exe_dir()?;
    let game_dir = game_folder_for(&exe_dir, app_id.trim(), &normalized);
    let template = resolve_runner_template(handle)?;
    let target = create_dummy_executable(&game_dir, &normalized, display_name, &template)?;
    Ok(target.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_app_ids() {
        assert!(validate_app_id("356875221078245376").is_ok());
        assert!(validate_app_id("1022248949865791588").is_ok());
        assert!(validate_app_id("").is_err());
        assert!(validate_app_id("../123").is_err());
        assert!(validate_app_id("12a").is_err());
    }

    #[test]
    fn normalizes_relative_paths() {
        assert_eq!(
            normalize_relative_executable("overwatch.exe").unwrap(),
            "overwatch.exe"
        );
        assert_eq!(
            normalize_relative_executable(" Binaries\\Win64\\Game.exe ").unwrap(),
            "Binaries/Win64/Game.exe"
        );
        assert_eq!(
            normalize_relative_executable("classic marathon/classic marathon steam.exe").unwrap(),
            "classic marathon/classic marathon steam.exe"
        );
    }

    #[test]
    fn rejects_unsafe_relative_paths() {
        assert!(normalize_relative_executable("").is_err());
        assert!(normalize_relative_executable("   ").is_err());
        assert!(normalize_relative_executable("/abs/game.exe").is_err());
        assert!(normalize_relative_executable("\\abs\\game.exe").is_err());
        assert!(normalize_relative_executable("C:\\Games\\game.exe").is_err());
        assert!(normalize_relative_executable("../escape.exe").is_err());
        assert!(normalize_relative_executable("bin/../../escape.exe").is_err());
        assert!(normalize_relative_executable("bin/./game.exe").is_err());
        assert!(normalize_relative_executable("bin//game.exe").is_err());
        assert!(normalize_relative_executable("bin/game?.exe").is_err());
        assert!(normalize_relative_executable("bin/name.").is_err());
        assert!(normalize_relative_executable("CON.exe").is_err());
        assert!(normalize_relative_executable("lpt1").is_err());
        assert!(normalize_relative_executable("com0.txt").is_ok());
    }

    #[test]
    fn splits_paths_and_builds_game_folders() {
        assert_eq!(
            split_relative_executable("Binaries/Win64/Game.exe"),
            ("Binaries/Win64".to_string(), "Game.exe".to_string())
        );
        assert_eq!(
            split_relative_executable("game.exe"),
            (String::new(), "game.exe".to_string())
        );
        let dir = game_folder_for(Path::new("/app"), "123", "Binaries/Win64/Game.exe");
        assert!(dir.ends_with(Path::new("games").join("123").join("Binaries").join("Win64")));
        let exe = game_executable_path(Path::new("/app"), "123", "game.exe");
        assert!(exe.ends_with(Path::new("games").join("123").join("game.exe")));
    }
}

// ---- App config (custom executables & Steam entries) ------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomExecutable {
    pub name: String,
    pub os: String,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SteamEntry {
    /// Discord application id of the game.
    pub app_id: String,
    /// Steam AppID used for `appmanifest_<id>.acf`.
    pub steam_app_id: String,
    pub game_name: String,
    pub install_dir: String,
    pub executable_name: String,
    pub steamapps_path: String,
    pub game_dir: String,
    pub executable_path: String,
    pub acf_path: String,
    #[serde(default)]
    pub created_at: u64,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    #[serde(default)]
    pub custom_executables: HashMap<String, Vec<CustomExecutable>>,
    #[serde(default)]
    pub steam_entries: Vec<SteamEntry>,
    #[serde(default)]
    pub steam_library: Option<String>,
    /// Emit a virtual Xbox 360 controller while dummy processes run (default on).
    #[serde(default = "default_true")]
    pub virtual_gamepad: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            custom_executables: HashMap::new(),
            steam_entries: Vec::new(),
            steam_library: None,
            virtual_gamepad: true,
        }
    }
}

pub fn config_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to resolve config directory: {}", e))?;
    Ok(dir.join("config.json"))
}

pub fn load_from(path: &Path) -> AppConfig {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return AppConfig::default(),
        Err(e) => {
            eprintln!("Failed to read config {}: {}", path.display(), e);
            return AppConfig::default();
        }
    };
    match serde_json::from_str::<AppConfig>(&content) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("Config {} is corrupt ({}); starting fresh", path.display(), e);
            let backup = path.with_extension("json.bak");
            let _ = fs::copy(path, backup);
            AppConfig::default()
        }
    }
}

pub fn save_to(path: &Path, config: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config directory: {}", e))?;
    }
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize config: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, &json).map_err(|e| format!("Failed to write config: {}", e))?;
    // `rename` does not replace an existing file on Windows.
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp_path, path).or_else(|_| {
        let _ = fs::remove_file(&tmp_path);
        fs::write(path, &json)
    })
    .map_err(|e| format!("Failed to save config: {}", e))
}

pub fn load_app_config(app: &AppHandle) -> Result<AppConfig, String> {
    Ok(load_from(&config_file_path(app)?))
}

pub fn save_app_config(app: &AppHandle, config: &AppConfig) -> Result<(), String> {
    save_to(&config_file_path(app)?, config)
}

fn validate_custom_executable(executable: &CustomExecutable) -> Result<CustomExecutable, String> {
    let name = normalize_relative_executable(&executable.name)?;
    let os = executable.os.trim().to_string();
    if os.is_empty() || os.len() > 20 || !os.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(format!("Invalid platform: {}", executable.os));
    }
    let label = executable
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .map(|label| label.chars().take(80).collect::<String>());
    Ok(CustomExecutable { name, os, label })
}

pub fn add_custom_executable(
    config: &mut AppConfig,
    app_id: &str,
    executable: &CustomExecutable,
    previous_name: Option<&str>,
) -> Result<CustomExecutable, String> {
    validate_app_id(app_id)?;
    let validated = validate_custom_executable(executable)?;
    let previous_normalized = match previous_name {
        Some(name) => Some(normalize_relative_executable(name)?),
        None => None,
    };
    let entries = config
        .custom_executables
        .entry(app_id.trim().to_string())
        .or_default();
    if let Some(previous) = previous_normalized {
        entries.retain(|entry| !entry.name.eq_ignore_ascii_case(&previous));
    }
    entries.retain(|entry| !entry.name.eq_ignore_ascii_case(&validated.name));
    entries.push(validated.clone());
    Ok(validated)
}

pub fn remove_custom_executable(
    config: &mut AppConfig,
    app_id: &str,
    name: &str,
) -> Result<(), String> {
    validate_app_id(app_id)?;
    let normalized = normalize_relative_executable(name)?;
    let entries = config
        .custom_executables
        .get_mut(app_id.trim())
        .ok_or_else(|| "Custom executable not found".to_string())?;
    let before = entries.len();
    entries.retain(|entry| !entry.name.eq_ignore_ascii_case(&normalized));
    if entries.len() == before {
        return Err("Custom executable not found".to_string());
    }
    if entries.is_empty() {
        config.custom_executables.remove(app_id.trim());
    }
    Ok(())
}

pub fn find_steam_entry<'a>(config: &'a AppConfig, app_id: &str) -> Option<&'a SteamEntry> {
    config
        .steam_entries
        .iter()
        .find(|entry| entry.app_id == app_id.trim())
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_app_config(app: AppHandle) -> Result<AppConfig, String> {
    load_app_config(&app)
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_custom_executable(
    app: AppHandle,
    app_id: String,
    executable: CustomExecutable,
    previous_name: Option<String>,
) -> Result<AppConfig, String> {
    let mut config = load_app_config(&app)?;
    add_custom_executable(&mut config, &app_id, &executable, previous_name.as_deref())?;
    save_app_config(&app, &config)?;
    Ok(config)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_custom_executable(
    app: AppHandle,
    app_id: String,
    name: String,
) -> Result<AppConfig, String> {
    let mut config = load_app_config(&app)?;
    remove_custom_executable(&mut config, &app_id, &name)?;
    save_app_config(&app, &config)?;
    Ok(config)
}

#[cfg(test)]
mod config_tests {
    use super::*;

    fn executable(name: &str, label: Option<&str>) -> CustomExecutable {
        CustomExecutable {
            name: name.to_string(),
            os: "win32".to_string(),
            label: label.map(str::to_string),
        }
    }

    #[test]
    fn adds_replaces_and_renames_custom_executables() {
        let mut config = AppConfig::default();
        add_custom_executable(&mut config, "123", &executable("Game.exe", Some("  ")), None).unwrap();
        add_custom_executable(&mut config, "123", &executable("bin/Game.exe", Some(" Main ")), None)
            .unwrap();
        assert_eq!(config.custom_executables["123"].len(), 2);
        assert_eq!(config.custom_executables["123"][0].label, None);
        assert_eq!(
            config.custom_executables["123"][1].label.as_deref(),
            Some("Main")
        );

        // Case-insensitive duplicate replaces the existing entry.
        add_custom_executable(&mut config, "123", &executable("BIN\\game.exe", None), None)
            .unwrap();
        assert_eq!(config.custom_executables["123"].len(), 2);
        assert_eq!(config.custom_executables["123"][1].name, "BIN/game.exe");

        // Renaming removes the previous entry.
        add_custom_executable(
            &mut config,
            "123",
            &executable("Other.exe", None),
            Some("bin/Game.exe"),
        )
        .unwrap();
        let names: Vec<_> = config.custom_executables["123"]
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert!(names.contains(&"Other.exe"));
        assert!(!names.contains(&"bin/Game.exe"));
    }

    #[test]
    fn rejects_invalid_custom_executables() {
        let mut config = AppConfig::default();
        assert!(add_custom_executable(&mut config, "123", &executable("../evil.exe", None), None).is_err());
        assert!(add_custom_executable(&mut config, "abc", &executable("game.exe", None), None).is_err());
        let mut bad_os = executable("game.exe", None);
        bad_os.os = "".to_string();
        assert!(add_custom_executable(&mut config, "123", &bad_os, None).is_err());
        assert!(config.custom_executables.is_empty());
    }

    #[test]
    fn removes_custom_executables() {
        let mut config = AppConfig::default();
        add_custom_executable(&mut config, "123", &executable("Game.exe", None), None).unwrap();
        remove_custom_executable(&mut config, "123", "game.exe").unwrap();
        assert!(config.custom_executables.is_empty());
        assert!(remove_custom_executable(&mut config, "123", "game.exe").is_err());
    }

    #[test]
    fn saves_and_loads_config() {
        let dir = std::env::temp_dir().join(format!(
            "dqc-config-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("config.json");
        let mut config = AppConfig::default();
        add_custom_executable(&mut config, "123", &executable("Game.exe", Some("Label")), None)
            .unwrap();
        config.steam_library = Some("D:/SteamLibrary/steamapps".to_string());
        save_to(&path, &config).unwrap();
        assert_eq!(load_from(&path), config);
        // Saving again replaces the existing file.
        save_to(&path, &config).unwrap();
        assert_eq!(load_from(&path), config);

        // Corrupt file falls back to defaults and keeps a backup.
        fs::write(&path, "{not json").unwrap();
        let recovered = load_from(&path);
        assert_eq!(recovered, AppConfig::default());
        assert!(dir.join("config.json.bak").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}