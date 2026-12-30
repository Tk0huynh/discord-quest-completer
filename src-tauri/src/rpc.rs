use serde::Deserialize;

pub use discord_sdk as ds;

pub struct Client {
    pub discord: ds::Discord,
    #[allow(dead_code)]
    pub wheel: ds::wheel::Wheel,
    #[allow(dead_code)]
    pub user: ds::user::User,
}

pub async fn make_client(
    app_id: ds::AppId,
    subs: ds::Subscriptions,
) -> Result<Client, String> {
    println!("Creating Discord client with app ID: {}", app_id);
    let (wheel, handler) = ds::wheel::Wheel::new(Box::new(|err| {
        eprintln!("Discord RPC error: {:?}", err);
    }));

    let mut user = wheel.user();

    let discord = ds::Discord::new(ds::DiscordApp::PlainId(app_id), subs, Box::new(handler))
        .map_err(|e| format!("Unable to create Discord RPC client: {}", e))?;

    user.0
        .changed()
        .await
        .map_err(|e| format!("Discord RPC closed before connecting: {:?}", e))?;

    let user = match &*user.0.borrow() {
        ds::wheel::UserState::Connected(user) => user.clone(),
        ds::wheel::UserState::Disconnected(err) => {
            return Err(format!("Failed to connect to Discord: {}", err));
        }
    };

    println!("Connected to Discord, local user is {:#?}", user);

    Ok(Client {
        discord,
        wheel,
        user,
    })
}

// ---- Activity builder (Rich Presence) -------------------------------------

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
    pub activity: ds::activity::ActivityBuilder,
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

    let mut rp = ds::activity::ActivityBuilder::default();

    rp = rp.kind(match activity.activity_kind.unwrap_or(0) {
        2 => ds::activity::ActivityKind::Listening,
        3 => ds::activity::ActivityKind::Watching,
        5 => ds::activity::ActivityKind::Competing,
        _ => ds::activity::ActivityKind::Playing,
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
            ds::activity::Assets::default()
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

    let client = make_client(app_id, ds::Subscriptions::ACTIVITY).await?;
    client
        .discord
        .update_activity(activity_result.activity)
        .await
        .map_err(|e| format!("Failed to update Discord activity: {}", e))?;

    Ok(client)
}
