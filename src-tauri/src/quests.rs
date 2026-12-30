//! Discord Quests helper: video ("watch video") quests.
//!
//! The app reads the session token of the official Discord desktop client from
//! local storage on this computer (Windows Chromium OSCrypt + DPAPI), keeps it
//! in RAM only, and sends quest requests to `discord.com` exclusively. The
//! token is never written to disk or logged.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

const DISCORD_API_BASE: &str = "https://discord.com/api/v10";
const DISCORD_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) discord/1.0.9275 Chrome/138.0.7204.251 Electron/37.6.0 Safari/537.36";
const REQUEST_TIMEOUT_SECS: u64 = 20;
const TOKEN_MARKER: &[u8] = b"dQw4w9WgXcQ:";
const OSCYPT_PREFIX: &[u8] = b"v10";
const ENROLL_LOCATION_QUEST_HOME: i64 = 11;

// ---- Public payloads -------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct QuestAccount {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    /// `official` (read from the official Discord app) or `manual`.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QuestTaskInfo {
    pub key: String,
    pub task_type: String,
    pub target: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QuestInfo {
    pub id: String,
    pub name: String,
    pub game_name: String,
    pub publisher: Option<String>,
    pub expires_at: Option<String>,
    pub enrolled: bool,
    pub completed: bool,
    pub claimed: bool,
    pub is_video: bool,
    pub video_task_key: Option<String>,
    pub video_task_type: Option<String>,
    pub video_target_seconds: f64,
    pub video_progress_seconds: f64,
    pub has_desktop_task: bool,
    pub has_console_task: bool,
    pub tasks: Vec<QuestTaskInfo>,
    pub rewards: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QuestOverview {
    pub account: QuestAccount,
    pub video_quests: Vec<QuestInfo>,
    pub other_quests: Vec<QuestInfo>,
    pub enrollment_blocked_until: Option<String>,
    pub access_suspended_until: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct VideoProgressResult {
    pub progress_seconds: f64,
    pub completed: bool,
    pub claimed: bool,
}

// ---- Session state (RAM only) ---------------------------------------------

#[derive(Clone)]
struct CachedSession {
    token: String,
    source: String,
}

static SESSION: OnceLock<Mutex<Option<CachedSession>>> = OnceLock::new();
static SEALED_METADATA: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn session_cell() -> &'static Mutex<Option<CachedSession>> {
    SESSION.get_or_init(|| Mutex::new(None))
}

fn sealed_cell() -> &'static Mutex<HashMap<String, String>> {
    SEALED_METADATA.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cached_session() -> Option<CachedSession> {
    session_cell()
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
}

fn store_session(token: String, source: &str) {
    if let Ok(mut guard) = session_cell().lock() {
        *guard = Some(CachedSession {
            token,
            source: source.to_string(),
        });
    }
}

fn clear_session() {
    if let Ok(mut guard) = session_cell().lock() {
        *guard = None;
    }
    if let Ok(mut guard) = sealed_cell().lock() {
        guard.clear();
    }
}

// ---- Pure helpers (unit-tested) -------------------------------------------

fn looks_like_discord_token(value: &str) -> bool {
    let mut parts = value.split('.');
    let (Some(first), Some(second), Some(third), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let valid = |part: &str, min_len: usize| {
        part.len() >= min_len
            && part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    };
    valid(first, 20) && valid(second, 4) && valid(third, 20)
}

fn validate_quest_id(quest_id: &str) -> Result<(), String> {
    let trimmed = quest_id.trim();
    if trimmed.is_empty() || trimmed.len() > 25 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("Invalid quest id: {}", quest_id));
    }
    Ok(())
}

fn validate_task_key(task_key: &str) -> Result<(), String> {
    let trimmed = task_key.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(format!("Invalid quest task key: {}", task_key));
    }
    Ok(())
}

fn is_base64_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/' || byte == b'='
}

fn rfind_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    (0..=haystack.len() - needle.len())
        .rev()
        .find(|&start| &haystack[start..start + needle.len()] == needle)
}

