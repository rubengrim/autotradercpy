use std::{collections::HashMap, error::Error, thread, time::Duration};

use anyhow::anyhow;
use chrono::NaiveDateTime;
use reqwest::{
    blocking::Client,
    header::{HeaderMap, HeaderValue},
    StatusCode,
};
use rust_decimal::{prelude::FromPrimitive, Decimal};
use serde_json::Value;

use crate::{utilities::toml_to_deserializeable, AccountBalances, Direction, Position};

use super::IGDetails;

const URL_ROOT: &'static str = "https://demo-api.ig.com/gateway/deal";

pub struct IGRestClient {
    reqwest_client: Client,
    common_headers: HeaderMap,
    auth_headers: Option<HeaderMap>,
    lightstreamer_endpoint: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug)]
enum RequestType {
    GET,
    HEAD,
    POST,
    PUT,
    DELETE,
}

#[derive(Debug)]
pub struct IGRequestError {
    pub message: String,
    pub status: Option<StatusCode>,
}

impl std::fmt::Display for IGRequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.status {
            Some(status) => write!(f, "IG request error (status {}): {}", status, self.message),
            None => write!(f, "IG request error: {}", self.message),
        }
    }
}

impl Error for IGRequestError {}

impl IGRestClient {
    pub fn new() -> Result<Self, anyhow::Error> {
        let auth_details = toml_to_deserializeable::<IGDetails>("ig_auth.toml")?;
        let api_key = auth_details.api_key;

        let mut common_headers = HeaderMap::new();
        common_headers.insert(
            "Content-Type",
            HeaderValue::from_static("application/json; charset=UTF-8"),
        );
        common_headers.insert(
            "Accept",
            HeaderValue::from_static("application/json; charset=UTF-8"),
        );
        common_headers.insert("X-IG-API-KEY", HeaderValue::from_str(api_key.as_str())?);

        Ok(Self {
            reqwest_client: Client::new(),
            common_headers,
            auth_headers: None,
            lightstreamer_endpoint: None,
        })
    }

    fn send_request(
        &self,
        request_type: RequestType,
        endpoint: &str,
        version: u32,
        body: HashMap<&str, String>,
    ) -> Result<(HeaderMap, Value), Box<dyn Error>> {
        const MAX_RETRIES: usize = 2;
        assert!(MAX_RETRIES > 0); // Must be able retry at least once
        const MS_BETWEEN_RETRIES: u64 = 2000;

        let url = format!("{URL_ROOT}{endpoint}");
        log::debug!(target: "IGRestClient", "Sending {:?} request (version {}) to {}", request_type, version, url);

        for i in 0..(1 + MAX_RETRIES) {
            // Build request
            let request = match request_type {
                RequestType::GET => self.reqwest_client.get(url.clone()),
                RequestType::HEAD => self.reqwest_client.head(url.clone()),
                RequestType::POST => self.reqwest_client.post(url.clone()),
                RequestType::PUT => self.reqwest_client.put(url.clone()),
                RequestType::DELETE => self.reqwest_client.delete(url.clone()),
            }
            .headers(self.common_headers.clone())
            .headers(self.auth_headers.clone().unwrap_or(HeaderMap::new()))
            .header("Version", version)
            .json(&body)
            .build()
            .unwrap();

            match self.reqwest_client.execute(request) {
                Ok(response) => {
                    let status = response.status();
                    if status == 403 {
                        if i == 0 {
                            // 403 can mean that the api request limit was reached, so wait a minute and try again
                            log::warn!(target: "IGRestClient", "Suspecting that api request limit was reached. Retrying in 60s");
                            thread::sleep(Duration::from_secs(61));
                            continue;
                        } else if i > 0 {
                            // Return error if the 403 doesn't resolve after waiting a minute
                            return Err(Box::new(IGRequestError {
                                message: format!(
                                    "{:?} request to '{}' with version '{}' failed\nResponse:\n{:?}",
                                    request_type,
                                    url,
                                    version,
                                    response.text().unwrap_or_default()
                                )
                                .to_string(),
                                status: Some(status),
                            }));
                        }
                    } else if status.is_client_error() {
                        // No point in retrying if we got a client error different than 403
                        return Err(Box::new(IGRequestError {
                            message: format!(
                                "{:?} request to '{}' with version '{}' failed\nResponse:\n{:?}",
                                request_type,
                                url,
                                version,
                                response.text().unwrap_or_default()
                            )
                            .to_string(),
                            status: Some(status),
                        }));
                    } else if status.is_server_error() {
                        if i < MAX_RETRIES {
                            // Wait and retry on server error
                            log::error!(
                                "Server error received from request to {:?}. Retrying in {:?}ms",
                                endpoint,
                                MS_BETWEEN_RETRIES
                            );
                            thread::sleep(Duration::from_millis(MS_BETWEEN_RETRIES));
                            continue;
                        } else if i == MAX_RETRIES {
                            // Return error if we can't retry again
                            return Err(Box::new(IGRequestError {
                                message: format!(
                                    "{:?} request to '{}' with version '{}' failed\nResponse:\n{:?}",
                                    request_type,
                                    url,
                                    version,
                                    response.text().unwrap_or_default()
                                )
                                .to_string(),
                                status: Some(status),
                            }));
                        }
                    } else if status.is_success() {
                        return Ok((response.headers().clone(), response.json::<Value>()?));
                    }
                }
                Err(e) => {
                    return Err(Box::new(IGRequestError {
                        message: format!(
                            "{:?} request to '{}' with version '{}' failed to send: {}",
                            request_type, url, version, e
                        )
                        .to_string(),
                        status: None,
                    }));
                }
            };
        }

        unreachable!();
    }

