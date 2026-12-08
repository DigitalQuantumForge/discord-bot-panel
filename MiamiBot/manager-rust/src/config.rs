use std::path::{Path, PathBuf};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_OWNER: &str = "5665567667";
pub const REPO_NAME: &str = "discord-bot-panel";
pub const RELEASES_API: &str =
    "https://api.github.com/repos/5665567667/discord-bot-panel/releases/latest";
pub const PYTHON_MIN: (u8, u8) = (3, 11);
pub const SERVICE_NAME: &str = "MiamiBotManager";

#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub runtime: PathBuf,
    pub venv: PathBuf,
    pub app: PathBuf,
    pub data: PathBuf,
    pub logs: PathBuf,
    pub config: PathBuf,
    pub backups: PathBuf,
    pub pids: PathBuf,
}

impl Paths {
    pub fn new(root: PathBuf) -> Self {
        let j = |p: &str| root.join(p);
        Self {
            runtime: j("runtime"),
            venv: j("venv"),
            app: j("python-app"),
            data: j("data"),
            logs: j("logs"),
            config: j("config"),
            backups: j("backups"),
            pids: j("data/pids"),
            root,
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for d in [&self.data, &self.logs, &self.config, &self.backups, &self.pids] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ComponentSpec {
    pub name: &'static str,
    pub cwd: PathBuf,
    pub args: Vec<String>,
}

pub fn find_app_dir(root: &Path) -> Option<PathBuf> {
    for cand in ["python-app", "miami-discord-bot", "app", "."] {
        let p = root.join(cand);
        if p.join("bot").join("main.py").exists() {
            return Some(p);
        }
    }
    None
}

pub fn detect_components(root: &Path) -> Vec<ComponentSpec> {
    let mut out = Vec::new();
    let Some(app) = find_app_dir(root) else {
        return out;
    };

    if app.join("bot").join("main.py").exists() {
        out.push(ComponentSpec {
            name: "discord-bot",
            cwd: app.clone(),
            args: vec!["-m".into(), "bot.main".into()],
        });
    }
    if app.join("panel").join("app.py").exists() {
        out.push(ComponentSpec {
            name: "web-panel",
            cwd: app.clone(),
            args: vec![
                "-m".into(),
                "uvicorn".into(),
                "panel.app:app".into(),
                "--host".into(),
                "127.0.0.1".into(),
                "--port".into(),
                "8000".into(),
            ],
        });
    }
    out
}

pub fn venv_python(paths: &Paths) -> PathBuf {
    if cfg!(windows) {
        paths.venv.join("Scripts").join("python.exe")
    } else {
        paths.venv.join("bin").join("python")
    }
}

pub fn runtime_python(paths: &Paths) -> PathBuf {
    if cfg!(windows) {
        paths.runtime.join("python").join("python.exe")
    } else {
        paths.runtime.join("python").join("bin").join("python")
    }
}

pub fn python_exe(paths: &Paths) -> Option<PathBuf> {
    let v = venv_python(paths);
    if v.exists() {
        return Some(v);
    }
    let r = runtime_python(paths);
    if r.exists() {
        return Some(r);
    }
    None
}

pub fn load_dotenv(paths: &Paths) {
    let f = paths.root.join(".env");
    if f.exists() {
        dotenvy::from_path(f).ok();
    }
}

pub fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

pub fn panel_base_url() -> String {
    let host = env_or("PANEL_HOST", "127.0.0.1");
    let port = env_or("PANEL_PORT", "8000");
    format!("http://{host}:{port}")
}

pub fn bot_api_url() -> String {
    let port = env_or("INTERNAL_API_PORT", "8001");
    format!("http://127.0.0.1:{port}")
}