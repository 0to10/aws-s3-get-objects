use serde::Deserialize;

#[derive(Deserialize)]
pub struct Request {
    pub bucket: String,
    pub prefix: String,
    pub path: String,
    pub cursor: Option<String>,
    pub options: Option<Options>,
}

#[derive(Default, Deserialize)]
pub struct Options {
    pub resource_name: Option<String>,
    pub omit_exact_prefix_match: Option<bool>,
    pub page_size: Option<i32>,
}
