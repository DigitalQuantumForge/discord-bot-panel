import base64

code = b'''use std::path::PathBuf;
use crate::config::{self, Paths};
use crate::menu::{self, ControlAction, MainMenuAction, ServiceAction};
use crate::{installer, monitor, process, service, updater};

pub async fn run(root: PathBuf) -> Result<(), String> {
    let paths = Paths::new(root);
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    config::load_dotenv(&paths);
    process::cleanup_orphans(&paths);
    let specs = config::detect_components(&paths.root);
    let mut pm = process::ProcessManager::new(paths.clone());
    pm.register(specs);
    loop {
        match menu::main_menu(&mut pm) {
            MainMenuAction::Install => {
                match installer::install_and_repair(&paths).await {
                    Ok(msg) => {
                        pm.register(config::detect_components(&paths.root));
                        menu::show_result("INSTALL OK", &msg, true);
                    }
                    Err(e) => {
                        let m = vec![format!("ERR: {}", e)];
                        menu::show_result("INSTALL FAIL", &m, false);
                    }
                }
            }
            MainMenuAction::Update => {
                match updater::update_all(&paths).await {
                    Ok(msg) => { menu::show_result("UPDATE OK", &msg, true); }
                    Err(e) => {
                        let m = vec![format!("ERR: {}", e)];
                        menu::show_result("UPDATE FAIL", &m, false);
                    }
                }
            }
            MainMenuAction::Control => loop {
                match menu::control_menu(&mut pm) {
                    ControlAction::Start => {
                        let mut msg: Vec<String> = Vec::new();
                        let names = pm.component_names();
                        if names.is_empty() {
                            msg.push("No components. Run Install first.".into());
                            menu::show_result("START", &msg, false);
                            continue;
                        }
                        for n in names {
                            match pm.start(n).await {
                                Ok(()) => { msg.push(format!("{} started", n)); }
                                Err(e) => { msg.push(format!("{}: {}", n, e)); }
                            }
                        }
                        menu::show_result("START", &msg, true);
                    }
                    ControlAction::Stop => {
                        let mut msg: Vec<String> = Vec::new();
                        for n in pm.component_names() {
                            pm.stop(n).await.map_err(|e| e.to_string())?;
                            msg.push(format!("{} stopped", n));
                        }
                        menu::show_result("STOP", &msg, true);
                    }
                    ControlAction::Back => break,
                    ControlAction::None => {}
                }
            },
            MainMenuAction::Ping => {
                let r = monitor::ping(&mut pm, &paths).await;
                menu::show_ping(
                    r.bot_online, &r.gateway, r.latency,
                    r.panel_online, r.http_status, r.resp_ms, &r.errors,
                );
            }
            MainMenuAction::Service => loop {
                match menu::service_menu() {
                    ServiceAction::Install => {
                        let mut msg: Vec<String> = Vec::new();
                        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                        match service::install_service(&exe) {
                            Ok(()) => {
                                msg.push("Service installed".into());
                                menu::show_result("SERVICE", &msg, true);
                            }
                            Err(e) => {
                                msg.push(format!("ERR: {}", e));
                                menu::show_result("SERVICE FAIL", &msg, false);
                            }
                        }
                    }
                    ServiceAction::Uninstall => {
                        let mut msg: Vec<String> = Vec::new();
                        match service::uninstall_service() {
                            Ok(()) => {
                                msg.push("Service removed".into());
                                menu::show_result("SERVICE", &msg, true);
                            }
                            Err(e) => {
                                msg.push(format!("ERR: {}", e));
                                menu::show_result("SERVICE FAIL", &msg, false);
                            }
                        }
                    }
                    ServiceAction::Start => {
                        let mut msg: Vec<String> = Vec::new();
                        match service::start_service() {
                            Ok(()) => {
                                msg.push("Service started".into());
                                menu::show_result("SERVICE", &msg, true);
                            }
                            Err(e) => {
                                msg.push(format!("ERR: {}", e));
                                menu::show_result("SERVICE FAIL", &msg, false);
                            }
                        }
                    }
                    ServiceAction::Stop => {
                        let mut msg: Vec<String> = Vec::new();
                        match service::stop_service() {
                            Ok(()) => {
                                msg.push("Service stopped".into());
                                menu::show_result("SERVICE", &msg, true);
                            }
                            Err(e) => {
                                msg.push(format!("ERR: {}", e));
                                menu::show_result("SERVICE FAIL", &msg, false);
                            }
                        }
                    }
                    ServiceAction::Back => break,
                    ServiceAction::None => {}
                }
            },
            MainMenuAction::Exit => {
                pm.stop_all().await;
                return Ok(());
            }
            MainMenuAction::None => {}
        }
    }
}
