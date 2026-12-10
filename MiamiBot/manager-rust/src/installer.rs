installer = r"""use std::process::Stdio;
use crate::config::{self, Paths, PYTHON_MIN};

pub async fn install_and_repair(paths: &Paths) -> Result<Vec<String>, String> {
    let mut log = Vec::new();
    log.push("-> Proverka struktury proekta".into());
    check_structure(paths, &mut log)?;
    log.push("-> Proverka Python Runtime".into());
    ensure_runtime(paths, &mut log).await?;
    check_python_version(paths, &mut log)?;
    log.push("-> Sozdanie venv".into());
    ensure_venv(paths, &mut log)?;
    log.push("-> Proverka pip".into());
    ensure_pip(paths, &mut log)?;
    log.push("-> Ustanovka zavisimostey".into());
    install_requirements(paths, &mut log)?;
    log.push("-> Sozdanie papok".into());
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    log.push("-> Sozdanie .env".into());
    ensure_env(paths, &mut log)?;
    log.push("OK: Vse gotovo".into());
    Ok(log)
}

fn check_structure(paths: &Paths, log: &mut Vec<String>) -> Result<(), String> {
    if config::find_app_dir(&paths.root).is_some() {
        log.push("  OK: Struktura naidena".into());
        return Ok(());
    }
    let zip = paths.root.join("miami-discord-bot.zip");
    if zip.exists() {
        log.push("  -> Vosstanovlenie iz zip".into());
        extract_zip(&zip, &paths.app)?;
        if config::find_app_dir(&paths.root).is_some() { return Ok(()); }
    }
    Err("Struktura proekta ne naidena".into())
}

fn extract_zip(archive: &std::path::Path, target: &std::path::Path) -> Result<(), String> {
    let f = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Bad archive: {e}"))?;
    std::fs::create_dir_all(target).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let mut entry = z.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        if name.contains("..") || name.starts_with('/') {
            return Err(format!("Unsafe path: {name}"));
        }
        let out = target.join(&name);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        } else {
            if let Some(p) = out.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
            let mut dst = std::fs::File::create(&out).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

async fn ensure_runtime(paths: &Paths, log: &mut Vec<String>) -> Result<(), String> {
    if config::runtime_python(paths).exists() {
        log.push("  OK: Runtime naiden".into());
        return Ok(());
    }
    log.push("  -> Skachivanie Python Runtime".into());
    let client = reqwest::Client::builder().user_agent("miami-manager").build().map_err(|e| e.to_string())?;
    let json: serde_json::Value = client
        .get("https://api.github.com/repos/astral-sh/python-build-standalone/releases/latest")
        .send().await.map_err(|e| format!("GitHub API: {e}"))?
        .json().await.map_err(|e| e.to_string())?;
    let triple = if cfg!(windows) { "x86_64-pc-windows-msvc-install_only.tar.gz" }
                 else { "x86_64-unknown-linux-gnu-install_only.tar.gz" };
    let url = json["assets"].as_array().ok_or("Bad API response")?
        .iter().find_map(|a| {
            let n = a["name"].as_str()?;
            if n.contains(triple) { a["browser_download_url"].as_str().map(str::to_string) } else { None }
        }).ok_or("Runtime archive not found")?;
    let bytes = client.get(&url).send().await.map_err(|e| format!("Download: {e}"))?
        .bytes().await.map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&paths.runtime).map_err(|e| e.to_string())?;
    let tmp = paths.runtime.join("runtime.tar.gz");
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    let file = std::fs::File::open(&tmp).map_err(|e| e.to_string())?;
    tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(&paths.runtime).map_err(|e| format!("Unpack: {e}"))?;
    std::fs::remove_file(&tmp).ok();
    if !config::runtime_python(paths).exists() { return Err("Python not found after unpack".into()); }
    log.push("  OK: Runtime razvyornut".into());
    Ok(())
}

fn run_capture(py: &std::path::Path, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new(py).args(args).stdout(Stdio::piped()).stderr(Stdio::piped())
        .output().map_err(|e| format!("{py:?}: {e}"))?;
    if !out.status.success() { return Err(format!("Error: {}", String::from_utf8_lossy(&out.stderr).trim())); }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn check_python_version(paths: &Paths, log: &mut Vec<String>) -> Result<(), String> {
    let py = config::runtime_python(paths);
    let v = run_capture(&py, &["--version"])?;
    let ver_str = v.split_whitespace().nth(1).ok_or("No version")?;
    let parts: Vec<&str> = ver_str.split('.').collect();
    if parts.len() < 2 { return Err(format!("Bad version: {v}")); }
    let major: u8 = parts[0].parse().unwrap_or(0);
    let minor: u8 = parts[1].parse().unwrap_or(0);
    if (major, minor) < PYTHON_MIN { return Err(format!("Python {v} too old, need >= 3.11")); }
    run_capture(&py, &["-c", "import sys, ssl, sqlite3; print('ok')"])?;
    log.push(format!("  OK: Python {v}"));
    Ok(())
}

fn ensure_venv(paths: &Paths, _log: &mut Vec<String>) -> Result<(), String> {
    let rt = config::runtime_python(paths);
    let venv = config::venv_python(paths);
    if venv.exists() { return Ok(()); }
    run_capture(&rt, &["-m", "venv", paths.venv.to_str().unwrap_or("venv")])?;
    Ok(())
}

fn ensure_pip(paths: &Paths, _log: &mut Vec<String>) -> Result<(), String> {
    let py = config::venv_python(paths);
    if run_capture(&py, &["-m", "pip", "--version"]).is_ok() { return Ok(()); }
    run_capture(&py, &["-m", "ensurepip", "--upgrade"])?;
    Ok(())
}

fn install_requirements(paths: &Paths, _log: &mut Vec<String>) -> Result<(), String> {
    let py = config::venv_python(paths);
    let req = config::find_app_dir(&paths.root).map(|a| a.join("requirements.txt")).filter(|p| p.exists()).ok_or("requirements.txt not found")?;
    let st = std::process::Command::new(&py).args(["-m", "pip", "install", "--upgrade", "pip"]).status().map_err(|e| e.to_string())?;
    if !st.success() { return Err("pip upgrade failed".into()); }
    let st = std::process::Command::new(&py).args(["-m", "pip", "install", "-r", req.to_str().unwrap_or(""), "--disable-pip-version-check"])
        .current_dir(config::find_app_dir(&paths.root).unwrap_or_default()).status().map_err(|e| e.to_string())?;
    if !st.success() { return Err("requirements install failed".into()); }
    Ok(())
}

fn ensure_env(paths: &Paths, log: &mut Vec<String>) -> Result<(), String> {
    let env = paths.root.join(".env");
    if env.exists() { log.push("  OK: .env exists".into()); return Ok(()); }
    let example = config::find_app_dir(&paths.root).map(|a| a.join(".env.example")).filter(|p| p.exists());
    match example {
        Some(ex) => { std::fs::copy(&ex, &env).map_err(|e| e.to_string())?; log.push("  WARN: .env created from example".into()); }
        None => log.push("  WARN: .env.example not found".into()),
    }
    Ok(())
}