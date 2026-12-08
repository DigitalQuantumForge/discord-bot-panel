use std::process::Command;
use std::thread;
use std::time::Duration;

use crate::config::SERVICE_NAME;

pub fn service_exists() -> bool {
    if !cfg!(windows) {
        return false;
    }

    let output = Command::new("sc")
        .args(["query", SERVICE_NAME])
        .output()
        .ok();

    match output {
        Some(out) => out.status.success(),
        None => false,
    }
}

pub fn service_status() -> Option<String> {
    if !cfg!(windows) {
        return None;
    }

    let output = Command::new("sc")
        .args(["query", SERVICE_NAME])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if line.contains("STATE") {
            if line.contains("RUNNING") {
                return Some("RUNNING".into());
            } else if line.contains("STOPPED") {
                return Some("STOPPED".into());
            } else if line.contains("START_PENDING") {
                return Some("STARTING".into());
            } else if line.contains("STOP_PENDING") {
                return Some("STOPPING".into());
            }
        }
    }
    Some("UNKNOWN".into())
}

pub fn install_service(exe_path: &std::path::Path) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Установка службы поддерживается только в Windows".into());
    }

    if service_exists() {
        return Err(format!(
            "Служба «{SERVICE_NAME}» уже существует.\nУдалите её сначала или используйте пункт «Запустить»."
        ));
    }

    let exe = exe_path
        .to_str()
        .ok_or("Неверный путь к .exe")?;

    let is_admin = Command::new("net")
        .args(["session"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if !is_admin {
        return Err("Запустите от имени администратора".into());
    }

    let status = Command::new("sc")
        .args([
            "create",
            SERVICE_NAME,
            "binPath=",
            exe,
            "start=",
            "auto",
            "DisplayName=",
            "Miami Discord Bot Manager",
            "obj=",
            "LocalSystem",
        ])
        .status()
        .map_err(|e| format!("Ошибка sc create: {e}"))?;

    if !status.success() {
        return Err("Не удалось создать службу".into());
    }

    Command::new("sc")
        .args([
            "failure",
            SERVICE_NAME,
            "reset=",
            "86400",
            "actions=",
            "restart/5000/restart/5000/restart/5000",
        ])
        .status()
        .ok();

    Ok(())
}

pub fn uninstall_service() -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Только для Windows".into());
    }

    if !service_exists() {
        return Err("Служба не установлена".into());
    }

    if let Some(status) = service_status() {
        if status == "RUNNING" {
            Command::new("sc")
                .args(["stop", SERVICE_NAME])
                .status()
                .ok();
            thread::sleep(Duration::from_secs(2));
        }
    }

    let status = Command::new("sc")
        .args(["delete", SERVICE_NAME])
        .status()
        .map_err(|e| format!("Ошибка sc delete: {e}"))?;

    if !status.success() {
        return Err("Не удалось удалить службу".into());
    }
    Ok(())
}

pub fn start_service() -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Только для Windows".into());
    }

    if !service_exists() {
        return Err("Служба не установлена".into());
    }

    if let Some(status) = service_status() {
        if status == "RUNNING" {
            return Err("Служба уже запущена".into());
        }
    }

    Command::new("sc")
        .args(["start", SERVICE_NAME])
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn stop_service() -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Только для Windows".into());
    }

    if !service_exists() {
        return Err("Служба не установлена".into());
    }

    Command::new("sc")
        .args(["stop", SERVICE_NAME])
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}