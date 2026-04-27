use crate::utilities::toml_to_deserializeable;
use anyhow::anyhow;
use lightstreamer_client::ls_client::{LightstreamerClient, Transport};
use lightstreamer_client::subscription::Subscription;
use reqwest::header::HeaderMap;
use signal_hook::low_level::signal_name;
use signal_hook::{consts::SIGINT, consts::SIGTERM, iterator::Signals};
use std::sync::Arc;
use tokio::sync::Notify;

use super::IGDetails;

// A lot of this is taken from here:
// https://github.com/daniloaz/ig_trading_api/blob/main/src/streaming_api.rs

const MAX_CONNECTION_ATTEMPTS: u64 = 1;

pub struct IGStreamingClient {
    ls_client: LightstreamerClient,
}

impl IGStreamingClient {
    pub async fn connect(&mut self) {
        // Create a new Notify instance to send a shutdown signal to the signal handler thread.
        let shutdown_signal = Arc::new(tokio::sync::Notify::new());
        // Spawn a new thread to handle SIGINT and SIGTERM process signals.
        IGStreamingClient::setup_signal_hook(Arc::clone(&shutdown_signal)).await;
        //
        // Infinite loop that will indefinitely retry failed connections unless
        // a SIGTERM or SIGINT signal is received.
        //
        let retry_interval_ms: u64 = 0;
        let mut retry_counter: u64 = 0;
        while retry_counter < MAX_CONNECTION_ATTEMPTS {
            match self.ls_client.connect(Arc::clone(&shutdown_signal)).await {
                Ok(_) => {
                    self.ls_client.disconnect().await;
                    break;
                }
                Err(e) => {
                    log::warn!(target: "IGStreamingClient",
                        "Retrying connection in {} seconds",
                        format!("{:.2}", retry_interval_ms as f64 / 1000.0)
                    );
                    log::error!(target: "IGStreamingClient", "Failed to connect: {:?}", e);
                    tokio::time::sleep(std::time::Duration::from_millis(retry_interval_ms)).await;
                    // retry_interval_ms = (retry_interval_ms + (200 * retry_counter)).min(5000);
                    retry_counter += 1;
                }
            }
        }

        if retry_counter == MAX_CONNECTION_ATTEMPTS {
            log::error!(target: "IGStreamingClient",
                "Failed to connect after {} retries. Exiting",
                retry_counter
            );
        } else {
            log::info!(target: "IGStreamingClient","Exiting from Lightstreamer client");
        }
    }

    pub fn new(
        subscriptions: Vec<Subscription>,
        auth_headers: HeaderMap,
        ls_endpoint: String,
    ) -> Result<Self, anyhow::Error> {
        // Get the CST and X-SECURITY-TOKEN values from the REST API session.
        let (Some(cst), Some(x_security_token)) = (
            auth_headers.get("CST"),
            auth_headers.get("X-SECURITY-TOKEN"),
        ) else {
            return Err(anyhow!("Couldn't find CST and X-SECURITY-TOKEN in the IG rest client's authentication headers"));
        };

        // Read auth details from file
        let auth_details = toml_to_deserializeable::<IGDetails>("ig_auth.toml")?;

        log::info!(
            "CST-{}|XST-{}",
            cst.to_str().unwrap(),
            x_security_token.to_str().unwrap()
        );

        // Create a new Lightstreamer client instance
        let mut ls_client = match LightstreamerClient::new(
            Some(&format!("{}/lightstreamer", ls_endpoint)),
            None,
            Some(auth_details.identifier.as_str()),
            Some(&format!(
                "CST-{}|XST-{}",
                cst.to_str().unwrap(),
                x_security_token.to_str().unwrap()
            )),
        ) {
            Ok(ls_client) => ls_client,
            Err(e) => return Err(anyhow!("{}", e)),
        };

        // Add all subscriptions to the client
        for subscription in subscriptions {
            ls_client.subscribe(subscription);
        }

        // Instruct client to connect over websocket
        // Not really sure why this is done
        ls_client
            .connection_options
            .set_forced_transport(Some(Transport::WsStreaming));

        Ok(Self { ls_client })
    }

    /// Sets up a signal hook for SIGINT and SIGTERM.
    ///
    /// Creates a signal hook for the specified signals and spawns a thread to handle them.
    /// When a signal is received, it logs the signal name and performs cleanup before exiting with 0 code
    /// to indicate orderly shutdown.
    ///
    /// # Arguments
    ///
    /// * `full_path` - The full path to the application configuration file.
    ///
    /// # Panics
    ///
    /// The function panics if it fails to create the signal iterator.
    ///
    async fn setup_signal_hook(shutdown_signal: Arc<Notify>) {
        // Create a signal set of signals to be handled and a signal iterator to monitor them.
        let signals = &[SIGINT, SIGTERM];
        let mut signals_iterator = Signals::new(signals).expect("Failed to create signal iterator");

        // Create a new thread to handle signals sent to the process
        tokio::spawn(async move {
            for signal in signals_iterator.forever() {
                println!("Received signal: {}", signal_name(signal).unwrap());
                let _ = shutdown_signal.notify_one();
                break;
            }
        });
    }
}
