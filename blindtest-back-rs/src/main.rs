use std::{env, error::Error, path::PathBuf};

use axum::http::HeaderValue;
use blindtest::{api, host_auth::HostAuth, service::RoomService};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

const DEV_PASSWORD: &str = "christmas";

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // Render (and most hosts) give the port in $PORT
    let port: u16 = setting("PORT", "7070")
        .parse()
        .map_err(|_| "PORT must be a port number")?;
    // Comma-separated origins allowed to call the API from another port (development only)
    let cors_origins = setting("CORS_ORIGINS", "http://localhost:4000")
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(HeaderValue::from_str)
        .collect::<Result<Vec<_>, _>>()?;
    // The exported frontend (blindtest-front/out)
    let static_dir = PathBuf::from(setting("STATIC_DIR", "static"));

    let shutdown = CancellationToken::new();
    let rooms = RoomService::new(HostAuth::new(host_password()?));
    let app = api::app(rooms, cors_origins, static_dir, shutdown.clone());

    let listener = TcpListener::bind(("0.0.0.0", port)).await?;
    println!("Blind Test is listening on port {port}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            stop_signal().await;
            println!("Shutting down");
            shutdown.cancel();
        })
        .await?;
    Ok(())
}

fn setting(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_owned())
}

/// Required in release builds, so a public site never runs with a default password.
fn host_password() -> Result<String, &'static str> {
    let password = match env::var("HOST_PASSWORD") {
        Ok(password) if !password.trim().is_empty() => password,
        _ if cfg!(debug_assertions) => DEV_PASSWORD.to_owned(),
        _ => return Err("Set the host password with the HOST_PASSWORD environment variable"),
    };
    if password == DEV_PASSWORD {
        eprintln!("Warning: using the development host password '{DEV_PASSWORD}'");
    }
    Ok(password)
}

/// Waits for Ctrl+C, or for the hosting platform to ask the app to stop.
async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate()).expect("can listen for SIGTERM");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c()
        .await
        .expect("can listen for Ctrl+C");
}
