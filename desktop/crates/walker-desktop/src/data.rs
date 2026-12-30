//! Where the native version keeps its data, and the first-launch import of the server database.

use std::path::PathBuf;

use walker_core::store::Store;

/// `%APPDATA%\Walker Native` (override: `WALKER_DATA_DIR`). Distinct from the server version's
/// `%APPDATA%\Walker`, which is only ever read.
pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("WALKER_DATA_DIR") {
        return PathBuf::from(dir);
    }
    let base = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    base.join("Walker Native")
}

/// The server version's database (override: `WALKER_IMPORT_SOURCE`; `none` disables the import).
fn import_source() -> Option<PathBuf> {
    match std::env::var("WALKER_IMPORT_SOURCE") {
        Ok(v) if v.eq_ignore_ascii_case("none") => None,
        Ok(v) => Some(PathBuf::from(v)),
        Err(_) => std::env::var("APPDATA").ok().map(|a| PathBuf::from(a).join("Walker").join("walker.db")),
    }
}

/// Open the native database; on first launch, import the server database once. Returns the store
/// and a one-line message about the import, if one ran or failed.
pub fn open() -> Result<(Store, Option<String>), Box<dyn std::error::Error>> {
    let dir = data_dir();
    let mut store = Store::open(&dir.join("walker.db"))?;
    let mut message = None;
    if store.is_empty()?
        && store.last_import()?.is_none()
        && let Some(source) = import_source().filter(|p| p.exists())
    {
        let now = walker_core::chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        message = Some(match store.import_server_db(&source, &dir.join("backups"), &now) {
            Ok((summary, backup)) => {
                format!("Imported from the server version: {summary}. Backup: {}", backup.display())
            }
            Err(e) => format!("The server database could not be imported: {e}"),
        });
    }
    Ok((store, message))
}
