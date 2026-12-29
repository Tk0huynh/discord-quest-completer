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
