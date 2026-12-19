//! P30 主题局部覆盖：默认恒等、逐 token 合并、不可变基主题与 serde。

use klinegp_core::{Color, Theme, ThemeOverrides};

const fn c(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

fn palette(seed: u8) -> [Color; 8] {
    std::array::from_fn(|index| {
        c(
            seed.wrapping_add(index as u8),
            seed.wrapping_add(20).wrapping_add(index as u8),
            seed.wrapping_add(40).wrapping_add(index as u8),
            255,
        )
    })
}

#[test]
fn empty_overrides_are_identity_on_dark_and_light() {
    let empty = ThemeOverrides::default();
    assert_eq!(empty, ThemeOverrides::new());
    assert!(empty.is_empty());
    for base in [Theme::dark(), Theme::light()] {
        let before = base.clone();
        let merged = empty.apply_to(&base);
        assert_eq!(merged, base);
        assert_eq!(base, before, "base theme must not be mutated");
        assert_eq!(base.with_overrides(&empty), base);
    }
    for override_value in [
        empty.with_bg(c(1, 2, 3, 4)),
        empty.with_grid(c(1, 2, 3, 4)),
        empty.with_axis_line(c(1, 2, 3, 4)),
        empty.with_axis_text(c(1, 2, 3, 4)),
        empty.with_up(c(1, 2, 3, 4)),
        empty.with_down(c(1, 2, 3, 4)),
        empty.with_volume_up(c(1, 2, 3, 4)),
        empty.with_volume_down(c(1, 2, 3, 4)),
        empty.with_crosshair(c(1, 2, 3, 4)),
        empty.with_tooltip_bg(c(1, 2, 3, 4)),
        empty.with_tooltip_text(c(1, 2, 3, 4)),
        empty.with_series_palette(palette(10)),
    ] {
        assert!(!override_value.is_empty());
    }
}

#[test]
fn each_builder_overrides_only_its_own_token() {
    let base = Theme::dark();
    let values = [
        c(1, 11, 21, 31),
        c(2, 12, 22, 32),
        c(3, 13, 23, 33),
        c(4, 14, 24, 34),
        c(5, 15, 25, 35),
        c(6, 16, 26, 36),
        c(7, 17, 27, 37),
        c(8, 18, 28, 38),
        c(9, 19, 29, 39),
        c(10, 20, 30, 40),
        c(11, 21, 31, 41),
    ];
    let custom_palette = palette(50);

    let merged = ThemeOverrides::new().with_bg(values[0]).apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            bg: values[0],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new().with_grid(values[1]).apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            grid: values[1],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new()
        .with_axis_line(values[2])
        .apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            axis_line: values[2],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new()
        .with_axis_text(values[3])
        .apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            axis_text: values[3],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new().with_up(values[4]).apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            up: values[4],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new().with_down(values[5]).apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            down: values[5],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new()
        .with_volume_up(values[6])
        .apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            volume_up: values[6],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new()
        .with_volume_down(values[7])
        .apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            volume_down: values[7],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new()
        .with_crosshair(values[8])
        .apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            crosshair: values[8],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new()
        .with_tooltip_bg(values[9])
        .apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            tooltip_bg: values[9],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new()
        .with_tooltip_text(values[10])
        .apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            tooltip_text: values[10],
            ..base.clone()
        }
    );
    let merged = ThemeOverrides::new()
        .with_series_palette(custom_palette)
        .apply_to(&base);
    assert_eq!(
        merged,
        Theme {
            series_palette: custom_palette,
            ..base.clone()
        }
    );

    // 组合覆盖：所有指定字段都写入，未指定字段仍来自基主题。
    let all = ThemeOverrides::new()
        .with_bg(values[0])
        .with_grid(values[1])
        .with_axis_line(values[2])
        .with_axis_text(values[3])
        .with_up(values[4])
        .with_down(values[5])
        .with_volume_up(values[6])
        .with_volume_down(values[7])
        .with_crosshair(values[8])
        .with_tooltip_bg(values[9])
        .with_tooltip_text(values[10])
        .with_series_palette(custom_palette);
    let expected = Theme {
        bg: values[0],
        grid: values[1],
        axis_line: values[2],
        axis_text: values[3],
        up: values[4],
        down: values[5],
        volume_up: values[6],
        volume_down: values[7],
        crosshair: values[8],
        tooltip_bg: values[9],
        tooltip_text: values[10],
        series_palette: custom_palette,
    };
    assert_eq!(all.apply_to(&base), expected);
    assert_eq!(base.with_overrides(&all), expected);
    assert_eq!(base, Theme::dark(), "original base remains unchanged");
    let copied = all;
    assert_eq!(copied, all, "ThemeOverrides is Copy");
    // 局部覆盖层叠加到另一基主题时，未覆盖字段跟随新基主题。
    let small = ThemeOverrides::new().with_bg(values[0]);
    let light = small.apply_to(&Theme::light());
    assert_eq!(light.bg, values[0]);
    assert_eq!(light.grid, Theme::light().grid);
    assert_eq!(light.axis_line, Theme::light().axis_line);
}

#[test]
fn overrides_serde_roundtrip_and_missing_fields_default_to_none() {
    let custom_palette = palette(90);
    let overrides = ThemeOverrides::new()
        .with_bg(c(1, 2, 3, 4))
        .with_tooltip_text(c(9, 8, 7, 255))
        .with_series_palette(custom_palette);
    let json = serde_json::to_string(&overrides).expect("serialize overrides");
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
    let object = value.as_object().expect("JSON object");
    assert_eq!(object.len(), 3, "None fields are skipped: {json}");
    assert!(object.contains_key("bg"));
    assert!(object.contains_key("tooltip_text"));
    assert!(object.contains_key("series_palette"));
    assert!(!object.contains_key("grid"));
    let back: ThemeOverrides = serde_json::from_str(&json).expect("deserialize overrides");
    assert_eq!(back, overrides);
    let from_empty: ThemeOverrides = serde_json::from_str("{}").expect("empty object");
    assert!(from_empty.is_empty());
    let partial: ThemeOverrides =
        serde_json::from_str(r#"{"up":{"r":7,"g":8,"b":9,"a":10}}"#).expect("partial");
    assert_eq!(partial.up, Some(c(7, 8, 9, 10)));
    assert!(partial.bg.is_none());
    assert!(!partial.is_empty());
    let merged = partial.apply_to(&Theme::dark());
    assert_eq!(merged.up, c(7, 8, 9, 10));
    assert_eq!(merged.bg, Theme::dark().bg);
}
