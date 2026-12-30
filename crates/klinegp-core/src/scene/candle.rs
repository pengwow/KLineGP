//! 蜡烛图场景 builder：四档 LOD 与 Column 像素列聚合。

use std::collections::BTreeMap;

use smallvec::SmallVec;

use super::builder::SceneBuilder;
use super::chart_style::ChartStyle;
use super::layer::{ClipId, Layer};
use super::lod::{LodLevel, decide_lod};
use super::prim::Prim;
use crate::data::{BAR_BLOCK_SIZE, Bar, BarBlock, Series};
use crate::geometry::{Point, Rect};
use crate::scale::{PriceMapper, PriceScale, Viewport, index_to_x, visible_range};
use crate::theme::{Color, Theme};

/// 一次 `build_candles` 调用的统计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildStats {
    /// 按 `vp.bar_width` 选择的 LOD。
    pub lod: LodLevel,
    /// `visible_range` 返回的 bar 数（含 overscan）。
    pub visible_bars: usize,
    /// 本次实际追加的图元数量（含 overscan 中被裁剪可见的图元）。
    pub emitted: usize,
    /// 因价格映射 y（面积还含横坐标）非有限而跳过的 bar 数。
    pub skipped_non_finite: usize,
}

/// 面积形态的收盘折线宽度（逻辑 px）。
pub const AREA_LINE_WIDTH: f64 = 2.0;
/// 面积形态孤立单点的圆角半径（逻辑 px），直径为其两倍。
pub const AREA_POINT_RADIUS: f64 = 1.5;
/// 面积填充相对折线颜色的 alpha；以主题调色板首色为基准，不引入渐变色。
pub const AREA_FILL_ALPHA: u8 = 0x40;

/// Column 模式下一个非空像素列的聚合结果（不保存完整 bar）。
#[derive(Clone, Copy)]
struct Bucket {
    min_low: f64,
    max_high: f64,
    first_open: f64,
    last_close: f64,
    count: usize,
}

impl Bucket {
    fn new(bar: &Bar) -> Self {
        Self {
            min_low: bar.low,
            max_high: bar.high,
            first_open: bar.open,
            last_close: bar.close,
            count: 1,
        }
    }

    fn add(&mut self, bar: &Bar) {
        if bar.low < self.min_low {
            self.min_low = bar.low;
        }
        if bar.high > self.max_high {
            self.max_high = bar.high;
        }
        self.last_close = bar.close;
        self.count += 1;
    }

    fn from_block(block: &BarBlock) -> Self {
        Self {
            min_low: block.min_low,
            max_high: block.max_high,
            first_open: block.first_open,
            last_close: block.last_close,
            count: block.count,
        }
    }

    fn add_block(&mut self, block: &BarBlock) {
        self.min_low = self.min_low.min(block.min_low);
        self.max_high = self.max_high.max(block.max_high);
        self.last_close = block.last_close;
        self.count += block.count;
    }
}

/// Dense 像素列桶的容量上限：常规窗口（含 Retina 8K 逻辑宽）远小于该值；
/// 极端超宽 plot 回退到稀疏 BTreeMap，避免为少量可见 bar 分配巨大数组。
const COLUMN_DENSE_LIMIT: usize = 65_536;

/// Column 模式的像素列聚合容器。可见 bar 数通常 ≥ 像素列数，用按列下标的
/// Vec<Option<Bucket>> 替代每 bar 一次 BTreeMap 查找，保持“按列升序输出”的语义。
enum ColumnBuckets {
    Dense(Vec<Option<Bucket>>),
    Sparse(BTreeMap<usize, Bucket>),
}

impl ColumnBuckets {
    fn new(cols: usize, visible_bars: usize) -> Self {
        if cols <= COLUMN_DENSE_LIMIT && cols <= visible_bars.saturating_mul(8).max(64) {
            Self::Dense(vec![None; cols])
        } else {
            Self::Sparse(BTreeMap::new())
        }
    }

