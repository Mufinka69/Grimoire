use std::{
    cell::RefCell,
    ffi::OsString,
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use gtk::{
    FileChooserAction, FileChooserNative, FileFilter, MessageDialog, ResponseType, glib, prelude::*,
};
use rustix::{
    fs::{
        AtFlags, FileType, Mode, OFlags, RenameFlags, Stat, fstat, open, openat, renameat_with,
        statat, unlinkat,
    },
    io::Errno,
};
use tauri::WebviewWindow;
use tokio::sync::oneshot;
use uuid::Uuid;

use super::{Error, Outcome};

pub(super) async fn export(
    window: WebviewWindow,
    filename: String,
    source: String,
) -> Result<Outcome, Error> {
    let Some(path) = choose_file(window.clone(), filename).await? else {
        return Ok(Outcome::Cancelled);
    };
    let destination = tauri::async_runtime::spawn_blocking(move || Destination::prepare(path))
        .await
        .map_err(|_| Error::WriteFailed)??;
    let overwrite = if destination.original.is_some() {
        if !confirm_overwrite(window, destination.path.clone()).await? {
            return Ok(Outcome::Cancelled);
        }
        true
    } else {
        false
    };
    tauri::async_runtime::spawn_blocking(move || destination.publish(source.as_bytes(), overwrite))
        .await
        .map_err(|_| Error::WriteFailed)??;
    Ok(Outcome::Saved)
}

async fn run_dialog<T: Send + 'static>(
    window: WebviewWindow,
    show: impl FnOnce(gtk::Window, oneshot::Sender<Result<T, Error>>) + Send + 'static,
) -> Result<T, Error> {
    let (sender, receiver) = oneshot::channel();
    let parent = window.clone();
    window
        .run_on_main_thread(move || match parent.gtk_window() {
            Ok(parent) => show(parent.upcast(), sender),
            Err(_) => {
                let _ = sender.send(Err(Error::Unavailable));
            }
        })
        .map_err(|_| Error::Unavailable)?;
    receiver.await.map_err(|_| Error::Unavailable)?
}

async fn choose_file(window: WebviewWindow, filename: String) -> Result<Option<PathBuf>, Error> {
    run_dialog(window, move |parent, sender| {
        let dialog = FileChooserNative::new(
            Some("Eksportuj do LaTeX"),
            Some(&parent),
            FileChooserAction::Save,
            Some("Zapisz"),
            Some("Anuluj"),
        );
        let filter = FileFilter::new();
        filter.set_name(Some("Źródła LaTeX (.tex)"));
        filter.add_pattern("*.[tT][eE][xX]");
        dialog.add_filter(filter);
        dialog.set_modal(true);
        dialog.set_local_only(true);
        dialog.set_current_name(&filename);
        // Ask separately after resolving the final name, including any added extension.
        dialog.set_do_overwrite_confirmation(false);
        let sender = Rc::new(RefCell::new(Some(sender)));
        let response = Rc::clone(&sender);
        dialog.connect_response(move |dialog, choice| {
            if let Some(sender) = response.borrow_mut().take() {
                let selection = if choice == ResponseType::Accept {
                    dialog.filename().map(Some).ok_or(Error::UnsafeDestination)
                } else {
                    Ok(None)
                };
                let _ = sender.send(selection);
            }
        });
        dialog.show();
        glib::timeout_add_local(Duration::from_millis(50), move || {
            if sender
                .borrow()
                .as_ref()
                .is_some_and(|sender| !sender.is_closed())
            {
                glib::ControlFlow::Continue
            } else {
                dialog.hide();
                glib::ControlFlow::Break
            }
        });
    })
    .await
}

async fn confirm_overwrite(window: WebviewWindow, path: PathBuf) -> Result<bool, Error> {
    run_dialog(window, move |parent, sender| {
        let path = path.to_string_lossy();
        let dialog = MessageDialog::builder()
            .transient_for(&parent)
            .modal(true)
            .destroy_with_parent(true)
            .message_type(gtk::MessageType::Question)
            .text("Zastąpić istniejący plik?")
            .secondary_text(path.as_ref())
            .build();
        dialog.add_button("Anuluj", ResponseType::Cancel);
        dialog.add_button("Zastąp plik", ResponseType::Accept);
        dialog.set_default_response(ResponseType::Cancel);
        let sender = Rc::new(RefCell::new(Some(sender)));
        let response = Rc::clone(&sender);
        dialog.connect_response(move |dialog, choice| {
            if let Some(sender) = response.borrow_mut().take() {
                let _ = sender.send(Ok(choice == ResponseType::Accept));
            }
            dialog.close();
        });
        dialog.show_all();
        glib::timeout_add_local(Duration::from_millis(50), move || {
            if sender
                .borrow()
                .as_ref()
                .is_some_and(|sender| !sender.is_closed())
            {
                glib::ControlFlow::Continue
            } else {
                dialog.hide();
                glib::ControlFlow::Break
            }
        });
    })
    .await
}

