use chrono::Utc;
use lightstreamer_client::{
    item_update::ItemUpdate,
    subscription::{Snapshot, Subscription, SubscriptionMode},
    subscription_listener::SubscriptionListener,
};
use regex::Regex;
use reqwest::header::HeaderMap;
use rust_decimal::Decimal;
use std::{
    collections::HashMap,
    str::FromStr,
    sync::{Arc, Mutex},
};

use crate::{
    ig_api::{rest_api::IGRestClient, streaming_api::IGStreamingClient, IGDetails},
    utilities::toml_to_deserializeable,
    Application, Bar, Candle, Fill, Ticker,
};

pub async fn live_setup() -> Result<(), anyhow::Error> {
    let app = Arc::new(Mutex::new(LiveApplication::create().await));

    //
    // Create price subscription
    //
    let update_interval = app.lock().unwrap().update_interval.as_str().to_string();
    let items = app
        .lock()
        .unwrap()
        .tickers
        .iter()
        .map(|t| format!("CHART:{}:{}", t, update_interval))
        .collect::<Vec<String>>();
    let fields = vec![
        "BID_OPEN".to_string(),
        "BID_HIGH".to_string(),
        "BID_LOW".to_string(),
        "BID_CLOSE".to_string(),
        "LTV".to_string(),
    ];
    let mut price_subscription =
        Subscription::new(SubscriptionMode::Merge, Some(items), Some(fields)).unwrap();
    let _ = price_subscription
        .set_requested_max_frequency(Some(app.lock().unwrap().update_interval.to_frequency()));
    price_subscription
        .set_requested_snapshot(Some(Snapshot::Yes))
        .unwrap();
    // Create and add listener
    let price_data_listener = Box::new(PriceDataListener::new(
        &app.lock().unwrap().tickers,
        app.clone(),
    ));
    price_subscription.add_listener(price_data_listener);

    //
    // Create fill subscription
    //
    let ig_details = toml_to_deserializeable::<IGDetails>("ig_auth.toml")?;
    let items = vec![format!("TRADE:{}", ig_details.account_id)];
    let fields = vec!["CONFIRMS".to_string()];
    let mut fill_subscription =
        Subscription::new(SubscriptionMode::Distinct, Some(items), Some(fields)).unwrap();
    fill_subscription
        .set_requested_snapshot(Some(Snapshot::No))
        .unwrap();
    // Create and add listener
    let fill_listener = Box::new(FillListener::new(app.clone()));
    fill_subscription.add_listener(fill_listener);

    let auth_headers = app.lock().unwrap().get_authentication_headers().unwrap();
    let ls_endpoint = app.lock().unwrap().get_lightstreamer_endpoint().unwrap();
    // Create streaming client and connect
    let mut ig_streaming_client = IGStreamingClient::new(
        vec![price_subscription, fill_subscription],
        auth_headers,
        ls_endpoint,
    )
    .expect("Could not create streaming client");
    ig_streaming_client.connect().await;

    Ok(())
}

struct FillListener {
    app: Arc<Mutex<dyn Application + Send>>,
}

impl FillListener {
    fn new(app: Arc<Mutex<dyn Application + Send>>) -> Self {
        Self { app }
    }
}

// pub struct Fill {
//     pub deal_id: DealID,
//     pub ticker: Ticker,
//     pub size: Decimal,
//     pub direction: Direction,
//     pub status: PositionStatus,
//     pub level_at_fill: Decimal,
// }

impl SubscriptionListener for FillListener {
    fn on_item_update(&mut self, update: &ItemUpdate) {
        log::info!(target: "FillListener", "Fields: {:?}", update.get_fields());
    }

    fn on_item_lost_updates(
        &mut self,
        _item_name: Option<&str>,
        _item_pos: usize,
        _lost_updates: u32,
    ) {
        log::warn!("Item lost");
    }
}

struct PriceDataListener {
    // Latest available candle for each ticker
    tickers: HashMap<Ticker, Option<Candle>>,
    // When every ticker has a candle, the bar is sent to the app
    app: Arc<Mutex<dyn Application + Send>>,
}

