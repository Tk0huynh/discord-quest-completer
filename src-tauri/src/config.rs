use crate::executable::{normalize_relative_executable, validate_app_id};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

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

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AppConfig {
    #[serde(default)]
    pub custom_executables: HashMap<String, Vec<CustomExecutable>>,
    #[serde(default)]
    pub steam_entries: Vec<SteamEntry>,
    #[serde(default)]
    pub steam_library: Option<String>,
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
mod tests {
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
