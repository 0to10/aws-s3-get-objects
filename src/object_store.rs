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
    fn list(
        &self,
        bucket: &str,
        prefix: &str,
        cursor: Option<&str>,
        limit: i32,
    ) -> impl Future<Output = Result<Page, GetObjectsError>> + Send;

    fn read(&self, bucket: &str, key: &str) -> impl Future<Output = Result<Vec<u8>, GetObjectsError>> + Send;
}