    pub fn authentication_headers(&self) -> Option<HeaderMap> {
        self.auth_headers.clone()
    }

    pub fn login(&mut self) -> Result<(), anyhow::Error> {
        // Read authentication configuration file and create login headers
        let auth_details = toml_to_deserializeable::<IGDetails>("ig_auth.toml")?;
        log::info!(target: "IGRestClient", "Logging in to IG as {} (using authentication details from {})", auth_details.identifier, "ig_auth.toml");

        let mut body = HashMap::new();
        body.insert("identifier", auth_details.identifier);
        body.insert("password", auth_details.password);
        body.insert("encryptedPassword", "null".to_string());

        match self.send_request(RequestType::POST, "/session", 2, body) {
            Ok((headers, body)) => {
                // Get cst and x-security-token from response headers
                let Some(cst) = headers.get("cst") else {
                    return Err(anyhow!("Couldn't find CST header in response"));
                };
                let Some(x_security_token) = headers.get("x-security-token") else {
                    return Err(anyhow!("Couldn't find X-SECURITY-TOKEN header in response"));
                };

                // Create headers for this session. Version key is set later
                let mut auth_headers = HeaderMap::new();
                auth_headers.insert("CST", cst.clone());
                auth_headers.insert("X-SECURITY-TOKEN", x_security_token.clone());
                self.auth_headers = Some(auth_headers);

                // Store lightstreamer endpoint
                let Some(Value::String(ls_endpoint)) = body.get("lightstreamerEndpoint") else {
                    return Err(anyhow!("Couldn't find lightstreamerEndpoint in response"));
                };
                self.lightstreamer_endpoint = Some(ls_endpoint.clone());

                log::info!(target: "IGRestClient", "Successfully logged in to IG");
                return Ok(());
            }
            Err(e) => return Err(anyhow!(e.to_string())),
        }
    }

    pub fn lightstreamer_endpoint(&self) -> Option<String> {
        self.lightstreamer_endpoint.clone()
    }

    pub fn account(&self, account_id: &str) -> Result<AccountBalances, anyhow::Error> {
        match self.send_request(RequestType::GET, "/accounts", 1, HashMap::new()) {
            Ok((_headers, body)) => {
                if let Value::Array(accounts) = body.get("accounts").unwrap() {
                    for account in accounts {
                        if account.get("accountId").unwrap() == account_id {
                            let balances = account.get("balance").unwrap();

                            return Ok(AccountBalances {
                                equity: Decimal::from_f64(
                                    balances.get("balance").unwrap().as_f64().unwrap(),
                                )
                                .unwrap(),
                                available: Decimal::from_f64(
                                    balances.get("available").unwrap().as_f64().unwrap(),
                                )
                                .unwrap(),
                                holdings: Decimal::from_f64(
                                    balances.get("deposit").unwrap().as_f64().unwrap(),
                                )
                                .unwrap(),
                            });
                        }
                    }

                    return Err(anyhow!(
                        "Couldn't find data for account id '{}' in return body from IG",
                        account_id
                    ));
                } else {
                    return Err(anyhow!(
                        "Wrong return body from IG. Should contain array with accounts but doesn't"
                    ));
                }
            }
            Err(e) => return Err(anyhow!("Couldn't get account data: {}", e.to_string())),
        }
    }

