mod api;
mod auth;
mod database;
mod events;
mod mailer;
mod reports;
mod sync;
mod users;

use std::{env, net::SocketAddr, sync::Arc};

use api::{router, RateLimiter};
use auth::AuthService;
use database::Database;
use events::EventHub;
use mailer::MailService;
use sync::SyncService;
use users::UserService;

#[derive(Clone)]
pub struct AppState {
    pub database: Database,
    pub auth: AuthService,
    pub users: UserService,
    pub sync: SyncService,
    pub mail: MailService,
    pub events: EventHub,
    pub limiter: RateLimiter,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            env::var("RUST_LOG").unwrap_or_else(|_| "elyra_server=info,tower_http=info".into()),
        )
        .init();

    api::mailboxes::validate_domain()?;
    let database = Database::connect_from_env().await?;
    let mut args = std::env::args().skip(1);
    if let Some(command) = args.next() {
        match (command.as_str(), args.next(), args.next()) {
            ("deliver", Some(recipient), None) => {
                std::process::exit(api::mailboxes::receive(&database, recipient).await);
            }
            _ => return Err("Usage: elyra-server [deliver recipient]".into()),
        }
    }
    database.migrate().await?;
    let state = Arc::new(AppState {
        database: database.clone(),
        auth: AuthService::from_env()?,
        users: UserService::new(database.clone()),
        sync: SyncService::new(database.clone()),
        mail: MailService::from_env()?,
        events: EventHub::new(),
        limiter: RateLimiter::default(),
    });
    let address: SocketAddr = env::var("ELYRA_SERVER_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8787".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, "Elyra server listening");
    axum::serve(
        listener,
        router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    Ok(())
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
}
