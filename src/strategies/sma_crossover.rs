use rust_decimal::Decimal;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    indicators::SimpleMovingAverage, types::*, utilities::date_time_to_string, DataConsumer,
    Strategy,
};

pub struct SMACrossover {
    ticker: Ticker,
    latest_bar: Bar,
    sma_long: SimpleMovingAverage,
    sma_short: SimpleMovingAverage,
    previous_sma_long: Option<Decimal>, // Value of the long sma previous update
    previous_sma_short: Option<Decimal>, // Value of the short sma previous update
    signal_tx: UnboundedSender<Signal>,
}

impl SMACrossover {
    pub fn new(
        ticker: Ticker,
        period_long: u32,
        period_short: u32,
        signal_tx: UnboundedSender<Signal>,
    ) -> Self {
        Self {
            ticker,
            latest_bar: Bar::empty(),
            sma_long: SimpleMovingAverage::new(period_long),
            sma_short: SimpleMovingAverage::new(period_short),
            previous_sma_long: None,
            previous_sma_short: None,
            signal_tx,
        }
    }
}

impl DataConsumer for SMACrossover {
    fn on_bar(&mut self, bar: &Bar) {
        self.previous_sma_long = self.sma_long.get_value();
        self.previous_sma_short = self.sma_short.get_value();

        let price = bar.tickers.get(&self.ticker.clone()).unwrap().close;
        self.sma_long.update(price);
        self.sma_short.update(price);

        self.latest_bar = bar.clone();
    }

    fn end_of_feed(&mut self) {}
}

#[derive(PartialEq, Eq)]
enum PeriodLength {
    None,
    Long,
    Short,
}

impl Strategy for SMACrossover {
    fn run(&mut self) {
        if let (Some(long), Some(short), Some(prev_long), Some(prev_short)) = (
            self.sma_long.get_value(),
            self.sma_short.get_value(),
            self.previous_sma_long,
            self.previous_sma_short,
        ) {
            // Calculate the largest value SMA this update
            let largest_sma = if long > short {
                PeriodLength::Long
            } else if long < short {
                PeriodLength::Short
            } else {
                PeriodLength::None
            };

            // Calculate the largest value SMA last update
            let prev_largest_sma = if prev_long > prev_short {
                PeriodLength::Long
            } else if prev_long < prev_short {
                PeriodLength::Short
            } else {
                PeriodLength::None
            };

            if prev_largest_sma == PeriodLength::Long && largest_sma == PeriodLength::Short {
                // Send buy signal
                log::trace!(
                    target: "SMACrossover",
                    "emitting buy signal for '{}' at bar {}",
                    self.ticker,
                    date_time_to_string(&self.latest_bar.date_time),
                );
                self.signal_tx
                    .send(Signal::new(self.ticker.clone(), Direction::Long))
                    .unwrap();
            }
            if prev_largest_sma == PeriodLength::Short && largest_sma == PeriodLength::Long {
                // Send sell signal
                log::trace!(
                    target: "SMACrossover",
                    "emitting sell signal for ticker '{}' at bar {}",
                    self.ticker,
                    date_time_to_string(&self.latest_bar.date_time),
                );
                self.signal_tx
                    .send(Signal::new(self.ticker.clone(), Direction::Short))
                    .unwrap();
            }
        }
    }
}
