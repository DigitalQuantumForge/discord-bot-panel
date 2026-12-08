use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use sysinfo::{Pid, System};
use tokio::process::Command;

use crate::config::{python_exe, ComponentSpec, Paths};

pub struct Component {
    pub spec: ComponentSpec,
    pub child: Option<tokio::process::Child>,
    pub pid: Option<u32>,
    pub started: Option<Instant>,
    pub log: PathBuf,
    pub last_error: Option<String>,
}

pub struct ProcessManager {
    paths: Paths,
    comps: HashMap<String, Component>,
}

impl ProcessManager {
    pub fn new(paths: Paths) -> Self {
        Self {
            paths,
            comps: HashMap::new(),
        }
    }

    pub fn register(&mut self, specs: Vec<ComponentSpec>) {
        for s in specs {
            let log = self.paths.logs.join(format!("{}.log", s.name));
            self.comps.insert(
                s.name.to_string(),
                Component {
                    spec: s,
                    child: None,
                    pid: None,
                    started: None,
                    log,
                    last_error: None,
                },
            );
        }
    }

    pub fn component_names(&self) -> Vec<&'static str> {
        self.comps.values().map(|c| c.spec.name).collect()
    }

    pub fn is_running(&mut self, name: &str) -> bool {
        let Some(c) = self.comps.get_mut(name) else {
            return false;
        };
        let Some(ch) = c.child.as_mut() else {
            return false;
        };
        match ch.try_wait() {
            Ok(Some(status)) => {
                c.child = None;
                c.pid = None;
                c.last_error = Some(format!("процесс завершился со статусом {status}"));
                false
            }
            Ok(None) => true,
            Err(_) => false,
        }
    }

    pub async fn start(&mut self, name: &str) -> Result<(), String> {
        if self.is_running(name) {
            return Ok(());
        }
        let py = python_exe(&self.paths)
            .ok_or_else(|| "Python Runtime не найден. Выполните пункт [1].".to_string())?;

        let c = self
            .comps
            .get_mut(name)
            .ok_or_else(|| format!("Компонент «{name}» не найден"))?;

        let logf = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&c.log)
            .map_err(|e| format!("Не удалось открыть лог: {e}"))?;
        let logf2 = logf.try_clone().map_err(|e| e.to_string())?;

        let mut cmd = Command::new(&py);
        cmd.current_dir(&c.spec.cwd)
            .args(&c.spec.args)
            .env("MIAMI_COMPONENT", name)
            .stdout(std::process::Stdio::from(logf))
            .stderr(std::process::Stdio::from(logf2));

        let child = cmd
            .spawn()
            .map_err(|e| format!("Не удалось запустить «{name}»: {e}"))?;
        let pid = child.id();
        c.child = Some(child);
        c.pid = pid;
        c.started = Some(Instant::now());
        c.last_error = None;

        if let Some(p) = pid {
            let _ = std::fs::write(self.paths.pids.join(format!("{name}.pid")), p.to_string());
        }
        tracing::info!("Компонент {name} запущен, PID {pid:?}");
        Ok(())
    }

    pub async fn stop(&mut self, name: &str) -> Result<(), String> {
        let pid = match self.comps.get_mut(name).and_then(|c| c.pid) {
            Some(p) => p,
            None => return Ok(()),
        };

        #[cfg(unix)]
        {
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }

        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if !self.is_running(name) {
                break;
            }
            if Instant::now() > deadline {
                if let Some(c) = self.comps.get_mut(name) {
                    if let Some(ch) = c.child.as_mut() {
                        let _ = ch.start_kill();
                    }
                }
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }

        #[cfg(windows)]
        {
            if let Some(c) = self.comps.get_mut(name) {
                if let Some(ch) = c.child.as_mut() {
                    let _ = ch.start_kill();
                }
            }
            let _ = self.is_running(name);
        }

        let _ = std::fs::remove_file(self.paths.pids.join(format!("{name}.pid")));
        tracing::info!("Компонент {name} остановлен");
        Ok(())
    }

    pub fn state(&mut self, name: &str) -> (bool, Option<u32>, Option<Duration>, Option<String>) {
        let run = self.is_running(name);
        let c = &self.comps[name];
        let up = if run {
            c.started.map(|s| s.elapsed())
        } else {
            None
        };
        (run, c.pid, up, c.last_error.clone())
    }

    pub fn usage(&mut self, pid: u32) -> (f32, u64) {
        let mut sys = System::new();
        let pid = Pid::from_u32(pid);
        if sys.refresh_process(pid) {
            if let Some(p) = sys.process(pid) {
                return (p.cpu(), p.memory());
            }
        }
        (0.0, 0)
    }

    pub async fn stop_all(&mut self) {
        let names: Vec<String> = self.comps.keys().cloned().collect();
        for n in names {
            let _ = self.stop(&n).await;
        }
    }
}

pub fn cleanup_orphans(paths: &Paths) {
    let mut sys = System::new_all();
    sys.refresh_all();
    let rd = match std::fs::read_dir(&paths.pids) {
        Ok(r) => r,
        Err(_) => return,
    };
    for entry in rd.flatten() {
        let pid: u32 = match std::fs::read_to_string(entry.path())
            .ok()
            .and_then(|s| s.trim().parse().ok())
        {
            Some(p) => p,
            None => {
                let _ = std::fs::remove_file(entry.path());
                continue;
            }
        };
        let ours = sys
            .process(Pid::from_u32(pid))
            .map(|p| {
                let joined = p.cmd().join(" ");
                joined.contains("bot.main") || joined.contains("panel.app:app")
            })
            .unwrap_or(false);
        if ours {
            #[cfg(unix)]
            {
                let _ = std::process::Command::new("kill")
                    .args(["-TERM", &pid.to_string()])
                    .status();
            }
            #[cfg(windows)]
            {
                let _ = std::process::Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T"])
                    .status();
            }
            tracing::warn!("Осиротевший процесс PID {pid} завершён");
        }
        let _ = std::fs::remove_file(entry.path());
    }
}