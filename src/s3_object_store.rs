use aws_sdk_s3::error::{DisplayErrorContext, SdkError};
use aws_sdk_s3::operation::get_object::{GetObjectError, GetObjectOutput};
use aws_sdk_s3::operation::list_objects_v2::{ListObjectsV2Error, ListObjectsV2Output};
use aws_sdk_s3::primitives::{AggregatedBytes, ByteStreamError};
use aws_sdk_s3::types::Object;
use aws_sdk_s3::Client;

use crate::error::GetObjectsError;
use crate::object_store::{ObjectStore, ObjectSummary, Page};

const FOLDER_SEPARATOR: &str = "/";
const UNAVAILABLE: &str = "the objects could not be listed or read";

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
    ) -> Result<Page, GetObjectsError> {
        let response: ListObjectsV2Output = self
            .client
            .list_objects_v2()
            .bucket(bucket)
            .prefix(prefix)
            .delimiter(FOLDER_SEPARATOR)
            .set_continuation_token(cursor.map(str::to_owned))
            .max_keys(limit)
            .send()
            .await
            .map_err(|e: SdkError<ListObjectsV2Error>| -> GetObjectsError {
                unavailable(&format!("cannot list objects under {prefix}"), e)
            })?;

        let objects: Vec<ObjectSummary> = response
            .contents()
            .iter()
            .map(|object: &Object| -> ObjectSummary {
                ObjectSummary {
                    key: object.key().unwrap_or_default().to_owned(),
                    size: object.size().unwrap_or_default(),
                }
            })
            .collect();

        Ok(Page {
            objects,
            next_cursor: response.next_continuation_token,
        })
    }

    async fn read(
        &self,
        bucket: &str,
        key: &str,
        max_bytes: i64,
    ) -> Result<Vec<u8>, GetObjectsError> {
        let object: GetObjectOutput = self
            .client
            .get_object()
            .bucket(bucket)
            .key(key)
            .send()
            .await
            .map_err(|e: SdkError<GetObjectError>| -> GetObjectsError {
                unavailable(&format!("cannot read object {key}"), e)
            })?;

        if object.content_length().unwrap_or(i64::MAX) > max_bytes {
            eprintln!("object {key} grew after it was listed");

            return Err(GetObjectsError::ObjectsUnavailable(UNAVAILABLE.to_owned()));
        }

        let body: AggregatedBytes = object
            .body
            .collect()
            .await
            .map_err(|e: ByteStreamError| -> GetObjectsError {
                unavailable(&format!("cannot read object {key}"), e)
            })?;

        Ok(body.to_vec())
    }
}

/// Logs the details and returns an error without them, because it reaches the caller.
fn unavailable(details: &str, cause: impl std::error::Error) -> GetObjectsError {
    eprintln!("{details}: {}", DisplayErrorContext(cause));

    GetObjectsError::ObjectsUnavailable(UNAVAILABLE.to_owned())
}
