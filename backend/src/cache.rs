//! Per-user cache for `GET /tasks/view-my-tasks`.
//!
//! Redis when `REDIS_URL` is set, otherwise an in-process map. The in-memory backend
//! is per process: it is lost on restart and not shared between API instances.
//!
//! Cache failures never fail a request: a broken Redis is logged and treated as a miss.

use std::{collections::HashMap, sync::Arc, time::Duration};

use redis::{aio::ConnectionManager, AsyncCommands};
use serde::{de::DeserializeOwned, Serialize};
use tokio::{sync::RwLock, time::Instant};
use uuid::Uuid;

const KEY_PREFIX: &str = "taskboard:my-tasks:";

pub fn my_tasks_key(user_id: Uuid) -> String {
    format!("{KEY_PREFIX}{user_id}")
}

#[derive(Clone)]
pub enum Cache {
    // Boxed: the manager is ~240 bytes, far larger than the memory variant.
    Redis(Box<ConnectionManager>),
    Memory(Arc<MemoryCache>),
}

#[derive(Default)]
pub struct MemoryCache {
    entries: RwLock<HashMap<String, (Instant, String)>>,
}

impl Cache {
    pub async fn connect_redis(url: &str) -> anyhow::Result<Self> {
        let client = redis::Client::open(url)?;
        let manager =
            tokio::time::timeout(Duration::from_secs(3), ConnectionManager::new(client)).await??;
        Ok(Self::Redis(Box::new(manager)))
    }

    pub fn memory() -> Self {
        Self::Memory(Arc::default())
    }

    pub fn backend_name(&self) -> &'static str {
        match self {
            Self::Redis(_) => "redis",
            Self::Memory(_) => "in-memory",
        }
    }

    pub async fn get_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let raw = self.get(key).await?;
        match serde_json::from_str(&raw) {
            Ok(value) => Some(value),
            Err(err) => {
                tracing::warn!(key, error = %err, "discarding undecodable cache entry");
                self.delete(&[key.to_owned()]).await;
                None
            }
        }
    }

    pub async fn set_json<T: Serialize>(&self, key: &str, value: &T, ttl: Duration) {
        match serde_json::to_string(value) {
            Ok(raw) => self.set(key, raw, ttl).await,
            Err(err) => tracing::warn!(key, error = %err, "could not serialize cache entry"),
        }
    }

    async fn get(&self, key: &str) -> Option<String> {
        match self {
            Self::Redis(conn) => conn
                .as_ref()
                .clone()
                .get::<_, Option<String>>(key)
                .await
                .inspect_err(
                    |err| tracing::warn!(key, error = %err, "redis GET failed; treating as miss"),
                )
                .ok()
                .flatten(),
            Self::Memory(mem) => {
                let entries = mem.entries.read().await;
                entries
                    .get(key)
                    .filter(|(expires_at, _)| *expires_at > Instant::now())
                    .map(|(_, value)| value.clone())
            }
        }
    }

    async fn set(&self, key: &str, value: String, ttl: Duration) {
        match self {
            Self::Redis(conn) => {
                let result: redis::RedisResult<()> = conn
                    .as_ref()
                    .clone()
                    .set_ex(key, value, ttl.as_secs().max(1))
                    .await;
                if let Err(err) = result {
                    tracing::warn!(key, error = %err, "redis SET failed");
                }
            }
            Self::Memory(mem) => {
                let mut entries = mem.entries.write().await;
                let now = Instant::now();
                entries.retain(|_, (expires_at, _)| *expires_at > now);
                entries.insert(key.to_owned(), (now + ttl, value));
            }
        }
    }

    pub async fn delete(&self, keys: &[String]) {
        if keys.is_empty() {
            return;
        }
        match self {
            Self::Redis(conn) => {
                let result: redis::RedisResult<()> = conn.as_ref().clone().del(keys).await;
                if let Err(err) = result {
                    tracing::warn!(?keys, error = %err, "redis DEL failed; entries will expire by TTL");
                }
            }
            Self::Memory(mem) => {
                let mut entries = mem.entries.write().await;
                for key in keys {
                    entries.remove(key);
                }
            }
        }
    }

    /// Drops every cached task list owned by these users.
    pub async fn invalidate_my_tasks(&self, user_ids: impl IntoIterator<Item = Uuid>) {
        let keys: Vec<String> = user_ids.into_iter().map(my_tasks_key).collect();
        self.delete(&keys).await;
    }

    /// Drops all task-list entries (used by the dev reset endpoint).
    pub async fn clear_my_tasks(&self) {
        match self {
            Self::Redis(conn) => {
                let mut conn = conn.as_ref().clone();
                let keys: Vec<String> = match conn.keys(format!("{KEY_PREFIX}*")).await {
                    Ok(keys) => keys,
                    Err(err) => {
                        tracing::warn!(error = %err, "redis KEYS failed");
                        return;
                    }
                };
                self.delete(&keys).await;
            }
            Self::Memory(mem) => mem
                .entries
                .write()
                .await
                .retain(|key, _| !key.starts_with(KEY_PREFIX)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_round_trip_and_invalidate() {
        let cache = Cache::memory();
        let user = Uuid::new_v4();
        let key = my_tasks_key(user);
        assert_eq!(cache.get_json::<Vec<u32>>(&key).await, None);

        cache
            .set_json(&key, &vec![1, 2, 3], Duration::from_secs(60))
            .await;
        assert_eq!(cache.get_json::<Vec<u32>>(&key).await, Some(vec![1, 2, 3]));

        cache.invalidate_my_tasks([user]).await;
        assert_eq!(cache.get_json::<Vec<u32>>(&key).await, None);
    }

    #[tokio::test]
    async fn memory_entries_expire() {
        let cache = Cache::memory();
        cache.set_json("k", &1, Duration::from_millis(20)).await;
        tokio::time::sleep(Duration::from_millis(40)).await;
        assert_eq!(cache.get_json::<i32>("k").await, None);
    }

    #[tokio::test]
    async fn clear_only_touches_task_keys() {
        let cache = Cache::memory();
        cache
            .set_json(&my_tasks_key(Uuid::new_v4()), &1, Duration::from_secs(60))
            .await;
        cache.set_json("other", &2, Duration::from_secs(60)).await;
        cache.clear_my_tasks().await;
        assert_eq!(cache.get_json::<i32>("other").await, Some(2));
    }
}
