use std::collections::VecDeque;

use rust_decimal::{prelude::FromPrimitive, Decimal};

pub struct SimpleMovingAverage {
    period: u32,
    deque: VecDeque<Decimal>,
    value: Option<Decimal>,
}

impl SimpleMovingAverage {
    pub fn new(period: u32) -> Self {
        Self {
            period,
            deque: VecDeque::new(),
            value: None,
        }
    }

    pub fn get_value(&self) -> Option<Decimal> {
        self.value
    }

    pub fn get_period(&self) -> u32 {
        self.period
    }

    pub fn update(&mut self, next_value: Decimal) -> Option<Decimal> {
        self.deque.push_back(next_value);

        if self.deque.len() > self.period as usize {
            self.deque.pop_front();
        }

        if self.deque.len() == self.period as usize {
            let sma = self.deque.iter().sum::<Decimal>() / Decimal::from_u32(self.period).unwrap();
            self.value = Some(sma);
        }

        return self.get_value();
    }
}
