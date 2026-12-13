use tauri::{State, ipc::Channel};
use tokio::{sync::watch, task::JoinHandle};

use crate::{
    CommandError,
    jobs::{JobError, JobSnapshot, Jobs},
};

impl From<JobError> for CommandError {
    fn from(error: JobError) -> Self {
        let (code, message) = match error {
            JobError::InvalidId => ("invalidJobId", "Identyfikator zadania jest nieprawidłowy."),
            JobError::NotFound => ("jobNotFound", "Zadanie nie jest już dostępne."),
            JobError::Busy => ("jobBusy", "Przykładowe zadanie jest już uruchomione."),
            JobError::Unavailable => ("jobUnavailable", "Nie można odczytać stanu zadania."),
        };
        Self {
            code,
            message: std::borrow::Cow::Borrowed(message),
            current: None,
        }
    }
}

#[tauri::command]
pub(crate) async fn job_start_demo(
    jobs: State<'_, Jobs>,
    on_event: Channel<JobSnapshot>,
) -> Result<JobSnapshot, CommandError> {
    jobs.start_demo(|state| deliver(state, on_event))
        .map_err(CommandError::from)
}

#[tauri::command]
pub(crate) async fn job_attach(
    jobs: State<'_, Jobs>,
    job_id: String,
    on_event: Channel<JobSnapshot>,
) -> Result<JobSnapshot, CommandError> {
    jobs.attach(&job_id, |state| deliver(state, on_event))
        .map_err(CommandError::from)
}

#[tauri::command]
pub(crate) async fn job_cancel(
    jobs: State<'_, Jobs>,
    job_id: String,
) -> Result<JobSnapshot, CommandError> {
    jobs.cancel(&job_id).map_err(CommandError::from)
}

fn deliver(
    mut state: watch::Receiver<JobSnapshot>,
    channel: Channel<JobSnapshot>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        while state.changed().await.is_ok() {
            let snapshot = state.borrow_and_update().clone();
            let terminal = snapshot.is_terminal();
            if channel.send(snapshot).is_err() || terminal {
                break;
            }
        }
    })
}
