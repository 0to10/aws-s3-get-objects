/// Logs on behalf of one request, so its lines can be found by the request ID.
pub struct RequestLog {
    request_id: String,
}

impl RequestLog {
    pub fn new(request_id: String) -> Self {
        Self { request_id }
    }

    pub fn error(&self, message: &str) {
        eprintln!("{}", self.format(message));
    }

    /// Object keys and causes can contain line breaks, so every line gets the ID.
    fn format(&self, message: &str) -> String {
        message
            .lines()
            .map(|line: &str| -> String { format!("request_id={} {line}", self.request_id) })
            .collect::<Vec<String>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_every_line_with_the_request_id() {
        let log: RequestLog = RequestLog::new("example-id".to_owned());

        assert_eq!(
            log.format("cannot read object a\nb: timeout"),
            "request_id=example-id cannot read object a\nrequest_id=example-id b: timeout"
        );
    }
}
