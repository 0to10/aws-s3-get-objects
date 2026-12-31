#![deny(dead_code)]
#![deny(unsafe_code)]

mod defaults;
mod error;
mod get_objects;
mod links;
mod object_store;
mod request;
mod request_log;
mod s3_object_store;
mod stored_json;

use std::sync::Arc;

use aws_config::{BehaviorVersion, SdkConfig};
use aws_sdk_s3::Client;
use lambda_runtime::{service_fn, Diagnostic, Error, LambdaEvent};
use serde_json::value::RawValue;

use crate::error::GetObjectsError;
use crate::get_objects::{get_objects, Response};
use crate::request::Request;
use crate::request_log::RequestLog;
use crate::s3_object_store::S3ObjectStore;

#[tokio::main]
async fn main() -> Result<(), Error> {
    let config: SdkConfig = aws_config::load_defaults(BehaviorVersion::latest()).await;
    let client: Client = Client::new(&config);

    lambda_runtime::run(service_fn(
        async |event: LambdaEvent<Box<RawValue>>| -> Result<Response, Diagnostic> {
            let request_id: String = event.context.request_id;
            let log: RequestLog = RequestLog::new(request_id.clone());

            respond(client.clone(), log, &event.payload)
                .await
                .map_err(|e: GetObjectsError| -> Diagnostic { e.into_diagnostic(&request_id) })
        },
    ))
    .await
}

/// The log belongs to one request, and so does the store that writes to it.
async fn respond(
    client: Client,
    log: RequestLog,
    payload: &RawValue,
) -> Result<Response, GetObjectsError> {
    let request: Request = Request::parse(payload, &log)?;

    get_objects(Arc::new(S3ObjectStore::new(client, log)), request).await
}
