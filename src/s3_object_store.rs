use aws_sdk_s3::error::DisplayErrorContext;
use aws_sdk_s3::Client;
use lambda_runtime::Error;

use crate::object_store::{ObjectStore, ObjectSummary};

pub struct S3ObjectStore {
    client: Client,
}

impl S3ObjectStore {
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

impl ObjectStore for S3ObjectStore {
    async fn list(&self, bucket: &str, prefix: &str) -> Result<Vec<ObjectSummary>, Error> {
        let mut pages = self
            .client
            .list_objects_v2()
            .bucket(bucket)
            .prefix(prefix)
            .into_paginator()
            .send();

        let mut summaries = Vec::new();

        while let Some(page) = pages.next().await {
            let page = page.map_err(|e| logged(format!("cannot list objects under {prefix}"), e))?;

            summaries.extend(page.contents().iter().map(|object| ObjectSummary {
                key: object.key().unwrap_or_default().to_owned(),
                size: object.size().unwrap_or_default(),
                last_modified: object.last_modified().map(|at| at.to_string()),
            }));
        }

        Ok(summaries)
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