    pub fn positions(&self) -> Result<Vec<Position>, anyhow::Error> {
        match self.send_request(RequestType::GET, "/positions", 2, HashMap::new()) {
            Ok((_headers, body)) => {
                if let Value::Array(positions) = body.get("positions").unwrap() {
                    let mut parsed_positions = vec![];
                    for position in positions {
                        let ticker = position
                            .get("market")
                            .unwrap()
                            .get("epic")
                            .unwrap()
                            .as_str()
                            .unwrap()
                            .to_string();
                        let position_data = position.get("position").unwrap();
                        let deal_id = position_data
                            .get("dealId")
                            .unwrap()
                            .as_str()
                            .unwrap()
                            .to_string();
                        let size =
                            Decimal::from_f64(position_data.get("size").unwrap().as_f64().unwrap())
                                .unwrap();
                        let direction =
                            match position_data.get("direction").unwrap().as_str().unwrap() {
                                "BUY" => Direction::Long,
                                "SELL" => Direction::Short,
                                _ => Direction::Long, // This arm shouldn't be triggered
                            };
                        let entered_at_str =
                            position_data.get("createdDate").unwrap().as_str().unwrap();
                        // Parse the date time string into DateTime<Utc>
                        // IG returns strings like '2024/12/21 18:30:18:000', so remove the last four chars
                        let entered_at = NaiveDateTime::parse_from_str(
                            &entered_at_str[..entered_at_str.len() - 4],
                            "%Y/%m/%d %H:%M:%S",
                        )
                        .unwrap()
                        .and_utc();
                        let entry_price = Decimal::from_f64(
                            position_data.get("level").unwrap().as_f64().unwrap(),
                        )
                        .unwrap();

                        parsed_positions.push(Position {
                            deal_id,
                            ticker,
                            size,
                            direction,
                            entered_at,
                            entry_price,
                        });
                    }

                    return Ok(parsed_positions);
                } else {
                    return Err(anyhow!(
                    "Wrong return body from IG. Should contain array with positions but doesn't"
                    ));
                }
            }
            Err(e) => return Err(anyhow!("Couldn't get positions: {}", e.to_string())),
        }
    }

    pub fn position(&self, deal_id: &str) -> Result<Position, anyhow::Error> {
        match self.send_request(
            RequestType::GET,
            format!("/positions/{}", deal_id).as_str(),
            2,
            HashMap::new(),
        ) {
            Ok((_headers, body)) => {
                let ticker = body
                    .get("market")
                    .unwrap()
                    .get("epic")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string();
                let position_data = body.get("position").unwrap();
                let deal_id = position_data
                    .get("dealId")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string();
                let size = Decimal::from_f64(position_data.get("size").unwrap().as_f64().unwrap())
                    .unwrap();
                let direction = match position_data.get("direction").unwrap().as_str().unwrap() {
                    "BUY" => Direction::Long,
                    "SELL" => Direction::Short,
                    _ => Direction::Long, // This arm shouldn't be triggered
                };
                let entered_at_str = position_data.get("createdDate").unwrap().as_str().unwrap();
                // Parse the date time string into DateTime<Utc>
                // IG returns strings like '2024/12/21 18:30:18:000', so remove the last four chars
                let entered_at = NaiveDateTime::parse_from_str(
                    &entered_at_str[..entered_at_str.len() - 4],
                    "%Y/%m/%d %H:%M:%S",
                )
                .unwrap()
                .and_utc();
                let entry_price =
                    Decimal::from_f64(position_data.get("level").unwrap().as_f64().unwrap())
                        .unwrap();

                return Ok(Position {
                    deal_id,
                    ticker,
                    size,
                    direction,
                    entered_at,
                    entry_price,
                });
            }
            Err(e) => return Err(anyhow!("Couldn't get position: {}", e.to_string())),
        }
    }

    // pub fn create_position(
    //     &self,
    //     ticker: Ticker,
    //     direction: Direction,
    //     currency_code: String,
    // ) -> Result<DealID, anyhow::Error> {
    //     Ok("".to_string())
    // }
}
