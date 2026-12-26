#![forbid(unsafe_code)]
use fjell_example_rust_react::{
    Ledger, app,
    roster::{Coach, Decision, Roster},
    schema_sdl,
};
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
    let url = env::var("FJELL_DEMO_DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://fjell:local-demo@127.0.0.1:55432/fjell_demo".into());
    let args: Vec<_> = env::args().skip(1).collect();
    let roster = match args.as_slice() {
        [] => None,
        [arg] if arg == "--roster" => Some(Coach::North),
        [arg] if arg == "--roster-away" => Some(Coach::South),
        [arg, rev] => {
            let decision = match arg.as_str() {
                "--roster-correct" => Decision::Correct,
                "--roster-revoke" => Decision::Revoke,
                "--roster-restore" => Decision::Restore,
                _ => return Err("Unknown roster command."),
            };
            let expected = rev
                .parse::<i32>()
                .ok()
                .filter(|v| *v > 0)
                .ok_or("Use a positive revision.")?;
            let revision = Roster::open(&url, Coach::North)
                .await
                .map_err(|_| "Cannot open the roster lab.")?
                .decide(expected, decision)
                .await
                .map_err(|_| "Decision was not applied. Check the revision and grant.")?;
            println!("Roster revision {revision}");
            return Ok(());
        }
        _ => return Err("See README for available local demo commands."),
    };
    let port = env::var("FJELL_DEMO_PORT")
        .unwrap_or_else(|_| "4317".to_owned())
        .parse::<u16>()
        .map_err(|_| "Check FJELL_DEMO_PORT.")?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|_| "Unable to bind the local port.")?;
    let web = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web");
    let (name, router) = if let Some(coach) = roster {
        let roster = Roster::open(&url, coach)
            .await
            .map_err(|_| "Cannot open the roster lab.")?;
        ("Roster", roster.app(web.join("dist-roster")))
    } else {
        let ledger = Ledger::open(&url).await.map_err(
            |_| "Could not open the local fjell_demo database. Check the README and PostgreSQL health.",
        )?;
        let assets = web.join("dist");
        if !assets.join("index.html").is_file() {
            eprintln!(
                "Only the API is available. Run npm ci and npm run build in web for the interface."
            );
        }
        ("Ledger", app(ledger, assets))
    };
    println!(
        "Fjell {name} at http://{}/",
        listener
            .local_addr()
            .map_err(|_| "Local address unavailable.")?
    );
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|_| "Local server stopped unexpectedly.")
}
