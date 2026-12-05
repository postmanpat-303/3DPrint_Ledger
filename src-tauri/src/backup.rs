use crate::store::Result;
use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection, SqlitePool};
use std::path::{Path, PathBuf};

pub async fn setting(db: &SqlitePool, key: &str, value: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(db)
    .await?;
    Ok(())
}
pub async fn get(db: &SqlitePool, key: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar("SELECT value FROM settings WHERE key=?")
        .bind(key)
        .fetch_optional(db)
        .await?)
}

async fn validate(db: &mut SqliteConnection) -> Result<()> {
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&mut *db)
        .await?;
    if integrity != "ok"
        || sqlx::query("PRAGMA foreign_key_check")
            .fetch_optional(db)
            .await?
            .is_some()
    {
        return Err("The backup failed SQLite integrity checks.".into());
    }
    Ok(())
}
async fn schema(db: &mut SqliteConnection) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query_as("SELECT name,sql FROM sqlite_schema WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .fetch_all(db).await?)
}

async fn copy(source: &mut SqliteConnection, destination: &mut SqliteConnection) -> Result<()> {
    use libsqlite3_sys::*;
    let mut source = source.lock_handle().await?;
    let mut destination = destination.lock_handle().await?;
    // The SQLx handle guards suspend their workers for the duration of the SQLite backup.
    unsafe {
        let handle = sqlite3_backup_init(
            destination.as_raw_handle().as_ptr(),
            c"main".as_ptr(),
            source.as_raw_handle().as_ptr(),
            c"main".as_ptr(),
        );
        if handle.is_null() {
            return Err("SQLite could not start the backup.".into());
        }
        let status = sqlite3_backup_step(handle, -1);
        let finish = sqlite3_backup_finish(handle);
        if status != SQLITE_DONE || finish != SQLITE_OK {
            return Err(format!("SQLite backup failed ({status}, {finish}).").into());
        }
    }
    Ok(())
}

pub fn name() -> String {
    format!(
        "3DPrint-Ledger-v1-{}-{}.ledger",
        chrono::Utc::now().format("%Y%m%dT%H%M%SZ"),
        uuid::Uuid::new_v4()
    )
}

pub async fn snapshot(db: &SqlitePool, path: &Path) -> Result<()> {
    let mut target = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true),
    )
    .await?;
    copy(&mut *db.acquire().await?, &mut target).await?;
    validate(&mut target).await?;
    target.close().await?;
    Ok(())
}

pub async fn publish(staged: &Path, folder: &Path) -> Result<PathBuf> {
    let name = staged.file_name().ok_or("Missing backup filename.")?;
    let final_path = folder.join(name);
    let partial = final_path.with_extension("partial");
    let result = async {
        tokio::fs::copy(staged, &partial).await?;
        tokio::fs::OpenOptions::new()
            .write(true)
            .open(&partial)
            .await?
            .sync_all()
            .await?;
        let mut copied = SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(&partial)
                .read_only(true),
        )
        .await?;
        validate(&mut copied).await?;
        copied.close().await?;
        tokio::fs::rename(&partial, &final_path).await?;
        Ok::<(), Box<dyn std::error::Error + Send + Sync>>(())
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&partial).await;
    }
    result?;
    // Filenames sort by UTC timestamp. Leave unrelated files and pre-restore safety copies alone.
    let mut reader = tokio::fs::read_dir(folder).await?;
    let mut backups = Vec::new();
    while let Some(entry) = reader.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("3DPrint-Ledger-v1-")
            && name.ends_with(".ledger")
            && entry.file_type().await?.is_file()
        {
            backups.push(entry.path());
        }
    }
    backups.sort_unstable_by(|a, b| b.cmp(a));
    for old in backups.into_iter().skip(14) {
        tokio::fs::remove_file(old).await?;
    }
    Ok(final_path)
}

pub async fn restore(db: &SqlitePool, staged: &Path, safety: &Path) -> Result<()> {
    let mut source = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(staged)
            .pragma("trusted_schema", "OFF"),
    )
    .await?;
    validate(&mut source).await?;
    let mut live = db.acquire().await?;
    let source_versions: Vec<(i64, bool, Vec<u8>)> =
        sqlx::query_as("SELECT version,success,checksum FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&mut source)
            .await?;
    let live_versions: Vec<(i64, bool, Vec<u8>)> =
        sqlx::query_as("SELECT version,success,checksum FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&mut *live)
            .await?;
    if source_versions.is_empty() || !live_versions.starts_with(&source_versions) {
        return Err("This backup uses different ledger migrations.".into());
    }
    if source_versions.len() < live_versions.len() {
        sqlx::migrate!().run_direct(&mut source).await?;
        validate(&mut source).await?;
    }
    if schema(&mut source).await? != schema(&mut live).await? {
        return Err("This backup uses a different ledger schema.".into());
    }
    drop(live);
    snapshot(db, safety).await?;
    copy(&mut source, &mut *db.acquire().await?).await?;
    Ok(())
}
