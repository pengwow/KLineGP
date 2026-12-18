//! 指标类型、参数键与参数校验（价格/量为原始数值单位，下标为 0 基 bar 下标）。

use std::hash::{Hash, Hasher};

use smallvec::SmallVec;
use thiserror::Error;

/// 内置指标种类；分别对应 MA、EMA、VOL、MACD、BOLL、KDJ、RSI。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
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
}

impl IndicatorKind {
    /// 全部内置指标，顺序为 MA、EMA、VOL、MACD、BOLL、KDJ、RSI。
    pub const ALL: [IndicatorKind; 7] = [
        Self::Ma,
        Self::Ema,
        Self::Vol,
        Self::Macd,
        Self::Boll,
        Self::Kdj,
        Self::Rsi,
    ];

    /// 指标显示名：`MA` / `EMA` / `VOL` / `MACD` / `BOLL` / `KDJ` / `RSI`。
    pub fn name(self) -> &'static str {
        match self {
            Self::Ma => "MA",
            Self::Ema => "EMA",
            Self::Vol => "VOL",
            Self::Macd => "MACD",
            Self::Boll => "BOLL",
            Self::Kdj => "KDJ",
            Self::Rsi => "RSI",
        }
    }

    /// 参数个数：MA/EMA=1，VOL=0，MACD=3，BOLL=2，KDJ=3，RSI=3。
    pub fn param_count(self) -> usize {
        match self {
            Self::Ma | Self::Ema => 1,
            Self::Vol => 0,
            Self::Macd | Self::Kdj | Self::Rsi => 3,
            Self::Boll => 2,
        }
    }

    /// 参数标签（与参数顺序一一对应）。
    pub fn param_labels(self) -> &'static [&'static str] {
        match self {
            Self::Ma | Self::Ema => &["周期"],
            Self::Vol => &[],
            Self::Macd => &["快线", "慢线", "信号"],
            Self::Boll => &["周期", "倍数"],
            Self::Kdj => &["周期", "K 平滑", "D 平滑"],
            Self::Rsi => &["周期1", "周期2", "周期3"],
        }
    }

    /// 该指标的默认参数：MA/EMA=20，VOL=[]，MACD=[12,26,9]，
    /// BOLL=[20,2]，KDJ=[9,3,3]，RSI=[6,12,24]。
    pub fn default_params(self) -> IndicatorParams {
        match self {
            Self::Ma | Self::Ema => IndicatorParams::new([20.0]),
            Self::Vol => IndicatorParams::new([]),
            Self::Macd => IndicatorParams::new([12.0, 26.0, 9.0]),
            Self::Boll => IndicatorParams::new([20.0, 2.0]),
            Self::Kdj => IndicatorParams::new([9.0, 3.0, 3.0]),
            Self::Rsi => IndicatorParams::new([6.0, 12.0, 24.0]),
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

    /// 校验参数个数、有限性、整数位与范围以及 MACD 的 `fast < slow` 关系。
    ///
    /// 规则：MA/EMA 的 period 为整数 1..=1000；VOL 无参数；MACD 三个参数均为整数
    /// 1..=1000 且 fast < slow；BOLL 的 period 为整数 2..=1000，k 为有限小数
    /// 0.1..=10.0；KDJ 与 RSI 的三个参数均为整数 1..=1000。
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
        }
        Ok(())
    }

    /// 显示名：`MA(20)` / `EMA(20)` / `VOL` / `MACD(12,26,9)` /
    /// `BOLL(20,2)` / `KDJ(9,3,3)` / `RSI(6,12,24)`。
    ///
    /// 整数参数不带 `.0`，非整数用 f64 最短表示。
    pub fn display_name(&self) -> String {
        if self.kind == IndicatorKind::Vol {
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
