use crate::{
    broker_simulation::BrokerSimulation,
    portfolio::NaivePortfolio,
    strategies::SMACrossover,
    types::*,
    utilities::{consts, rc_refcell},
    Application, DataConsumer, Portfolio, Strategy,
};
use chrono::{TimeZone, Utc};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::{cell::RefCell, rc::Rc, str::FromStr};
use tokio::sync::mpsc;

pub fn backtest_setup() {
    let (signal_tx, signal_rx) = mpsc::unbounded_channel::<Signal>();

    // Create strategies
    let sma_crossover1 = rc_refcell(SMACrossover::new(
        "aapl".to_string(),
        50,
        25,
        signal_tx.clone(),
    ));
    let strategies: Vec<Rc<RefCell<dyn Strategy>>> = vec![sma_crossover1.clone()];

    // Broker
    let broker = rc_refcell(BrokerSimulation::new(dec!(100_000)));

    // Portfolio
    let portfolio = rc_refcell(NaivePortfolio::new(broker.clone(), signal_rx));

    // Data consumers
    let data_consumers: Vec<Rc<RefCell<dyn DataConsumer>>> =
        vec![sma_crossover1.clone(), broker.clone(), portfolio.clone()];

    // Run backtest
    let mut current_bar_date_time = Utc.with_ymd_and_hms(2014, 8, 19, 0, 0, 0).unwrap();
    let mut reader = csv::Reader::from_path("data/aapl.csv").unwrap();
    loop {
        let bar = match reader.records().next() {
            Some(Ok(row)) => {
                let candle = Candle::new(
                    Decimal::from_str(row.get(3).unwrap()).unwrap(),
                    Decimal::from_str(row.get(4).unwrap()).unwrap(),
                    Decimal::from_str(row.get(5).unwrap()).unwrap(),
                    Decimal::from_str(row.get(1).unwrap()).unwrap(),
                    dec!(0.0),
                );
                Bar::from([("aapl".to_string(), candle)]).with_date_time(current_bar_date_time)
            }
            Some(Err(_)) => {
                log::error!("encountered error during csv read. aborting");
                break;
            }
            None => {
                log::info!("reached end of csv");
                for consumer in data_consumers.clone().iter() {
                    consumer.borrow_mut().end_of_feed();
                }
                break;
            }
        };

        current_bar_date_time += consts::DAY;

        // Push bar to consumers
        for consumer in data_consumers.clone().iter() {
            consumer.borrow_mut().on_bar(&bar);
        }

        // Run strategies
        for strategy in strategies.clone().iter() {
            strategy.borrow_mut().run();
        }

        portfolio.borrow_mut().update();
    }
}

struct BacktestingApplication {}

impl Application for BacktestingApplication {
    fn on_bar(&mut self, bar: &Bar) {}

    fn on_fill(&mut self, fill: &Fill) {}
}
