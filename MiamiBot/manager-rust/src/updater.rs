content = r"""use serde::Deserialize;
use sha2::{Digest, Sha256};
use crate::config::{Paths, RELEASES_API};

#[derive(Deserialize)]
struct Release { tag_name: String, body: Option<String>, assets: Vec<Asset> }
#[derive(Deserialize)]
struct Asset { name: String, browser_download_url: String }

pub async fn update_all(paths: &Paths) -> Result<Vec<String>, String> {
    let mut log = Vec::new();
    log.push("-> Checking GitHub Releases".into());
    let client = reqwest::Client::builder().user_agent("miami-manager").build().map_err(|e| e.to_string())?;
    let resp = client.get(RELEASES_API).send().await.map_err(|e| format!("GitHub API: {e}"))?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        log.push("  WARN: No releases yet".into());
        log.push("  Files unchanged".into());
        return Ok(log);
    }
    if !resp.status().is_success() { return Err(format!("GitHub API: {}", resp.status())); }
    let rel: Release = resp.json().await.map_err(|e| e.to_string())?;
    log.push(format!("  OK: Latest release: {}", rel.tag_name));
    let want = if cfg!(windows) { "miami-bot-win64.zip" } else { "miami-bot-linux64.tar.gz" };
    let asset = rel.assets.iter().find(|a| a.name == want).ok_or_else(|| format!("No {want} in release"))?;
    log.push(format!("  -> Downloading {want}"));
    let bytes = client.get(&asset.browser_download_url).send().await.map_err(|e| format!("Download: {e}"))?.bytes().await.map_err(|e| e.to_string())?;
    let got = format!("{:x}", Sha256::digest(&bytes));
    match find_sha256(rel.body.as_deref().unwrap_or(""), want) {
        Some(exp) if exp.eq_ignore_ascii_case(&got) => log.push("  OK: SHA256 verified".into()),
        Some(exp) => return Err(format!("SHA256 MISMATCH!\n  expected: {exp}\n  got:      {got}")),
        None => log.push("  WARN: No SHA256 in release notes".into()),
    }
    log.push("  -> Creating backup".into());
    backup_user_data(paths, &mut log)?;
    log.push("  -> Unpacking update".into());
    let tmp = paths.backups.join("update");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    if want.ends_with(".zip") {
        let mut cur = std::io::Cursor::new(&bytes);
        let mut z = zip::ZipArchive::new(&mut cur).map_err(|e| format!("Archive: {e}"))?;
        for i in 0..z.len() {
            let mut entry = z.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().to_string();
            if name.contains("..") { return Err(format!("Unsafe path: {name}")); }
            let out = tmp.join(&name);
            if entry.is_dir() { std::fs::create_dir_all(&out).map_err(|e| e.to_string())?; }
            else {
                if let Some(p) = out.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
                let mut dst = std::fs::File::create(&out).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut dst).map_err(|e| e.to_string())?;
            }
        }
    } else {
        tar::Archive::new(flate2::read::GzDecoder::new(&bytes[..])).unpack(&tmp).map_err(|e| format!("Unpack: {e}"))?;
    }
    log.push("  -> Applying update".into());
    apply_update(paths, &tmp, &mut log)?;
    log.push("OK: Update applied. Data preserved.".into());
    Ok(log)
}

fn find_sha256(body: &str, want: &str) -> Option<String> {
    for line in body.lines() {
        if line.contains(want) {
            if let Some(h) = line.split_whitespace().find(|t| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit())) {
                return Some(h.to_string());
            }
        }
    }
    None
}

fn backup_user_data(paths: &Paths, log: &mut Vec<String>) -> Result<(), String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dst = paths.backups.join(format!("backup-{stamp}"));
    std::fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
    for name in [".env", "data", "logs", "config"] {
        let src = paths.root.join(name);
        if src.exists() { copy_tree(&src, &dst.join(name), &[]).map_err(|e| format!("Backup {name}: {e}"))?; }
    }
    log.push(format!("  OK: Backup: {}", dst.display()));
    Ok(())
}

const PROTECTED: [&str; 7] = [".env", "data", "logs", "config", "backups", "venv", "runtime"];

fn apply_update(paths: &Paths, src: &std::path::Path, log: &mut Vec<String>) -> Result<(), String> {
    copy_tree(src, &paths.root, &PROTECTED)?;
    let new_mgr = src.join(if cfg!(windows) { "MiamiBot.exe" } else { "MiamiBot" });
    if new_mgr.exists() {
        let cur = std::env::current_exe().unwrap_or_default();
        let target = if cfg!(windows) { paths.root.join("MiamiBot.exe") } else { paths.root.join("MiamiBot") };
        if cur == target {
            std::fs::rename(&target, paths.backups.join("MiamiBot.old")).ok();
            std::fs::copy(&new_mgr, &target).map_err(|e| e.to_string())?;
            log.push("  OK: Miami Manager updated".into());
        }
    }
    Ok(())
}

fn copy_tree(src: &std::path::Path, dst: &std::path::Path, skip_top: &[&str]) -> Result<(), String> {
    let mut stack = vec![src.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rel = dir.strip_prefix(src).unwrap_or(std::path::Path::new(""));
        if let Some(first) = rel.components().next() {
            let f = first.as_os_str().to_string_lossy().to_string();
            if skip_top.contains(&f.as_str()) { continue; }
        }
        let out = dst.join(rel);
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let p = entry.path();
            if p.is_dir() { stack.push(p); }
            else { std::fs::copy(&p, out.join(entry.file_name())).map_err(|e| e.to_string())?; }
        }
    }
    Ok(())
}