#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backup;
mod filament_recipe;
mod printers;
mod store;
mod supplier_import;
#[cfg(test)]
mod tests;
mod updates;

use serde_json::Value;
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use tauri::{Manager, State};
use tokio::sync::Mutex;

struct Ledger {
    db: SqlitePool,
    directory: PathBuf,
    operations: Mutex<()>,
    backup_job: Mutex<()>,
}
fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[tauri::command]
async fn read_ledger(state: State<'_, Ledger>) -> Result<Value, String> {
    let _guard = state.operations.lock().await;
    store::snapshot(&state.db).await.map_err(message)
}
#[tauri::command]
async fn write_ledger(
    state: State<'_, Ledger>,
    action: String,
    data: Value,
) -> Result<i64, String> {
    let _guard = state.operations.lock().await;
    store::mutate(&state.db, &action, data)
        .await
        .map_err(message)
}
#[tauri::command]
async fn attachment(state: State<'_, Ledger>, id: i64) -> Result<Value, String> {
    let _guard = state.operations.lock().await;
    store::file(&state.db, id).await.map_err(message)
}

#[tauri::command]
async fn backup_folder(state: State<'_, Ledger>, folder: String) -> Result<(), String> {
    if !folder.is_empty() && !Path::new(&folder).is_absolute() {
        return Err("Enter an absolute folder path.".into());
    }
    let _job = state.backup_job.lock().await;
    let _guard = state.operations.lock().await;
    backup::setting(&state.db, "backup_folder", &folder)
        .await
        .map_err(message)?;
    backup::setting(&state.db, "backup_day", "")
        .await
        .map_err(message)
}

async fn run_backup(state: &Ledger, automatic: bool) -> store::Result<Option<String>> {
    let _job = state.backup_job.lock().await;
    let staging = tempfile::Builder::new()
        .prefix("backup-")
        .tempdir_in(&state.directory)?;
    let stage = staging.path().join(backup::name());
    let today = chrono::Local::now().date_naive().to_string();
    let folder = {
        let _guard = state.operations.lock().await;
        let folder = backup::get(&state.db, "backup_folder")
            .await?
            .unwrap_or_default();
        if folder.is_empty() {
            return if automatic {
                Ok(None)
            } else {
                Err("Save a backup folder first.".into())
            };
        }
        if automatic && backup::get(&state.db, "backup_day").await?.as_deref() == Some(&today) {
            return Ok(None);
        }
        if let Err(error) = backup::snapshot(&state.db, &stage).await {
            let _ = tokio::fs::remove_file(&stage).await;
            backup::setting(&state.db, "backup_error", &error.to_string()).await?;
            return Err(error);
        }
        folder
    };
    let result = backup::publish(&stage, Path::new(&folder)).await;
    let _ = tokio::fs::remove_file(&stage).await;
    let _guard = state.operations.lock().await;
    match result {
        Ok(path) => {
            backup::setting(&state.db, "backup_day", &today).await?;
            backup::setting(
                &state.db,
                "backup_success",
                &chrono::Local::now().to_rfc3339(),
            )
            .await?;
            backup::setting(&state.db, "backup_error", "").await?;
            Ok(Some(path.display().to_string()))
        }
        Err(error) => {
            backup::setting(&state.db, "backup_error", &error.to_string()).await?;
            Err(error)
        }
    }
}
#[tauri::command]
async fn backup_now(state: State<'_, Ledger>) -> Result<Option<String>, String> {
    run_backup(&state, false).await.map_err(message)
}
#[tauri::command]
async fn restore_backup(state: State<'_, Ledger>, file: String) -> Result<String, String> {
    let source = Path::new(&file);
    if !source.is_absolute() || source.extension().and_then(|s| s.to_str()) != Some("ledger") {
        return Err("Enter the full path to a .ledger backup.".into());
    }
    let _job = state.backup_job.lock().await;
    let staged = state.directory.join(format!("restore-{}", backup::name()));
    let safety = state
        .directory
        .join(format!("pre-restore-{}", backup::name()));
    let result = async {
        tokio::fs::copy(source, &staged).await?;
        let _guard = state.operations.lock().await;
        backup::restore(&state.db, &staged, &safety).await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(safety.display().to_string())
    }
    .await;
    let _ = tokio::fs::remove_file(&staged).await;
    result.map_err(message)
}

#[tauri::command]
async fn export_csv(
    app: tauri::AppHandle,
    state: State<'_, Ledger>,
    kind: String,
    month: String,
) -> Result<String, String> {
    let data = {
        let _guard = state.operations.lock().await;
        store::snapshot(&state.db).await.map_err(message)?
    };
    let folder = app.path().download_dir().map_err(message)?;
    tauri::async_runtime::spawn_blocking(move || {
        save_csv(&folder, &data, &kind, &month)
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|error| format!("Could not save CSV to {}. {error}", folder.display()))
    })
    .await
    .map_err(message)?
}

fn save_csv(folder: &Path, data: &Value, kind: &str, month: &str) -> store::Result<PathBuf> {
    use std::io::{ErrorKind, Write};

    if !month.is_empty()
        && (month.len() != 7
            || chrono::NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d").is_err())
    {
        return Err("Select a valid report month.".into());
    }
    let csv = csv_text(data, kind, month)?;
    let report = match kind {
        "orders" => "sales",
        "payments" => "receipts",
        _ => "expenses",
    };
    std::fs::create_dir_all(folder)?;
    let mut temporary = tempfile::NamedTempFile::new_in(folder)?;
    temporary.write_all(b"\xEF\xBB\xBF")?;
    temporary.write_all(csv.as_bytes())?;
    temporary.as_file().sync_all()?;

    let period = if month.is_empty() {
        "all-months"
    } else {
        month
    };
    let mut attempt = 1;
    loop {
        let name = if attempt == 1 {
            format!("{report}-{period}.csv")
        } else {
            format!("{report}-{period} ({attempt}).csv")
        };
        let path = folder.join(name);
        match temporary.persist_noclobber(&path) {
            Ok(_) => return Ok(path),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
                temporary = error.file;
                attempt += 1;
            }
            Err(error) => return Err(error.error.into()),
        }
    }
}

