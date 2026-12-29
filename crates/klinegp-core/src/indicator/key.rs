//! 指标类型、参数键与参数校验（价格/量为原始数值单位，下标为 0 基 bar 下标）。

use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use thiserror::Error;

use crate::i18n::Locale;

/// 内置指标种类：既有 7 个、P20 新增 18 个与 P21 新增 2 个，共 27 个。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndicatorKind {
    /// 简单移动平均。
    Ma,
    /// 指数移动平均。
    Ema,
    /// 成交量柱。
    Vol,
    /// 指数平滑异同移动平均。
    Macd,
    /// 布林带。
    Boll,
    /// 随机指标。
    Kdj,
    /// 相对强弱指标（三周期）。
    Rsi,
    /// 简单移动平均（带权重递推）。
    Sma,
    /// 多空指标。
    Bbi,
    /// 乖离率（三周期）。
    Bias,
    /// 人气意愿指标。
    Brar,
    /// 顺势指标。
    Cci,
    /// 趋向指标。
    Dmi,
    /// 带状能量线。
    Cr,
    /// 心理线。
    Psy,
    /// 平行线差指标。
    Dma,
    /// 三重指数平滑平均。
    Trix,
    /// 能量潮。
    Obv,
    /// 成交量比率。
    Vr,
    /// 威廉指标（三周期）。
    Wr,
    /// 动量指标。
    Mtm,
    /// 抛物线转向。
    Sar,
    /// 中价短长均线差振荡指标。
    Ao,
    /// 变动率指标。
    Roc,
    /// 价量趋势。
    Pvt,
    /// 简易波动指标（使用中价变动与成交量）。
    Emv,
    /// 平均价格（累计成交额 / 累计成交量）。
    Avp,
}

impl IndicatorKind {
    /// 全部内置指标：既有 7 个在前，P20 的 18 个居中，EMV/AVP 追加在后。
    pub const ALL: [IndicatorKind; 27] = [
        Self::Ma,
        Self::Ema,
        Self::Vol,
        Self::Macd,
        Self::Boll,
        Self::Kdj,
        Self::Rsi,
        Self::Sma,
        Self::Bbi,
        Self::Bias,
        Self::Brar,
        Self::Cci,
        Self::Dmi,
        Self::Cr,
        Self::Psy,
        Self::Dma,
        Self::Trix,
        Self::Obv,
        Self::Vr,
        Self::Wr,
        Self::Mtm,
        Self::Sar,
        Self::Ao,
        Self::Roc,
        Self::Pvt,
        Self::Emv,
        Self::Avp,
    ];

