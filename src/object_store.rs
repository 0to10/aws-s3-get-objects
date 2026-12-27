use std::future::Future;

use lambda_runtime::Error;

pub struct ObjectSummary {
    pub key: String,
    pub size: i64,
    pub last_modified: Option<String>,
}

pub trait ObjectStore: Send + Sync + 'static {
    fn list(
        &self,
        bucket: &str,
        prefix: &str,
    ) -> impl Future<Output = Result<Vec<ObjectSummary>, Error>> + Send;

    fn read(&self, bucket: &str, key: &str) -> impl Future<Output = Result<Vec<u8>, Error>> + Send;
}
