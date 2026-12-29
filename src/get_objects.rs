use std::collections::HashMap;
use std::sync::Arc;

use lambda_runtime::Error;
use serde::Serialize;
use serde_json::Value;
use tokio::task::JoinSet;

use crate::links::Links;
use crate::object_store::{ObjectStore, ObjectSummary};
use crate::request::Request;

const PAGE_SIZE: i32 = 100;
/// Lambda caps a response at 6 MB; the margin leaves room for the links and JSON escaping.
const MAX_TOTAL_BYTES: i64 = 5 * 1024 * 1024;
const MAX_PARALLEL_READS: usize = 16;

#[derive(Serialize)]
pub struct Response {
    #[serde(flatten)]
    resources: HashMap<String, Vec<Value>>,
    #[serde(rename = "_links")]
    links: Links,
}

pub async fn get_objects<S: ObjectStore>(
    store: Arc<S>,
    request: Request,
) -> Result<Response, Error> {
    let options = request.options.unwrap_or_default();
    let resource_name = options.resource_name.unwrap_or_else(|| "objects".to_owned());
    let omit_exact_prefix_match = options.omit_exact_prefix_match.unwrap_or(true);
    // API Gateway passes an absent query parameter as an empty string.
    let cursor = request.cursor.as_deref().filter(|cursor| !cursor.is_empty());

    let mut page = store
        .list(&request.bucket, &request.prefix, cursor, PAGE_SIZE)
        .await?;
    page.objects
        .retain(|summary| !(omit_exact_prefix_match && summary.key == request.prefix));

    ensure_within_limit(&page.objects)?;

    let links = Links::new(&request.path, cursor, page.next_cursor);
    let contents = read_all(store, request.bucket, page.objects).await?;

    Ok(Response {
        resources: HashMap::from([(resource_name, parse_valid(contents))]),
        links,
    })
}

fn ensure_within_limit(summaries: &[ObjectSummary]) -> Result<(), Error> {
    let total: i64 = summaries.iter().map(|summary| summary.size).sum();

    if total > MAX_TOTAL_BYTES {
        return Err(format!("total size of {total} bytes exceeds {MAX_TOTAL_BYTES}").into());
    }

    Ok(())
}

/// Discards contents that are not valid JSON.
fn parse_valid(contents: Vec<Vec<u8>>) -> Vec<Value> {
    contents
        .iter()
        .filter_map(|content| serde_json::from_slice(content).ok())
        .collect()
}

/// Reads in parallel and returns the contents in the order the objects were listed.
async fn read_all<S: ObjectStore>(
    store: Arc<S>,
    bucket: String,
    summaries: Vec<ObjectSummary>,
) -> Result<Vec<Vec<u8>>, Error> {
    let bucket: Arc<str> = bucket.into();
    let mut pending = summaries.into_iter().enumerate();
    let mut reads = JoinSet::new();
    let mut contents = Vec::new();

    loop {
        while reads.len() < MAX_PARALLEL_READS {
            let Some((position, summary)) = pending.next() else {
                break;
            };
            let store = Arc::clone(&store);
            let bucket = Arc::clone(&bucket);

            reads.spawn(async move {
                store
                    .read(&bucket, &summary.key)
                    .await
                    .map(|content| (position, content))
            });
        }

        match reads.join_next().await {
            Some(read) => contents.push(read??),
            None => break,
        }
    }

    contents.sort_by_key(|(position, _)| *position);

    Ok(contents.into_iter().map(|(_, content)| content).collect())
}

#[cfg(test)]
mod tests;
