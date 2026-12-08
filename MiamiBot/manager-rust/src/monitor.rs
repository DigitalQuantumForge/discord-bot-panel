use std::time::Duration;

use crate::config::{self, Paths};
use crate::process::ProcessManager;

pub struct PingResult {
    pub bot_online: bool,
    pub gateway: String,
    pub latency: Option<u64>,
    pub panel_online: bool,
    pub http_status: u16,
    pub resp_ms: u64,
    pub errors: Vec<String>,
}

pub async fn ping(pm: &mut ProcessManager, paths: &Paths) -> PingResult {
    let mut r = PingResult {
        bot_online: false,
        gateway: "—".into(),
        latency: None,
        panel_online: false,
        http_status: 0,
        resp_ms: 0,
        errors: vec![],
    };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    if pm.is_running("discord-bot") {
        r.bot_online = true;
        let token = config::env_or("INTERNAL_API_TOKEN", "");
        match client
            .get(format!("{}/state", config::bot_api_url()))
            .header("X-Internal-Token", &token)
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                let j: serde_json::Value = resp.json().await.unwrap_or_default();
                r.gateway = j["gateway"].as_str().unwrap_or("unknown").to_string();
                r.latency = j["latency_ms"].as_u64();
                if let Some(e) = j["last_error"].as_str().filter(|s| !s.is_empty()) {
                    r.errors.push(format!("Ошибка бота: {e}"));
                }
            }
            Ok(resp) => r.errors.push(format!("API бота: HTTP {}", resp.status())),
            Err(e) => r.errors.push(format!("API бота: {e}")),
        }
    } else {
        r.errors.push("Discord Bot не запущен".into());
    }

    let pwd = config::env_or("PANEL_PASSWORD", "");
    if pwd.is_empty() {
        r.errors.push("PANEL_PASSWORD не задан".into());
    } else {
        let t0 = std::time::Instant::now();
        match client
            .get(format!("{}/api/status", config::panel_base_url()))
            .basic_auth(config::env_or("PANEL_USER", "admin"), Some(&pwd))
            .send()
            .await
        {
            Ok(resp) => {
                r.http_status = resp.status().as_u16();
                r.resp_ms = t0.elapsed().as_millis() as u64;
                r.panel_online = resp.status().is_success();
            }
            Err(e) => r.errors.push(format!("Web Panel: {e}")),
        }
    }
    let _ = paths;
    r
}