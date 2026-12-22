# klinegp-core

`klinegp-core` is the pure-Rust computation core of **KLineGP**, an embeddable financial candlestick chart library. It has no GPUI dependency.

It provides the data model (`Series`, `Bar`, `Tick`, `Period`), incremental indicator runtimes, compile-time Rust custom indicator traits, overlay models, price/time scaling, pane layout, scene construction, themes, localization, and SVG scene export.

## Installation

```toml
[dependencies]
klinegp-core = "0.1.0"
```

Most applications that need a chart view should depend on the `klinegp` facade, which re-exports this crate together with the GPUI adapter. Use `klinegp-core` directly when you only need data, indicator computation, layout or scene data.

- API documentation: <https://docs.rs/klinegp-core>
- Guide and examples: <https://github.com/pengwow/KLineGP>
- Changelog: <https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md>

## License

Apache-2.0. See <https://github.com/pengwow/KLineGP/blob/main/LICENSE>.
