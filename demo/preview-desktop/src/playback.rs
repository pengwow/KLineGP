//! Simulated tick playback state. The data feeds live in `klinegp-preview-data`.

use std::collections::VecDeque;
use std::time::Duration;

use klinegp::{BigNumberStyle, Locale, Series};
use klinegp_preview_data as data;

use crate::format::{format_big_count, format_price};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaybackSpeed {
    One,
    Four,
    Sixteen,
}

impl PlaybackSpeed {
    pub(crate) const ALL: [Self; 3] = [Self::One, Self::Four, Self::Sixteen];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::One => "1×",
            Self::Four => "4×",
            Self::Sixteen => "16×",
        }
    }

    pub(crate) fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|speed| *speed == self)
            .unwrap_or(0)
    }

    pub(crate) fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::One)
    }

    pub(crate) fn interval(self) -> Duration {
        match self {
            Self::One => Duration::from_millis(500),
            Self::Four => Duration::from_millis(125),
            Self::Sixteen => Duration::from_millis(31),
        }
    }
}

pub(crate) struct PlaybackState {
    pub(crate) playing: bool,
    pub(crate) speed: PlaybackSpeed,
    pub(crate) ticks: u64,
    pub(crate) rolled: u64,
    pub(crate) last_price: Option<f64>,
    pub(crate) reference_price: f64,
    pub(crate) previous_close: f64,
    pub(crate) base_closed: usize,
    pub(crate) feed: Option<data::TickFeed>,
    pub(crate) order_book: Option<data::OrderBookFeed>,
    pub(crate) recent_trades: VecDeque<data::TradePrint>,
}

impl PlaybackState {
    pub(crate) fn new(symbol_index: usize, period: klinegp::Period, series: &Series) -> Self {
        let reference_price = series.last().map(|bar| bar.close).unwrap_or(0.0);
        let previous_close = if series.closed().len() >= 2 {
            series.closed()[series.closed().len() - 2].close
        } else {
            reference_price
        };
        Self {
            playing: false,
            speed: PlaybackSpeed::One,
            ticks: 0,
            rolled: 0,
            last_price: None,
            reference_price,
            previous_close,
            base_closed: series.len_closed(),
            feed: series
                .last()
                .map(|last_bar| data::TickFeed::new(symbol_index, period, last_bar)),
            order_book: series
                .last()
                .map(|last_bar| data::OrderBookFeed::new(symbol_index, period, last_bar.close)),
            recent_trades: VecDeque::with_capacity(data::RECENT_TRADES_LIMIT),
        }
    }

    pub(crate) fn total_bars(&self) -> u64 {
        self.base_closed as u64 + self.rolled + u64::from(self.ticks > 0)
    }

    pub(crate) fn change(&self) -> f64 {
        self.display_price() - self.previous_close
    }

    pub(crate) fn change_percent(&self) -> f64 {
        if self.previous_close > 0.0 {
            self.change() / self.previous_close * 100.0
        } else {
            0.0
        }
    }

    pub(crate) fn display_price(&self) -> f64 {
        self.last_price.unwrap_or(self.reference_price)
    }

    pub(crate) fn status_text(&self, locale: Locale, style: BigNumberStyle) -> String {
        let ticks = format_big_count(self.ticks, style);
        let bars = format_big_count(self.total_bars(), style);
        let mut status = match (locale, self.playing, self.ticks == 0) {
            (Locale::EnUs, true, _) => format!("Playing · Ticks {ticks} · Bars {bars}"),
            (Locale::ZhCn, true, _) => format!("播放中 · Tick {ticks} · K 线 {bars} 根"),
            (Locale::EnUs, false, true) => format!("Ready · Ticks {ticks} · Bars {bars}"),
            (Locale::ZhCn, false, true) => format!("待播放 · Tick {ticks} · K 线 {bars} 根"),
            (Locale::EnUs, false, false) => format!("Paused · Ticks {ticks} · Bars {bars}"),
            (Locale::ZhCn, false, false) => format!("已暂停 · Tick {ticks} · K 线 {bars} 根"),
        };
        if let Some(price) = self.last_price {
            let price = format_price(price, data::price_decimals(price));
            status.push_str(&match locale {
                Locale::EnUs => format!(" · Last {price}"),
                Locale::ZhCn => format!(" · 最新价 {price}"),
            });
        }
        status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_speed_round_trips_and_scales_intervals() {
        for speed in PlaybackSpeed::ALL {
            assert_eq!(PlaybackSpeed::from_index(speed.index()), speed);
        }
        assert!(PlaybackSpeed::Sixteen.interval() < PlaybackSpeed::One.interval());
    }
}
