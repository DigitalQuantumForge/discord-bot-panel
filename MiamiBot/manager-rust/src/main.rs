mod app;
mod config;
mod installer;
mod logging;
mod menu;
mod monitor;
mod process;
mod resource;
mod service;
mod updater;

use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    logging::init(&root.join("logs"));
    tracing::info!("Miami Manager v{} запущен", config::VERSION);

    if let Err(e) = app::run(root).await {
        eprintln!("Критическая ошибка: {e}");
        std::process::exit(1);
    }
}