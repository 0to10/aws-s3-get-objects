use lambda_runtime::Diagnostic;

/// The failures a caller can tell apart; the variant names are part of the response.
#[derive(Debug)]
pub enum GetObjectsError {
    InvalidRequest(String),
    ObjectsUnavailable(String),
    PageTooLarge(String),
}

impl From<GetObjectsError> for Diagnostic {
    fn from(error: GetObjectsError) -> Self {
        let (error_type, error_message): (&str, String) = match error {
            GetObjectsError::InvalidRequest(message) => ("InvalidRequest", message),
            GetObjectsError::ObjectsUnavailable(message) => ("ObjectsUnavailable", message),
            GetObjectsError::PageTooLarge(message) => ("PageTooLarge", message),
        };

        Self {
            error_type: error_type.to_owned(),
            error_message,
        }
    }
}
