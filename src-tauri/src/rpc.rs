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