    /// 指标显示名（大写短名，如 `MA` / `BOLL` / `SMA` / `DMI`）。
    pub fn name(self) -> &'static str {
        match self {
            Self::Ma => "MA",
            Self::Ema => "EMA",
            Self::Vol => "VOL",
            Self::Macd => "MACD",
            Self::Boll => "BOLL",
            Self::Kdj => "KDJ",
            Self::Rsi => "RSI",
            Self::Sma => "SMA",
            Self::Bbi => "BBI",
            Self::Bias => "BIAS",
            Self::Brar => "BRAR",
            Self::Cci => "CCI",
            Self::Dmi => "DMI",
            Self::Cr => "CR",
            Self::Psy => "PSY",
            Self::Dma => "DMA",
            Self::Trix => "TRIX",
            Self::Obv => "OBV",
            Self::Vr => "VR",
            Self::Wr => "WR",
            Self::Mtm => "MTM",
            Self::Sar => "SAR",
            Self::Ao => "AO",
            Self::Roc => "ROC",
            Self::Pvt => "PVT",
            Self::Emv => "EMV",
            Self::Avp => "AVP",
        }
    }

    /// 参数个数。
    pub fn param_count(self) -> usize {
        match self {
            Self::Ma | Self::Ema => 1,
            Self::Vol => 0,
            Self::Macd | Self::Kdj | Self::Rsi => 3,
            Self::Boll => 2,
            Self::Sma
            | Self::Dmi
            | Self::Psy
            | Self::Trix
            | Self::Vr
            | Self::Mtm
            | Self::Ao
            | Self::Roc
            | Self::Emv => 2,
            Self::Bbi => 4,
            Self::Bias | Self::Dma | Self::Wr | Self::Sar => 3,
            Self::Brar | Self::Cci | Self::Obv => 1,
            Self::Cr => 5,
            Self::Pvt | Self::Avp => 0,
        }
    }

    /// 参数标签（简体中文，与参数顺序一一对应）。
    ///
    /// 等价于 `self.param_labels_for(Locale::ZhCn)`，保留旧调用兼容。
    pub fn param_labels(self) -> &'static [&'static str] {
        self.param_labels_for(Locale::ZhCn)
    }

    /// 按界面语言返回参数标签（与参数顺序一一对应）。
    pub fn param_labels_for(self, locale: Locale) -> &'static [&'static str] {
        if locale == Locale::EnUs {
            return self.param_labels_en();
        }
        match self {
            Self::Ma | Self::Ema => &["周期"],
            Self::Vol => &[],
            Self::Macd => &["快线", "慢线", "信号"],
            Self::Boll => &["周期", "倍数"],
            Self::Kdj => &["周期", "K 平滑", "D 平滑"],
            Self::Rsi => &["周期1", "周期2", "周期3"],
            Self::Sma => &["周期", "权重"],
            Self::Bbi => &["周期1", "周期2", "周期3", "周期4"],
            Self::Bias => &["周期1", "周期2", "周期3"],
            Self::Brar => &["周期"],
            Self::Cci => &["周期"],
            Self::Dmi => &["周期", "ADX 周期"],
            Self::Cr => &["周期", "MA1 周期", "MA2 周期", "MA3 周期", "MA4 周期"],
            Self::Psy => &["周期", "MA 周期"],
            Self::Dma => &["周期1", "周期2", "MA 周期"],
            Self::Trix => &["周期", "MA 周期"],
            Self::Obv => &["MA 周期"],
            Self::Vr => &["周期", "MA 周期"],
            Self::Wr => &["周期1", "周期2", "周期3"],
            Self::Mtm => &["周期", "MA 周期"],
            Self::Sar => &["起始加速因子", "加速步长", "加速上限"],
            Self::Ao => &["短周期", "长周期"],
            Self::Roc => &["周期", "MA 周期"],
            Self::Pvt => &[],
            Self::Emv => &["周期", "MA 周期"],
            Self::Avp => &[],
        }
    }

    fn param_labels_en(self) -> &'static [&'static str] {
        match self {
            Self::Ma | Self::Ema => &["Period"],
            Self::Vol => &[],
            Self::Macd => &["Fast", "Slow", "Signal"],
            Self::Boll => &["Period", "Multiplier"],
            Self::Kdj => &["Period", "K Smoothing", "D Smoothing"],
            Self::Rsi => &["Period 1", "Period 2", "Period 3"],
            Self::Sma => &["Period", "Weight"],
            Self::Bbi => &["Period 1", "Period 2", "Period 3", "Period 4"],
            Self::Bias => &["Period 1", "Period 2", "Period 3"],
            Self::Brar | Self::Cci => &["Period"],
            Self::Dmi => &["Period", "ADX Period"],
            Self::Cr => &[
                "Period",
                "MA1 Period",
                "MA2 Period",
                "MA3 Period",
                "MA4 Period",
            ],
            Self::Psy | Self::Trix | Self::Vr | Self::Mtm | Self::Roc | Self::Emv => {
                &["Period", "MA Period"]
            }
            Self::Obv => &["MA Period"],
            Self::Dma => &["Period 1", "Period 2", "MA Period"],
            Self::Wr => &["Period 1", "Period 2", "Period 3"],
            Self::Sar => &["Start Factor", "Acceleration Step", "Max Factor"],
            Self::Ao => &["Short Period", "Long Period"],
            Self::Pvt | Self::Avp => &[],
        }
    }

    /// 该指标的默认参数。
    pub fn default_params(self) -> IndicatorParams {
        match self {
            Self::Ma | Self::Ema => IndicatorParams::new([20.0]),
            Self::Vol => IndicatorParams::new([]),
            Self::Macd => IndicatorParams::new([12.0, 26.0, 9.0]),
            Self::Boll => IndicatorParams::new([20.0, 2.0]),
            Self::Kdj => IndicatorParams::new([9.0, 3.0, 3.0]),
            Self::Rsi => IndicatorParams::new([6.0, 12.0, 24.0]),
            Self::Sma => IndicatorParams::new([12.0, 2.0]),
            Self::Bbi => IndicatorParams::new([3.0, 6.0, 12.0, 24.0]),
            Self::Bias => IndicatorParams::new([6.0, 12.0, 24.0]),
            Self::Brar => IndicatorParams::new([26.0]),
            Self::Cci => IndicatorParams::new([20.0]),
            Self::Dmi => IndicatorParams::new([14.0, 6.0]),
            Self::Cr => IndicatorParams::new([26.0, 10.0, 20.0, 40.0, 60.0]),
            Self::Psy => IndicatorParams::new([12.0, 6.0]),
            Self::Dma => IndicatorParams::new([10.0, 50.0, 10.0]),
            Self::Trix => IndicatorParams::new([12.0, 9.0]),
            Self::Obv => IndicatorParams::new([30.0]),
            Self::Vr => IndicatorParams::new([26.0, 6.0]),
            Self::Wr => IndicatorParams::new([6.0, 10.0, 14.0]),
            Self::Mtm => IndicatorParams::new([12.0, 6.0]),
            Self::Sar => IndicatorParams::new([2.0, 2.0, 20.0]),
            Self::Ao => IndicatorParams::new([5.0, 34.0]),
            Self::Roc => IndicatorParams::new([12.0, 6.0]),
            Self::Pvt => IndicatorParams::new([]),
            Self::Emv => IndicatorParams::new([14.0, 9.0]),
            Self::Avp => IndicatorParams::new([]),
        }
    }
}