    fn add(&mut self, col: usize, bar: &Bar) {
        match self {
            Self::Dense(slots) => {
                if let Some(slot) = slots.get_mut(col) {
                    match slot {
                        Some(bucket) => bucket.add(bar),
                        None => *slot = Some(Bucket::new(bar)),
                    }
                }
            }
            Self::Sparse(buckets) => {
                buckets
                    .entry(col)
                    .and_modify(|bucket| bucket.add(bar))
                    .or_insert_with(|| Bucket::new(bar));
            }
        }
    }

    fn add_block(&mut self, col: usize, block: &BarBlock) {
        match self {
            Self::Dense(slots) => {
                if let Some(slot) = slots.get_mut(col) {
                    match slot {
                        Some(bucket) => bucket.add_block(block),
                        None => *slot = Some(Bucket::from_block(block)),
                    }
                }
            }
            Self::Sparse(buckets) => {
                buckets
                    .entry(col)
                    .and_modify(|bucket| bucket.add_block(block))
                    .or_insert_with(|| Bucket::from_block(block));
            }
        }
    }

    /// 转为按列下标升序的 `(col, bucket)` 序列；所有输出都走这一条稳定路径。
    fn into_sorted(self) -> Vec<(usize, Bucket)> {
        match self {
            Self::Dense(slots) => slots
                .into_iter()
                .enumerate()
                .filter_map(|(col, bucket)| bucket.map(|bucket| (col, bucket)))
                .collect(),
            Self::Sparse(buckets) => buckets.into_iter().collect(),
        }
    }
}

/// 若一个完整 64-bar 块的**全部** bar 都落在同一像素列且 x 在 plot 内，返回该列；
/// 否则返回 None（调用者回退逐 bar，覆盖跨列、plot 外与边界舍入）。
fn whole_block_column(
    viewport: &Viewport,
    plot: Rect,
    cols: usize,
    block_start: usize,
) -> Option<usize> {
    let first_x = index_to_x(viewport, block_start as f64, plot);
    let last_x = index_to_x(viewport, (block_start + BAR_BLOCK_SIZE - 1) as f64, plot);
    if !first_x.is_finite() || !last_x.is_finite() {
        return None;
    }
    if first_x < plot.left() || last_x >= plot.right() {
        return None;
    }
    let first_col = (first_x - plot.left()).floor();
    let last_col = (last_x - plot.left()).floor();
    if !first_col.is_finite() || first_col != last_col || first_col < 0.0 {
        return None;
    }
    let col = first_col as usize;
    (col < cols).then_some(col)
}

/// 柱体颜色：收盘 >= 开盘用 `theme.up`（平盘归 up），否则用 `theme.down`。
fn direction_color(bar: &Bar, theme: &Theme) -> Color {
    if bar.close >= bar.open {
        theme.up
    } else {
        theme.down
    }
}

/// 按形态追加一根 Full LOD 的空心/OHLC 蜡烛；调用方负责已通过有限性检查。
#[expect(clippy::too_many_arguments)]
fn push_full_styled_candle(
    builder: &mut SceneBuilder,
    clip: ClipId,
    bar: &Bar,
    theme: &Theme,
    style: ChartStyle,
    x: f64,
    y_high: f64,
    y_low: f64,
    y_open: f64,
    y_close: f64,
    body_w: f64,
    stats: &mut BuildStats,
) {
    let color = direction_color(bar, theme);
    if style == ChartStyle::Ohlc {
        let tick = (body_w / 2.0).max(1.0);
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Line {
                from: Point { x, y: y_high },
                to: Point { x, y: y_low },
                width: 1.0,
                color,
                dash: None,
            },
        );
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Line {
                from: Point {
                    x: x - tick,
                    y: y_open,
                },
                to: Point { x, y: y_open },
                width: 1.0,
                color,
                dash: None,
            },
        );
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Line {
                from: Point { x, y: y_close },
                to: Point {
                    x: x + tick,
                    y: y_close,
                },
                width: 1.0,
                color,
                dash: None,
            },
        );
        stats.emitted += 3;
        return;
    }
    let hollow = match style {
        ChartStyle::CandleStroke => true,
        ChartStyle::CandleUpStroke => bar.close > bar.open,
        ChartStyle::CandleDownStroke => bar.close < bar.open,
        _ => false,
    };
    let mut top = y_open.min(y_close);
    let mut bottom = y_open.max(y_close);
    if bottom - top < 1.0 {
        let mid = (top + bottom) / 2.0;
        top = mid - 0.5;
        bottom = mid + 0.5;
    }
    if !hollow {
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Quad {
                rect: Rect::new(x - body_w / 2.0, top, body_w, bottom - top),
                color,
                corner_radius: 0.0,
            },
        );
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Line {
                from: Point { x, y: y_high },
                to: Point { x, y: y_low },
                width: 1.0,
                color,
                dash: None,
            },
        );
        stats.emitted += 2;
        return;
    }
    // 空心实体不填色：影线只在实体上方/下方出现，避免贯穿空心内部。
    let mut push_line = |from: Point, to: Point| {
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Line {
                from,
                to,
                width: 1.0,
                color,
                dash: None,
            },
        );
        stats.emitted += 1;
    };
    if y_high < top {
        push_line(Point { x, y: y_high }, Point { x, y: top });
    }
    if y_low > bottom {
        push_line(Point { x, y: bottom }, Point { x, y: y_low });
    }
    let left = x - body_w / 2.0;
    let right = x + body_w / 2.0;
    push_line(Point { x: left, y: top }, Point { x: right, y: top });
    push_line(
        Point { x: left, y: bottom },
        Point {
            x: right,
            y: bottom,
        },
    );
    push_line(Point { x: left, y: top }, Point { x: left, y: bottom });
    push_line(
        Point { x: right, y: top },
        Point {
            x: right,
            y: bottom,
        },
    );
}