/// Finds every `dQw4w9WgXcQ:<base64>` value in a LevelDB log/snapshot and
/// returns the decoded `v10` OSCrypt blobs, newest (last written) first.
fn encrypted_values_in(buffer: &[u8]) -> Vec<Vec<u8>> {
    let mut found = Vec::new();
    let mut search_end = buffer.len();
    while let Some(pos) = rfind_subslice(&buffer[..search_end], TOKEN_MARKER) {
        let start = pos + TOKEN_MARKER.len();
        let mut end = start;
        while end < buffer.len() && is_base64_byte(buffer[end]) {
            end += 1;
        }
        let run = &buffer[start..end];
        // The base64 run can continue into whatever bytes follow the value if
        // those happen to be base64 characters too (LevelDB values are binary).
        // Every 4-character prefix decodes to a `v10` blob with trailing
        // garbage, which AES-GCM rejects while decrypting; keep every candidate
        // so the exact boundary is still tried.
        let mut trim = run.len();
        while trim >= 4 {
            if let Ok(raw) = STANDARD.decode(&run[..trim]) {
                if raw.starts_with(OSCYPT_PREFIX)
                    && raw.len() > 3 + 12 + 16
                    && !found.contains(&raw)
                {
                    found.push(raw);
                }
            }
            trim -= 1;
        }
        search_end = pos;
    }
    found
}