/// 有序的 f64 参数数组（最多前 4 个内联存放；超过 4 个也能保存）。
#[derive(Clone, Debug, PartialEq)]
pub struct IndicatorParams(SmallVec<[f64; 4]>);

impl IndicatorParams {
    /// 由可迭代的 f64 构造参数数组，不做校验。
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self(values.into_iter().collect())
    }

    /// 参数切片（按指标参数顺序）。
    pub fn as_slice(&self) -> &[f64] {
        &self.0
    }

    /// 参数个数。
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// 是否没有参数（VOL）。
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Default for IndicatorParams {
    fn default() -> Self {
        Self(SmallVec::new())
    }
}

// f64 没有 Eq/Hash；参数在校验后是有限数，因此这里以位模式实现一致的 Hash，
// 并把 +0.0 / -0.0 归一为相同哈希（PartialEq 认为二者相等）。
impl Eq for IndicatorParams {}

impl Hash for IndicatorParams {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_usize(self.0.len());
        for value in &self.0 {
            let normalized = if *value == 0.0 { 0.0 } else { *value };
            state.write_u64(normalized.to_bits());
        }
    }
}

/// 指标键：指标种类 + 参数数值数组。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IndicatorKey {
    /// 指标种类。
    pub kind: IndicatorKind,
    /// 参数数组（顺序见 `IndicatorKind::param_labels`）。
    pub params: IndicatorParams,
}

/// 构造一个不校验的指标键（可用 `validate` 检查参数合法性）。
impl IndicatorKey {
    /// 用给定种类与参数构造键；不校验，调用方随后应 `validate()`。
    pub fn new(kind: IndicatorKind, params: impl IntoIterator<Item = f64>) -> Self {
        Self {
            kind,
            params: IndicatorParams::new(params),
        }
    }

    /// 该指标的默认参数键。
    pub fn default_for(kind: IndicatorKind) -> Self {
        Self {
            kind,
            params: kind.default_params(),
        }
    }

    /// `MA(period)` 键（参数不预先校验）。
    pub fn ma(period: u32) -> Self {
        Self::new(IndicatorKind::Ma, [period as f64])
    }

    /// `EMA(period)` 键（参数不预先校验）。
    pub fn ema(period: u32) -> Self {
        Self::new(IndicatorKind::Ema, [period as f64])
    }

    /// 无参数 `VOL` 键。
    pub fn vol() -> Self {
        Self::new(IndicatorKind::Vol, [])
    }

    /// `MACD(fast, slow, signal)` 键（参数不预先校验）。
    pub fn macd(fast: u32, slow: u32, signal: u32) -> Self {
        Self::new(
            IndicatorKind::Macd,
            [fast as f64, slow as f64, signal as f64],
        )
    }

    /// `BOLL(period, k)` 键（参数不预先校验）。
    pub fn boll(period: u32, k: f64) -> Self {
        Self::new(IndicatorKind::Boll, [period as f64, k])
    }

