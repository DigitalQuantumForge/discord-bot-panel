use std::fs::OpenOptions;
use std::path::Path;

pub fn init(log_dir: &Path) {
    let _ = std::fs::create_dir_all(log_dir);
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join("miami-manager.log"))
        .ok();

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "miami_manager=info,warn".into());

    if let Some(f) = file {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .with_writer(f)
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_writer(std::io::stderr)
            .init();
    }
}