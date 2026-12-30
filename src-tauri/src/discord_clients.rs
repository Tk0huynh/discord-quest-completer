use serde::Serialize;
use std::collections::BTreeSet;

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
    use std::process::Command;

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
    use std::process::Command;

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

#[cfg(test)]
mod tests {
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
}
