use lambda_runtime::Diagnostic;
use serde_json::{json, to_value, Value};

use super::*;
use crate::object_store::Page;
use crate::request::Options;

const PREFIX: &str = "example.com/files/";

enum Body {
    Bytes(&'static [u8]),
    Slow(&'static [u8]),
    Unreadable,
}

struct FakeObject {
    name: String,
    size: i64,
    body: Body,
}

struct FakeStore {
    objects: Vec<FakeObject>,
    listable: bool,
}

/// Pages like S3 does; the cursor is the position at which the next page starts.
impl ObjectStore for FakeStore {
    async fn list(
        &self,
        _bucket: &str,
        prefix: &str,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<Page, GetObjectsError> {
        if !self.listable {
            return Err(GetObjectsError::ObjectsUnavailable("cannot list".to_owned()));
        }

        let start: usize = cursor.map_or(0, |cursor: &str| -> usize { cursor.parse().unwrap() });
        let end: usize = start + limit as usize;

        Ok(Page {
            objects: self
                .objects
                .iter()
                .skip(start)
                .take(limit as usize)
                .map(|object: &FakeObject| -> ObjectSummary {
                    ObjectSummary {
                        key: format!("{prefix}{}", object.name),
                        size: object.size,
                    }
                })
                .collect(),
            next_cursor: (end < self.objects.len()).then(|| -> String { end.to_string() }),
        })
    }

    async fn read(&self, _bucket: &str, key: &str, _max_bytes: i64) -> Result<Vec<u8>, GetObjectsError> {
        let object: &FakeObject = self
            .objects
            .iter()
            .find(|object: &&FakeObject| -> bool { key == format!("{PREFIX}{}", object.name) })
            .expect("only listed objects are read");

        match object.body {
            Body::Bytes(bytes) => Ok(bytes.to_vec()),
            Body::Slow(bytes) => {
                for _ in 0..100 {
                    tokio::task::yield_now().await;
                }
                Ok(bytes.to_vec())
            }
            Body::Unreadable => Err(GetObjectsError::ObjectsUnavailable(format!("cannot read {key}"))),
        }
    }
}

fn object(name: &str, body: Body) -> FakeObject {
    let size: i64 = match body {
        Body::Bytes(bytes) | Body::Slow(bytes) => bytes.len() as i64,
        Body::Unreadable => 1,
    };

    FakeObject { name: name.to_owned(), size, body }
}

fn store(objects: Vec<FakeObject>) -> Arc<FakeStore> {
    Arc::new(FakeStore { objects, listable: true })
}

fn numbered(count: usize) -> Arc<FakeStore> {
    store(
        (0..count)
            .map(|n: usize| -> FakeObject { object(&n.to_string(), Body::Bytes(b"{}")) })
            .collect(),
    )
}

fn request() -> Request {
    Request {
        bucket: "example-bucket".to_owned(),
        prefix: PREFIX.to_owned(),
        path: "/files".to_owned(),
        cursor: None,
        options: None,
    }
}

async fn respond(store: Arc<FakeStore>, request: Request) -> Value {
    to_value(get_objects(store, request).await.unwrap()).unwrap()
}

fn sized(page_size: i32) -> Request {
    let options: Options = Options { page_size: Some(page_size), ..Options::default() };

    Request { options: Some(options), ..request() }
}

fn with_defaults(defaults: Value) -> Request {
    let options: Options = Options {
        defaults: Some(serde_json::from_value(defaults).unwrap()),
        ..Options::default()
    };

    Request { options: Some(options), ..request() }
}

async fn fail(store: Arc<FakeStore>, request: Request) -> Diagnostic {
    get_objects(store, request).await.err().expect("should fail").into_diagnostic("example-id")
}

fn count(response: &Value) -> Option<usize> {
    response["objects"].as_array().map(Vec::len)
}

#[tokio::test]
async fn returns_parsed_contents_with_links() {
    let store: Arc<FakeStore> = store(vec![object("a.json", Body::Bytes(br#"{"name": "Example"}"#))]);

    assert_eq!(
        respond(store, request()).await,
        json!({
            "_links": { "self": { "href": "/files" }, "next": null },
            "count": 1,
            "objects": [{ "name": "Example" }]
        })
    );
}

#[tokio::test]
async fn writes_the_list_then_the_links_then_the_count() {
    let response: Response = get_objects(store(vec![]), request()).await.unwrap();

    assert_eq!(
        serde_json::to_string(&response).unwrap(),
        r#"{"objects":[],"_links":{"self":{"href":"/files"},"next":null},"count":0}"#
    );
}

#[tokio::test]
async fn returns_contents_exactly_as_stored() {
    let store: Arc<FakeStore> = store(vec![object("a", Body::Bytes(br#"{"b": 1.10, "a": 1E2}"#))]);

    let response: Response = get_objects(store, request()).await.unwrap();

    assert!(serde_json::to_string(&response)
        .unwrap()
        .starts_with(r#"{"objects":[{"b": 1.10, "a": 1E2}]"#));
}

#[tokio::test]
async fn discards_objects_without_valid_json() {
    let store: Arc<FakeStore> = store(vec![
        object("empty", Body::Bytes(b"")),
        object("text", Body::Bytes(b"Contact: x")),
        object("binary", Body::Bytes(&[0xff])),
        object("valid", Body::Bytes(b"{\"a\": 1}")),
    ]);

    let response: Value = respond(store, request()).await;

    assert_eq!(response["objects"], json!([{ "a": 1 }]));
    assert_eq!(response["count"], json!(1));
}

#[tokio::test]
async fn returns_an_empty_list_when_nothing_matches() {
    assert_eq!(respond(store(vec![]), request()).await["objects"], json!([]));
}

#[tokio::test]
async fn keeps_listing_order_when_reads_finish_out_of_order() {
    let store: Arc<FakeStore> = store(vec![object("a", Body::Slow(b"{\"n\":1}")), object("b", Body::Bytes(b"{\"n\":2}"))]);

    assert_eq!(respond(store, request()).await["objects"], json!([{ "n": 1 }, { "n": 2 }]));
}

#[tokio::test]
async fn first_page_holds_100_objects_and_links_to_the_next() {
    let response: Value = respond(numbered(101), request()).await;

    assert_eq!(count(&response), Some(100));
    assert_eq!(
        response["_links"]["next"],
        json!({ "href": "/files?cursor=100", "cursor": "100" })
    );
}

#[tokio::test]
async fn page_size_can_be_set_up_to_200() {
    let response: Value = respond(numbered(201), sized(200)).await;

    assert_eq!(count(&response), Some(200));
    assert_eq!(response["_links"]["next"]["cursor"], json!("200"));
}

#[tokio::test]
async fn rejects_a_page_size_outside_1_to_200() {
    for page_size in [-1, 0, 201] {
        let error: Diagnostic = fail(numbered(1), sized(page_size)).await;

        assert_eq!(error.error_type, "InvalidRequest");
        assert_eq!(
            error.error_message,
            format!("invalid request: page_size {page_size} is not between 1 and 200 (request id: example-id)")
        );
    }
}

#[tokio::test]
async fn cursor_selects_the_next_page() {
    let request: Request = Request { cursor: Some("100".to_owned()), ..request() };

    let response: Value = respond(numbered(101), request).await;

    assert_eq!(count(&response), Some(1));
    assert_eq!(
        response["_links"],
        json!({ "self": { "href": "/files?cursor=100" }, "next": null })
    );
}

#[tokio::test]
async fn an_empty_cursor_means_the_first_page() {
    let request: Request = Request { cursor: Some(String::new()), ..request() };

    let response: Value = respond(numbered(1), request).await;

    assert_eq!(count(&response), Some(1));
    assert_eq!(response["_links"]["self"], json!({ "href": "/files" }));
}

#[tokio::test]
async fn omits_the_exact_prefix_match_by_default() {
    let store: Arc<FakeStore> = store(vec![object("", Body::Bytes(b"{\"n\":0}")), object("a", Body::Bytes(b"{\"n\":1}"))]);

    assert_eq!(respond(store, request()).await["objects"], json!([{ "n": 1 }]));
}

#[tokio::test]
async fn keeps_the_exact_prefix_match_on_request() {
    let store: Arc<FakeStore> = store(vec![object("", Body::Bytes(b"{\"n\":0}"))]);
    let options: Options = Options { omit_exact_prefix_match: Some(false), ..Options::default() };
    let request: Request = Request { options: Some(options), ..request() };

    assert_eq!(respond(store, request).await["objects"], json!([{ "n": 0 }]));
}

#[tokio::test]
async fn names_the_list_after_the_requested_resource() {
    let options: Options = Options { resource_name: Some("files".to_owned()), ..Options::default() };
    let request: Request = Request { options: Some(options), ..request() };

    assert_eq!(respond(store(vec![]), request).await["files"], json!([]));
}

#[tokio::test]
async fn fills_the_page_after_discarding_objects() {
    let store: Arc<FakeStore> = store(vec![
        object("a", Body::Bytes(b"invalid")),
        object("b", Body::Bytes(b"{\"n\":1}")),
        object("c", Body::Bytes(b"{\"n\":2}")),
        object("d", Body::Bytes(b"{\"n\":3}")),
    ]);

    let response: Value = respond(store, sized(2)).await;

    assert_eq!(response["objects"], json!([{ "n": 1 }, { "n": 2 }]));
    assert_eq!(response["_links"]["next"]["cursor"], json!("3"));
}

#[tokio::test]
async fn returns_what_it_has_after_3_rounds() {
    let store: Arc<FakeStore> = store(vec![
        object("a", Body::Bytes(b"{\"n\":1}")),
        object("b", Body::Bytes(b"invalid")),
        object("c", Body::Bytes(b"invalid")),
        object("d", Body::Bytes(b"invalid")),
        object("e", Body::Bytes(b"{\"n\":2}")),
    ]);

    let response: Value = respond(store, sized(2)).await;

    assert_eq!(response["objects"], json!([{ "n": 1 }]));
    assert_eq!(response["_links"]["next"]["cursor"], json!("4"));
}

#[tokio::test]
async fn leaves_a_later_round_over_the_size_limit_to_the_next_page() {
    let store: Arc<FakeStore> = store(vec![
        object("a", Body::Bytes(b"invalid")),
        object("b", Body::Bytes(b"{\"n\":1}")),
        FakeObject { size: MAX_TOTAL_BYTES, ..object("c", Body::Bytes(b"{\"n\":2}")) },
    ]);

    let response: Value = respond(store, sized(2)).await;

    assert_eq!(response["objects"], json!([{ "n": 1 }]));
    assert_eq!(response["_links"]["next"]["cursor"], json!("2"));
}

#[tokio::test]
async fn rejects_a_page_over_the_size_limit() {
    let half: i64 = MAX_TOTAL_BYTES / 2 + 1;
    let store: Arc<FakeStore> = store(vec![
        FakeObject { size: half, ..object("a", Body::Bytes(b"{}")) },
        FakeObject { size: half, ..object("b", Body::Bytes(b"{}")) },
    ]);

    let error: Diagnostic = fail(store, request()).await;

    assert_eq!(error.error_type, "PageTooLarge");
    assert!(error.error_message.contains("exceeds"), "{}", error.error_message);
}

#[tokio::test]
async fn fails_when_an_object_cannot_be_read() {
    let store: Arc<FakeStore> = store(vec![object("a", Body::Bytes(b"{}")), object("b", Body::Unreadable)]);

    let error: Diagnostic = fail(store, request()).await;

    assert_eq!(error.error_type, "ObjectsUnavailable");
    assert!(error.error_message.contains("cannot read"), "{}", error.error_message);
}

#[tokio::test]
async fn fails_when_listing_fails() {
    let store: Arc<FakeStore> = Arc::new(FakeStore { objects: vec![], listable: false });

    let error: Diagnostic = fail(store, request()).await;

    assert_eq!(error.error_type, "ObjectsUnavailable");
    assert!(error.error_message.contains("cannot list"), "{}", error.error_message);
}

#[tokio::test]
async fn adds_the_defaults_to_objects_that_lack_them() {
    let store: Arc<FakeStore> = store(vec![object("a", Body::Bytes(b"{\"n\":1}")), object("b", Body::Bytes(b"{}"))]);

    let response: Value = respond(store, with_defaults(json!({ "n": 0 }))).await;

    assert_eq!(response["objects"], json!([{ "n": 1 }, { "n": 0 }]));
}

#[tokio::test]
async fn counts_the_defaults_towards_the_size_limit() {
    let text: String = "x".repeat(MAX_TOTAL_BYTES as usize / 2);

    let error: Diagnostic = fail(numbered(2), with_defaults(json!({ "text": text }))).await;

    assert_eq!(error.error_type, "PageTooLarge");
}
