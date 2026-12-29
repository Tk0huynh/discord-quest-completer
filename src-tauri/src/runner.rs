use crate::rpc::{self, Client};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ActivityParams {
    pub app_id: String,
    pub details: Option<String>,
    pub state: Option<String>,
    #[serde(rename = "largeImageKey")]
    pub large_image_key: Option<String>,
    #[serde(rename = "largeImageText")]
    pub large_image_text: Option<String>,
    pub timestamp: Option<i64>,
    pub activity_kind: Option<i32>,
}

pub struct CreateActivityResult {
    pub activity: rpc::ds::activity::ActivityBuilder,
    pub app_id: u64,
}

pub fn parse_activity_json(activity_json: &str) -> Result<ActivityParams, String> {
    serde_json::from_str(activity_json)
        .map_err(|e| format!("Failed to parse activity JSON: {}", e))
}

pub fn create_activity(activity_json: String) -> Result<CreateActivityResult, String> {
    let activity: ActivityParams = parse_activity_json(&activity_json)?;

    let app_id: u64 = activity
        .app_id
        .trim()
        .parse::<u64>()
        .map_err(|e| format!("Invalid app_id '{}': {}", activity.app_id, e))?;

    let mut rp = rpc::ds::activity::ActivityBuilder::default();

    rp = rp.kind(match activity.activity_kind.unwrap_or(0) {
        2 => rpc::ds::activity::ActivityKind::Listening,
        3 => rpc::ds::activity::ActivityKind::Watching,
        5 => rpc::ds::activity::ActivityKind::Competing,
        _ => rpc::ds::activity::ActivityKind::Playing,
    });

    if let Some(details) = activity.details.filter(|value| !value.is_empty()) {
        rp = rp.details(details);
    }

    if let Some(state) = activity.state.filter(|value| !value.is_empty()) {
        rp = rp.state(state);
    }

    if let Some(ts) = activity.timestamp {
        rp = rp.start_timestamp(ts);
    }

    if let Some(large_image_key) = activity
        .large_image_key
        .filter(|value| !value.is_empty())
    {
        rp = rp.assets(
            rpc::ds::activity::Assets::default()
                .large(&large_image_key, activity.large_image_text),
        );
    }

    Ok(CreateActivityResult {
        activity: rp,
        app_id,
    })
}

pub async fn set_activity(activity_json: String) -> Result<Client, String> {
    let activity_result = create_activity(activity_json)?;
    let app_id = activity_result.app_id as i64;

    let client = rpc::make_client(app_id, rpc::ds::Subscriptions::ACTIVITY).await?;
    client
        .discord
        .update_activity(activity_result.activity)
        .await
        .map_err(|e| format!("Failed to update Discord activity: {}", e))?;

    Ok(client)
}