/// 结束一个面积连续段：至少两点时先画闭合填充（透明描边）再画开放收盘线；
/// 单点段画一个小圆点。`points` 在返回时清空。
fn flush_area_segment(
    builder: &mut SceneBuilder,
    clip: ClipId,
    plot: Rect,
    points: &mut Vec<Point>,
    color: Color,
    stats: &mut BuildStats,
) {
    if points.is_empty() {
        return;
    }
    if points.len() == 1 {
        let point = points[0];
        let radius = AREA_POINT_RADIUS;
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Quad {
                rect: Rect::new(
                    point.x - radius,
                    point.y - radius,
                    radius * 2.0,
                    radius * 2.0,
                ),
                color,
                corner_radius: radius,
            },
        );
        stats.emitted += 1;
        points.clear();
        return;
    }
    let first_x = points[0].x;
    let last_x = points[points.len() - 1].x;
    let mut polygon = Vec::with_capacity(points.len() + 2);
    polygon.push(Point {
        x: first_x,
        y: plot.bottom(),
    });
    polygon.extend(points.iter().copied());
    polygon.push(Point {
        x: last_x,
        y: plot.bottom(),
    });
    builder.push(
        Layer::Series,
        Some(clip),
        Prim::Polyline {
            points: polygon.into_iter().collect::<SmallVec<[Point; 8]>>(),
            width: 1.0,
            color: Color { a: 0, ..color },
            closed: true,
            fill: Some(Color {
                a: AREA_FILL_ALPHA,
                ..color
            }),
        },
    );
    stats.emitted += 1;
    builder.push(
        Layer::Series,
        Some(clip),
        Prim::Polyline {
            points: std::mem::take(points)
                .into_iter()
                .collect::<SmallVec<[Point; 8]>>(),
            width: AREA_LINE_WIDTH,
            color,
            closed: false,
            fill: None,
        },
    );
    stats.emitted += 1;
}

/// 向 `builder` 的 `Layer::Series` 追加一个 pane 的默认实体蜡烛图元。
///
/// 等价于 [`build_candles_with_style`] 传入 [`ChartStyle::CandleSolid`]，输出与 P1–P21
/// 的默认蜡烛完全一致。参数与 LOD 规则见带样式入口。
pub fn build_candles(
    builder: &mut SceneBuilder,
    series: &Series,
    vp: &Viewport,
    price: &PriceScale,
    plot: Rect,
    theme: &Theme,
) -> BuildStats {
    build_candles_with_style(
        builder,
        series,
        vp,
        price,
        plot,
        theme,
        ChartStyle::CandleSolid,
    )
}

