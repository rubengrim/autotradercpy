use std::mem;

use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use crate::{
    AccountBalances, Bar, BrokerInterface, DataConsumer, DealID, Direction, Fill, FillReason,
    Order, Position, PositionStatus, Ticker,
};

pub struct BrokerSimulation {
    balances: AccountBalances,
    positions: Vec<Position>,
    // Always empty since only market orders are supported for now
    working_orders: Vec<Order>,
    fills: Vec<Fill>,
    latest_bar: Bar,
    lifetime_position_count: u64,
}

impl BrokerSimulation {
    pub fn new(amount_available: Decimal) -> Self {
        Self {
            balances: AccountBalances {
                equity: amount_available,
                available: amount_available,
                holdings: dec!(0),
            },
            positions: Vec::new(),
            working_orders: Vec::new(),
            fills: Vec::new(),
            latest_bar: Bar::empty(),
            lifetime_position_count: 0,
        }
    }
}

impl DataConsumer for BrokerSimulation {
    fn on_bar(&mut self, bar: &crate::Bar) {
        self.latest_bar = bar.clone();
        calculate_holdings_and_equity(self);
    }

    fn end_of_feed(&mut self) {}
}

impl BrokerInterface for BrokerSimulation {
    fn get_positions(&self) -> &Vec<Position> {
        &self.positions
    }

    fn get_position(&self, deal_id: DealID) -> Option<&Position> {
        for position in self.positions.iter() {
            if deal_id == position.deal_id {
                return Some(&position);
            }
        }

        return None;
    }

    fn get_ticker_positions(&self, ticker: Ticker) -> Vec<&Position> {
        self.positions
            .iter()
            .filter(|p| p.ticker == ticker)
            .collect::<Vec<&Position>>()
    }

    fn get_fills(&mut self) -> Vec<Fill> {
        // Move self.fills to caller since it's not needed here anymore
        mem::replace(&mut self.fills, Vec::new())
    }

    fn get_account_balances(&self) -> &AccountBalances {
        &self.balances
    }

    fn place_order(&mut self, order: Order) -> Option<DealID> {
        log::trace!(target: "BrokerSimulation", "Attempting to place order on '{}'", order.ticker);
        let price = self
            .latest_bar
            .tickers
            .get(&order.ticker.clone())
            .unwrap()
            .close;
        // Calculate how much it would cost to place the order
        // TODO: Slippage and commission
        let fill_cost = order.size * price;

        if fill_cost <= self.balances.available {
            // Close any open position for this ticker
            self.close_ticker_positions(order.ticker.clone(), "Replaced by new order".to_string());

            // Remove any working orders for this ticker
            self.working_orders
                .retain(|working_order| working_order.ticker == order.ticker);

            // Create a deal id from the lifetime count of positions previously made and increase that count
            let deal_id = self.lifetime_position_count.to_string();
            self.lifetime_position_count += 1;

            // Create the position
            let position = Position {
                deal_id: deal_id.clone(),
                ticker: order.ticker.clone(),
                size: order.size,
                direction: order.direction,
                entered_at: self.latest_bar.date_time,
                entry_price: price,
            };

            // Create a fill for opening the position
            let fill = Fill {
                deal_id: position.deal_id.clone(),
                ticker: position.ticker.clone(),
                size: position.size,
                direction: position.direction,
                status: PositionStatus::Open,
                level_at_fill: price,
            };

            self.positions.push(position);
            self.fills.push(fill);

            // Remove the cost of filling from the available cash
            self.balances.available -= fill_cost;
            // Update holdings and equity
            calculate_holdings_and_equity(self);

            log::trace!(target: "BrokerSimulation", "Successfully placed order on '{}'", order.ticker);
            return Some(deal_id);
        }

        log::warn!(target: "BrokerSimulation", "Couldn't place order because of lacking available funds");
        return None;
    }

    fn close_position(&mut self, deal_id: DealID, close_message: String) {
        self.positions.retain(|position| {
            if position.deal_id == deal_id {
                let price = self
                    .latest_bar
                    .tickers
                    .get(&position.ticker.clone())
                    .unwrap()
                    .close;
                // Calculate how much the position was worth at entry
                let position_entry_worth = Decimal::from(position.size) * position.entry_price;
                // Calculate profit/loss
                let pnl = position.direction.as_dec()
                    * Decimal::from(position.size)
                    * (price - position.entry_price);
                // Since we are exiting the position, add what the position was worth at entry and the profit/loss to the available cash
                self.balances.available += position_entry_worth + pnl;

                // Create a fill that closes the position
                self.fills.push(Fill {
                    deal_id: position.deal_id.clone(),
                    ticker: position.ticker.clone(),
                    size: position.size,
                    direction: position.direction.reverse(),
                    status: PositionStatus::Closed,
                    level_at_fill: price,
                });

                log::trace!(
                    target: "BrokerSimulation",
                    "Closed position on '{}' (dealid {})",
                    position.ticker,
                    deal_id
                );

                // Remove the position by returning false
                return false;
            }

            // Keep the position by returning true
            return true;
        });

        calculate_holdings_and_equity(self);
    }

    fn close_ticker_positions(&mut self, ticker: Ticker, close_message: String) {
        let mut to_be_closed = vec![];
        for position in self.positions.iter() {
            if position.ticker == ticker {
                to_be_closed.push(position.deal_id.clone());
            }
        }

        if to_be_closed.len() > 0 {
            log::trace!(
                target: "BrokerSimulation",
                "closing all {} positions on '{}'",
                to_be_closed.len(),
                ticker,
            );

            for deal_id in to_be_closed {
                self.close_position(deal_id, close_message.clone());
            }
        }
    }
}

