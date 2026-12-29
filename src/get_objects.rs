use std::collections::HashMap;
use std::iter::Enumerate;
use std::sync::Arc;
use std::vec::IntoIter;

use serde::Serialize;
use serde_json::value::RawValue;
use tokio::task::{JoinError, JoinSet};

use crate::error::GetObjectsError;
use crate::links::Links;
use crate::object_store::{ObjectStore, ObjectSummary, Page};
use crate::request::{Options, Request};

const DEFAULT_PAGE_SIZE: i32 = 100;
const MAX_PAGE_SIZE: i32 = 200;
const MAX_ROUNDS: usize = 3;
/// Lambda caps a response at 6 MB; the margin leaves room for the links and JSON escaping.
const MAX_TOTAL_BYTES: i64 = 5 * 1024 * 1024;
const MAX_PARALLEL_READS: usize = 16;

#[derive(Serialize)]
pub struct Response {
    #[serde(flatten)]
    resources: HashMap<String, Vec<Box<RawValue>>>,
    #[serde(rename = "_links")]
    links: Links,
    count: usize,
}

struct FilledPage {
    items: Vec<Box<RawValue>>,
    next_cursor: Option<String>,
}

pub async fn get_objects<S: ObjectStore>(
    store: Arc<S>,
    request: Request,
) -> Result<Response, GetObjectsError> {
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

    let page: FilledPage = fill_page(
        store,
        &request.bucket,
        &request.prefix,
        cursor,
        page_size,
        omit_exact_prefix_match,
    )
    .await?;

    Ok(Response {
        count: page.items.len(),
        resources: HashMap::from([(resource_name, page.items)]),
        links: Links::new(&request.path, cursor, page.next_cursor),
    })
}

/// Lists and reads until the page is full, the objects run out or the rounds are used up.
///
/// Each round lists only as many objects as are still missing, so the page always ends
/// where a listing ends and the store's own cursor continues from there.
async fn fill_page<S: ObjectStore>(
    store: Arc<S>,
    bucket: &str,
    prefix: &str,
    cursor: Option<&str>,
    page_size: i32,
    omit_exact_prefix_match: bool,
) -> Result<FilledPage, GetObjectsError> {
    let mut items: Vec<Box<RawValue>> = Vec::new();
    let mut next_cursor: Option<String> = cursor.map(str::to_owned);
    let mut total_bytes: i64 = 0;

    for round in 1..=MAX_ROUNDS {
        let missing: i32 = page_size - items.len() as i32;
        let mut page: Page = store
            .list(bucket, prefix, next_cursor.as_deref(), missing)
            .await?;

        (&mut page.objects).retain(|summary: &ObjectSummary| -> bool {
            !(omit_exact_prefix_match && summary.key == prefix)
        });

        total_bytes += total_size(&page.objects);

        if total_bytes > MAX_TOTAL_BYTES {
            if round == 1 {
                return Err(GetObjectsError::PageTooLarge(format!(
                    "the page exceeds the maximum of {MAX_TOTAL_BYTES} bytes"
                )));
            }

            // The cursor still points at this round, so the next page starts with it.
            break;
        }

        let contents: Vec<Vec<u8>> = read_all(Arc::clone(&store), bucket, page.objects).await?;

        (&mut items).extend(parse_valid(contents));
        next_cursor = page.next_cursor;

        if next_cursor.is_none() || items.len() == page_size as usize {
            break;
        }
    }

    Ok(FilledPage { items, next_cursor })
}

fn ensure_valid_page_size(page_size: i32) -> Result<(), GetObjectsError> {
    if !(1..=MAX_PAGE_SIZE).contains(&page_size) {
        return Err(GetObjectsError::InvalidRequest(format!(
            "invalid request: page_size {page_size} is not between 1 and {MAX_PAGE_SIZE}"
        )));
    }

    Ok(())
}

fn total_size(summaries: &[ObjectSummary]) -> i64 {
    summaries
        .iter()
        .map(|summary: &ObjectSummary| -> i64 { summary.size })
        .sum()
}

/// Discards contents that are not valid JSON.
///
/// The text itself is checked and kept: building the values it describes could take many
/// times its size in memory.
fn parse_valid(contents: Vec<Vec<u8>>) -> Vec<Box<RawValue>> {
    contents
        .into_iter()
        .filter_map(|content: Vec<u8>| -> Option<Box<RawValue>> {
            RawValue::from_string(String::from_utf8(content).ok()?).ok()
        })
        .collect()
}

/// Reads in parallel and returns the contents in the order the objects were listed.
async fn read_all<S: ObjectStore>(
    store: Arc<S>,
    bucket: &str,
    summaries: Vec<ObjectSummary>,
) -> Result<Vec<Vec<u8>>, GetObjectsError> {
    let bucket: Arc<str> = bucket.into();
    let mut pending: Enumerate<IntoIter<ObjectSummary>> = summaries.into_iter().enumerate();
    let mut reads: JoinSet<Result<(usize, Vec<u8>), GetObjectsError>> = JoinSet::new();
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
                    .read(&bucket, &summary.key, summary.size)
                    .await
                    .map(|content: Vec<u8>| -> (usize, Vec<u8>) { (position, content) })
            });
        }

        match (&mut reads).join_next().await {
            Some(read) => (&mut contents).push(read.map_err(incomplete)??),
            None => break,
        }
    }

    (&mut contents).sort_by_key(|(position, _): &(usize, Vec<u8>)| -> usize { *position });

    Ok(contents
        .into_iter()
        .map(|(_, content): (usize, Vec<u8>)| -> Vec<u8> { content })
        .collect())
}

fn incomplete(_: JoinError) -> GetObjectsError {
    GetObjectsError::ObjectsUnavailable("the objects could not be listed or read".to_owned())
}

#[cfg(test)]
mod tests;