fn decrypt_oscrypt_value(key: &[u8], raw: &[u8]) -> Option<String> {
    if key.len() != 32 || raw.len() <= 3 + 12 + 16 || !raw.starts_with(OSCYPT_PREFIX) {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let nonce = Nonce::from_slice(&raw[3..15]);
    let plaintext = cipher.decrypt(nonce, &raw[15..]).ok()?;
    let token = String::from_utf8(plaintext).ok()?;
    if looks_like_discord_token(&token) {
        Some(token)
    } else {
        None
    }
}

fn tokens_in_leveldb(key: &[u8], buffer: &[u8]) -> Vec<String> {
    let mut tokens = Vec::new();
    for raw in encrypted_values_in(buffer) {
        if let Some(token) = decrypt_oscrypt_value(key, &raw) {
            if !tokens.contains(&token) {
                tokens.push(token);
            }
        }
    }
    tokens
}

fn parse_quest(value: &Value, sealed: &mut HashMap<String, String>) -> Option<QuestInfo> {
    let id = value
        .get("id")
        .and_then(Value::as_str)?
        .trim()
        .to_string();
    if id.is_empty() {
        return None;
    }
    if let Some(sealed_value) = value.get("traffic_metadata_sealed").and_then(Value::as_str) {
        if !sealed_value.is_empty() {
            sealed.insert(id.clone(), sealed_value.to_string());
        }
    }

    let config = value.get("config").unwrap_or(&Value::Null);
    let name = config
        .pointer("/messages/quest_name")
        .and_then(Value::as_str)
        .or_else(|| config.pointer("/application/name").and_then(Value::as_str))
        .unwrap_or("Discord quest")
        .trim()
        .to_string();
    let game_name = config
        .pointer("/messages/game_title")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .or_else(|| config.pointer("/application/name").and_then(Value::as_str))
        .unwrap_or("")
        .trim()
        .to_string();
    let publisher = config
        .pointer("/messages/game_publisher")
        .and_then(Value::as_str)
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    let expires_at = config
        .get("expires_at")
        .and_then(Value::as_str)
        .map(String::from);

    let status = value.get("user_status").unwrap_or(&Value::Null);
    let enrolled = status
        .get("enrolled_at")
        .map(|v| !v.is_null())
        .unwrap_or(false);
    let completed = status
        .get("completed_at")
        .map(|v| !v.is_null())
        .unwrap_or(false);
    let claimed = status
        .get("claimed_at")
        .map(|v| !v.is_null())
        .unwrap_or(false);
    let progress = status.get("progress").and_then(Value::as_object);

    let mut tasks = Vec::new();
    let mut has_desktop_task = false;
    let mut has_console_task = false;
    let mut desktop_video: Option<(String, String, f64, f64)> = None;
    let mut mobile_video: Option<(String, String, f64, f64)> = None;

    if let Some(task_map) = config
        .pointer("/task_config_v2/tasks")
        .and_then(Value::as_object)
    {
        for (key, task) in task_map {
            let task_type = task
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or(key.as_str())
                .to_string();
            let target = task.get("target").and_then(Value::as_f64).unwrap_or(0.0);
            let progress_value = progress
                .and_then(|map| map.get(key))
                .and_then(|entry| entry.get("value"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            tasks.push(QuestTaskInfo {
                key: key.clone(),
                task_type: task_type.clone(),
                target,
            });
            match task_type.as_str() {
                "PLAY_ON_DESKTOP" => has_desktop_task = true,
                "PLAY_ON_XBOX" | "PLAY_ON_PLAYSTATION" => has_console_task = true,
                "WATCH_VIDEO" => {
                    desktop_video = Some((key.clone(), task_type.clone(), target, progress_value))
                }
                "WATCH_VIDEO_ON_MOBILE" => {
                    mobile_video = Some((key.clone(), task_type.clone(), target, progress_value))
                }
                _ => {}
            }
        }
    }

    let chosen_video = desktop_video.or(mobile_video);
    let (video_task_key, video_task_type, video_target_seconds, video_progress_seconds) =
        match chosen_video {
            Some((key, task_type, target, value)) => {
                (Some(key), Some(task_type), target, value)
            }
            None => (None, None, 0.0, 0.0),
        };

    let mut rewards = Vec::new();
    if let Some(list) = config
        .pointer("/rewards_config/rewards")
        .and_then(Value::as_array)
    {
        for reward in list {
            if let Some(reward_name) = reward.pointer("/messages/name").and_then(Value::as_str) {
                let reward_name = reward_name.trim();
                if !reward_name.is_empty() && !rewards.iter().any(|r| r == reward_name) {
                    rewards.push(reward_name.to_string());
                }
            }
        }
    }
    rewards.truncate(4);

    Some(QuestInfo {
        id,
        name,
        game_name,
        publisher,
        expires_at,
        enrolled,
        completed,
        claimed,
        is_video: video_task_key.is_some(),
        video_task_key,
        video_task_type,
        video_target_seconds,
        video_progress_seconds,
        has_desktop_task,
        has_console_task,
        tasks,
        rewards,
    })
}

fn parse_video_progress(body: &Value, task_key: &str) -> VideoProgressResult {
    let status = body.get("user_status").unwrap_or(body);
    let progress = status.get("progress").and_then(Value::as_object);
    let value = progress
        .and_then(|map| map.get(task_key))
        .and_then(|entry| entry.get("value"))
        .and_then(Value::as_f64)
        .or_else(|| {
            progress
                .and_then(|map| map.get("WATCH_VIDEO"))
                .and_then(|entry| entry.get("value"))
                .and_then(Value::as_f64)
        });
    let completed = status
        .get("completed_at")
        .map(|v| !v.is_null())
        .unwrap_or(false);
    let claimed = status
        .get("claimed_at")
        .map(|v| !v.is_null())
        .unwrap_or(false);
    VideoProgressResult {
        progress_seconds: value.unwrap_or(0.0),
        completed,
        claimed,
    }
}

// ---- Reading the official Discord session (Windows) ------------------------

#[cfg(target_os = "windows")]
fn dpapi_unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptUnprotectData(
            p_in: *const DataBlob,
            ppsz: *mut *mut u16,
            p_entropy: *const DataBlob,
            p_reserved: *mut std::ffi::c_void,
            p_prompt: *mut std::ffi::c_void,
            flags: u32,
            p_out: *mut DataBlob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }

    let input = DataBlob {
        cb_data: data.len() as u32,
        pb_data: data.as_ptr() as *mut u8,
    };
    let mut output = DataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
            &mut output,
        )
    };
    if ok == 0 || output.pb_data.is_null() {
        return Err("Windows DPAPI could not decrypt the Discord key".to_string());
    }
    let result = unsafe {
        std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec()
    };
    unsafe {
        LocalFree(output.pb_data as *mut std::ffi::c_void);
    }
    Ok(result)
}