fn csv_text(data: &Value, kind: &str, month: &str) -> store::Result<String> {
    let (headers, date_key): (&[&str], &str) = match kind {
        "orders" => (
            &[
                "id",
                "business",
                "ordered_on",
                "sold_on",
                "status",
                "total",
                "paid",
            ],
            "sold_on",
        ),
        "payments" => (
            &[
                "id", "reseller", "paid_on", "method", "amount", "note", "lines",
            ],
            "paid_on",
        ),
        "expenses" => (
            &[
                "id", "category", "supplier", "spent_on", "cents", "quantity", "method",
            ],
            "spent_on",
        ),
        _ => return Err("Unknown CSV export.".into()),
    };
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(headers)?;
    for item in data[kind].as_array().ok_or("Ledger data unavailable.")? {
        if !month.is_empty()
            && !item[date_key]
                .as_str()
                .is_some_and(|date| date.starts_with(month))
        {
            continue;
        }
        writer.write_record(headers.iter().map(|key| match &item[*key] {
            Value::Null => String::new(),
            Value::String(value) => {
                if value.trim_start().starts_with(['=', '+', '-', '@'])
                    || value.starts_with(['\t', '\r', '\n'])
                {
                    format!("'{value}")
                } else {
                    value.clone()
                }
            }
            value => value.to_string(),
        }))?;
    }
    Ok(String::from_utf8(writer.into_inner()?)?)
}
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let directory = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&directory)?;
            let db = tauri::async_runtime::block_on(store::open(&directory.join("ledger.sqlite")))
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            app.manage(Ledger {
                db,
                directory,
                operations: Mutex::new(()),
                backup_job: Mutex::new(()),
            });
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut timer = tokio::time::interval(std::time::Duration::from_secs(900));
                loop {
                    timer.tick().await;
                    let _ = run_backup(&handle.state::<Ledger>(), true).await;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            slice_3mf,
            read_ledger,
            write_ledger,
            attachment,
            printers::printer_preview,
            backup_folder,
            backup_now,
            restore_backup,
            export_csv,
            updates::app_version,
            updates::check_for_update,
            updates::open_coffee,
            updates::open_project,
            updates::open_update_download
        ])
        .run(tauri::generate_context!())
        .expect("Could not start 3DPrint Ledger");
}

#[tauri::command]
async fn slice_3mf(request: tauri::ipc::Request<'_>) -> Result<tauri::ipc::Response, String> {
    let tauri::ipc::InvokeBody::Raw(data) = request.body() else {
        return Err("Choose a 3MF project.".into());
    };
    if data.len() > 100 * 1024 * 1024 || !data.starts_with(b"PK\x03\x04") {
        return Err("Choose a 3MF project under 100 MB.".into());
    }
    let slicer = match request
        .headers()
        .get("x-slicer")
        .and_then(|v| v.to_str().ok())
    {
        Some("snapmaker") => r"C:\Program Files\Snapmaker_Orca\snapmaker-orca.exe",
        Some("bambu") => r"C:\Program Files\Bambu Studio\bambu-studio.exe",
        Some("orca") => r"C:\Program Files\OrcaSlicer\orca-slicer.exe",
        _ => return Err("Select a supported slicer.".into()),
    };
    let plate = request
        .headers()
        .get("x-plate")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u8>().ok())
        .filter(|n| *n > 0)
        .ok_or("Select a plate number.")?;
    let bytes = data.clone();
    tauri::async_runtime::spawn_blocking(move || slice_project(bytes, slicer, plate))
        .await
        .map_err(message)?
        .map(tauri::ipc::Response::new)
}

#[cfg(not(windows))]
fn slice_project(_: Vec<u8>, _: &str, _: u8) -> Result<Vec<u8>, String> {
    Err("Export a sliced plate from the slicer on this computer.".into())
}

#[cfg(windows)]
fn slice_project(bytes: Vec<u8>, slicer: &str, plate: u8) -> Result<Vec<u8>, String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let exe = Path::new(slicer);
    if !exe.is_file() {
        return Err(
            "The selected slicer was not found in Program Files. Import a sliced plate instead."
                .into(),
        );
    }
    let temp = tempfile::tempdir().map_err(message)?;
    let input = temp.path().join("project.3mf");
    std::fs::write(&input, bytes).map_err(message)?;
    let mut child = Command::new(exe)
        .current_dir(temp.path())
        .arg("--slice")
        .arg(plate.to_string())
        .arg("--outputdir")
        .arg(temp.path())
        .args(["--export-3mf", "estimate.3mf"])
        .arg(input)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .spawn()
        .map_err(message)?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(message)? {
            if !status.success() {
                return Err("Could not slice this plate. Check the plate number and printer profile in the selected slicer.".into());
            }
            break;
        }
        if start.elapsed() > Duration::from_secs(300) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(
                "Slicing exceeded five minutes. Export a sliced plate from your slicer.".into(),
            );
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let output = temp.path().join("estimate.3mf");
    if std::fs::metadata(&output)
        .map_err(|_| "The slicer produced no sliced plate.")?
        .len()
        > 100 * 1024 * 1024
    {
        return Err("Sliced file exceeds 100 MB.".into());
    }
    std::fs::read(output).map_err(message)
}
