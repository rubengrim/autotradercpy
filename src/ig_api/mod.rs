pub mod rest_api;
pub mod streaming_api;

#[derive(serde::Deserialize, Debug)]
pub struct IGDetails {
    pub api_key: String,
    pub identifier: String,
    pub password: String,
    pub account_id: String,
}