#[cfg(target_os = "windows")]
fn official_discord_token_candidates() -> Vec<String> {
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return Vec::new();
    };
    let root = std::path::PathBuf::from(appdata);
    let mut tokens: Vec<String> = Vec::new();

    for folder in ["discord", "discordptb", "discordcanary", "discorddevelopment"] {
        let base = root.join(folder);
        let Ok(state_text) = std::fs::read_to_string(base.join("Local State")) else {
            continue;
        };
        let Ok(state_json) = serde_json::from_str::<Value>(&state_text) else {
            continue;
        };
        let Some(encrypted_key) = state_json
            .pointer("/os_crypt/encrypted_key")
            .and_then(Value::as_str)
        else {
            continue;
        };
        let Ok(blob) = STANDARD.decode(encrypted_key.trim()) else {
            continue;
        };
        let Some(blob) = blob.strip_prefix(&b"DPAPI"[..]) else {
            continue;
        };
        let Ok(key) = dpapi_unprotect(blob) else {
            continue;
        };
        if key.len() != 32 {
            continue;
        }

        let leveldb = base.join("Local Storage").join("leveldb");
        let Ok(entries) = std::fs::read_dir(&leveldb) else {
            continue;
        };
        let mut files: Vec<(SystemTime, std::path::PathBuf)> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let ext = path
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(ext.as_str(), "log" | "ldb" | "sst") {
                    return None;
                }
                let modified = entry.metadata().ok()?.modified().ok()?;
                Some((modified, path))
            })
            .collect();
        files.sort_by(|a, b| b.0.cmp(&a.0));

        for (_, path) in files {
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            for token in tokens_in_leveldb(&key, &bytes) {
                if !tokens.contains(&token) {
                    tokens.push(token);
                }
            }
        }
    }
    tokens
}

#[cfg(not(target_os = "windows"))]
fn official_discord_token_candidates() -> Vec<String> {
    Vec::new()
}

// ---- Discord REST calls ----------------------------------------------------

struct ApiResponse {
    status: u16,
    body: Value,
}

fn api_error(response: &ApiResponse) -> String {
    let detail = response
        .body
        .get("message")
        .and_then(Value::as_str)
        .map(|text| text.trim().to_string())
        .or_else(|| {
            response.body.as_str().map(|text| {
                text.trim().chars().take(200).collect::<String>()
            })
        })
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "Discord rejected the request".to_string());
    let retry = if response.status == 429 {
        response
            .body
            .get("retry_after")
            .and_then(Value::as_f64)
            .map(|seconds| format!(" (retry after {:.1}s)", seconds))
            .unwrap_or_default()
    } else {
        String::new()
    };
    format!("HTTP {}: {}{}", response.status, detail, retry)
}

async fn discord_api(
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> Result<ApiResponse, String> {
    let client = tauri_plugin_http::reqwest::Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))?;
    let url = format!("{}{}", DISCORD_API_BASE, path);
    let mut request = match method {
        "GET" => client.get(&url),
        "POST" => client.post(&url),
        other => return Err(format!("Unsupported HTTP method: {}", other)),
    };
    request = request
        .header("Authorization", token)
        .header("User-Agent", DISCORD_USER_AGENT)
        .header("Accept", "*/*")
        .header("Origin", "https://discord.com")
        .header("Referer", "https://discord.com/quests")
        .header("X-Discord-Locale", "en-US");
    if let Some(body) = body {
        let encoded = serde_json::to_string(&body)
            .map_err(|e| format!("Could not encode request body: {}", e))?;
        request = request.header("Content-Type", "application/json").body(encoded);
    }
    let response = request
        .send()
        .await
        .map_err(|e| format!("Request to Discord failed: {}", e))?;
    let status = response.status().as_u16();
    let text = response.text().await.unwrap_or_default();
    let body = serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text));
    Ok(ApiResponse { status, body })
}

