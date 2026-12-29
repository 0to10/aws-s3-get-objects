use serde::Serialize;

#[derive(Serialize)]
pub struct Links {
    #[serde(rename = "self")]
    current: Link,
    next: Option<NextLink>,
}

#[derive(Serialize)]
struct Link {
    href: String,
}

#[derive(Serialize)]
struct NextLink {
    href: String,
    cursor: String,
}

impl Links {
    pub fn new(path: &str, cursor: Option<&str>, next_cursor: Option<String>) -> Self {
        Self {
            current: Link {
                href: cursor.map_or_else(
                    || -> String { path.to_owned() },
                    |cursor: &str| -> String { href(path, cursor) },
                ),
            },
            next: next_cursor.map(|cursor: String| -> NextLink {
                NextLink {
                    href: href(path, &cursor),
                    cursor,
                }
            }),
        }
    }
}

fn href(path: &str, cursor: &str) -> String {
    format!("{path}?cursor={}", percent_encode(cursor))
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte: u8| -> String {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    char::from(byte).to_string()
                }
                _ => format!("%{byte:02X}"),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{json, to_value};

    use super::*;

    #[test]
    fn first_and_only_page_has_no_next() {
        let links: Links = Links::new("/files", None, None);

        assert_eq!(
            to_value(links).unwrap(),
            json!({ "self": { "href": "/files" }, "next": null })
        );
    }

    #[test]
    fn next_carries_the_encoded_href_and_the_raw_cursor() {
        let links: Links = Links::new("/files", None, Some("a+b/c=".to_owned()));

        assert_eq!(
            to_value(links).unwrap()["next"],
            json!({ "href": "/files?cursor=a%2Bb%2Fc%3D", "cursor": "a+b/c=" })
        );
    }

    #[test]
    fn self_includes_the_current_cursor() {
        let links: Links = Links::new("/files", Some("a+b"), None);

        assert_eq!(
            to_value(links).unwrap()["self"],
            json!({ "href": "/files?cursor=a%2Bb" })
        );
    }
}
