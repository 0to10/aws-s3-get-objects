use super::*;
use crate::object_store::ObjectSummary;
use crate::request::Options;

const PREFIX: &str = "example.com/.well-known/";

enum Body {
    Bytes(&'static [u8]),
    Slow(&'static [u8]),
    Unreadable,
}

struct FakeObject {
    name: &'static str,
    size: i64,
    body: Body,
}

struct FakeStore {
    objects: Vec<FakeObject>,
    listable: bool,
}

impl ObjectStore for FakeStore {
    async fn list(&self, _bucket: &str, prefix: &str) -> Result<Vec<ObjectSummary>, Error> {
        if !self.listable {
            return Err("cannot list".into());
        }

        Ok(self
            .objects
            .iter()
            .map(|object| ObjectSummary {
                key: format!("{prefix}{}", object.name),
                size: object.size,
                last_modified: Some("2026-01-01T00:00:00Z".to_owned()),
            })
            .collect())
    }

    async fn read(&self, _bucket: &str, key: &str) -> Result<Vec<u8>, Error> {
        let object = self
            .objects
            .iter()
            .find(|object| key == format!("{PREFIX}{}", object.name))
            .ok_or("no such key")?;

        match object.body {
            Body::Bytes(bytes) => Ok(bytes.to_vec()),
            Body::Slow(bytes) => {
                for _ in 0..100 {
                    tokio::task::yield_now().await;
                }
                Ok(bytes.to_vec())
            }
            Body::Unreadable => Err(format!("cannot read {key}").into()),
        }
    }
}

fn object(name: &'static str, body: Body) -> FakeObject {
    let size = match body {
        Body::Bytes(bytes) | Body::Slow(bytes) => bytes.len() as i64,
        Body::Unreadable => 1,
    };

    FakeObject { name, size, body }
}

fn store(objects: Vec<FakeObject>) -> Arc<FakeStore> {
    Arc::new(FakeStore { objects, listable: true })
}

fn request(options: Option<Options>) -> Request {
    Request {
        bucket: "example-bucket".to_owned(),
        prefix: PREFIX.to_owned(),
        options,
    }
}

fn keys(result: &HashMap<String, Vec<ObjectWithContent>>) -> Vec<&str> {
    result["objects"].iter().map(|object| object.key.as_str()).collect()
}

#[tokio::test]
async fn returns_metadata_and_content() {
    let store = store(vec![object("security.txt", Body::Bytes(b"Contact: x\n"))]);

    let result = get_objects(store, request(None)).await.unwrap();

    assert_eq!(
        result.get("objects"),
        Some(&vec![ObjectWithContent {
            key: "example.com/.well-known/security.txt".to_owned(),
            size: 11,
            last_modified: Some("2026-01-01T00:00:00Z".to_owned()),
            content: "Contact: x\n".to_owned(),
        }])
    );
}

#[tokio::test]
async fn returns_an_empty_list_when_nothing_matches() {
    let result = get_objects(store(vec![]), request(None)).await.unwrap();

    assert_eq!(result.get("objects"), Some(&vec![]));
}

#[tokio::test]
async fn keeps_listing_order_when_reads_finish_out_of_order() {
    let store = store(vec![object("a", Body::Slow(b"a")), object("b", Body::Bytes(b"b"))]);

    let result = get_objects(store, request(None)).await.unwrap();

    assert_eq!(keys(&result), ["example.com/.well-known/a", "example.com/.well-known/b"]);
}

#[tokio::test]
async fn returns_every_object_beyond_the_parallel_read_limit() {
    let objects = (0..MAX_PARALLEL_READS * 2 + 1).map(|_| object("a", Body::Bytes(b"a"))).collect();

    let result = get_objects(store(objects), request(None)).await.unwrap();

    assert_eq!(result["objects"].len(), MAX_PARALLEL_READS * 2 + 1);
}

#[tokio::test]
async fn omits_the_exact_prefix_match_by_default() {
    let store = store(vec![object("", Body::Bytes(b"")), object("a", Body::Bytes(b"a"))]);

    let result = get_objects(store, request(None)).await.unwrap();

    assert_eq!(keys(&result), ["example.com/.well-known/a"]);
}

#[tokio::test]
async fn keeps_the_exact_prefix_match_on_request() {
    let store = store(vec![object("", Body::Bytes(b""))]);
    let options = Options { omit_exact_prefix_match: Some(false), ..Options::default() };

    let result = get_objects(store, request(Some(options))).await.unwrap();

    assert_eq!(keys(&result), [PREFIX]);
}

#[tokio::test]
async fn names_the_list_after_the_requested_resource() {
    let options = Options { resource_name: Some("files".to_owned()), ..Options::default() };

    let result = get_objects(store(vec![]), request(Some(options))).await.unwrap();

    assert_eq!(result.keys().collect::<Vec<_>>(), ["files"]);
}

#[tokio::test]
async fn rejects_a_total_size_over_the_limit() {
    let half = MAX_TOTAL_BYTES / 2 + 1;
    let store = store(vec![
        FakeObject { name: "a", size: half, body: Body::Bytes(b"a") },
        FakeObject { name: "b", size: half, body: Body::Bytes(b"b") },
    ]);

    let error = get_objects(store, request(None)).await.unwrap_err();

    assert!(error.to_string().contains("exceeds"), "{error}");
}

#[tokio::test]
async fn names_the_object_that_is_not_utf8() {
    let store = store(vec![object("logo.png", Body::Bytes(&[0xff]))]);

    let error = get_objects(store, request(None)).await.unwrap_err();

    assert!(error.to_string().contains("logo.png"), "{error}");
}

#[tokio::test]
async fn fails_when_an_object_cannot_be_read() {
    let store = store(vec![object("a", Body::Bytes(b"a")), object("b", Body::Unreadable)]);

    let error = get_objects(store, request(None)).await.unwrap_err();

    assert!(error.to_string().contains("cannot read"), "{error}");
}

#[tokio::test]
async fn fails_when_listing_fails() {
    let store = Arc::new(FakeStore { objects: vec![], listable: false });

    let error = get_objects(store, request(None)).await.unwrap_err();

    assert!(error.to_string().contains("cannot list"), "{error}");
}
