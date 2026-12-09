mod job_commands;
mod jobs;
mod library;
mod storage;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tokio::sync::OnceCell;

#[derive(Clone, Serialize)]
struct CommandError {
    code: &'static str,
    message: &'static str,
}

impl From<storage::ProfileError> for CommandError {
    fn from(error: storage::ProfileError) -> Self {
        match error {
            storage::ProfileError::NewerSchema => Self {
                code: "newerSchema",
                message: "Profil wymaga nowszej wersji MathNotes.",
            },
            storage::ProfileError::Locked => Self {
                code: "profileLocked",
                message: "Użyj wcześniej otwartego okna MathNotes i spróbuj ponownie.",
            },
            _ => Self::profile_unavailable(),
        }
    }
}

impl CommandError {
    fn profile_unavailable() -> Self {
        Self {
            code: "profileUnavailable",
            message: "Nie można otworzyć lokalnego profilu MathNotes.",
        }
    }
}

type ProfileState = OnceCell<storage::Profile>;

#[tauri::command]
async fn library_list(
    app: AppHandle,
    profile: State<'_, ProfileState>,
) -> Result<Vec<library::LibraryItem>, CommandError> {
    profile
        .get_or_try_init(|| async {
            let path = app
                .path()
                .app_data_dir()
                .map_err(|_| CommandError::profile_unavailable())?
                .join("profile");
            tauri::async_runtime::spawn_blocking(move || storage::Profile::open(&path))
                .await
                .map_err(|_| CommandError::profile_unavailable())?
                .map_err(CommandError::from)
        })
        .await?;
    Ok(library::list())
}

#[tauri::command]
fn ipc_probe_denied() {}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ProfileState::new())
        .manage(jobs::Jobs::default())
        .invoke_handler(tauri::generate_handler![
            library_list,
            ipc_probe_denied,
            job_commands::job_start_demo,
            job_commands::job_attach,
            job_commands::job_cancel,
        ])
        .run(tauri::generate_context!())
        .expect("error while running MathNotes");
}
