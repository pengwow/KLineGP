//! `BigNumberStyle` 与 `format_big_number` 大数缩写规则测试。

use klinegp_core::{BigNumberStyle, MAX_PRICE_PRECISION, format_big_number, format_decimal};

#[test]
fn international_regular_tiers() {
    assert_eq!(
        format_big_number(1234.5, 2, BigNumberStyle::International),
        "1.23K"
    );
    assert_eq!(
        format_big_number(1.234e6, 2, BigNumberStyle::International),
        "1.23M"
    );
    assert_eq!(
        format_big_number(1.23e9, 2, BigNumberStyle::International),
        "1.23B"
    );
    assert_eq!(
        format_big_number(1.5e12, 2, BigNumberStyle::International),
        "1.50T"
    );
}

#[test]
fn chinese_regular_tiers() {
    assert_eq!(
        format_big_number(12_345.0, 2, BigNumberStyle::Chinese),
        "1.23万"
    );
    assert_eq!(
        format_big_number(1.23e8, 2, BigNumberStyle::Chinese),
        "1.23亿"
    );
    assert_eq!(
        format_big_number(1.5e12, 2, BigNumberStyle::Chinese),
        "1.50万亿"
    );
}

#[test]
fn international_promotion_boundaries() {
    // 999.99 未达 1000，不进位。
    assert_eq!(
        format_big_number(999_990.0, 2, BigNumberStyle::International),
        "999.99K"
    );
    assert_eq!(
        format_big_number(999_994.0, 2, BigNumberStyle::International),
        "999.99K"
    );
    // 999.9996 四舍五入为 1000.00，按显示值升档到 M。
    assert_eq!(
        format_big_number(999_999.6, 2, BigNumberStyle::International),
        "1.00M"
    );
    // 999_999_999.6 在初始 M 档显示为 1000.00M，升档到 B。
    assert_eq!(
        format_big_number(999_999_999.6, 2, BigNumberStyle::International),
        "1.00B"
    );
    // 低于最小档直接原样输出。
    assert_eq!(
        format_big_number(999.0, 2, BigNumberStyle::International),
        "999.00"
    );
    // 临近最小档但未舍入值未达阈值时不加后缀（不因为四舍五入到 1000 就带 K）。
    assert_eq!(
        format_big_number(999.996, 2, BigNumberStyle::International),
        "1000.00"
    );
    // B → T 相邻最高边界升档。
    assert_eq!(
        format_big_number(999_999_999_999.0, 2, BigNumberStyle::International),
        "1.00T"
    );
}

#[test]
fn chinese_promotion_boundaries() {
    assert_eq!(
        format_big_number(99_990_000.0, 2, BigNumberStyle::Chinese),
        "9999.00万"
    );
    assert_eq!(
        format_big_number(99_999_900.0, 2, BigNumberStyle::Chinese),
        "9999.99万"
    );
    // 9999.9996 万四舍五入为 10000.00 万，按显示值升档到亿。
    assert_eq!(
        format_big_number(99_999_996.0, 2, BigNumberStyle::Chinese),
        "1.00亿"
    );
    assert_eq!(
        format_big_number(12_345.0, 2, BigNumberStyle::Chinese),
        "1.23万"
    );
    assert_eq!(
        format_big_number(9_999.0, 2, BigNumberStyle::Chinese),
        "9999.00"
    );
    assert_eq!(
        format_big_number(999_999_999_999.0, 2, BigNumberStyle::Chinese),
        "1.00万亿"
    );
}

#[test]
fn highest_tier_never_promotes_further() {
    assert_eq!(
        format_big_number(1.5e15, 2, BigNumberStyle::International),
        "1500.00T"
    );
    // 已在最高档“万亿”，按 1e12 缩放后不加分组直接输出 15000.00。
    assert_eq!(
        format_big_number(1.5e16, 2, BigNumberStyle::Chinese),
        "15000.00万亿"
    );
}

#[test]
fn negative_values_keep_sign_and_promote_by_abs() {
    assert_eq!(
        format_big_number(-1234.5, 2, BigNumberStyle::International),
        "-1.23K"
    );
    assert_eq!(
        format_big_number(-99_999_996.0, 2, BigNumberStyle::Chinese),
        "-1.00亿"
    );
}

#[test]
fn zero_and_negative_zero_have_no_sign_or_suffix() {
    for style in [BigNumberStyle::International, BigNumberStyle::Chinese] {
        assert_eq!(format_big_number(0.0, 2, style), "0.00");
        assert_eq!(format_big_number(-0.0, 2, style), "0.00");
        assert_eq!(format_big_number(0.0, 0, style), "0");
        assert_eq!(format_big_number(-0.0, 0, style), "0");
        // 负数舍入到零同样不保留负号，也不加后缀。
        assert_eq!(format_big_number(-0.0001, 2, style), "0.00");
    }
}

#[test]
fn non_finite_values_delegate_to_format_decimal() {
    for style in [BigNumberStyle::International, BigNumberStyle::Chinese] {
        for decimals in [0, 2, 20] {
            assert_eq!(format_big_number(f64::NAN, decimals, style), "NaN");
            assert_eq!(format_big_number(f64::INFINITY, decimals, style), "inf");
            assert_eq!(
                format_big_number(f64::NEG_INFINITY, decimals, style),
                "-inf"
            );
        }
    }
}

#[test]
fn below_min_tier_has_no_grouping_and_fixed_decimals() {
    assert_eq!(
        format_big_number(1234.0, 2, BigNumberStyle::Chinese),
        "1234.00"
    );
    assert_eq!(
        format_big_number(123_456.0, 0, BigNumberStyle::International),
        "123K"
    );
}

#[test]
fn decimals_are_clamped_to_max_price_precision() {
    let formatted = format_big_number(1234.567890123456, 20, BigNumberStyle::International);
    let expected = format!(
        "{}K",
        format_decimal(1.234567890123456, MAX_PRICE_PRECISION, false, false)
    );
    assert_eq!(formatted, expected);

    // 小数位（不含整数部分与后缀）恰好为 MAX_PRICE_PRECISION 位。
    let without_suffix = formatted.strip_suffix('K').expect("K suffix");
    let (_, fraction) = without_suffix.split_once('.').expect("fraction part");
    assert_eq!(fraction.len(), MAX_PRICE_PRECISION);
}