async fn validate_token(token: &str) -> Result<QuestAccount, String> {
    let response = discord_api("GET", "/users/@me", token, None).await?;
    if response.status != 200 {
        return Err(api_error(&response));
    }
    let id = response
        .body
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "Discord returned an unexpected account payload".to_string())?
        .to_string();
    let username = response
        .body
        .get("username")
        .and_then(Value::as_str)
        .unwrap_or("discord user")
        .to_string();
    let global_name = response
        .body
        .get("global_name")
        .and_then(Value::as_str)
        .map(String::from);
    Ok(QuestAccount {
        id,
        username,
        global_name,
        source: String::new(),
    })
}

async fn resolve_session() -> Result<CachedSession, String> {
    if let Some(session) = cached_session() {
        return Ok(session);
    }
    let candidates = official_discord_token_candidates();
    if candidates.is_empty() {
        return Err("No official Discord session was found on this computer. Open the official Discord app and log in, then press Refresh — or paste a token manually below.".to_string());
    }
    let mut rejected = 0;
    for token in candidates {
        match validate_token(&token).await {
            Ok(_) => {
                store_session(token.clone(), "official");
                return Ok(CachedSession {
                    token,
                    source: "official".to_string(),
                });
            }
            Err(error) if error.starts_with("HTTP 401") || error.starts_with("HTTP 403") => {
                rejected += 1;
            }
            Err(error) => return Err(error),
        }
    }
    if rejected > 0 {
        Err("The official Discord session was rejected (HTTP 401). Make sure you are logged in to the official Discord app, then try again.".to_string())
    } else {
        Err("Could not read the official Discord session.".to_string())
    }
}

async fn fetch_overview_with(session: &CachedSession) -> Result<QuestOverview, String> {
    let mut account = validate_token(&session.token).await?;
    account.source = session.source.clone();
    let response = discord_api("GET", "/quests/@me", &session.token, None).await?;
    if response.status != 200 {
        return Err(api_error(&response));
    }
    let quests = response
        .body
        .get("quests")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut sealed = HashMap::new();
    let mut video_quests = Vec::new();
    let mut other_quests = Vec::new();
    for quest in &quests {
        let Some(info) = parse_quest(quest, &mut sealed) else {
            continue;
        };
        if info.claimed {
            continue;
        }
        if info.is_video {
            video_quests.push(info);
        } else {
            other_quests.push(info);
        }
    }
    if let Ok(mut cache) = sealed_cell().lock() {
        *cache = sealed;
    }
    Ok(QuestOverview {
        account,
        video_quests,
        other_quests,
        enrollment_blocked_until: response
            .body
            .get("quest_enrollment_blocked_until")
            .and_then(Value::as_str)
            .map(String::from),
        access_suspended_until: response
            .body
            .get("quest_access_suspended_until")
            .and_then(Value::as_str)
            .map(String::from),
    })
}

// ---- Tauri commands --------------------------------------------------------

/// Loads the active quests of the signed-in Discord account. The token is read
/// from the official Discord app automatically (or was set manually) and kept
/// in RAM only.
#[tauri::command(rename_all = "snake_case")]
pub async fn discord_video_quests() -> Result<QuestOverview, String> {
    for attempt in 0..2 {
        let session = resolve_session().await?;
        match fetch_overview_with(&session).await {
            Ok(overview) => return Ok(overview),
            Err(error) if error.starts_with("HTTP 401") => {
                let was_manual = session.source == "manual";
                clear_session();
                if was_manual || attempt == 1 {
                    return Err("Discord rejected the saved session (HTTP 401). Log in again in the official Discord app or update the token.".to_string());
                }
            }
            Err(error) => return Err(error),
        }
    }
    Err("Could not load Discord quests.".to_string())
}

