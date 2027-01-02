# Theming

Theming in KLineGP is data, not global state: the host injects a `Theme` value when it creates the view, and can later replace it, toggle between the two presets or layer partial `ThemeOverrides` on top. The theme colours axes, grid lines, candles, tooltips and overlays; it is unrelated to any documentation-site theme.

## Positioning

- `Theme` is injected by the host and is not a global singleton. Two views can use different themes at the same time.
- `Theme::dark()` and `Theme::light()` are the two built-in presets. Both use red for rising / flat and green for falling.
- The theme is colour data only. It does not control chart shape, layout, data or locale.

## Theme tokens

`Theme` contains exactly twelve tokens. Every colour is a `Color { r, g, b, a }` with channels in `0..=255` and straight (non-premultiplied) alpha.

| Token | Type | Meaning |
|---|---|---|
| `bg` | `Color` | Plot background colour. |
| `grid` | `Color` | Grid line colour. |
| `axis_line` | `Color` | Axis line colour. |
| `axis_text` | `Color` | Axis label text colour. |
| `up` | `Color` | Rising and flat candle colour (red in the presets). |
| `down` | `Color` | Falling candle colour (green in the presets). |
| `volume_up` | `Color` | Rising volume bar colour. |
| `volume_down` | `Color` | Falling volume bar colour. |
| `crosshair` | `Color` | Crosshair colour. |
| `tooltip_bg` | `Color` | Tooltip background colour. |
| `tooltip_text` | `Color` | Tooltip text colour. |
| `series_palette` | `[Color; 8]` | Eight-colour palette used by indicators, overlays and markers. |

`Color` is the core colour type shared by themes, Overlay styles and marker styles. `Theme::with_overrides(&ThemeOverrides) -> Theme` returns a new theme with the override layer applied; it does not modify the base theme.

## Switching and overriding

| View method | Behaviour |
|---|---|
| `theme()` | Returns the currently effective theme: the base theme with the override layer applied. |
| `base_theme()` | Returns the base theme without overrides. |
| `theme_overrides()` | Returns the current partial override layer. |
| `set_theme(theme, cx)` | Replaces the base theme and keeps the existing overrides applied on top. It clears the text cache, invalidates the scene cache and requests a repaint without rebuilding the entity. |
| `set_theme_overrides(overrides, cx)` | Replaces the partial override layer. Returns `false` when the value is equal; otherwise it rebuilds the effective theme, clears caches and repaints. |
| `clear_theme_overrides(cx)` | Clears every override and restores the base theme; returns `false` when there is no override. |
| `toggle_theme(cx)` | Switches between the presets: dark goes to light, any other base theme goes to dark. Returns whether the theme changed. |
| `is_light_theme()` | Whether the base theme equals `Theme::light()`; overrides do not affect this check. |

`ThemeOverrides` mirrors the twelve theme tokens as `Option` fields, including `series_palette: Option<[Color; 8]>`. `ThemeOverrides::new()` creates an empty layer, `is_empty()` reports whether every field is `None`, and `apply_to(&Theme)` produces a new theme where unset tokens keep the base value. The chained `with_*` builders set individual fields; `series_palette` is replaced as a whole 8-colour array rather than patched per index.

```rust
use klinegp_core::{Color, ThemeOverrides};

let overrides = ThemeOverrides::new()
    .with_bg(Color { r: 0x0B, g: 0x0F, b: 0x14, a: 0xFF })
    .with_grid(Color { r: 0x21, g: 0x26, b: 0x2D, a: 0xFF })
    .with_up(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF })
    .with_down(Color { r: 0x3F, g: 0xB9, b: 0x50, a: 0xFF });

view.set_theme_overrides(overrides, cx);
```

The GPUI adapter converts core colours to GPUI colours in one place: `rgba(color: Color)` returns a GPUI `Rgba` (0.0..=1.0 channels without premultiplication) and `hsla(color: Color)` returns a GPUI `Hsla`, which is used for baked text run colours.

## Locale and fonts

- `Locale::{ZhCn, EnUs}` lists the two supported UI languages. `Locale::ALL` returns both in stable order, and the default is `ZhCn`.
- `locale()` returns the current language and `set_locale(locale, cx)` switches it. A real change retranslates an open parameter dialog, clears the text cache, invalidates the scene and requests a repaint; an equal value returns `false`. `ChartConfig.locale` sets the initial language.
- Locale affects display text only; numeric formats are controlled by `DisplayOptions`, and time formats by the chart-level `ChartTimeZone` (`DisplayOptions.show_timezone_suffix` controls the tooltip suffix), not by the locale.
- `font_family: Option<SharedString>` sets the font family in `ChartConfig`. `None` uses the GPUI default `.SystemUIFont`. There is no runtime setter for `font_family`.

## Theme colours versus chart style

`ChartStyle` selects how the main series is drawn and is separate from theme colours. `ChartConfig.chart_style` sets the initial shape, `chart_style()` reads it and `set_chart_style(style, cx)` switches it at runtime; a real change only invalidates the scene cache and requests a repaint.

| Style | Drawing |
|---|---|
| `ChartStyle::CandleSolid` | Solid candles with full-height wicks; the default and the historical rendering. |
| `ChartStyle::CandleStroke` | All candles are hollow outlines with wicks drawn around the body. |
| `ChartStyle::CandleUpStroke` | Rising candles (`close > open`) are hollow, the rest are solid. |
| `ChartStyle::CandleDownStroke` | Falling candles (`close < open`) are hollow, the rest are solid. |
| `ChartStyle::Ohlc` | Vertical high-low bars with left open and right close ticks, without a body fill. |
| `ChartStyle::Area` | Close-price line with a translucent fill down to the plot bottom; isolated single points draw a small dot. |

The theme supplies the colours: `up` and `down` colour candles (with `close >= open` treated as rising, including flat bars), and `Area` uses `series_palette[0]` for its line. Chart style affects only the main series, not indicator outputs, axes, the volume pane or the data.

## Limits

- Only the twelve `Theme` / `ThemeOverrides` tokens exist; there are no arbitrary additional theme tokens.
- The theme is not global; it is owned by each view and injected by the host.
- Both `OverlayStyle.color` and `MarkerStyle.color` use `OverlayColor`: `Palette(index)` for the 8-color `series_palette` (`0..8`) or `Custom(Color)` for any RGBA; `MarkerStyle` also carries `shape: MarkerShape`.
- `set_theme` and `toggle_theme` keep the current override layer. To return completely to a preset, clear the overrides separately with `clear_theme_overrides`.
- `is_light_theme()` compares the base theme with `Theme::light()`; custom base themes are treated as dark by `toggle_theme`.

## Related

- [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html) — `ChartConfig` fields including `chart_style`, `locale`, `theme_overrides` and `font_family`.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — Overlay styles using theme palette or custom RGBA colors.
- [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) — marker styles that index the theme palette.
- [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html) — display formatting that is separate from theme colours.

---

Source: https://pengwow.github.io/KLineGP/guide/theming.html
