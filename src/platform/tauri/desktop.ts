import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { JobPort, JobSnapshot } from "../contracts/jobs";
import type { DesktopLifecyclePort, LibraryPort } from "../contracts/library";

export const isDesktop = isTauri;

export function createDesktopLibrary(): LibraryPort {
  return {
    list: (offset) => invoke("library_list", { offset }),
    listFolders: (offset) => invoke("library_list_folders", { offset }),
    createFolder: (input) => invoke("library_create_folder", { input }),
    renameFolder: (folderId, title) => invoke("library_rename_folder", { folderId, title }),
    listTrash: (offset) => invoke("library_list_trash", { offset }),
    setTrashed: (input) => invoke("library_set_trashed", { input }),
    moveFolder: (input) => invoke("library_move_folder", { input }),
    createNote: (input) => invoke("library_create_note", { input }),
    openNote: (noteId) => invoke("library_open_note", { noteId }),
    saveNote: (input) => invoke("library_save_note", { input }),
    listRevisions: (noteId, offset) => invoke("library_list_revisions", { noteId, offset }),
    restoreNote: (input) => invoke("library_restore_note", { input }),
    search: (query, offset) => invoke("library_search", { query, offset }),
  };
}

export function createDesktopLifecycle(): DesktopLifecyclePort {
  const window = getCurrentWindow();
  return {
    onCloseRequested(shouldAllow, onCloseFailed) {
      let pending = false;
      return window.onCloseRequested(async (event) => {
        event.preventDefault();
        if (pending) return;
        pending = true;
        try {
          if (!await shouldAllow()) {
            pending = false;
            return;
          }
          await window.destroy();
        } catch (error) {
          pending = false;
          onCloseFailed(error);
        }
      });
    },
  };
}

export function createDesktopJobs(): JobPort {
  return {
    startDemo: (receive) => invoke<JobSnapshot>("job_start_demo", { onEvent: new Channel(receive) }),
    attach: (jobId, receive) => invoke<JobSnapshot>("job_attach", { jobId, onEvent: new Channel(receive) }),
    cancel: (jobId) => invoke<JobSnapshot>("job_cancel", { jobId }),
  };
}
