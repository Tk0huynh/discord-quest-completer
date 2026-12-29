use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

pub const DISCORD_DETECTABLE_URL: &str =
    "https://discord.com/api/v10/applications/detectable";
pub const MIRROR_DETECTABLE_URL: &str =
    "https://markterence.github.io/discord-quest-completer/detectable.json";
const REQUEST_TIMEOUT_SECS: u64 = 25;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameExecutable {
    #[serde(default)]
    pub is_launcher: bool,
    pub name: String,
    pub os: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Game {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub executables: Vec<GameExecutable>,
}

fn value_to_id(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn trim_executable(value: &Value) -> Option<GameExecutable> {
    let obj = value.as_object()?;
    let name = obj.get("name")?.as_str()?.trim().to_string();
    let os = obj.get("os")?.as_str()?.trim().to_string();
    if name.is_empty() || os.is_empty() {
        return None;
    }
    let is_launcher = obj
        .get("is_launcher")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    Some(GameExecutable {
        is_launcher,
        name,
        os,
    })
}

fn trim_game(value: &Value) -> Option<Game> {
    let obj = value.as_object()?;
    let id = value_to_id(obj.get("id")?)?;
    let name = obj.get("name")?.as_str()?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let aliases = obj
        .get("aliases")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let executables = obj
        .get("executables")
        .and_then(|e| e.as_array())
        .map(|arr| arr.iter().filter_map(trim_executable).collect())
        .unwrap_or_default();
    Some(Game {
        id,
        name,
        aliases,
        executables,
    })
}

/// Parse the raw detectable.json payload (Discord API / mirror / bundled file)
/// into the small subset of fields the app actually needs.
pub fn parse_detectable(body: &str) -> Result<Vec<Game>, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|e| format!("Response is not valid JSON: {}", e))?;
    let entries = value
        .as_array()
        .ok_or_else(|| "Game list response is not an array".to_string())?;
    let games: Vec<Game> = entries.iter().filter_map(trim_game).collect();
    if games.is_empty() {
        return Err("Game list is empty".to_string());
    }
    Ok(games)
}

async fn fetch_text(url: &str) -> Result<String, String> {
    let client = tauri_plugin_http::reqwest::Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

    let response = client
        .get(url)
        .header("User-Agent", "discord-quest-completer")
        .send()
        .await
        .map_err(|e| format!("Request to {} failed: {}", url, e))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!(
            "{} responded with HTTP {}",
            url,
            status.as_u16()
        ));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read response from {}: {}", url, e))?;

    String::from_utf8(bytes.to_vec())
        .map_err(|e| format!("Response from {} is not valid UTF-8: {}", url, e))
}

pub async fn fetch_gamelist(source: &str) -> Result<Vec<Game>, String> {
    let url = match source {
        "discord" => DISCORD_DETECTABLE_URL,
        "mirror" => MIRROR_DETECTABLE_URL,
        other => return Err(format!("Unknown game list source: {}", other)),
    };
    let body = fetch_text(url).await?;
    parse_detectable(&body)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn fetch_gamelist_from_discord() -> Result<Vec<Game>, String> {
    fetch_gamelist("discord").await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn fetch_gamelist_from_mirror() -> Result<Vec<Game>, String> {
    fetch_gamelist("mirror").await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_trims_entries() {
        let body = r#"[
            {"id":"356875221078245376","name":"Overwatch","aliases":[],"executables":[{"is_launcher":false,"name":"overwatch.exe","os":"win32"}],"overlay":true,"themes":["Action"]},
            {"id":123456789012345678,"name":" Numeric Id Game ","aliases":["Nickname",""],"executables":[]},
            {"id":"42","name":"No Executables Field"},
            {"name":"Missing id"},
            {"id":"43","name":""},
            "not an object"
        ]"#;
        let games = parse_detectable(body).unwrap();
        assert_eq!(games.len(), 3);
        assert_eq!(games[0].id, "356875221078245376");
        assert_eq!(games[0].executables.len(), 1);
        assert_eq!(games[0].executables[0].name, "overwatch.exe");
        assert_eq!(games[1].id, "123456789012345678");
        assert_eq!(games[1].name, "Numeric Id Game");
        assert_eq!(games[1].aliases, vec!["Nickname".to_string()]);
        assert!(games[2].executables.is_empty());
    }

    #[test]
    fn rejects_invalid_payloads() {
        assert!(parse_detectable("not json").is_err());
        assert!(parse_detectable("{\"error\":\"nope\"}").is_err());
        assert!(parse_detectable("[]").is_err());
        assert!(parse_detectable("[{\"id\":\"1\"}]").is_err());
    }

    #[test]
    fn trims_unknown_executable_fields() {
        let body = r#"[{"id":"1","name":"Game","executables":[{"is_launcher":true,"name":"launcher.exe","os":"win32","extra":1},{"name":"","os":"win32"},{"name":"x","os":""}]}]"#;
        let games = parse_detectable(body).unwrap();
        assert_eq!(games[0].executables.len(), 1);
        assert!(games[0].executables[0].is_launcher);
    }
}
