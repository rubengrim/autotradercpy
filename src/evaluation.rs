use std::collections::HashMap;

use rust_decimal::Decimal;

use crate::{
    utilities::{copy_dir_rec, date_time_to_string},
    AccountBalances, Bar, Candle, Position, Ticker,
};

#[derive(serde::Serialize)]
pub struct ClosedPosition {
    ticker: Ticker,
    size: Decimal,    // Signed size of trade
    entry: String,    // Date time of entry as string
    exit: String,     // Date time of exit as string
    pnl_prc: Decimal, // Profit/loss in %
    close_message: String,
}

// Writes portfolio data to file
pub struct PortfolioDataLogger {
    date_times: Vec<String>,
    ticker_data: HashMap<Ticker, Vec<Candle>>,
    closed_positions: Vec<ClosedPosition>,
    balances: Vec<AccountBalances>,
}

impl PortfolioDataLogger {
    pub fn new() -> Self {
        Self {
            date_times: Vec::new(),
            ticker_data: HashMap::new(),
            closed_positions: Vec::new(),
            balances: Vec::new(),
        }
    }

    pub fn save_to_file(&mut self) {
        const SAVE_TIMESTAMPED_BT_DATA: bool = false;

        // Create or reset folder 'backtests/latest'
        let dir_path = "backtests/latest".to_string();
        let _ = std::fs::remove_dir_all(dir_path.clone());
        std::fs::create_dir_all(dir_path.clone()).unwrap();

        log::info!(target: "PortfolioDataLogger", "saving backtest data to '{}'", dir_path);

        // Only analyze bars up to the point when the last position was closed
        // TODO: This might not be good to do
        if let Some(last_closed_position) = self.closed_positions.last() {
            // The date time when the last closed position was closed
            let last_exit = last_closed_position.exit.clone();
            let last_exit_idx = self
                .date_times
                .iter()
                .position(|p| *p == last_exit)
                .unwrap();

            // Save date times
            let mut writer = csv::Writer::from_path(format!("{dir_path}/date_times.csv")).unwrap();
            writer.write_record(&["date_time"]).unwrap();
            self.date_times
                .iter()
                .enumerate()
                .for_each(|(idx, date_time)| {
                    if idx <= last_exit_idx {
                        writer.write_record(&[date_time]).unwrap();
                    }
                });
            writer.flush().unwrap();

            // Save balances
            let mut writer = csv::Writer::from_path(format!("{dir_path}/balances.csv")).unwrap();
            writer
                .write_record(&["equity", "available", "holdings"])
                .unwrap();
            self.balances
                .iter()
                .enumerate()
                .for_each(|(idx, balances)| {
                    if idx <= last_exit_idx {
                        writer
                            .write_record(&[
                                balances.equity.to_string(),
                                balances.available.to_string(),
                                balances.holdings.to_string(),
                            ])
                            .unwrap();
                    }
                });
            writer.flush().unwrap();

            // Save symbol list
            let mut writer = csv::Writer::from_path(format!("{dir_path}/symbols.csv")).unwrap();
            writer.write_record(&["symbols"]).unwrap();
            self.ticker_data.keys().for_each(|symbol| {
                writer.write_record(&[symbol]).unwrap();
            });
            writer.flush().unwrap();

            // Save ohlc data for every symbol
            for (symbol, price_data) in self.ticker_data.iter() {
                let mut writer =
                    csv::Writer::from_path(format!("{dir_path}/{symbol}.csv")).unwrap();
                price_data.iter().enumerate().for_each(|(idx, ohlc)| {
                    if idx <= last_exit_idx {
                        writer.serialize(ohlc).unwrap();
                    }
                });
                writer.flush().unwrap();
            }

            // Save closed positions
            let mut writer =
                csv::Writer::from_path(format!("{dir_path}/closed_positions.csv")).unwrap();
            self.closed_positions.iter().for_each(|position| {
                writer.serialize(position).unwrap();
            });
            writer.flush().unwrap();

            // Copy the backtest data to a permanent folder named by date and time
            if SAVE_TIMESTAMPED_BT_DATA {
                let date_time_path = format!(
                    "backtests/{}",
                    chrono::Utc::now().format("%Y_%m_%d-%H_%M_%S")
                );
                log::info!(target: "PortfolioDataLogger", "copying backtest data to '{}'", date_time_path);
                copy_dir_rec(dir_path, date_time_path, true).unwrap();
            }
        }
    }

    pub fn record_bar(&mut self, bar: &Bar) {
        // Store formatted date time
        self.date_times.push(date_time_to_string(&bar.date_time));

        // Store ohlc data for each symbol
        for (ticker, ohlc) in bar.tickers.iter() {
            if self.ticker_data.contains_key(ticker) {
                self.ticker_data.get_mut(ticker).unwrap().push(ohlc.clone());
            } else {
                self.ticker_data.insert(ticker.clone(), vec![ohlc.clone()]);
            }
        }
    }

    pub fn record_closed_position(
        &mut self,
        position: Position,
        close_message: String,
        bar_at_close: &Bar,
    ) {
        // Calculate profit/loss in %
        let pnl_prc = (bar_at_close
            .tickers
            .get(&position.ticker.clone())
            .unwrap()
            .close
            - position.entry_price)
            / position.entry_price;

        self.closed_positions.push(ClosedPosition {
            ticker: position.ticker.clone(),
            size: position.signed_size(),
            entry: date_time_to_string(&position.entered_at),
            exit: date_time_to_string(&bar_at_close.date_time),
            pnl_prc,
            close_message,
        });
    }

    pub fn record_balances(&mut self, balances: AccountBalances) {
        self.balances.push(balances);
    }
}
