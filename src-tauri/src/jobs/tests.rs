use std::sync::Barrier;

use super::*;

fn no_delivery(_: watch::Receiver<JobSnapshot>) -> JoinHandle<()> {
    tokio::spawn(async {})
}

#[test]
fn reconnects_to_latest_progress_and_cancels_the_worker_once() {
    tauri::async_runtime::block_on(async {
        let jobs = Jobs::default();
        let initial = jobs.start_demo(no_delivery).unwrap();
        assert_eq!(initial.sequence, 0);
        assert!(matches!(jobs.start_demo(no_delivery), Err(JobError::Busy)));

        let (snapshots, mut events) = tokio::sync::mpsc::channel(24);
        let attached = jobs
            .attach(&initial.job_id, |mut state| {
                tokio::spawn(async move {
                    while state.changed().await.is_ok() {
                        let snapshot = state.borrow_and_update().clone();
                        snapshots.send(snapshot).await.unwrap();
                    }
                })
            })
            .unwrap();
        let progress = tokio::time::timeout(Duration::from_secs(2), events.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(progress.sequence > attached.sequence);

        let cancelled = jobs.cancel(&initial.job_id).unwrap();
        assert_eq!(cancelled.status, JobStatus::Cancelled);
        let terminal = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                let snapshot = events.recv().await.unwrap();
                if snapshot.is_terminal() {
                    break snapshot;
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(terminal, cancelled);
        assert_eq!(jobs.cancel(&initial.job_id).unwrap(), cancelled);
        assert_eq!(
            jobs.attach(&initial.job_id, |_| panic!(
                "terminal attaches need no delivery task"
            ))
            .unwrap(),
            cancelled
        );

        let next = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                match jobs.start_demo(no_delivery) {
                    Ok(next) => break next,
                    Err(JobError::Busy) => tokio::task::yield_now().await,
                    Err(error) => panic!("unexpected start failure: {error:?}"),
                }
            }
        })
        .await
        .unwrap();
        assert_ne!(initial.job_id, next.job_id);
        jobs.cancel(&next.job_id).unwrap();
    });
}

#[test]
fn finish_and_cancel_race_preserves_exactly_one_terminal_state() {
    tauri::async_runtime::block_on(async {
        let jobs = Jobs::default();
        let id = Uuid::new_v4();
        let (latest, _) = watch::channel(JobSnapshot {
            job_id: id.to_string(),
            sequence: 10,
            status: JobStatus::Running,
            completed_steps: TOTAL_STEPS - 1,
            total_steps: TOTAL_STEPS,
        });
        jobs.registry().unwrap().jobs.push_back(Job {
            id,
            latest,
            delivery: None,
        });

        let barrier = Arc::new(Barrier::new(2));
        let racer = barrier.clone();
        let worker = jobs.clone();
        let finish = tokio::task::spawn_blocking(move || {
            racer.wait();
            worker.advance(id, TOTAL_STEPS);
        });
        let app = jobs.clone();
        let cancel = tokio::task::spawn_blocking(move || {
            barrier.wait();
            app.cancel(&id.to_string()).unwrap()
        });
        finish.await.unwrap();
        let terminal = cancel.await.unwrap();
        assert!(terminal.is_terminal());
        assert_eq!(terminal.sequence, 11);
        assert!(!jobs.advance(id, TOTAL_STEPS));
        assert_eq!(jobs.cancel(&terminal.job_id).unwrap(), terminal);
    });
}

#[test]
fn rejects_malformed_and_unknown_job_ids() {
    let jobs = Jobs::default();
    assert!(matches!(jobs.cancel("../job"), Err(JobError::InvalidId)));
    assert!(matches!(
        jobs.cancel(&Uuid::new_v4().to_string()),
        Err(JobError::NotFound)
    ));
}
