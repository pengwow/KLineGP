# klinegp-core

`klinegp-core` is the pure-Rust computation core of **KLineGP**, an embeddable financial candlestick chart library. It has no GPUI dependency.

It provides the data model (`Series`, `Bar`, `Tick`, `Period`), incremental indicator runtimes, compile-time Rust custom indicator traits, overlay models, price/time scaling, pane layout, scene construction, themes, localization, and SVG scene export.

## Time zones

`DisplayOptions` stays `Copy` and controls precision, grouping, trailing zeros and the `show_timezone_suffix` flag. Time zones are chart-level: `ChartTimeZone` is either `Fixed(TimeZoneOffset)` or `Resolver(Arc<dyn TimeZoneResolver>)`, defaults to fixed UTC, and resolves each timestamp through `offset_at` / `label_at` / `format_tooltip_time`. `time_ticks_with_zone` formats axis ticks per timestamp, and `TimeLabelContext.timezone` is the offset resolved for that tick. `Bar.ts` always remains UTC milliseconds; time zones only affect display text.

The optional, default-off `iana-timezone` feature adds `IanaTimeZone`, `IanaTimeZoneError` and `ChartTimeZone::iana(&str)`, backed by `jiff 0.2.46` with a bundled tzdb (IANA rules including DST). Default builds keep the original dependency set:

```toml
klinegp-core = { version = "0.10.0", features = ["iana-timezone"] }
```

## Installation

```toml
[dependencies]
klinegp-core = "0.10.0"
```

Most applications that need a chart view should depend on the `klinegp` facade, which re-exports this crate together with the GPUI adapter. Use `klinegp-core` directly when you only need data, indicator computation, layout or scene data.

- API documentation: <https://docs.rs/klinegp-core>
- Guide and examples: <https://github.com/pengwow/KLineGP>
- Changelog: <https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md>

## License

Apache-2.0. See <https://github.com/pengwow/KLineGP/blob/main/LICENSE>.
