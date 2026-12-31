use serde::Deserialize;
use serde_json::value::RawValue;

use crate::defaults::Defaults;
use crate::error::GetObjectsError;

#[derive(Deserialize)]
pub struct Request {
    pub bucket: String,
    pub prefix: String,
    pub path: String,
    pub cursor: Option<String>,
    pub options: Option<Options>,
}

/// Parsed here rather than by the runtime, which would answer with an error type of its own.
impl TryFrom<&RawValue> for Request {
    type Error = GetObjectsError;

    fn try_from(payload: &RawValue) -> Result<Self, Self::Error> {
        serde_json::from_str(payload.get()).map_err(|e: serde_json::Error| -> GetObjectsError {
            eprintln!("cannot parse the request: {e}");

            GetObjectsError::InvalidRequest(
                "invalid request: a parameter is missing or has the wrong type".to_owned(),
            )
        })
    }
}

#[derive(Default, Deserialize)]
pub struct Options {
    pub resource_name: Option<String>,
    pub omit_exact_prefix_match: Option<bool>,
    pub page_size: Option<i32>,
    pub defaults: Option<Defaults>,
}

#[cfg(test)]
mod tests {
    use lambda_runtime::Diagnostic;

    use super::*;

    fn parse(payload: &str) -> Result<Request, GetObjectsError> {
        let payload: Box<RawValue> = RawValue::from_string(payload.to_owned()).unwrap();

        Request::try_from(payload.as_ref())
    }

    #[test]
    fn parses_a_request_without_optional_parameters() {
        let request: Request = parse(r#"{"bucket":"b","prefix":"p/","path":"/files"}"#).unwrap();

        assert_eq!(request.path, "/files");
        assert!(request.options.is_none());
    }

    #[test]
    fn reports_a_missing_parameter_as_an_invalid_request() {
        let error: GetObjectsError = parse(r#"{"bucket":"b","prefix":"p/"}"#).err().unwrap();
        let error: Diagnostic = error.into();

        assert_eq!(error.error_type, "InvalidRequest");
        assert_eq!(
            error.error_message,
            "invalid request: a parameter is missing or has the wrong type"
        );
    }
}
