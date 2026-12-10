app = r"""use std::path::PathBuf;
use crate::config::{self, Paths};
use crate::menu::{self, ControlAction, MainMenuAction, ServiceAction};
use crate::{installer, monitor, process, service, updater};

pub async fn run(root: PathBuf) -> Result<(), String> {
    let paths = Paths::new(root);
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    config::load_dotenv(&paths);
    process::cleanup_orphans(&paths);
    let specs = config::detect_components(&paths.root);
    if specs.is_empty() { tracing::warn!("No Python components found"); }
    let mut pm = process::ProcessManager::new(paths.clone());
    pm.register(specs);
    loop {
        match menu::main_menu(&mut pm) {
            MainMenuAction::Install => {
                match installer::install_and_repair(&paths).await {
                    Ok(messages) => { pm.register(config::detect_components(&paths.root)); menu::show_result("INSTALL DONE", &messages, true); }
                    Err(e) => { menu::show_result("INSTALL ERROR", &[format!("ERR: {e}")], false); }
                }
            }
            MainMenuAction::Update => {
                match updater::update_all(&paths).await {
                    Ok(messages) => { menu::show_result("UPDATE", &messages, true); }
                    Err(e) => { menu::show_result("UPDATE ERROR", &[format!("ERR: {e}")], false); }
                }
            }
            MainMenuAction::Control => loop {
                match menu::control_menu(&mut pm) {
                    ControlAction::Start => {
                        let mut messages: Vec<String> = Vec::new();
                        let names = pm.component_names();
                        if names.is_empty() { messages.push("ERR: No components. Run [1]".into()); menu::show_result("START", &messages, false); continue; }
                        for n in names { match pm.start(n).await { Ok(()) => messages.push(format!("OK: {n} started")), Err(e) => messages.push(format!("ERR: {n}: {e}")), } }
                        menu::show_result("START", &messages, true);
                    }
                    ControlAction::Stop => {
                        let mut messages: Vec<String> = Vec::new();
                        for n in pm.component_names() { pm.stop(n).await.map_err(|e| e.to_string())?; messages.push(format!("OK: {n} stopped")); }
                        menu::show_result("STOP", &messages, true);
                    }
                    ControlAction::Back => break,
                    ControlAction::None => {}
                }
            },
            MainMenuAction::Ping => {
                let r = monitor::ping(&mut pm, &paths).await;
                menu::show_ping(r.bot_online, &r.gateway, r.latency, r.panel_online, r.http_status, r.resp_ms, &r.errors);
            }
            MainMenuAction::Service => loop {
                match menu::service_menu() {
                    ServiceAction::Install => {
                        let mut messages: Vec<String> = Vec::new();
                        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                        match service::install_service(&exe) {
                            Ok(()) => { messages.push(format!("OK: Service installed")); messages.push("  sc start MiamiBotManager".into()); menu::show_result("SERVICE", &messages, true); }
                            Err(e) => { messages.push(format!("ERR: {e}")); menu::show_result("SERVICE ERROR", &messages, false); }
                        }
                    }
                    ServiceAction::Uninstall => {
                        let mut messages: Vec<String> = Vec::new();
                        match service::uninstall_service() {
                            Ok(()) => { messages.push("OK: Service removed".into()); menu::show_result("SERVICE", &messages, true); }
                            Err(e) => { messages.push(format!("ERR: {e}")); menu::show_result("SERVICE ERROR", &messages, false); }
                        }
                    }
                    ServiceAction::Start => {
                        let mut messages: Vec<String> = Vec::new();
                        match service::start_service() {
                            Ok(()) => { messages.push("OK: Service started".into()); menu::show_result("SERVICE", &messages, true); }
                            Err(e) => { messages.push(format!("ERR: {e}")); menu::show_result("SERVICE ERROR", &messages, false); }
                        }
                    }
                    ServiceAction::Stop => {
                        let mut messages: Vec<String> = Vec::new();
                        match service::stop_service() {
                            Ok(()) => { messages.push("OK: Service stopped".into()); menu::show_result("SERVICE", &messages, true); }
                            Err(e) => { messages.push(format!("ERR: {e}")); menu::show_result("SERVICE ERROR", &messages, false); }
                        }
                    }
                    ServiceAction::Back => break,
                    ServiceAction::None => {}
                }
            },
            MainMenuAction::Exit => { pm.stop_all().await; return Ok(()); }
            MainMenuAction::None => {}
        }
    }
}