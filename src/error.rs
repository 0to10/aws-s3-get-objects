use lambda_runtime::Diagnostic;

/// The failures a caller can tell apart; the variant names are part of the response.
#[derive(Debug)]
pub enum GetObjectsError {
    InvalidRequest(String),
    ObjectsUnavailable(String),
    PageTooLarge(String),
}

impl GetObjectsError {
    /// The request ID comes last: API Gateway maps errors on the start of the message.
    pub fn into_diagnostic(self, request_id: &str) -> Diagnostic {
        let (error_type, message): (&str, String) = match self {
            Self::InvalidRequest(message) => ("InvalidRequest", message),
            Self::ObjectsUnavailable(message) => ("ObjectsUnavailable", message),
            Self::PageTooLarge(message) => ("PageTooLarge", message),
        };

        Diagnostic {
            error_type: error_type.to_owned(),
            error_message: format!("{message} (request id: {request_id})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_type_ends_with_the_request_id() {
        let cases: [(GetObjectsError, &str); 3] = [
            (GetObjectsError::InvalidRequest("invalid request: a".to_owned()), "InvalidRequest"),
            (GetObjectsError::ObjectsUnavailable("b".to_owned()), "ObjectsUnavailable"),
            (GetObjectsError::PageTooLarge("c".to_owned()), "PageTooLarge"),
        ];
        let messages: [&str; 3] = [
            "invalid request: a (request id: example-id)",
            "b (request id: example-id)",
            "c (request id: example-id)",
        ];

        for ((error, error_type), message) in cases.into_iter().zip(messages) {
            let diagnostic: Diagnostic = error.into_diagnostic("example-id");

            assert_eq!(diagnostic.error_type, error_type);
            assert_eq!(diagnostic.error_message, message);
        }
    }
}