/// Accepts a quest (desktop Quest Home location) when it is not enrolled yet.
#[tauri::command(rename_all = "snake_case")]
pub async fn discord_enroll_quest(quest_id: String) -> Result<(), String> {
    validate_quest_id(&quest_id)?;
    let session = resolve_session().await?;
    let sealed = sealed_cell()
        .lock()
        .ok()
        .and_then(|cache| cache.get(&quest_id).cloned());
    let body = json!({
        "location": ENROLL_LOCATION_QUEST_HOME,
        "is_targeted": false,
        "metadata_sealed": Value::Null,
        "traffic_metadata_sealed": sealed.map(Value::String).unwrap_or(Value::Null),
    });
    let response = discord_api(
        "POST",
        &format!("/quests/{}/enroll", quest_id),
        &session.token,
        Some(body),
    )
    .await?;
    if (200..300).contains(&response.status) {
        return Ok(());
    }
    let error = api_error(&response);
    if response.status == 400 && error.to_ascii_lowercase().contains("already") {
        return Ok(());
    }
    if response.status == 401 {
        clear_session();
    }
    Err(error)
}

/// Reports watched seconds so Discord credits the video quest. `timestamp` is
/// the total number of seconds watched so far (float seconds).
#[tauri::command(rename_all = "snake_case")]
pub async fn discord_video_progress(
    quest_id: String,
    task_key: String,
    timestamp: f64,
) -> Result<VideoProgressResult, String> {
    validate_quest_id(&quest_id)?;
    validate_task_key(&task_key)?;
    if !timestamp.is_finite() || timestamp < 0.0 {
        return Err("Invalid video timestamp".to_string());
    }
    let session = resolve_session().await?;
    let response = discord_api(
        "POST",
        &format!("/quests/{}/video-progress", quest_id),
        &session.token,
        Some(json!({ "timestamp": timestamp })),
    )
    .await?;
    if !(200..300).contains(&response.status) {
        let error = api_error(&response);
        if response.status == 401 {
            clear_session();
        }
        return Err(error);
    }
    Ok(parse_video_progress(&response.body, &task_key))
}

/// Claims the reward of a completed quest (desktop Quest Home location).
#[tauri::command(rename_all = "snake_case")]
pub async fn discord_claim_quest_reward(quest_id: String) -> Result<(), String> {
    validate_quest_id(&quest_id)?;
    let session = resolve_session().await?;
    let sealed = sealed_cell()
        .lock()
        .ok()
        .and_then(|cache| cache.get(&quest_id).cloned());
    let body = json!({
        "platform": 0,
        "location": ENROLL_LOCATION_QUEST_HOME,
        "is_targeted": false,
        "metadata_sealed": Value::Null,
        "traffic_metadata_sealed": sealed.map(Value::String).unwrap_or(Value::Null),
    });
    let response = discord_api(
        "POST",
        &format!("/quests/{}/claim-reward", quest_id),
        &session.token,
        Some(body),
    )
    .await?;
    if (200..300).contains(&response.status) {
        return Ok(());
    }
    let error = api_error(&response);
    if response.status == 400 && error.to_ascii_lowercase().contains("already") {
        return Ok(());
    }
    if response.status == 401 {
        clear_session();
    }
    Err(error)
}

/// Validates and stores a manually pasted Discord user token (RAM only).
#[tauri::command(rename_all = "snake_case")]
pub async fn discord_set_token(token: String) -> Result<QuestAccount, String> {
    let token = token.trim().to_string();
    if token.len() < 20
        || token.len() > 500
        || token
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("That does not look like a Discord user token.".to_string());
    }
    let mut account = validate_token(&token).await?;
    store_session(token, "manual");
    account.source = "manual".to_string();
    Ok(account)
}