impl PriceDataListener {
    fn new(tickers: &Vec<Ticker>, app: Arc<Mutex<dyn Application + Send>>) -> Self {
        let mut tickers_map = HashMap::new();
        for ticker in tickers.iter() {
            tickers_map.insert(ticker.clone(), None);
        }

        Self {
            tickers: tickers_map,
            app,
        }
    }
}

impl SubscriptionListener for PriceDataListener {
    // TODO: Handle invalid fields/values
    fn on_item_update(&mut self, update: &ItemUpdate) {
        let item_name = update.item_name.clone().unwrap_or(String::from("N/A"));
        // Captures everything between the first and second colon
        // CHART:CS.D.BITCOIN.CFD.IP:SECOND -> CS.D.BITCOIN.CFD.IP
        let re = Regex::new("^[^:]*:([^:]*):.*").unwrap();
        let ticker = match re.captures(item_name.as_str()) {
            Some(captures) => captures[1].to_string(),
            None => {
                log::error!(
                    "Received update for item {}, which has invalid format",
                    item_name.as_str()
                );
                return;
            }
        };

        let field_value_to_dec = |field: &str| -> Decimal {
            Decimal::from_str(update.get_value(field).unwrap_or("0.0")).unwrap()
        };
        let ohlc = Candle::new(
            field_value_to_dec("BID_OPEN"),
            field_value_to_dec("BID_HIGH"),
            field_value_to_dec("BID_LOW"),
            field_value_to_dec("BID_CLOSE"),
            field_value_to_dec("LTV"),
        );

        match self.tickers.get_mut(&ticker) {
            Some(v) => *v = Some(ohlc),
            None => {
                log::error!(
                    "Received update for item {}, which wasn't expected (item was not registered)",
                    ticker
                );
                return;
            }
        }

        // Check if all tickers have received an update
        let mut all_tickers_have_candle = true;
        for ticker_data in self.tickers.values() {
            if ticker_data.is_none() {
                all_tickers_have_candle = false;
                break;
            }
        }

        if all_tickers_have_candle {
            let tickers = self
                .tickers
                .iter_mut()
                .map(|(k, v)| (k.clone(), v.take().unwrap()))
                .collect::<HashMap<Ticker, Candle>>();
            self.app.lock().unwrap().on_bar(&Bar {
                tickers,
                date_time: Utc::now(),
            });
        }

        log::info!("Received update for epic {}", ticker);
    }
}

#[allow(dead_code)]
enum UpdateTimeInterval {
    Second,
    Minute1,
    Minute5,
    Hour,
}

impl UpdateTimeInterval {
    fn to_frequency(&self) -> f64 {
        match self {
            Self::Second => 1.0,
            Self::Minute1 => 1.0 / 60.0,
            Self::Minute5 => 1.0 / (5.0 * 60.0),
            Self::Hour => 1.0 / (60.0 * 60.0),
        }
    }

    fn as_str(&self) -> &str {
        match self {
            Self::Second => "SECOND",
            Self::Minute1 => "1MINUTE",
            Self::Minute5 => "5MINUTE",
            Self::Hour => "HOUR",
        }
    }
}

struct LiveApplication {
    rest_client: IGRestClient,
    tickers: Vec<Ticker>,
    update_interval: UpdateTimeInterval,
}

impl LiveApplication {
    async fn create() -> Self {
        // Create rest client and login
        let rest_client = tokio::task::spawn_blocking(move || {
            let mut client = IGRestClient::new().unwrap();
            match client.login() {
                Ok(_) => {}
                Err(e) => log::error!("{}", e),
            }
            client
        })
        .await
        .expect("Failed to create rest client");

        let mut tickers = vec![];
        tickers.push("CS.D.ETHUSD.CFD.IP".to_string());
        tickers.push("CS.D.BITCOIN.CFD.IP".to_string());

        Self {
            rest_client,
            tickers,
            update_interval: UpdateTimeInterval::Minute1,
        }
    }

    fn get_authentication_headers(&self) -> Option<HeaderMap> {
        self.rest_client.authentication_headers()
    }

    fn get_lightstreamer_endpoint(&self) -> Option<String> {
        self.rest_client.lightstreamer_endpoint()
    }
}

impl Application for LiveApplication {
    fn on_bar(&mut self, bar: &Bar) {}

    fn on_fill(&mut self, fill: &Fill) {}
}
