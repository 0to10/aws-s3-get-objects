use std::collections::HashMap;
use std::sync::Arc;

use lambda_runtime::Error;
use serde::Serialize;
use tokio::task::JoinSet;

use crate::object_store::{ObjectStore, ObjectSummary};
use crate::request::Request;

/// Lambda caps a response at 6 MB; the margin leaves room for metadata and JSON escaping.
const MAX_TOTAL_BYTES: i64 = 5 * 1024 * 1024;
const MAX_PARALLEL_READS: usize = 16;

#[derive(Debug, PartialEq, Serialize)]
pub struct ObjectWithContent {
    key: String,
    size: i64,
    last_modified: Option<String>,
    content: String,
}

pub async fn get_objects<S: ObjectStore>(
    store: Arc<S>,
    request: Request,
) -> Result<HashMap<String, Vec<ObjectWithContent>>, Error> {
    let options = request.options.unwrap_or_default();
    let resource_name = options.resource_name.unwrap_or_else(|| "objects".to_owned());
    let omit_exact_prefix_match = options.omit_exact_prefix_match.unwrap_or(true);

    let mut summaries = store.list(&request.bucket, &request.prefix).await?;
    summaries.retain(|summary| !(omit_exact_prefix_match && summary.key == request.prefix));

    ensure_within_limit(&summaries)?;

    let objects = read_all(store, request.bucket, summaries).await?;

    Ok(HashMap::from([(resource_name, objects)]))
}

fn ensure_within_limit(summaries: &[ObjectSummary]) -> Result<(), Error> {
    let total: i64 = summaries.iter().map(|summary| summary.size).sum();

    if total > MAX_TOTAL_BYTES {
        return Err(format!("total size of {total} bytes exceeds {MAX_TOTAL_BYTES}").into());
    }

    Ok(())
}

/// Reads in parallel and returns the objects in the order they were listed.
async fn read_all<S: ObjectStore>(
    store: Arc<S>,
    bucket: String,
    summaries: Vec<ObjectSummary>,
) -> Result<Vec<ObjectWithContent>, Error> {
    let bucket: Arc<str> = bucket.into();
    let mut pending = summaries.into_iter().enumerate();
    let mut reads = JoinSet::new();
    let mut objects = Vec::new();

    loop {
        while reads.len() < MAX_PARALLEL_READS {
            let Some((position, summary)) = pending.next() else {
                break;
            };
            let store = Arc::clone(&store);
            let bucket = Arc::clone(&bucket);

            reads.spawn(async move {
                read_one(store.as_ref(), &bucket, summary)
                    .await
                    .map(|object| (position, object))
            });
        }

        match reads.join_next().await {
            Some(read) => objects.push(read??),
            None => break,
        }
    }

    objects.sort_by_key(|(position, _)| *position);

    Ok(objects.into_iter().map(|(_, object)| object).collect())
}

async fn read_one<S: ObjectStore>(
    store: &S,
    bucket: &str,
    summary: ObjectSummary,
) -> Result<ObjectWithContent, Error> {
    let bytes = store.read(bucket, &summary.key).await?;
    let content = String::from_utf8(bytes)
        .map_err(|_| format!("object {} is not UTF-8 text", summary.key))?;

    Ok(ObjectWithContent {
        key: summary.key,
        size: summary.size,
        last_modified: summary.last_modified,
        content,
    })
}

#[cfg(test)]
mod tests;
