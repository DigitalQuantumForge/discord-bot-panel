cat > /workspaces/discord-bot-panel/MiamiBot/manager-rust/src/installer.rs << 'RUSTEOF'
use std::process::Stdio;
use crate::config::{self, Paths, PYTHON_MIN};

pub async fn install_and_repair(paths: &Paths) -> Result<Vec<String>, String> {
    let mut log = Vec::new();
    log.push("→ Проверка структуры проекта".into());
    check_structure(paths, &mut log)?;
    log.push("→ Проверка Python Runtime".into());
    ensure_runtime(paths, &mut log).await?;
    check_python_version(paths, &mut log)?;
    log.push("→ Создание виртуального окружения".into());
    ensure_venv(paths, &mut log)?;
    log.push("→ Проверка pip".into());
    ensure_pip(paths, &mut log)?;
    log.push("→ Установка зависимостей".into());
    install_requirements(paths, &mut log)?;
    log.push("→ Создание служебных папок".into());
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    log.push("→ Создание .env".into());
    ensure_env(paths, &mut log)?;
    log.push("✅ Всё готово".into());
    Ok(log)
}

fn check_structure(paths: &Paths, log: &mut Vec<String>) -> Result<(), String> {
    if config::find_app_dir(&paths.root).is_some() { log.push("  ✓ Структура найдена".into()); return Ok(()); }
    let zip = paths.root.join("miami-discord-bot.zip");
    if zip.exists() {
        log.push("  → Восстановление из miami-discord-bot.zip".into());
        extract_zip(&zip, &paths.app)?;
        if config::find_app_dir(&paths.root).is_some() { return Ok(()); }
    }
    Err("Структура проекта не найдена".into())
}

fn extract_zip(archive: &std::path::Path, target: &std::path::Path) -> Result<(), String> {
    let f = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Повреждённый архив: {e}"))?;
    std::fs::create_dir_all(target).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let mut entry = z.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        if name.contains("..") || name.starts_with('/') { return Err(format!("Небезопасный путь: {name}")); }
        let out = target.join(&name);
        if entry.is_dir() { std::fs::create_dir_all(&out).map_err(|e| e.to_string())?; }
        else {
            if let Some(p) = out.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
            let mut dst = std::fs::File::create(&out).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

async fn ensure_runtime(paths: &Paths, log: &mut Vec<String>) -> Result<(), String> {
    if config::runtime_python(paths).exists() { log.push("  ✓ Runtime найден".into()); return Ok(()); }
    log.push("  → Скачивание Python Runtime".into());
    let client = reqwest::Client::builder().user_agent("miami-manager").build().map_err(|e| e.to_string())?;
    let json: serde_json::Value = client.get("https://api.github.com/repos/astral-sh/python-build-standalone/releases/latest").send().await.map_err(|e| format!("GitHub API: {e}"))?.json().await.map_err(|e| e.to_string())?;
    let triple = if cfg!(windows) { "x86_64-pc-windows-msvc-install_only.tar.gz" } else { "x86_64-unknown-linux-gnu-install_only.tar.gz" };
    let url = json["assets"].as_array().ok_or("Некорректный ответ API")?.iter().find_map(|a| {
        let n = a["name"].as_str()?;
        if n.contains(triple) { a["browser_download_url"].as_str().map(str::to_string) } else { None }
    }).ok_or("Архив
