import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import type { JobPort, JobSnapshot } from "../contracts/jobs";
import type { LibraryItem, LibraryPort } from "../contracts/library";

export const isDesktop = isTauri;

export function createDesktopLibrary(): LibraryPort {
  return {
    list: () => invoke<LibraryItem[]>("library_list"),
  };
}

export function createDesktopJobs(): JobPort {
  return {
    startDemo: (receive) => invoke<JobSnapshot>("job_start_demo", { onEvent: new Channel(receive) }),
    attach: (jobId, receive) => invoke<JobSnapshot>("job_attach", { jobId, onEvent: new Channel(receive) }),
    cancel: (jobId) => invoke<JobSnapshot>("job_cancel", { jobId }),
  };
}
