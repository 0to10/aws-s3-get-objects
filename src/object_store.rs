use std::future::Future;

use crate::error::GetObjectsError;

pub struct ObjectSummary {
    pub key: String,
    pub size: i64,
}

pub struct Page {
    pub objects: Vec<ObjectSummary>,
    pub next_cursor: Option<String>,
}

pub trait ObjectStore: Send + Sync + 'static {
    /// Lists the objects directly under the prefix, without those in nested folders.
    fn list(
        &self,
        bucket: &str,
        prefix: &str,
        cursor: Option<&str>,
        limit: i32,
    ) -> impl Future<Output = Result<Page, GetObjectsError>> + Send;

    /// Fails, without loading the content, when the object is larger than `max_bytes`.
    fn read(
        &self,
        bucket: &str,
        key: &str,
        max_bytes: i64,
    ) -> impl Future<Output = Result<Vec<u8>, GetObjectsError>> + Send;
}
