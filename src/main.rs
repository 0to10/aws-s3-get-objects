#![deny(dead_code)]
#![deny(unsafe_code)]

mod defaults;
mod error;
mod get_objects;
mod links;
mod object_store;
mod request;
mod s3_object_store;
mod stored_json;

use std::sync::Arc;

use aws_config::{BehaviorVersion, SdkConfig};
use aws_sdk_s3::Client;
use lambda_runtime::{service_fn, Error, LambdaEvent};
use serde_json::value::RawValue;

use crate::error::GetObjectsError;
use crate::get_objects::{get_objects, Response};
use crate::request::Request;
use crate::s3_object_store::S3ObjectStore;

#[tokio::main]
async fn main() -> Result<(), Error> {
    let config: SdkConfig = aws_config::load_defaults(BehaviorVersion::latest()).await;
    let store: Arc<S3ObjectStore> = Arc::new(S3ObjectStore::new(Client::new(&config)));

    lambda_runtime::run(service_fn(
        async |event: LambdaEvent<Box<RawValue>>| -> Result<Response, GetObjectsError> {
            let request: Request = Request::try_from(event.payload.as_ref())?;

            get_objects(Arc::clone(&store), request).await
        },
    ))
    .await
}
