use std::collections::HashMap;
use std::iter::Enumerate;
use std::sync::Arc;
use std::vec::IntoIter;

use lambda_runtime::Error;
use serde::Serialize;
use serde_json::Value;
use tokio::task::JoinSet;

use crate::links::Links;
use crate::object_store::{ObjectStore, ObjectSummary, Page};
use crate::request::{Options, Request};

const DEFAULT_PAGE_SIZE: i32 = 100;
const MAX_PAGE_SIZE: i32 = 200;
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
    let options: Options = request.options.unwrap_or_default();
    let resource_name: String = options
        .resource_name
        .unwrap_or_else(|| -> String { "objects".to_owned() });
    let omit_exact_prefix_match: bool = options.omit_exact_prefix_match.unwrap_or(true);
    let page_size: i32 = options.page_size.unwrap_or(DEFAULT_PAGE_SIZE);

    ensure_valid_page_size(page_size)?;

    // API Gateway passes an absent query parameter as an empty string.
    let cursor: Option<&str> = request
        .cursor
        .as_deref()
        .filter(|cursor: &&str| -> bool { !cursor.is_empty() });

    let mut page: Page = store
        .list(&request.bucket, &request.prefix, cursor, page_size)
        .await?;

    (&mut page.objects).retain(|summary: &ObjectSummary| -> bool {
        !(omit_exact_prefix_match && summary.key == request.prefix)
    });

    ensure_within_limit(&page.objects)?;

    let links: Links = Links::new(&request.path, cursor, page.next_cursor);
    let contents: Vec<Vec<u8>> = read_all(store, request.bucket, page.objects).await?;

    Ok(Response {
        resources: HashMap::from([(
            resource_name,
            parse_valid(contents))
        ]),
        links,
    })
}

fn ensure_valid_page_size(page_size: i32) -> Result<(), Error> {
    if !(1..=MAX_PAGE_SIZE).contains(&page_size) {
        return Err(format!("page_size {page_size} is not between 1 and {MAX_PAGE_SIZE}").into());
    }

    Ok(())
}

fn ensure_within_limit(summaries: &[ObjectSummary]) -> Result<(), Error> {
    let total: i64 = summaries.iter().map(|summary: &ObjectSummary| -> i64 {
        summary.size
    }).sum();

    if total > MAX_TOTAL_BYTES {
        return Err(format!("total size of {total} bytes exceeds {MAX_TOTAL_BYTES}").into());
    }

    Ok(())
}

/// Discards contents that are not valid JSON.
fn parse_valid(contents: Vec<Vec<u8>>) -> Vec<Value> {
    contents
        .iter()
        .filter_map(|content: &Vec<u8>| -> Option<Value> {
            serde_json::from_slice(content).ok()
        })
        .collect()
}

/// Reads in parallel and returns the contents in the order the objects were listed.
async fn read_all<S: ObjectStore>(
    store: Arc<S>,
    bucket: String,
    summaries: Vec<ObjectSummary>,
) -> Result<Vec<Vec<u8>>, Error> {
    let bucket: Arc<str> = bucket.into();
    let mut pending: Enumerate<IntoIter<ObjectSummary>> = summaries.into_iter().enumerate();
    let mut reads: JoinSet<Result<(usize, Vec<u8>), Error>> = JoinSet::new();
    let mut contents: Vec<(usize, Vec<u8>)> = Vec::new();

    loop {
        while reads.len() < MAX_PARALLEL_READS {
            let Some((position, summary)): Option<(usize, ObjectSummary)> = (&mut pending).next() else {
                break;
            };
            let store: Arc<S> = Arc::clone(&store);
            let bucket: Arc<str> = Arc::clone(&bucket);

            (&mut reads).spawn(async move {
                store
                    .read(&bucket, &summary.key)
                    .await
                    .map(|content: Vec<u8>| -> (usize, Vec<u8>) { (position, content) })
            });
        }

        match (&mut reads).join_next().await {
            Some(read) => (&mut contents).push(read??),
            None => break,
        }
    }

    (&mut contents).sort_by_key(|(position, _): &(usize, Vec<u8>)| -> usize { *position });

    Ok(contents
        .into_iter()
        .map(|(_, content): (usize, Vec<u8>)| -> Vec<u8> { content })
        .collect())
}

#[cfg(test)]
mod tests;