fn calculate_holdings_and_equity(broker: &mut BrokerSimulation) {
    broker.balances.holdings = dec!(0.0);
    for position in broker.positions.iter() {
        let price = broker
            .latest_bar
            .tickers
            .get(&position.ticker.clone())
            .unwrap()
            .close;

        // Calculate profit/loss
        let pnl = match position.direction {
            Direction::Long => Decimal::from(position.size) * (price - position.entry_price),
            Direction::Short => Decimal::from(position.size) * (position.entry_price - price),
        };
        // Calculate how much the position was worth at entry
        let position_entry_worth = Decimal::from(position.size) * position.entry_price;
        // How much we would get if we closed the position right now
        let position_current_worth = position_entry_worth + pnl;
        broker.balances.holdings += position_current_worth;
    }

    broker.balances.equity = broker.balances.holdings + broker.balances.available;
}

#[test]
fn test_broker_sim_position_management() {
    let mut broker = BrokerSimulation::new(dec!(100_000));
    broker.on_bar(&Bar::from([
        (
            "dummy1".to_string(),
            crate::types::Candle::from_price(dec!(100)),
        ),
        (
            "dummy2".to_string(),
            crate::types::Candle::from_price(dec!(100)),
        ),
        (
            "dummy3".to_string(),
            crate::types::Candle::from_price(dec!(100)),
        ),
    ]));

    // Place order on dummy1
    let _ = broker.place_order(Order {
        ticker: "dummy1".to_string(),
        size: dec!(10),
        direction: Direction::Long,
    });
    assert!(broker.fills.len() == 1);
    assert!(broker.positions.len() == 1);
    assert!(broker.positions[0].deal_id == "0".to_string());
    assert!(broker.positions[0].entry_price == dec!(100));

    // Place order on dummy2
    let _ = broker.place_order(Order {
        ticker: "dummy2".to_string(),
        size: dec!(10),
        direction: Direction::Long,
    });
    assert!(broker.fills.len() == 2);
    assert!(broker.positions.len() == 2);

    // Place order on dummy1 again
    let id = broker
        .place_order(Order {
            ticker: "dummy1".to_string(),
            size: dec!(10),
            direction: Direction::Long,
        })
        .unwrap();
    // The previous position on dummy1 should close, so we should have four fills
    assert!(broker.fills.len() == 4);
    // Positions should stay at 2
    assert!(broker.positions.len() == 2);

    // Try to place an order of 100000 units on dummy3. This should not work since we can't afford it
    assert!(broker
        .place_order(Order {
            ticker: "dummy3".to_string(),
            size: dec!(100000),
            direction: Direction::Long,
        })
        .is_none(),);

    // Check that fills get moved to the caller when calling get_fills()
    let _ = broker.get_fills();
    assert!(broker.fills.len() == 0);

    // Test close_position()
    assert!(broker.get_position(id.clone()).is_some());
    broker.close_position(id.clone(), "message".to_string());
    assert!(broker.get_position(id.clone()).is_none());

    // Test close_ticker_positions()
    assert!(broker.get_ticker_positions("dummy2".to_string()).len() == 1);
    broker.close_ticker_positions("dummy2".to_string(), "message".to_string());
    assert!(broker.get_ticker_positions("dummy2".to_string()).len() == 0);

    // Test get_positions() and check that all positions are closed
    assert!(broker.get_positions().len() == 0);
}

#[test]
fn test_broker_sim_balance_management() {
    let mut broker = BrokerSimulation::new(dec!(100_000));
    broker.on_bar(&Bar::from([(
        "dummy1".to_string(),
        crate::types::Candle::from_price(dec!(100)),
    )]));

    assert!(
        *broker.get_account_balances()
            == AccountBalances {
                equity: dec!(100_000),
                available: dec!(100_000),
                holdings: dec!(0),
            }
    );
    // Buy 10 shares
    let _ = broker.place_order(Order {
        ticker: "dummy1".to_string(),
        size: dec!(10),
        direction: Direction::Long,
    });
    assert!(
        *broker.get_account_balances()
            == AccountBalances {
                equity: dec!(100_000),
                available: dec!(99_000),
                holdings: dec!(1_000),
            }
    );

    // Price goes up
    broker.on_bar(&Bar::from([(
        "dummy1".to_string(),
        crate::types::Candle::from_price(dec!(200)),
    )]));
    assert!(
        *broker.get_account_balances()
            == AccountBalances {
                equity: dec!(101_000),
                available: dec!(99_000),
                holdings: dec!(2_000),
            }
    );

    // Exit position
    broker.close_ticker_positions("dummy1".to_string(), "-".to_string());
    assert!(
        *broker.get_account_balances()
            == AccountBalances {
                equity: dec!(101_000),
                available: dec!(101_000),
                holdings: dec!(0),
            }
    );

    // Short 10 shares
    let _ = broker.place_order(Order {
        ticker: "dummy1".to_string(),
        size: dec!(10),
        direction: Direction::Short,
    });
    assert!(
        *broker.get_account_balances()
            == AccountBalances {
                equity: dec!(101_000),
                available: dec!(99_000),
                holdings: dec!(2_000),
            }
    );

    // Price goes down
    broker.on_bar(&Bar::from([(
        "dummy1".to_string(),
        crate::types::Candle::from_price(dec!(100)),
    )]));
    assert!(
        *broker.get_account_balances()
            == AccountBalances {
                equity: dec!(102_000),
                available: dec!(99_000),
                holdings: dec!(3_000),
            }
    );

    // Exit position
    broker.close_ticker_positions("dummy1".to_string(), "-".to_string());
    assert!(
        *broker.get_account_balances()
            == AccountBalances {
                equity: dec!(102_000),
                available: dec!(102_000),
                holdings: dec!(0),
            }
    );
}
