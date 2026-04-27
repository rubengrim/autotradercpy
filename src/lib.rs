pub mod broker_simulation;
pub mod evaluation;
pub mod ig_api;
// pub mod ig_broker;
pub mod backtest_setup;
pub mod indicators;
pub mod live_setup;
pub mod portfolio;
pub mod strategies;
pub mod types;
pub mod utilities;

use types::*;

pub trait Application {
    fn on_bar(&mut self, bar: &Bar);

    fn on_fill(&mut self, fill: &Fill);
}

pub trait DataConsumer {
    fn on_bar(&mut self, bar: &Bar);

    fn end_of_feed(&mut self);
}

pub trait Strategy: DataConsumer {
    fn run(&mut self);
}

pub trait Portfolio: DataConsumer {
    fn update(&mut self);
}

pub trait BrokerInterface {
    fn get_positions(&self) -> &Vec<Position>;

    fn get_position(&self, deal_id: DealID) -> Option<&Position>;

    fn get_ticker_positions(&self, ticker: Ticker) -> Vec<&Position>;

    fn get_fills(&mut self) -> Vec<Fill>;

    fn get_account_balances(&self) -> &AccountBalances;

    fn place_order(&mut self, order: Order) -> Option<DealID>;

    fn close_position(&mut self, deal_id: DealID, close_message: String);

    fn close_ticker_positions(&mut self, ticker: Ticker, close_message: String);
}
