//! Bounded local queues. Public progress never contains prompts or provider output.
use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    routing::{get, post},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{Semaphore, watch},
    time::Instant,
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub phase: String,
    pub started_at: u128,
    pub updated_at: u128,
    pub timeout_seconds: u64,
}
struct Entry {
    progress: Progress,
    cancel: watch::Sender<bool>,
}
pub struct Manager {
    entries: Mutex<HashMap<String, Entry>>,
    slots: Arc<Semaphore>,
    capacity: usize,
}
#[derive(Debug, PartialEq)]
pub enum WorkError {
    Full,
    Duplicate,
    Cancelled,
    Timeout,
}
fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}
pub fn new_id() -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    format!(
        "{}-{}",
        now(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}
fn active(status: &str) -> bool {
    matches!(status, "queued" | "running")
}

/// Admission happens before spawning, so clients can cancel as soon as they get an ID.
pub struct Ticket<'a> {
    manager: &'a Manager,
    id: String,
    cancelled: watch::Receiver<bool>,
    deadline: Instant,
    finished: bool,
}
impl Drop for Ticket<'_> {
    fn drop(&mut self) {
        if !self.finished {
            self.manager.finish(&self.id, "cancelled");
        }
    }
}
impl Ticket<'_> {
    pub async fn run<T, E>(
        mut self,
        work: impl Future<Output = Result<T, E>>,
    ) -> Result<Result<T, E>, WorkError> {
        let manager = self.manager;
        let id = self.id.clone();
        // Cancellation sent before the task is first polled must not be lost.
        let already_cancelled = *self.cancelled.borrow();
        let result = if already_cancelled {
            Err(WorkError::Cancelled)
        } else {
            tokio::select! { biased;
                _=self.cancelled.changed()=>Err(WorkError::Cancelled),
                _=tokio::time::sleep_until(self.deadline)=>Err(WorkError::Timeout),
                value=async {
                    let _permit=manager.slots.acquire().await.expect("queue stays open");
                    if let Some(e)=manager.entries.lock().unwrap().get_mut(&id) {
                        e.progress.status="running".into();e.progress.phase="starting".into();e.progress.updated_at=now();
                    }
                    work.await
                }=>Ok(value)
            }
        };
        manager.finish(
            &id,
            match &result {
                Ok(Ok(_)) => "finished",
                Ok(Err(_)) => "failed",
                Err(WorkError::Timeout) => "timeout",
                _ => "cancelled",
            },
        );
        self.finished = true;
        result
    }
}
impl Manager {
    pub fn new(concurrency: usize, capacity: usize) -> Self {
        assert!(concurrency > 0 && capacity >= concurrency);
        Self {
            entries: Mutex::new(HashMap::new()),
            slots: Arc::new(Semaphore::new(concurrency)),
            capacity,
        }
    }
    pub fn get(&self, id: &str) -> Option<Progress> {
        self.entries
            .lock()
            .unwrap()
            .get(id)
            .map(|e| e.progress.clone())
    }
    pub fn stage(&self, id: &str, phase: &str) {
        if let Some(e) = self.entries.lock().unwrap().get_mut(id) {
            if active(&e.progress.status) {
                e.progress.phase = phase.into();
                e.progress.updated_at = now();
            }
        }
    }
    fn finish(&self, id: &str, status: &str) {
        if let Some(e) = self.entries.lock().unwrap().get_mut(id) {
            e.progress.status = status.into();
            e.progress.phase = status.into();
            e.progress.updated_at = now();
        }
    }
    pub fn cancel(&self, id: &str) -> bool {
        let map = self.entries.lock().unwrap();
        map.get(id)
            .is_some_and(|e| active(&e.progress.status) && e.cancel.send(true).is_ok())
    }
    pub fn list(&self) -> Vec<Progress> {
        let mut list: Vec<_> = self
            .entries
            .lock()
            .unwrap()
            .values()
            .map(|e| e.progress.clone())
            .collect();
        list.sort_by_key(|e| std::cmp::Reverse(e.started_at));
        list.truncate(100);
        list
    }
    pub fn reserve(
        &self,
        id: &str,
        kind: &str,
        timeout: Duration,
    ) -> Result<Ticket<'_>, WorkError> {
        let mut map = self.entries.lock().unwrap();
        if map.get(id).is_some_and(|e| active(&e.progress.status)) {
            return Err(WorkError::Duplicate);
        }
        if map.values().filter(|e| active(&e.progress.status)).count() >= self.capacity {
            return Err(WorkError::Full);
        }
        if map.len() >= 200 {
            let oldest = map
                .iter()
                .filter(|(_, e)| !active(&e.progress.status))
                .min_by_key(|(_, e)| e.progress.updated_at)
                .map(|(id, _)| id.clone());
            if let Some(id) = oldest {
                map.remove(&id);
            }
        }
        let (tx, rx) = watch::channel(false);
        let timestamp = now();
        map.insert(
            id.into(),
            Entry {
                progress: Progress {
                    id: id.into(),
                    kind: kind.into(),
                    status: "queued".into(),
                    phase: "queued".into(),
                    started_at: timestamp,
                    updated_at: timestamp,
                    timeout_seconds: timeout.as_secs(),
                },
                cancel: tx,
            },
        );
        Ok(Ticket {
            manager: self,
            id: id.into(),
            cancelled: rx,
            deadline: Instant::now() + timeout,
            finished: false,
        })
    }
    pub async fn run<T, E>(
        &self,
        id: &str,
        kind: &str,
        timeout: Duration,
        work: impl Future<Output = Result<T, E>>,
    ) -> Result<Result<T, E>, WorkError> {
        self.reserve(id, kind, timeout)?.run(work).await
    }
}
pub fn manager() -> &'static Manager {
    static MANAGER: OnceLock<Manager> = OnceLock::new();
    MANAGER.get_or_init(|| Manager::new(2, 8))
}
pub fn render_manager() -> &'static Manager {
    static MANAGER: OnceLock<Manager> = OnceLock::new();
    MANAGER.get_or_init(|| Manager::new(1, 4))
}
pub fn stage(phase: &str) {
    if let Ok(id) = crate::xingchi::REQUEST_ID.try_with(Clone::clone) {
        manager().stage(&id, phase);
    }
}
pub fn routes() -> Router<crate::api::AppState> {
    Router::new()
        .route("/api/tasks", get(list))
        .route("/api/tasks/{id}", get(status))
        .route("/api/tasks/{id}/cancel", post(cancel))
}
async fn list() -> Json<Vec<Progress>> {
    let mut entries = manager().list();
    entries.extend(render_manager().list());
    entries.sort_by_key(|e| std::cmp::Reverse(e.started_at));
    entries.truncate(100);
    Json(entries)
}
async fn status(Path(id): Path<String>) -> Result<Json<Progress>, StatusCode> {
    manager()
        .get(&id)
        .or_else(|| render_manager().get(&id))
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}
async fn cancel(Path(id): Path<String>) -> StatusCode {
    let ai = manager().cancel(&id);
    let render = render_manager().cancel(&id);
    if ai || render {
        StatusCode::ACCEPTED
    } else {
        StatusCode::CONFLICT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn queue_is_bounded_and_cancel_releases_slot() {
        let m = Arc::new(Manager::new(1, 2));
        let first_ticket = m.reserve("first", "test", Duration::from_secs(10)).unwrap();
        let first = first_ticket.run(std::future::pending::<Result<(), ()>>());
        tokio::pin!(first);
        assert!(
            tokio::time::timeout(Duration::from_millis(2), &mut first)
                .await
                .is_err()
        );
        let second = m
            .reserve("second", "test", Duration::from_secs(10))
            .unwrap();
        assert!(matches!(
            m.reserve("third", "test", Duration::from_secs(1)),
            Err(WorkError::Full)
        ));
        assert!(m.cancel("first"));
        assert_eq!(first.await, Err(WorkError::Cancelled));
        assert_eq!(second.run(async { Ok::<_, ()>(42) }).await, Ok(Ok(42)));
        assert!(!m.cancel("second"));
    }
    #[tokio::test]
    async fn cancellation_before_poll_and_application_failure_are_reported() {
        let m = Manager::new(1, 2);
        let ticket = m.reserve("early", "test", Duration::from_secs(1)).unwrap();
        assert!(m.cancel("early"));
        assert_eq!(
            ticket
                .run(async {
                    panic!("cancelled work must never run");
                    #[allow(unreachable_code)]
                    Ok::<(), ()>(())
                })
                .await,
            Err(WorkError::Cancelled)
        );
        assert_eq!(
            m.run("failure", "test", Duration::from_secs(1), async {
                Err::<(), _>("provider")
            })
            .await,
            Ok(Err("provider"))
        );
        assert_eq!(m.get("failure").unwrap().status, "failed");
        assert!(!m.cancel("failure"));
    }
    #[tokio::test]
    async fn deadlines_include_queue_time_and_dropped_requests_release_permits() {
        let m = Manager::new(1, 3);
        let waiting = m
            .reserve("waiting", "test", Duration::from_millis(2))
            .unwrap();
        tokio::time::sleep(Duration::from_millis(4)).await;
        assert_eq!(
            waiting.run(std::future::pending::<Result<(), ()>>()).await,
            Err(WorkError::Timeout)
        );
        assert_eq!(m.get("waiting").unwrap().status, "timeout");
        {
            let work = m.run(
                "dropped",
                "test",
                Duration::from_secs(1),
                std::future::pending::<Result<(), ()>>(),
            );
            tokio::pin!(work);
            assert!(
                tokio::time::timeout(Duration::from_millis(2), &mut work)
                    .await
                    .is_err()
            );
        }
        assert_eq!(m.get("dropped").unwrap().status, "cancelled");
        assert_eq!(
            m.run("next", "test", Duration::from_secs(1), async {
                Ok::<_, ()>(7)
            })
            .await,
            Ok(Ok(7))
        );
    }
    #[test]
    fn duplicate_and_unstarted_drop_are_bounded() {
        let m = Manager::new(1, 2);
        let t = m.reserve("id", "test", Duration::from_secs(1)).unwrap();
        assert!(matches!(
            m.reserve("id", "test", Duration::from_secs(1)),
            Err(WorkError::Duplicate)
        ));
        drop(t);
        assert_eq!(m.get("id").unwrap().status, "cancelled");
        assert!(!m.cancel("id"));
    }
}
