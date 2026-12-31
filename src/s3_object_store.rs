use aws_sdk_s3::error::{DisplayErrorContext, ProvideErrorMetadata, SdkError};
use aws_sdk_s3::operation::get_object::{GetObjectError, GetObjectOutput};
use aws_sdk_s3::operation::list_objects_v2::{ListObjectsV2Error, ListObjectsV2Output};
use aws_sdk_s3::primitives::{AggregatedBytes, ByteStreamError};
use aws_sdk_s3::types::Object;
use aws_sdk_s3::Client;

use crate::error::GetObjectsError;
use crate::object_store::{ObjectStore, ObjectSummary, Page};
use crate::request_log::RequestLog;

const FOLDER_SEPARATOR: &str = "/";
const UNAVAILABLE: &str = "the objects could not be listed or read";
const INVALID_CURSOR: &str = "invalid request: the cursor is not valid";

pub struct S3ObjectStore {
    client: Client,
    log: RequestLog,
}

impl S3ObjectStore {
    pub fn new(client: Client, log: RequestLog) -> Self {
        Self { client, log }
    }

    /// Logs the details and returns an error without them, because it reaches the caller.
    fn unavailable(&self, details: &str) -> GetObjectsError {
        self.log.error(details);

        GetObjectsError::ObjectsUnavailable(UNAVAILABLE.to_owned())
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
                let cursor_rejected: bool = rejects_cursor(&e, cursor);
                let unavailable: GetObjectsError = self.unavailable(&format!(
                    "cannot list objects under {prefix}: {}",
                    DisplayErrorContext(e)
                ));

                if cursor_rejected {
                    GetObjectsError::InvalidRequest(INVALID_CURSOR.to_owned())
                } else {
                    unavailable
                }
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
                self.unavailable(&format!("cannot read object {key}: {}", DisplayErrorContext(e)))
            })?;

        if object.content_length().unwrap_or(i64::MAX) > max_bytes {
            return Err(self.unavailable(&format!("object {key} grew after it was listed")));
        }

        let body: AggregatedBytes = object
            .body
            .collect()
            .await
            .map_err(|e: ByteStreamError| -> GetObjectsError {
                self.unavailable(&format!("cannot read object {key}: {}", DisplayErrorContext(e)))
            })?;

        Ok(body.to_vec())
    }
}

/// S3 has no error code of its own for a cursor it did not issue. The cursor is the only
/// argument of a listing that can be invalid in this way: the page size is checked before.
fn rejects_cursor(error: &impl ProvideErrorMetadata, cursor: Option<&str>) -> bool {
    cursor.is_some() && error.code() == Some("InvalidArgument")
}

#[cfg(test)]
mod tests {
    use aws_sdk_s3::error::ErrorMetadata;

    use super::*;

    fn error(code: &str) -> ListObjectsV2Error {
        ListObjectsV2Error::generic(ErrorMetadata::builder().code(code).build())
    }

    #[test]
    fn blames_the_cursor_for_an_invalid_argument() {
        assert!(rejects_cursor(&error("InvalidArgument"), Some("tampered")));
    }

    #[test]
    fn does_not_blame_the_cursor_for_other_errors() {
        assert!(!rejects_cursor(&error("AccessDenied"), Some("a")));
        assert!(!rejects_cursor(&error("InvalidArgument"), None));
    }

    #[test]
    fn maps_to_a_400_in_api_gateway() {
        assert!(INVALID_CURSOR.starts_with("invalid request:"));
    }
}