/// Drops the in-memory session (token and cached sealed quest metadata).
#[tauri::command(rename_all = "snake_case")]
pub fn discord_forget_session() {
    clear_session();
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD_TOKEN: &str =
        "MTIzNDU2Nzg5MDEyMzQ1Njc4OTAxMg.old1.abcdefghijklmnopqrstuvwxyz012345";
    const NEW_TOKEN: &str =
        "OTg3NjU0MzIxMDk4NzY1NDMyMTA5OA.new2.zyxwvutsrqponmlkjihgfedcba543210";

    fn encrypt_v10(key: &[u8; 32], nonce: [u8; 12], plaintext: &str) -> Vec<u8> {
        let cipher = Aes256Gcm::new_from_slice(key).unwrap();
        let ciphertext = cipher
            .encrypt(Nonce::from_slice(&nonce), plaintext.as_bytes())
            .unwrap();
        let mut raw = OSCYPT_PREFIX.to_vec();
        raw.extend_from_slice(&nonce);
        raw.extend_from_slice(&ciphertext);
        raw
    }

    #[test]
    fn recognises_discord_token_shape() {
        assert!(looks_like_discord_token(NEW_TOKEN));
        assert!(!looks_like_discord_token("not-a-token"));
        assert!(!looks_like_discord_token(
            "short.abc.012345678901234567890123456789"
        ));
        assert!(!looks_like_discord_token(&format!("{} with space", NEW_TOKEN)));
    }

    #[test]
    fn reads_newest_token_from_leveldb_snapshot() {
        let key = [7u8; 32];
        let mut buffer = Vec::new();
        buffer.extend_from_slice(b"\x00\x01noise _https://discord.com\x00");
        buffer.extend_from_slice(TOKEN_MARKER);
        buffer.extend_from_slice(STANDARD.encode(encrypt_v10(&key, [1u8; 12], OLD_TOKEN)).as_bytes());
        buffer.extend_from_slice(b"\x00noise");
        buffer.extend_from_slice(TOKEN_MARKER);
        buffer.extend_from_slice(STANDARD.encode(encrypt_v10(&key, [2u8; 12], NEW_TOKEN)).as_bytes());
        // Binary garbage that happens to be valid base64 characters after the value.
        buffer.extend_from_slice(b"trailing");

        let tokens = tokens_in_leveldb(&key, &buffer);
        assert_eq!(tokens, vec![NEW_TOKEN.to_string(), OLD_TOKEN.to_string()]);
    }

    #[test]
    fn ignores_values_encrypted_with_another_key() {
        let written_with = [1u8; 32];
        let wrong_key = [2u8; 32];
        let mut buffer = Vec::new();
        buffer.extend_from_slice(TOKEN_MARKER);
        buffer.extend_from_slice(STANDARD.encode(encrypt_v10(&written_with, [9u8; 12], NEW_TOKEN)).as_bytes());
        assert!(tokens_in_leveldb(&wrong_key, &buffer).is_empty());
    }

    #[test]
    fn parses_video_quest_and_prefers_desktop_task() {
        let payload: Value = serde_json::from_str(
            r#"{
              "id": "123456789012345678",
              "config": {
                "expires_at": "2027-01-01T07:59:00+00:00",
                "application": {"id": "1", "name": "Netflix"},
                "messages": {"quest_name": "Netflix | What Next?", "game_title": "Netflix", "game_publisher": "Netflix"},
                "task_config_v2": {"join_operator": "or", "tasks": {
                  "WATCH_VIDEO_ON_MOBILE": {"type": "WATCH_VIDEO_ON_MOBILE", "target": 59},
                  "WATCH_VIDEO": {"type": "WATCH_VIDEO", "target": 59}
                }},
                "rewards_config": {"rewards": [{"messages": {"name": "200 Orbs"}}]}
              },
              "user_status": {
                "enrolled_at": "2026-12-20T00:00:00+00:00",
                "completed_at": null,
                "claimed_at": null,
                "progress": {"WATCH_VIDEO": {"value": 12.5}}
              },
              "traffic_metadata_sealed": "sealed-value"
            }"#,
        )
        .unwrap();
        let mut sealed = HashMap::new();
        let info = parse_quest(&payload, &mut sealed).unwrap();
        assert_eq!(info.name, "Netflix | What Next?");
        assert_eq!(info.game_name, "Netflix");
        assert_eq!(info.publisher.as_deref(), Some("Netflix"));
        assert!(info.is_video);
        assert_eq!(info.video_task_key.as_deref(), Some("WATCH_VIDEO"));
        assert_eq!(info.video_task_type.as_deref(), Some("WATCH_VIDEO"));
        assert_eq!(info.video_target_seconds, 59.0);
        assert_eq!(info.video_progress_seconds, 12.5);
        assert!(info.enrolled);
        assert!(!info.completed);
        assert_eq!(info.rewards, vec!["200 Orbs".to_string()]);
        assert_eq!(
            sealed.get("123456789012345678").map(String::as_str),
            Some("sealed-value")
        );
    }

    #[test]
    fn falls_back_to_mobile_video_task_and_flags_console_tasks() {
        let payload: Value = serde_json::from_str(
            r#"{
              "id": "222",
              "config": {
                "application": {"name": "MONOPOLY GO!"},
                "messages": {"quest_name": "MONOPOLY GO! | Quest"},
                "task_config_v2": {"tasks": {
                  "WATCH_VIDEO_ON_MOBILE": {"type": "WATCH_VIDEO_ON_MOBILE", "target": 33},
                  "PLAY_ON_XBOX": {"type": "PLAY_ON_XBOX", "target": 900},
                  "PLAY_ON_PLAYSTATION": {"type": "PLAY_ON_PLAYSTATION", "target": 900}
                }},
                "rewards_config": {"rewards": []}
              },
              "user_status": {"progress": {"WATCH_VIDEO_ON_MOBILE": {"value": 5}}}
            }"#,
        )
        .unwrap();
        let mut sealed = HashMap::new();
        let info = parse_quest(&payload, &mut sealed).unwrap();
        assert!(info.is_video);
        assert_eq!(
            info.video_task_key.as_deref(),
            Some("WATCH_VIDEO_ON_MOBILE")
        );
        assert_eq!(info.video_target_seconds, 33.0);
        assert_eq!(info.video_progress_seconds, 5.0);
        assert!(!info.enrolled);
        assert!(info.has_console_task);
        assert!(!info.has_desktop_task);
        assert_eq!(info.tasks.len(), 3);
    }

    #[test]
    fn parses_video_progress_response() {
        let body: Value = serde_json::from_str(
            r#"{"completed_at": null, "claimed_at": null, "progress": {"WATCH_VIDEO": {"value": 42.25}}}"#,
        )
        .unwrap();
        let result = parse_video_progress(&body, "WATCH_VIDEO");
        assert_eq!(result.progress_seconds, 42.25);
        assert!(!result.completed);
        assert!(!result.claimed);

        let done: Value = serde_json::from_str(
            r#"{"completed_at": "2026-12-30T00:00:00+00:00", "claimed_at": null, "progress": {}}"#,
        )
        .unwrap();
        let result = parse_video_progress(&done, "WATCH_VIDEO");
        assert_eq!(result.progress_seconds, 0.0);
        assert!(result.completed);
    }

    #[test]
    fn validates_quest_ids_and_task_keys() {
        assert!(validate_quest_id("123456789012345678").is_ok());
        assert!(validate_quest_id("123/../x").is_err());
        assert!(validate_task_key("WATCH_VIDEO").is_ok());
        assert!(validate_task_key("WATCH_VIDEO; DROP").is_err());
    }

    #[test]
    fn formats_discord_http_errors() {
        let response = ApiResponse {
            status: 403,
            body: json!({"message": "You are not eligible for this quest", "code": 50001}),
        };
        assert_eq!(
            api_error(&response),
            "HTTP 403: You are not eligible for this quest"
        );
        let limited = ApiResponse {
            status: 429,
            body: json!({"message": "You are being rate limited.", "retry_after": 12.34}),
        };
        assert_eq!(
            api_error(&limited),
            "HTTP 429: You are being rate limited. (retry after 12.3s)"
        );
    }
}
