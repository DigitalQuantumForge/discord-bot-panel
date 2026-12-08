use std::path::PathBuf;

use crate::config::{self, Paths};
use crate::menu::{self, ControlAction, MainMenuAction, ServiceAction};
use crate::{installer, monitor, process, resource, service, updater};

pub async fn run(root: PathBuf) -> Result<(), String> {
    let paths = Paths::new(root);
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    config::load_dotenv(&paths);
    process::cleanup_orphans(&paths);

    let specs = config::detect_components(&paths.root);
    if specs.is_empty() {
        tracing::warn!("Python-компоненты не обнаружены");
    }
    let mut pm = process::ProcessManager::new(paths.clone());
    pm.register(specs);

    loop {
        match menu::main_menu(&mut pm) {
            MainMenuAction::Install => {
                match installer::install_and_repair(&paths).await {
                    Ok(messages) => {
                        pm.register(config::detect_components(&paths.root));
                        menu::show_result("УСТАНОВКА ЗАВЕРШЕНА", &messages, true);
                    }
                    Err(e) => {
                        let messages = vec![format!("❌ {e}")];
                        menu::show_result("ОШИБКА УСТАНОВКИ", &messages, false);
                    }
                }
            }
            MainMenuAction::Update => {
                match updater::update_all(&paths).await {
                    Ok(messages) => {
                        menu::show_result("ОБНОВЛЕНИЕ", &messages, true);
                    }
                    Err(e) => {
                        let messages = vec![format!("❌ {e}")];
                        menu::show_result("ОШИБКА ОБНОВЛЕНИЯ", &messages, false);
                    }
                }
            }
            MainMenuAction::Control => loop {
                match menu::control_menu(&mut pm) {
                    ControlAction::Start => {
                        let mut messages = Vec::new();
                        let names = pm.component_names();
                        if names.is_empty() {
                            messages.push("❌ Компоненты не найдены. Выполните пункт [1]".into());
                            menu::show_result("ЗАПУСК", &messages, false);
                            continue;
                        }
                        for n in names {
                            match pm.start(n).await {
                                Ok(()) => messages.push(format!("✓ «{n}» запущен")),
                                Err(e) => messages.push(format!("❌ {n}: {e}")),
                            }
                        }
                        menu::show_result("ЗАПУСК КОМПОНЕНТОВ", &messages, true);
                    }
                    ControlAction::Stop => {
                        let mut messages = Vec::new();
                        let names = pm.component_names();
                        for n in names {
                            pm.stop(n).await.map_err(|e| e.to_string())?;
                            messages.push(format!("✓ «{n}» остановлен"));
                        }
                        menu::show_result("ОСТАНОВКА", &messages, true);
                    }
                    ControlAction::Back => break,
                    ControlAction::None => {}
                }
            },
            MainMenuAction::Ping => {
                let r = monitor::ping(&mut pm, &paths).await;
                menu::show_ping(
                    r.bot_online,
                    &r.gateway,
                    r.latency,
                    r.panel_online,
                    r.http_status,
                    r.resp_ms,
                    &r.errors,
                );
            }
            MainMenuAction::Service => loop {
                match menu::service_menu() {
                    ServiceAction::Install => {
                        let mut messages = Vec::new();
                        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                        match service::install_service(&exe) {
                            Ok(()) => {
                                messages.push(format!("✓ Служба «{}» установлена", config::SERVICE_NAME));
                                messages.push("  Запуск: sc start MiamiBotManager".into());
                                messages.push("  Остановка: sc stop MiamiBotManager".into());
                                menu::show_result("СЛУЖБА УСТАНОВЛЕНА", &messages, true);
                            }
                            Err(e) => {
                                messages.push(format!("❌ {e}"));
                                menu::show_result("ОШИБКА", &messages, false);
                            }
                        }
                    }
                    ServiceAction::Uninstall => {
                        let mut messages = Vec::new();
                        match service::uninstall_service() {
                            Ok(()) => {
                                messages.push(format!("✓ Служба «{}» удалена", config::SERVICE_NAME));
                                menu::show_result("СЛУЖБА УДАЛЕНА", &messages, true);
                            }
                            Err(e) => {
                                messages.push(format!("❌ {e}"));
                                menu::show_result("ОШИБКА", &messages, false);
                            }
                        }
                    }
                    ServiceAction::Start => {
                        let mut messages = Vec::new();
                        match service::start_service() {
                            Ok(()) => {
                                messages.push("✓ Служба запущена".into());
                                menu::show_result("СЛУЖБА ЗАПУЩЕНА", &messages, true);
                            }
                            Err(e) => {
                                messages.push(format!("❌ {e}"));
                                menu::show_result("ОШИБКА", &messages, false);
                            }
                        }
                    }
                    ServiceAction::Stop => {
                        let mut messages = Vec::new();
                        match service::stop_service() {
                            Ok(()) => {
                                messages.push("✓ Служба остановлена".into());
                                menu::show_result("СЛУЖБА ОСТАНОВЛЕНА", &messages, true);
                            }
                            Err(e) => {
                                messages.push(format!("❌ {e}"));
                                menu::show_result("ОШИБКА", &messages, false);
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