    /// `KDJ(n, k_smooth, d_smooth)` 键（参数不预先校验）。
    pub fn kdj(n: u32, k_smooth: u32, d_smooth: u32) -> Self {
        Self::new(
            IndicatorKind::Kdj,
            [n as f64, k_smooth as f64, d_smooth as f64],
        )
    }

    /// `RSI(periods)` 键；参数必须恰为 3 个（否则 `validate` 返回 `WrongCount`）。
    pub fn rsi(periods: &[u32]) -> Self {
        Self::new(
            IndicatorKind::Rsi,
            periods.iter().map(|period| *period as f64),
        )
    }

    /// `SMA(period, weight)` 键（参数不预先校验）。
    pub fn sma(period: u32, weight: u32) -> Self {
        Self::new(IndicatorKind::Sma, [period as f64, weight as f64])
    }

    /// `BBI(p1, p2, p3, p4)` 键（参数不预先校验）。
    pub fn bbi(p1: u32, p2: u32, p3: u32, p4: u32) -> Self {
        Self::new(
            IndicatorKind::Bbi,
            [p1 as f64, p2 as f64, p3 as f64, p4 as f64],
        )
    }

    /// `BIAS(periods)` 键（参数不预先校验）。
    pub fn bias(periods: &[u32; 3]) -> Self {
        Self::new(
            IndicatorKind::Bias,
            periods.iter().map(|period| *period as f64),
        )
    }

    /// `BRAR(period)` 键（参数不预先校验）。
    pub fn brar(period: u32) -> Self {
        Self::new(IndicatorKind::Brar, [period as f64])
    }

    /// `CCI(period)` 键（参数不预先校验）。
    pub fn cci(period: u32) -> Self {
        Self::new(IndicatorKind::Cci, [period as f64])
    }

    /// `DMI(period, adx_period)` 键（参数不预先校验）。
    pub fn dmi(period: u32, adx_period: u32) -> Self {
        Self::new(IndicatorKind::Dmi, [period as f64, adx_period as f64])
    }

    /// `CR(period, ma1, ma2, ma3, ma4)` 键（参数不预先校验）。
    pub fn cr(period: u32, ma1: u32, ma2: u32, ma3: u32, ma4: u32) -> Self {
        Self::new(
            IndicatorKind::Cr,
            [
                period as f64,
                ma1 as f64,
                ma2 as f64,
                ma3 as f64,
                ma4 as f64,
            ],
        )
    }

    /// `PSY(period, ma_period)` 键（参数不预先校验）。
    pub fn psy(period: u32, ma_period: u32) -> Self {
        Self::new(IndicatorKind::Psy, [period as f64, ma_period as f64])
    }

    /// `DMA(n1, n2, ma_period)` 键（参数不预先校验）。
    pub fn dma(n1: u32, n2: u32, ma_period: u32) -> Self {
        Self::new(IndicatorKind::Dma, [n1 as f64, n2 as f64, ma_period as f64])
    }

    /// `TRIX(period, ma_period)` 键（参数不预先校验）。
    pub fn trix(period: u32, ma_period: u32) -> Self {
        Self::new(IndicatorKind::Trix, [period as f64, ma_period as f64])
    }

    /// `OBV(ma_period)` 键（参数不预先校验）。
    pub fn obv(ma_period: u32) -> Self {
        Self::new(IndicatorKind::Obv, [ma_period as f64])
    }

    /// `VR(period, ma_period)` 键（参数不预先校验）。
    pub fn vr(period: u32, ma_period: u32) -> Self {
        Self::new(IndicatorKind::Vr, [period as f64, ma_period as f64])
    }

    /// `WR(periods)` 键（参数不预先校验）。
    pub fn wr(periods: &[u32; 3]) -> Self {
        Self::new(
            IndicatorKind::Wr,
            periods.iter().map(|period| *period as f64),
        )
    }

    /// `MTM(period, ma_period)` 键（参数不预先校验）。
    pub fn mtm(period: u32, ma_period: u32) -> Self {
        Self::new(IndicatorKind::Mtm, [period as f64, ma_period as f64])
    }

    /// `SAR(start_af, step_af, max_af)` 键；三个参数为百分比数值（参数不预先校验）。
    pub fn sar(start_af: f64, step_af: f64, max_af: f64) -> Self {
        Self::new(IndicatorKind::Sar, [start_af, step_af, max_af])
    }

    /// `AO(short, long)` 键（参数不预先校验）。
    pub fn ao(short: u32, long: u32) -> Self {
        Self::new(IndicatorKind::Ao, [short as f64, long as f64])
    }

