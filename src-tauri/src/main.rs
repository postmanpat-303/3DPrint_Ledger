#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backup;
mod filament_recipe;
mod printers;
mod store;
mod supplier_import;
#[cfg(test)]
mod tests;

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
            read_ledger,
            write_ledger,
            attachment,
            printers::printer_preview,
            backup_folder,
            backup_now,
            restore_backup,
            export_csv
        ])
        .run(tauri::generate_context!())
        .expect("Could not start 3DPrint Ledger");
}
