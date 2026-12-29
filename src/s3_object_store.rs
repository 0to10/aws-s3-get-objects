use aws_sdk_s3::error::DisplayErrorContext;
use aws_sdk_s3::Client;
use lambda_runtime::Error;

use crate::object_store::{ObjectStore, ObjectSummary, Page};

pub struct S3ObjectStore {
    client: Client,
}

impl S3ObjectStore {
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

impl ObjectStore for S3ObjectStore {
    async fn list(
        &self,
        bucket: &str,
        prefix: &str,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<Page, Error> {
        let response = self
            .client
            .list_objects_v2()
            .bucket(bucket)
            .prefix(prefix)
            .set_continuation_token(cursor.map(str::to_owned))
            .max_keys(limit)
            .send()
            .await
            .map_err(|e| logged(format!("cannot list objects under {prefix}"), e))?;

        let objects = response
            .contents()
            .iter()
            .map(|object| ObjectSummary {
                key: object.key().unwrap_or_default().to_owned(),
                size: object.size().unwrap_or_default(),
            })
            .collect();

        Ok(Page {
            objects,
            next_cursor: response.next_continuation_token,
        })
    }

    async fn read(&self, bucket: &str, key: &str) -> Result<Vec<u8>, Error> {
        let object = self
            .client
            .get_object()
            .bucket(bucket)
            .key(key)
            .send()
            .await
            .map_err(|e| logged(format!("cannot read object {key}"), e))?;

        let body = object
            .body
            .collect()
            .await
            .map_err(|e| logged(format!("cannot read object {key}"), e))?;

        Ok(body.to_vec())
    }
}

/// Logs the full cause and returns only the message, because the returned error
/// reaches the caller of the function.
fn logged(message: String, cause: impl std::error::Error) -> Error {
    eprintln!("{message}: {}", DisplayErrorContext(cause));

    message.into()
}
