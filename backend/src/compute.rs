//! Bound requests before they retain a snapshot. A queued request owns no
//! execution capacity, so a busy account cannot block another account.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{sync::Notify, time::Instant};

const RUNNING: usize = 4;
const WAITING: usize = 8;
const PER_USER: usize = 2;
const WAIT_PER_USER: usize = 2;
const WAIT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Compute,
    // Keep two PostgreSQL readers available to live tables.
    Aggregate,
}

#[derive(Default)]
pub struct Pool(Arc<Mutex<Queue>>);

#[derive(Default)]
struct Queue {
    running: Vec<Arc<Entry>>,
    waiting: VecDeque<Arc<Entry>>,
}

struct Entry {
    uid: String,
    kind: Kind,
    ready: Notify,
}

// Dropping the future while queued, after promotion, or during a failed
// snapshot releases the same reservation. Blocking work takes ownership.
pub struct Permit {
    queue: Arc<Mutex<Queue>>,
    entry: Arc<Entry>,
}

impl Queue {
    fn available(&self, entry: &Entry) -> bool {
        self.running.len() < RUNNING
            && self.running.iter().filter(|e| e.uid == entry.uid).count() < PER_USER
            && (entry.kind != Kind::Aggregate
                || self
                    .running
                    .iter()
                    .filter(|e| e.kind == Kind::Aggregate)
                    .count()
                    < 2)
    }
}

impl Pool {
    pub async fn acquire(&self, uid: &str, kind: Kind) -> Option<Permit> {
        self.acquire_until(uid, kind, Instant::now() + WAIT).await
    }

    async fn acquire_until(&self, uid: &str, kind: Kind, deadline: Instant) -> Option<Permit> {
        let entry = Arc::new(Entry {
            uid: uid.into(),
            kind,
            ready: Notify::new(),
        });
        let queued = {
            let mut queue = self.0.lock().unwrap();
            if queue.available(&entry) {
                queue.running.push(entry.clone());
                false
            } else {
                if queue.waiting.len() >= WAITING
                    || queue.waiting.iter().filter(|e| e.uid == uid).count() >= WAIT_PER_USER
                {
                    return None;
                }
                queue.waiting.push_back(entry.clone());
                true
            }
        };
        let permit = Permit {
            queue: self.0.clone(),
            entry,
        };
        if queued {
            tokio::time::timeout_at(deadline, permit.entry.ready.notified())
                .await
                .ok()?;
            if Instant::now() >= deadline {
                return None;
            }
        }
        Some(permit)
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut queue = self.queue.lock().unwrap();
        let matches = |e: &Arc<Entry>| Arc::ptr_eq(e, &self.entry);
        if let Some(index) = queue.running.iter().position(matches) {
            queue.running.swap_remove(index);
            // Oldest eligible waiter wins. A user at their limit keeps
            // their place without holding up anyone else.
            while let Some(i) = queue.waiting.iter().position(|e| queue.available(e)) {
                let next = queue.waiting.remove(i).unwrap();
                next.ready.notify_one();
                queue.running.push(next);
            }
        } else {
            queue.waiting.retain(|e| !matches(e));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind::*, *};
    use std::{
        pin::Pin,
        task::{Context, Waker},
    };

    fn pending<'a>(
        pool: &'a Pool,
        uid: &'static str,
        kind: Kind,
    ) -> Pin<Box<impl Future<Output = Option<Permit>> + 'a>> {
        let mut future = Box::pin(pool.acquire(uid, kind));
        assert!(
            future
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        future
    }

    #[tokio::test]
    async fn per_user_limit_skips_blocked_waiters_and_preserves_order() {
        let pool = Pool::default();
        let first = pool.acquire("a", Compute).await.unwrap();
        let second = pool.acquire("a", Compute).await.unwrap();
        let third = pending(&pool, "a", Compute);
        let fourth = pending(&pool, "a", Compute);
        assert!(pool.acquire("a", Compute).await.is_none());
        let b = pool.acquire("b", Compute).await.unwrap();
        let _c = pool.acquire("c", Compute).await.unwrap();
        let d = pending(&pool, "d", Compute);
        drop(b);
        let _d = d.await.unwrap();
        drop(first);
        let _third = third.await.unwrap();
        drop(second);
        assert!(fourth.await.is_some());
    }

    #[tokio::test]
    async fn full_queue_and_cancellation_before_and_after_promotion() {
        let pool = Pool::default();
        let mut active = Vec::new();
        for uid in ["a", "b", "c", "d"] {
            active.push(pool.acquire(uid, Compute).await.unwrap());
        }
        let mut waiting: Vec<_> = ["e", "f", "g", "h", "i", "j", "k", "l"]
            .map(|uid| pending(&pool, uid, Compute))
            .into();
        assert!(pool.acquire("m", Compute).await.is_none());
        waiting.pop();
        let _m = pending(&pool, "m", Compute);
        active.pop();
        drop(waiting.remove(0));
        assert!(waiting.remove(0).await.is_some());
    }

    #[tokio::test]
    async fn timeout_removes_the_waiter_and_a_freed_slot_can_promote_two_classes() {
        let pool = Pool::default();
        let first = pool.acquire("a", Aggregate).await.unwrap();
        let _second = pool.acquire("a", Aggregate).await.unwrap();
        assert!(
            pool.acquire_until("a", Compute, Instant::now() + Duration::from_millis(5))
                .await
                .is_none()
        );
        assert!(pool.0.lock().unwrap().waiting.is_empty());
        let a = pending(&pool, "a", Compute);
        let b = pending(&pool, "b", Aggregate);
        drop(first);
        let _a = a.await.unwrap();
        let _b = b.await.unwrap();
        let _c = pool.acquire("c", Compute).await.unwrap();
        assert_eq!(pool.0.lock().unwrap().running.len(), 4);
    }
}