/// 按显式 [`ChartStyle`] 向 `Layer::Series` 追加一个 pane 的主图序列，返回本次统计。
///
/// `plot` 为 scene-local 逻辑 px 的绘图区；`vp.bar_width` 单位为逻辑 px / bar；`price`
/// 提供价格到 y 的换算。若 `plot` 非法或 `bar_width` 非有限/<=0，仅返回 lod 非零的
/// 全 0 统计且不追加图元（也不登记裁剪矩形）。否则先登记 `builder.clip(plot)`，按
/// `vp.bar_width` 自行选择 LOD 并只遍历 `visible_range` 内的 bar。
///
/// `CandleSolid` 的 Full/Thin 路径与旧入口逐图元一致；其余蜡烛形态只在 Full 绘制，
/// Thin 回退为旧的 1px 实体与影线；面积在 Full/Thin 绘制，Line/Column 时全部形态
/// 回退为旧的竖线/像素列聚合。`emitted` 是本调用实际 push 的图元数（面积每个连续段
/// 通常为填充+折线两条，孤立单点为一条圆点）。
pub fn build_candles_with_style(
    builder: &mut SceneBuilder,
    series: &Series,
    vp: &Viewport,
    price: &PriceScale,
    plot: Rect,
    theme: &Theme,
    style: ChartStyle,
) -> BuildStats {
    let lod = decide_lod(vp.bar_width);
    let mut stats = BuildStats {
        lod,
        visible_bars: 0,
        emitted: 0,
        skipped_non_finite: 0,
    };
    if !plot.is_valid() || !vp.bar_width.is_finite() || vp.bar_width <= 0.0 {
        return stats;
    }
    let clip = builder.clip(plot);
    let range = visible_range(vp, plot, series.len());
    stats.visible_bars = range.len();
    let mapper = PriceMapper::new(price, plot);
    let y_of = |value| mapper.as_ref().map_or(f64::NAN, |mapper| mapper.y(value));

    match lod {
        LodLevel::Full | LodLevel::Thin => {
            if style == ChartStyle::Area {
                // 收盘折线：只要求 close 可映射；不可映射位置断开连续段，
                // 孤立单点仍由 flush_area_segment 画成小圆点。
                let color = theme.series_palette[0];
                let mut points = Vec::new();
                for i in range {
                    let Some(bar) = series.get(i) else {
                        continue;
                    };
                    let x = index_to_x(vp, i as f64, plot);
                    let y_close = y_of(bar.close);
                    if !x.is_finite() || !y_close.is_finite() {
                        stats.skipped_non_finite += 1;
                        flush_area_segment(builder, clip, plot, &mut points, color, &mut stats);
                        continue;
                    }
                    points.push(Point { x, y: y_close });
                }
                flush_area_segment(builder, clip, plot, &mut points, color, &mut stats);
            } else {
                let body_w = if lod == LodLevel::Thin {
                    1.0
                } else {
                    (vp.bar_width * 0.7).max(1.0)
                };
                for i in range {
                    let Some(bar) = series.get(i) else {
                        continue;
                    };
                    let x = index_to_x(vp, i as f64, plot);
                    let y_high = y_of(bar.high);
                    let y_low = y_of(bar.low);
                    if !y_high.is_finite() || !y_low.is_finite() {
                        stats.skipped_non_finite += 1;
                        continue;
                    }
                    let y_open = y_of(bar.open);
                    let y_close = y_of(bar.close);
                    if !y_open.is_finite() || !y_close.is_finite() {
                        stats.skipped_non_finite += 1;
                        continue;
                    }
                    if lod == LodLevel::Full && style != ChartStyle::CandleSolid {
                        push_full_styled_candle(
                            builder, clip, &bar, theme, style, x, y_high, y_low, y_open, y_close,
                            body_w, &mut stats,
                        );
                        continue;
                    }
                    let color = direction_color(&bar, theme);
                    let mut top = y_open.min(y_close);
                    let mut bottom = y_open.max(y_close);
                    if bottom - top < 1.0 {
                        let mid = (top + bottom) / 2.0;
                        top = mid - 0.5;
                        bottom = mid + 0.5;
                    }
                    // 先 push body Quad，再 push wick Line（finish 后同层 Quad 在前）。
                    builder.push(
                        Layer::Series,
                        Some(clip),
                        Prim::Quad {
                            rect: Rect::new(x - body_w / 2.0, top, body_w, bottom - top),
                            color,
                            corner_radius: 0.0,
                        },
                    );
                    builder.push(
                        Layer::Series,
                        Some(clip),
                        Prim::Line {
                            from: Point { x, y: y_high },
                            to: Point { x, y: y_low },
                            width: 1.0,
                            color,
                            dash: None,
                        },
                    );
                    stats.emitted += 2;
                }
            }
        }
        LodLevel::Line => {
            for i in range {
                let Some(bar) = series.get(i) else {
                    continue;
                };
                let x = index_to_x(vp, i as f64, plot);
                let y_high = y_of(bar.high);
                let y_low = y_of(bar.low);
                if !y_high.is_finite() || !y_low.is_finite() {
                    stats.skipped_non_finite += 1;
                    continue;
                }
                builder.push(
                    Layer::Series,
                    Some(clip),
                    Prim::Line {
                        from: Point { x, y: y_high },
                        to: Point { x, y: y_low },
                        width: 1.0,
                        color: direction_color(&bar, theme),
                        dash: None,
                    },
                );
                stats.emitted += 1;
            }
        }
        LodLevel::Column => {
            let cols = plot.width.ceil().max(0.0) as usize;
            if cols == 0 {
                return stats;
            }
            let mut buckets = ColumnBuckets::new(cols, range.len());
            let closed_len = series.len_closed();
            let blocks = series.bar_blocks();
            let closed_bars = series.closed();
            let forming = series.forming();
            let block_limit = range.end.min(closed_len);
            let mut i = range.start;
            while i < range.end {
                let block_index = i / BAR_BLOCK_SIZE;
                let block_start = block_index * BAR_BLOCK_SIZE;
                let block_end = block_start + BAR_BLOCK_SIZE;
                // 只有从块边界开始、完整覆盖在 range/closed 内、极值可绘且整块落在同一
                // 像素列的块才使用摘要；其余情形逐 bar 回退，保持 skipped/颜色/边界语义。
                if i == block_start
                    && block_end <= block_limit
                    && let Some(block) = blocks.get(block_index)
                    && y_of(block.min_low).is_finite()
                    && y_of(block.max_high).is_finite()
                    && let Some(col) = whole_block_column(vp, plot, cols, block_start)
                {
                    buckets.add_block(col, block);
                    i = block_end;
                    continue;
                }
                let Some(bar) = closed_bars
                    .get(i)
                    .or_else(|| (i == closed_len).then_some(forming).flatten())
                else {
                    i += 1;
                    continue;
                };
                // 规格步骤 4：先按 price_to_y 检查该 bar 的 high/low 是否可绘。
                let y_high = y_of(bar.high);
                let y_low = y_of(bar.low);
                if !y_high.is_finite() || !y_low.is_finite() {
                    stats.skipped_non_finite += 1;
                    i += 1;
                    continue;
                }
                let x = index_to_x(vp, i as f64, plot);
                if x < plot.left() || x >= plot.right() {
                    i += 1;
                    continue;
                }
                let col = ((x - plot.left()).floor() as usize).min(cols - 1);
                buckets.add(col, bar);
                i += 1;
            }
            // 输出始终按 col 升序（Dense/Sparse 两条路径统一为 Vec）。
            for (col, bucket) in buckets.into_sorted() {
                let x_col = plot.left() + col as f64 + 0.5;
                let y_hi = y_of(bucket.max_high);
                let y_lo = y_of(bucket.min_low);
                if !y_hi.is_finite() || !y_lo.is_finite() {
                    // 防御：预筛后桶内极值理论上有限；仍按该桶 bar 数计入跳过。
                    stats.skipped_non_finite += bucket.count;
                    continue;
                }
                let color = if bucket.last_close >= bucket.first_open {
                    theme.up
                } else {
                    theme.down
                };
                builder.push(
                    Layer::Series,
                    Some(clip),
                    Prim::Line {
                        from: Point { x: x_col, y: y_hi },
                        to: Point { x: x_col, y: y_lo },
                        width: 1.0,
                        color,
                        dash: None,
                    },
                );
                stats.emitted += 1;
            }
        }
    }
    stats
}