    /// `ROC(period, ma_period)` 键（参数不预先校验）。
    pub fn roc(period: u32, ma_period: u32) -> Self {
        Self::new(IndicatorKind::Roc, [period as f64, ma_period as f64])
    }

    /// 无参数 `PVT` 键。
    pub fn pvt() -> Self {
        Self::new(IndicatorKind::Pvt, [])
    }

    /// `EMV(period, ma_period)` 键（参数不预先校验）。
    pub fn emv(period: u32, ma_period: u32) -> Self {
        Self::new(IndicatorKind::Emv, [period as f64, ma_period as f64])
    }

    /// 无参数 `AVP` 键。
    pub fn avp() -> Self {
        Self::new(IndicatorKind::Avp, [])
    }

    /// 校验参数个数、有限性、整数位与范围以及 MACD 的 `fast < slow` 关系。
    ///
    /// 规则：MA/EMA 的 period 为整数 1..=1000；VOL 无参数；MACD 三个参数均为整数
    /// 1..=1000 且 fast < slow；BOLL 的 period 为整数 2..=1000，k 为有限小数
    /// 0.1..=10.0；KDJ 与 RSI 的三个参数均为整数 1..=1000。
    ///
    /// 新增指标除 PVT/AVP 无参数外，周期类参数均为整数 1..=1000；SMA 的权重不超过
    /// 周期，AO 的短周期小于长周期；SAR 的三个百分比参数为有限小数
    /// 0.01..=100.0 且起始因子不超过上限。
    pub fn validate(&self) -> Result<(), IndicatorParamError> {
        let expected = self.kind.param_count();
        let values = self.params.as_slice();
        if values.len() != expected {
            return Err(IndicatorParamError::WrongCount {
                expected,
                got: values.len(),
            });
        }
        if values.iter().any(|value| !value.is_finite()) {
            return Err(IndicatorParamError::NonFinite);
        }

        fn ensure_integer(value: f64, index: usize) -> Result<(), IndicatorParamError> {
            if value.fract() != 0.0 {
                return Err(IndicatorParamError::NotInteger { index });
            }
            Ok(())
        }

        fn ensure_range(
            value: f64,
            index: usize,
            min: f64,
            max: f64,
        ) -> Result<(), IndicatorParamError> {
            if value < min || value > max {
                return Err(IndicatorParamError::OutOfRange { index });
            }
            Ok(())
        }

        fn ensure_integer_range(
            value: f64,
            index: usize,
            min: f64,
            max: f64,
        ) -> Result<(), IndicatorParamError> {
            ensure_integer(value, index)?;
            ensure_range(value, index, min, max)
        }

        fn ensure_periods(values: &[f64]) -> Result<(), IndicatorParamError> {
            for (index, value) in values.iter().enumerate() {
                ensure_integer_range(*value, index, 1.0, 1000.0)?;
            }
            Ok(())
        }

        match self.kind {
            IndicatorKind::Ma | IndicatorKind::Ema => {
                ensure_integer(values[0], 0)?;
                ensure_range(values[0], 0, 1.0, 1000.0)?;
            }
            IndicatorKind::Vol => {}
            IndicatorKind::Macd => {
                for (index, value) in values.iter().enumerate() {
                    ensure_integer(*value, index)?;
                    ensure_range(*value, index, 1.0, 1000.0)?;
                }
                if values[0] >= values[1] {
                    return Err(IndicatorParamError::InvalidRelation(
                        "MACD fast must be less than slow",
                    ));
                }
            }
            IndicatorKind::Boll => {
                ensure_integer(values[0], 0)?;
                ensure_range(values[0], 0, 2.0, 1000.0)?;
                ensure_range(values[1], 1, 0.1, 10.0)?;
            }
            IndicatorKind::Kdj | IndicatorKind::Rsi => {
                for (index, value) in values.iter().enumerate() {
                    ensure_integer(*value, index)?;
                    ensure_range(*value, index, 1.0, 1000.0)?;
                }
            }
            IndicatorKind::Sma => {
                ensure_periods(values)?;
                if values[1] > values[0] {
                    return Err(IndicatorParamError::InvalidRelation(
                        "SMA weight must not exceed period",
                    ));
                }
            }
            IndicatorKind::Ao => {
                ensure_periods(values)?;
                if values[0] >= values[1] {
                    return Err(IndicatorParamError::InvalidRelation(
                        "AO short period must be less than long period",
                    ));
                }
            }
            IndicatorKind::Sar => {
                for (index, value) in values.iter().enumerate() {
                    ensure_range(*value, index, 0.01, 100.0)?;
                }
                if values[0] > values[2] {
                    return Err(IndicatorParamError::InvalidRelation(
                        "SAR start factor must not exceed max factor",
                    ));
                }
            }
            IndicatorKind::Pvt | IndicatorKind::Avp => {}
            IndicatorKind::Bbi
            | IndicatorKind::Bias
            | IndicatorKind::Brar
            | IndicatorKind::Cci
            | IndicatorKind::Dmi
            | IndicatorKind::Cr
            | IndicatorKind::Psy
            | IndicatorKind::Dma
            | IndicatorKind::Trix
            | IndicatorKind::Obv
            | IndicatorKind::Vr
            | IndicatorKind::Wr
            | IndicatorKind::Mtm
            | IndicatorKind::Roc
            | IndicatorKind::Emv => ensure_periods(values)?,
        }
        Ok(())
    }

