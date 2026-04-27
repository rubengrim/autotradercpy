use std::collections::HashMap;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

pub type Ticker = String;

pub type DealID = String;

#[derive(Clone, Copy, serde::Serialize, Debug)]
pub struct Candle {
    pub open: Decimal,
    pub high: Decimal,
    pub low: Decimal,
    pub close: Decimal,
    pub volume: Decimal,
}

impl Candle {
    pub fn new(
        open: Decimal,
        high: Decimal,
        low: Decimal,
        close: Decimal,
        volume: Decimal,
    ) -> Self {
        Self {
            open,
            high,
            low,
            close,
            volume,
        }
    }

    pub fn from_price(price: Decimal) -> Self {
        Self {
            open: price,
            high: price,
            low: price,
            close: price,
            volume: dec!(0.0),
        }
    }

    pub fn from_price_and_volume(price: Decimal, volume: Decimal) -> Self {
        Self {
            open: price,
            high: price,
            low: price,
            close: price,
            volume,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Long,
    Short,
}

impl Direction {
    pub fn as_dec(&self) -> Decimal {
        match *self {
            Direction::Long => dec!(1.0),
            Direction::Short => dec!(-1.0),
        }
    }

    pub fn as_i64(&self) -> i64 {
        match *self {
            Direction::Long => 1,
            Direction::Short => -1,
        }
    }

    pub fn reverse(&self) -> Direction {
        match *self {
            Direction::Long => Direction::Short,
            Direction::Short => Direction::Long,
        }
    }

    pub fn is_long(&self) -> bool {
        *self == Direction::Long
    }

    pub fn is_short(&self) -> bool {
        *self == Direction::Short
    }
}

pub enum PositionStatus {
    Closed,
    Open,
}

#[derive(Clone, Debug)]
pub struct Position {
    pub deal_id: DealID,
    pub ticker: Ticker,
    pub size: Decimal,
    pub direction: Direction,
    pub entered_at: DateTime<Utc>,
    pub entry_price: Decimal,
}

impl Position {
    pub fn signed_size(&self) -> Decimal {
        self.direction.as_dec() * self.size
    }
}

pub struct Order {
    pub ticker: Ticker,
    pub size: Decimal,
    pub direction: Direction,
}

// A fill can either be sent due to opening a position or closing a trade
pub enum FillReason {
    OpenPosition,
    ClosePosition {
        // The position that was closed
        position: Position,
        // Description of why the trade was closed
        close_message: String,
    },
    Other,
}

pub struct Fill {
    pub deal_id: DealID,
    pub ticker: Ticker,
    pub size: Decimal,
    pub direction: Direction,
    pub status: PositionStatus,
    pub level_at_fill: Decimal,
}

#[derive(Clone, Debug)]
pub struct Bar {
    pub tickers: HashMap<Ticker, Candle>,
    pub date_time: DateTime<Utc>,
}

impl Bar {
    pub fn empty() -> Self {
        Self {
            tickers: HashMap::new(),
            date_time: Utc::now(),
        }
    }

    pub fn with_date_time(&mut self, date_time: DateTime<Utc>) -> Self {
        Self {
            tickers: self.tickers.clone(),
            date_time,
        }
    }
}

impl<const N: usize> From<[(Ticker, Candle); N]> for Bar {
    fn from(value: [(Ticker, Candle); N]) -> Self {
        Self {
            tickers: HashMap::from(value),
            date_time: Utc::now(),
        }
    }
}

#[derive(Debug)]
pub struct Signal {
    pub ticker: Ticker,
    pub direction: Direction,
}

impl Signal {
    pub fn new(ticker: Ticker, direction: Direction) -> Self {
        Self { ticker, direction }
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub struct AccountBalances {
    // The total amount owned by the account
    pub equity: Decimal,
    // The amount available for use
    pub available: Decimal,
    // The combined worth of the account's positions
    pub holdings: Decimal,
}
