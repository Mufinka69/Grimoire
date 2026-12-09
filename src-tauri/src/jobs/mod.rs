use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use serde::Serialize;
use tokio::{sync::watch, task::JoinHandle};
use uuid::Uuid;

const HISTORY_LIMIT: usize = 32;
const TOTAL_STEPS: u8 = 20;
const STEP_DELAY: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum JobStatus {
    Queued,
    Running,
    Succeeded,
    Cancelled,
}

impl JobStatus {
    fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Cancelled)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobSnapshot {
    job_id: String,
    sequence: u32,
    status: JobStatus,
    completed_steps: u8,
    total_steps: u8,
}

impl JobSnapshot {
    pub(crate) fn is_terminal(&self) -> bool {
        self.status.is_terminal()
    }
}

#[derive(Debug)]
pub(crate) enum JobError {
    InvalidId,
    NotFound,
    Busy,
    Unavailable,
}

struct Job {
    id: Uuid,
    latest: watch::Sender<JobSnapshot>,
    delivery: Option<JoinHandle<()>>,
}

impl Job {
    fn attach(
        &mut self,
        deliver: impl FnOnce(watch::Receiver<JobSnapshot>) -> JoinHandle<()>,
    ) -> JobSnapshot {
        if let Some(previous) = self.delivery.take() {
            previous.abort();
        }
        let receiver = self.latest.subscribe();
        let snapshot = receiver.borrow().clone();
        if !snapshot.is_terminal() {
            self.delivery = Some(deliver(receiver));
        }
        snapshot
    }

    fn set_state(&self, status: JobStatus, completed_steps: u8) {
        self.latest.send_modify(|current| {
            current.sequence += 1;
            current.status = status;
            current.completed_steps = completed_steps;
        });
    }
}

#[derive(Default)]
struct Registry {
    jobs: VecDeque<Job>,
    worker: Option<Uuid>,
}

impl Registry {
    fn find(&mut self, id: Uuid) -> Result<&mut Job, JobError> {
        self.jobs
            .iter_mut()
            .find(|job| job.id == id)
            .ok_or(JobError::NotFound)
    }
}

#[derive(Clone, Default)]
pub(crate) struct Jobs(Arc<Mutex<Registry>>);

impl Jobs {
    pub(crate) fn start_demo(
        &self,
        deliver: impl FnOnce(watch::Receiver<JobSnapshot>) -> JoinHandle<()>,
    ) -> Result<JobSnapshot, JobError> {
        let mut registry = self.registry()?;
        if registry.worker.is_some() {
            return Err(JobError::Busy);
        }
        if registry.jobs.len() == HISTORY_LIMIT {
            registry.jobs.pop_front();
        }
        let id = Uuid::new_v4();
        let (latest, receiver) = watch::channel(JobSnapshot {
            job_id: id.to_string(),
            sequence: 0,
            status: JobStatus::Queued,
            completed_steps: 0,
            total_steps: TOTAL_STEPS,
        });
        let mut job = Job {
            id,
            latest,
            delivery: None,
        };
        let initial = job.attach(deliver);
        registry.jobs.push_back(job);
        registry.worker = Some(id);
        tokio::spawn(self.clone().run_demo(id, receiver));
        Ok(initial)
    }

    pub(crate) fn attach(
        &self,
        id: &str,
        deliver: impl FnOnce(watch::Receiver<JobSnapshot>) -> JoinHandle<()>,
    ) -> Result<JobSnapshot, JobError> {
        let id = parse_id(id)?;
        let mut registry = self.registry()?;
        Ok(registry.find(id)?.attach(deliver))
    }

    pub(crate) fn cancel(&self, id: &str) -> Result<JobSnapshot, JobError> {
        let id = parse_id(id)?;
        let mut registry = self.registry()?;
        let job = registry.find(id)?;
        let current = job.latest.borrow().clone();
        if !current.is_terminal() {
            job.set_state(JobStatus::Cancelled, current.completed_steps);
        }
        Ok(job.latest.borrow().clone())
    }

    async fn run_demo(self, id: Uuid, mut state: watch::Receiver<JobSnapshot>) {
        if self.advance(id, 0) {
            for completed in 1..=TOTAL_STEPS {
                let cancelled =
                    tokio::time::timeout(STEP_DELAY, state.wait_for(JobSnapshot::is_terminal))
                        .await
                        .is_ok();
                if cancelled || !self.advance(id, completed) {
                    break;
                }
            }
        }
        if let Ok(mut registry) = self.registry() {
            registry.worker = None;
        }
    }

    fn advance(&self, id: Uuid, completed: u8) -> bool {
        let Ok(mut registry) = self.registry() else {
            return false;
        };
        let Ok(job) = registry.find(id) else {
            return false;
        };
        if job.latest.borrow().is_terminal() {
            return false;
        }
        let status = if completed == TOTAL_STEPS {
            JobStatus::Succeeded
        } else {
            JobStatus::Running
        };
        job.set_state(status, completed);
        true
    }

    fn registry(&self) -> Result<MutexGuard<'_, Registry>, JobError> {
        self.0.lock().map_err(|_| JobError::Unavailable)
    }
}

fn parse_id(raw: &str) -> Result<Uuid, JobError> {
    if raw.len() != 36 {
        return Err(JobError::InvalidId);
    }
    let id = Uuid::parse_str(raw).map_err(|_| JobError::InvalidId)?;
    if id.get_version_num() != 4 || id.to_string() != raw {
        return Err(JobError::InvalidId);
    }
    Ok(id)
}

#[cfg(test)]
mod tests;
