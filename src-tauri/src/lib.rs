mod executable;
mod gamepad;
mod gamelist;
mod process;
mod quests;
mod rpc;
mod steam;

use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

static DISCORD_CLIENT: OnceLock<Mutex<Option<rpc::Client>>> = OnceLock::new();

fn discord_client() -> &'static Mutex<Option<rpc::Client>> {
    DISCORD_CLIENT.get_or_init(|| Mutex::new(None))
}

fn take_client() -> Option<rpc::Client> {
    let mut guard = discord_client()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.take()
}

#[tauri::command(rename_all = "snake_case")]
fn create_fake_game(
    handle: AppHandle,
    app_id: String,
    executable_name: String,
    display_name: Option<String>,
) -> Result<String, String> {
    executable::create_fake_game(&handle, &app_id, &executable_name, display_name.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
async fn connect_to_discord_rpc_3(handle: AppHandle, activity_json: String) {
    let activity = match rpc::parse_activity_json(&activity_json) {
        Ok(activity) => activity,
        Err(error) => {
            let _ = handle.emit(
                "client_error",
                serde_json::json!({ "app_id": "", "error": error }),
            );
            return;
        }
    };
    let app_id = activity.app_id.clone();

    // Replace any previous RPC connection.
    if let Some(old_client) = take_client() {
        old_client.discord.disconnect().await;
    }

    let _ = handle.emit(
        "client_connecting",
        serde_json::json!({ "app_id": app_id }),
    );

    let app = handle.clone();
    tauri::async_runtime::spawn(async move {
        match rpc::set_activity(activity_json).await {
            Ok(client) => {
                if let Some(old_client) = take_client() {
                    old_client.discord.disconnect().await;
                }
                {
                    let mut guard = discord_client()
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *guard = Some(client);
                }
                let _ = app.emit("client_connected", serde_json::json!({ "app_id": app_id }));
            }
            Err(error) => {
                eprintln!("Failed to connect to Discord RPC: {}", error);
                let _ = app.emit(
                    "client_error",
                    serde_json::json!({ "app_id": app_id, "error": error }),
                );
            }
        }
    });
}

#[tauri::command(rename_all = "snake_case")]
async fn disconnect_from_discord_rpc(handle: AppHandle) {
    if let Some(client) = take_client() {
        client.discord.disconnect().await;
    }
    let _ = handle.emit("client_disconnected", serde_json::json!({}));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            create_fake_game,
            connect_to_discord_rpc_3,
            disconnect_from_discord_rpc,
            gamelist::fetch_gamelist_from_discord,
            gamelist::fetch_gamelist_from_mirror,
            executable::get_app_config,
            executable::save_custom_executable,
            executable::delete_custom_executable,
            steam::detect_steam_libraries,
            steam::remember_steam_library,
            steam::create_steam_dummy,
            steam::remove_steam_dummy,
            process::start_game_process,
            process::stop_game_process,
            process::detect_discord_clients,
            process::open_official_discord,
            gamepad::get_virtual_gamepad_status,
            gamepad::set_virtual_gamepad_enabled,
            quests::discord_video_quests,
            quests::discord_enroll_quest,
            quests::discord_video_progress,
            quests::discord_claim_quest_reward,
            quests::discord_set_token,
            quests::discord_forget_session,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
