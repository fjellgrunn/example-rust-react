#![forbid(unsafe_code)]
use fjell_example_rust_react::{Ledger, app, schema_sdl};
use std::{env, path::PathBuf, process::ExitCode};

#[tokio::main]
async fn main() -> ExitCode {
    if env::args().nth(1).as_deref() == Some("--schema") {
        print!("{}", schema_sdl());
        return ExitCode::SUCCESS;
    }
    match start().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}
async fn start() -> Result<(), &'static str> {
    let port = env::var("FJELL_DEMO_PORT")
        .unwrap_or_else(|_| "4317".to_owned())
        .parse::<u16>()
        .map_err(|_| "Check FJELL_DEMO_PORT.")?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|_| "Unable to bind the local port.")?;
    let url = env::var("FJELL_DEMO_DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://fjell:local-demo@127.0.0.1:55432/fjell_demo".into());
    let ledger = Ledger::open(&url).await.map_err(
        |_| "Could not open the local fjell_demo database. Check the README and PostgreSQL health.",
    )?;
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web/dist");
    if !assets.join("index.html").is_file() {
        eprintln!(
            "Only the API is available. Run npm ci and npm run build in web for the interface."
        );
    }
    println!(
        "Fjell Ledger at http://{}/",
        listener
            .local_addr()
            .map_err(|_| "Local address unavailable.")?
    );
    axum::serve(listener, app(ledger, assets))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|_| "Local server stopped unexpectedly.")
}
