use std::{cell::RefCell, rc::Rc};

use crate::{
    evaluation::PortfolioDataLogger, types::Bar, BrokerInterface, DataConsumer, Direction,
    FillReason, Order, Portfolio, PositionStatus, Signal,
};
use rust_decimal_macros::dec;
use tokio::sync::mpsc::UnboundedReceiver;

pub struct NaivePortfolio {
    broker: Rc<RefCell<dyn BrokerInterface>>,
    signal_rx: UnboundedReceiver<Signal>,
    latest_bar: Bar,
    data_logger: PortfolioDataLogger,
}

impl NaivePortfolio {
    pub fn new(
        broker: Rc<RefCell<dyn BrokerInterface>>,
        signal_rx: UnboundedReceiver<Signal>,
    ) -> Self {
        Self {
            broker,
            signal_rx,
            latest_bar: Bar::empty(),
            data_logger: PortfolioDataLogger::new(),
        }
    }
}

impl DataConsumer for NaivePortfolio {
    fn on_bar(&mut self, bar: &Bar) {
        self.latest_bar = bar.clone();
        self.data_logger.record_bar(&bar);
    }

    fn end_of_feed(&mut self) {
        self.data_logger.save_to_file();
    }
}

impl Portfolio for NaivePortfolio {
    fn update(&mut self) {
        let balances = self.broker.borrow().get_account_balances().clone();
        // Record the balances
        self.data_logger.record_balances(balances);

        // Send buy orders or exit any ticker position on signal
        while let Ok(signal) = self.signal_rx.try_recv() {
            let price = self
                .latest_bar
                .tickers
                .get(&signal.ticker.clone())
                .unwrap()
                .close;
            let size = (balances.equity / dec!(10.0)) / price;
            match signal.direction {
                Direction::Long => {
                    let _ = self.broker.borrow_mut().place_order(Order {
                        ticker: signal.ticker,
                        size,
                        direction: Direction::Long,
                    });
                }
                Direction::Short => {
                    self.broker
                        .borrow_mut()
                        .close_ticker_positions(signal.ticker, "Manual close".to_string());
                }
            }
        }

        // Read fills and send any closed positions to the evaluator
        for fill in self.broker.borrow_mut().get_fills() {
            if let PositionStatus::Closed = fill.status {
                // TEMP commented away
                // self.data_logger
                //     .record_closed_position(position, close_message, &self.latest_bar);
            }
        }
    }
}
