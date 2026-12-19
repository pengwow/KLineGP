//! P1.4 golden 测试的固定 64 根 bar fixture 与公共构造。
#![allow(dead_code)]

use klinegp_core::data::{Bar, Period, Series};
use klinegp_core::geometry::Rect;
use klinegp_core::scale::{PriceScale, PriceScaleMode, Viewport, autoscale_price, clamp_viewport};
use klinegp_core::theme::Theme;

/// golden 使用的固定 scene-local 绘图区（逻辑 px）。
pub const PLOT: Rect = Rect::new(17.5, 40.25, 860.0, 520.0);
/// golden fixture 的 bar 数量。
pub const BAR_COUNT: usize = 64;
/// 固定右侧留白比例。
pub const RIGHT_PADDING_RATIO: f64 = 0.08;

/// 固定 64 根 bar：含上涨、下跌、平盘/十字星、长上下影线与长实体。
pub fn bars() -> Vec<Bar> {
    let mut bars = Vec::with_capacity(BAR_COUNT);
    let mut prev_close = 100.0_f64;
    for i in 0..BAR_COUNT {
        let ts = 1_700_000_000_000_i64 + i as i64 * 60_000;
        let base = prev_close;
        let (open, close, high, low, volume) = match i % 8 {
            0 => {
                let close = base + 1.25;
                (base, close, close + 0.8, base - 0.45, 1_000.0)
            }
            1 => {
                let close = base - 0.9;
                (base, close, base + 0.6, close - 0.7, 1_250.0)
            }
            2 => (base, base, base + 2.4, base - 1.8, 800.0),
            3 => {
                let close = base + 0.6;
                (base, close, close + 5.5, base - 4.25, 2_000.0)
            }
            4 => {
                let close = base - 1.35;
                (base, close, base + 3.4, close - 4.9, 1_900.0)
            }
            5 => (base, base, base + 0.25, base - 0.25, 600.0),
            6 => {
                let close = base + 2.1;
                (base, close, close + 1.1, base - 0.9, 1_500.0)
            }
            _ => {
                let close = base - 1.8;
                (base, close, base + 1.2, close - 1.3, 1_700.0)
            }
        };
        let bar = Bar {
            ts,
            open,
            high,
            low,
            close,
            volume,
        };
        assert_eq!(bar.validate(), Ok(()), "fixture bar {i} must be valid");
        prev_close = close;
        bars.push(bar);
    }
    bars
}

/// 用固定 bars 构造的合法 `Series`（全部 closed，无 forming）。
pub fn series() -> Series {
    Series::from_closed("GOLDEN", Period::Min1, bars()).expect("golden fixture must be valid")
}

/// 固定绘图区。
pub fn plot() -> Rect {
    PLOT
}

/// 固定主题（dark）。
pub fn theme() -> Theme {
    Theme::dark()
}

/// 由 bar_width（逻辑 px / bar）与固定绘图区构造视口；经 clamp，初始处在自动跟随位置。
pub fn viewport(bar_width: f64) -> Viewport {
    clamp_viewport(
        Viewport {
            right: f64::NAN,
            bar_width,
            right_padding_ratio: RIGHT_PADDING_RATIO,
        },
        BAR_COUNT,
        PLOT.width,
    )
}

/// 固定价格轴：由全部 64 根 bar 经 autoscale_price（Linear、默认 pads）确定性求得。
pub fn price_scale(series: &Series) -> PriceScale {
    let template = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let auto = autoscale_price(series, 0..series.len(), &template, &[]);
    assert_eq!(auto.scale.validate(), Ok(()));
    assert_eq!(auto.warning, None);
    auto.scale
}
