use serde::{Deserialize, Serialize};
use std::time::Duration;

const RELEASES: &str = "https://github.com/postmanpat-303/3DPrint_Ledger/releases";
const API: &str = "https://api.github.com/repos/postmanpat-303/3DPrint_Ledger/releases";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
}

#[derive(Serialize)]
pub(crate) struct Update {
    version: String,
    tag: String,
}

fn version_parts(value: &str) -> Option<(u64, u64, u64)> {
    let mut parts = value.split('.');
    let version = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(version)
}

fn release_parts(tag: &str) -> Option<((u64, u64, u64), Option<u64>)> {
    let tag = tag.strip_prefix('v')?;
    if let Some((version, preview)) = tag.split_once("-preview.") {
        Some((version_parts(version)?, Some(preview.parse().ok()?)))
    } else {
        Some((version_parts(tag)?, None))
    }
}

fn newer_release(releases: Vec<Release>, installed: (u64, u64, u64)) -> Option<Update> {
    releases
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let (version, preview) = release_parts(&release.tag_name)?;
            (version > installed).then_some((version, preview, release.tag_name))
        })
        .max_by_key(|(version, preview, _)| (*version, preview.is_none(), *preview))
        .map(|((major, minor, patch), _, tag)| Update {
            version: format!("{major}.{minor}.{patch}"),
            tag,
        })
}

#[tauri::command]
pub(crate) fn app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub(crate) async fn check_for_update(app: tauri::AppHandle) -> Result<Option<Update>, String> {
    let installed = &app.package_info().version;
    let installed = (installed.major, installed.minor, installed.patch);
    let response = reqwest::Client::builder()
        .user_agent("3DPrint-Ledger")
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(super::message)?
        .get(API)
        .query(&[("per_page", 100)])
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| format!("Could not check GitHub for updates. {error}"))?;
    let releases = serde_json::from_slice(&response.bytes().await.map_err(super::message)?)
        .map_err(super::message)?;
    Ok(newer_release(releases, installed))
}

#[tauri::command]
pub(crate) fn open_update_download(tag: String) -> Result<(), String> {
    let ((major, minor, patch), preview) = release_parts(&tag).ok_or("Unknown release version.")?;
    let mut safe_tag = format!("v{major}.{minor}.{patch}");
    if let Some(preview) = preview {
        safe_tag.push_str(&format!("-preview.{preview}"));
    }
    let url = format!("{RELEASES}/tag/{safe_tag}");

    open_link(&url)
}

#[tauri::command]
pub(crate) fn open_project() -> Result<(), String> {
    open_link("https://github.com/postmanpat-303/3DPrint_Ledger")
}

#[tauri::command]
pub(crate) fn open_coffee() -> Result<(), String> {
    open_link("https://buymeacoffee.com/postmanpat")
}

fn open_link(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut opener = {
        let mut command = std::process::Command::new("rundll32.exe");
        command.arg("url.dll,FileProtocolHandler");
        command
    };
    #[cfg(target_os = "linux")]
    let mut opener = std::process::Command::new("xdg-open");
    #[cfg(target_os = "macos")]
    let mut opener = std::process::Command::new("open");

    opener.arg(url).spawn().map_err(super::message)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_releases_numerically_and_includes_previews() {
        let release = |tag: &str, draft| Release {
            tag_name: tag.into(),
            draft,
        };
        let update = newer_release(
            vec![
                release("v0.1.10", false),
                release("v0.1.10-preview.1", false),
                release("v0.1.10-preview.2", false),
                release("v0.2.0", true),
                release("v1.0.0-unknown", false),
            ],
            (0, 1, 5),
        )
        .unwrap();
        assert_eq!(update.tag, "v0.1.10-preview.2");
        assert!(newer_release(vec![release("v0.1.5-preview.1", false)], (0, 1, 5)).is_none());
        assert!(release_parts("v0.1.10/../../bad").is_none());
    }
}
