use serde::Serialize;
use tauri::{
    AppHandle, State,
    ipc::{Channel, Response},
};
use tokio::sync::Semaphore;

use crate::{
    CommandError,
    latex::{Artifact, Compiler, Error, Phase, Request},
    library,
    library_commands::{ProfileState, with_profile},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CompileError {
    code: &'static str,
    message: std::borrow::Cow<'static, str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diagnostic: Option<String>,
}

static ARTIFACT_READERS: Semaphore = Semaphore::const_new(4);

impl From<CommandError> for CompileError {
    fn from(error: CommandError) -> Self {
        Self {
            code: error.code,
            message: error.message,
            diagnostic: None,
        }
    }
}

impl From<Error> for CompileError {
    fn from(error: Error) -> Self {
        let (code, message, diagnostic) = match error {
            Error::Unavailable => (
                "compileUnavailable",
                "Brak zgodnego lokalnego profilu izolowanego składu.",
                None,
            ),
            Error::InvalidInput => (
                "invalidInput",
                "Nieprawidłowa migawka lub przekroczony limit PDF.",
                None,
            ),
            Error::Busy => ("busy", "Trwa skład innej notatki.", None),
            Error::NotFound => ("notFound", "Wynik składu jest już niedostępny.", None),
            Error::Cancelled => ("cancelled", "Skład został anulowany.", None),
            Error::Timeout => ("compileTimeout", "Skład przekroczył limit czasu.", None),
            Error::Isolation => (
                "isolation",
                "Nie można potwierdzić bezpiecznego wykonania składu.",
                None,
            ),
            Error::Typesetting(log) => (
                "typesetting",
                "LaTeX nie utworzył dokumentu PDF.",
                Some(log),
            ),
        };
        Self {
            code,
            message: std::borrow::Cow::Borrowed(message),
            diagnostic,
        }
    }
}

#[tauri::command]
pub(crate) async fn tex_compile_available() -> bool {
    tauri::async_runtime::spawn_blocking(Compiler::available)
        .await
        .unwrap_or(false)
}

#[tauri::command]
pub(crate) async fn tex_compile_note(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    compiler: State<'_, Compiler>,
    input: Request,
    on_progress: Channel<Phase>,
) -> Result<Artifact, CompileError> {
    if !Compiler::available() {
        return Err(Error::Unavailable.into());
    }
    let id = input.note_id.clone();
    let generation = input.generation;
    let source = with_profile(app, profile, move |db| {
        let note = library::open_note(db, &id)?;
        if note.generation != generation {
            return Err(library::Error::GenerationConflict(Box::new(note)));
        }
        Ok(note.source)
    })
    .await?;
    let compiler = compiler.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        compiler.run(input, &source, |phase| {
            let _ = on_progress.send(phase);
        })
    })
    .await
    .map_err(|_| Error::Isolation)?
    .map_err(CompileError::from)
}

#[tauri::command]
pub(crate) async fn tex_cancel_compile(
    compiler: State<'_, Compiler>,
    operation_id: String,
) -> Result<(), CompileError> {
    compiler.cancel(&operation_id).map_err(CompileError::from)
}

#[tauri::command]
pub(crate) async fn tex_read_artifact(
    compiler: State<'_, Compiler>,
    artifact_id: String,
    begin: usize,
    end: usize,
) -> Result<Response, CompileError> {
    let _reader = ARTIFACT_READERS.try_acquire().map_err(|_| Error::Busy)?;
    compiler
        .read(&artifact_id, begin, end)
        .map(Response::new)
        .map_err(CompileError::from)
}