#[derive(Eq, PartialEq)]
struct Identity {
    device: u64,
    inode: u64,
    size: i64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl From<Stat> for Identity {
    fn from(stat: Stat) -> Self {
        Self {
            device: stat.st_dev,
            inode: stat.st_ino,
            size: stat.st_size,
            modified: (stat.st_mtime, stat.st_mtime_nsec as i64),
            changed: (stat.st_ctime, stat.st_ctime_nsec as i64),
        }
    }
}

impl Identity {
    fn matches_relocated(&self, moved: &Self) -> bool {
        self.device == moved.device
            && self.inode == moved.inode
            && self.size == moved.size
            && self.modified == moved.modified
    }
}

struct Destination {
    path: PathBuf,
    directory: File,
    name: OsString,
    original: Option<Identity>,
}

fn identity(directory: &File, name: &OsString) -> Result<Option<Identity>, Error> {
    match statat(directory, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if FileType::from_raw_mode(stat.st_mode).is_file() => Ok(Some(stat.into())),
        Ok(_) => Err(Error::UnsafeDestination),
        Err(Errno::NOENT) => Ok(None),
        Err(error) => Err(io::Error::from(error).into()),
    }
}

impl Destination {
    fn prepare(mut path: PathBuf) -> Result<Self, Error> {
        if !path.is_absolute() {
            return Err(Error::UnsafeDestination);
        }
        let mut name = path
            .file_name()
            .ok_or(Error::UnsafeDestination)?
            .to_os_string();
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("tex"))
        {
            name.push(".tex");
            path.set_file_name(&name);
        }
        let directory = Self::open_parent(&path)?;
        let original = identity(&directory, &name)?;
        Ok(Self {
            path,
            directory,
            name,
            original,
        })
    }

    fn open_parent(path: &Path) -> Result<File, Error> {
        open(
            path.parent().ok_or(Error::UnsafeDestination)?,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(|_| Error::UnsafeDestination)
    }

    fn check_parent(&self) -> Result<(), Error> {
        let selected = Self::open_parent(&self.path).map_err(|_| Error::DestinationChanged)?;
        let selected = fstat(&selected).map_err(io::Error::from)?;
        let opened = fstat(&self.directory).map_err(io::Error::from)?;
        if (selected.st_dev, selected.st_ino) != (opened.st_dev, opened.st_ino) {
            return Err(Error::DestinationChanged);
        }
        Ok(())
    }

    fn publish(self, bytes: &[u8], overwrite: bool) -> Result<(), Error> {
        if self.original.is_some() != overwrite {
            return Err(Error::DestinationChanged);
        }
        let temporary = OsString::from(format!(".mathnotes-recovery-{}.tex", Uuid::new_v4()));
        let mut output = File::from(
            openat(
                &self.directory,
                Path::new(&temporary),
                OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::RUSR | Mode::WUSR,
            )
            .map_err(io::Error::from)?,
        );
        let result = (|| {
            output.write_all(bytes)?;
            output.sync_all()?;
            self.check_parent()?;
            if overwrite {
                if identity(&self.directory, &self.name)? != self.original {
                    return Err(Error::DestinationChanged);
                }
                return self.exchange_confirmed(&temporary);
            } else {
                renameat_with(
                    &self.directory,
                    &temporary,
                    &self.directory,
                    &self.name,
                    RenameFlags::NOREPLACE,
                )
                .map_err(io::Error::from)?;
            }
            self.directory
                .sync_all()
                .map_err(|_| Error::SyncUncertain)?;
            self.check_parent().map_err(|_| Error::PublicationMoved)
        })();
        if let Err(error) = &result
            && !matches!(
                error,
                Error::SyncUncertain
                    | Error::RecoveryAvailable
                    | Error::RecoveryUncertain
                    | Error::PublicationMoved
            )
        {
            let _ = unlinkat(&self.directory, &temporary, AtFlags::empty());
        }
        result
    }

    fn exchange_confirmed(&self, temporary: &OsString) -> Result<(), Error> {
        renameat_with(
            &self.directory,
            temporary,
            &self.directory,
            &self.name,
            RenameFlags::EXCHANGE,
        )
        .map_err(io::Error::from)?;
        self.directory
            .sync_all()
            .map_err(|_| Error::RecoveryUncertain)?;
        self.check_parent().map_err(|_| Error::PublicationMoved)?;
        // renameat2 changes ctime. The object moved out of the selected name
        // still has its original device, inode, size and modification time.
        if !matches!(identity(&self.directory, temporary), Ok(Some(moved))
            if self.original.as_ref().is_some_and(|confirmed| confirmed.matches_relocated(&moved)))
        {
            return Err(Error::RecoveryAvailable);
        }
        unlinkat(&self.directory, temporary, AtFlags::empty())
            .map_err(|_| Error::RecoveryUncertain)?;
        self.directory.sync_all().map_err(|_| Error::SyncUncertain)
    }
}

#[cfg(test)]
mod tests;