    /// 显示名：`MA(20)` / `EMA(20)` / `VOL` / `MACD(12,26,9)` /
    /// `BOLL(20,2)` / `KDJ(9,3,3)` / `RSI(6,12,24)` / `SMA(12,2)` 等；
    /// 无参数指标 `VOL`、`PVT` 与 `AVP` 只显示名称。
    ///
    /// 整数参数不带 `.0`，非整数用 f64 最短表示。
    pub fn display_name(&self) -> String {
        if matches!(
            self.kind,
            IndicatorKind::Vol | IndicatorKind::Pvt | IndicatorKind::Avp
        ) {
            return self.kind.name().to_owned();
        }
        let args = self
            .params
            .as_slice()
            .iter()
            .map(|value| format_param_value(*value))
            .collect::<Vec<_>>()
            .join(",");
        format!("{}({args})", self.kind.name())
    }
}

/// 参数值的最短文本表示：整数不带 `.0`（f64 Display 即最短表示），-0 归一为 0。
pub(crate) fn format_param_value(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        value.to_string()
    }
}

/// `IndicatorKey::validate` 的失败原因。
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum IndicatorParamError {
    /// 参数个数不符：期望 `expected` 个，实际 `got` 个。
    #[error("expected {expected} parameters, got {got}")]
    WrongCount {
        /// 该指标期望的参数个数。
        expected: usize,
        /// 实际提供的参数个数。
        got: usize,
    },
    /// 某个参数不是有限数（NaN/无穷）。
    #[error("indicator parameter is not finite")]
    NonFinite,
    /// 指定下标的参数必须是整数。
    #[error("indicator parameter at index {index} must be an integer")]
    NotInteger {
        /// 要求整数的参数下标（0 基）。
        index: usize,
    },
    /// 指定下标的参数越出允许范围。
    #[error("indicator parameter at index {index} is out of range")]
    OutOfRange {
        /// 越界的参数下标（0 基）。
        index: usize,
    },
    /// 参数之间的关系不满足（例如 MACD 的 fast < slow）。
    #[error("invalid indicator parameter relation: {0}")]
    InvalidRelation(&'static str),
}

impl IndicatorParamError {
    /// 按界面语言返回错误文案；英文直接沿用既有 `Display`。
    pub fn localized_message(&self, locale: Locale) -> String {
        if locale == Locale::EnUs {
            return self.to_string();
        }
        match self {
            Self::WrongCount { expected, got } => {
                format!("参数个数不符：期望 {expected} 个，实际 {got} 个")
            }
            Self::NonFinite => "指标参数不是有限数".to_owned(),
            Self::NotInteger { index } => format!("指标参数下标 {index} 必须是整数"),
            Self::OutOfRange { index } => format!("指标参数下标 {index} 超出允许范围"),
            Self::InvalidRelation(relation) => match *relation {
                "MACD fast must be less than slow" => "MACD 快线周期必须小于慢线周期".to_owned(),
                "SMA weight must not exceed period" => "SMA 权重不能超过周期".to_owned(),
                "AO short period must be less than long period" => {
                    "AO 短周期必须小于长周期".to_owned()
                }
                "SAR start factor must not exceed max factor" => {
                    "SAR 起始加速因子不能超过加速上限".to_owned()
                }
                other => format!("指标参数关系无效：{other}"),
            },
        }
    }
}
