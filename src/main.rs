#![deny(dead_code)]
#![deny(unsafe_code)]

mod get_objects;
mod links;
mod object_store;
mod request;
mod s3_object_store;

use std::sync::Arc;

use aws_config::{BehaviorVersion, SdkConfig};
use aws_sdk_s3::Client;
use lambda_runtime::{service_fn, Error, LambdaEvent};

use crate::get_objects::{get_objects, Response};
use crate::request::Request;
use crate::s3_object_store::S3ObjectStore;

#[tokio::main]
async fn main() -> Result<(), Error> {
    let config: SdkConfig = aws_config::load_defaults(BehaviorVersion::latest()).await;
    let store: Arc<S3ObjectStore> = Arc::new(S3ObjectStore::new(Client::new(&config)));

    lambda_runtime::run(service_fn(
        async |event: LambdaEvent<Request>| -> Result<Response, Error> {
            get_objects(Arc::clone(&store), event.payload).await
        },
    ))
    .await
}
