# klinegp-gpui

`klinegp-gpui` is the GPUI 0.3 rendering, text, input and event adapter for **KLineGP** candlestick charts. It provides `KLineChartView` as a GPUI `Entity` plus `KLineChartElement`, the painter, text cache, chart events and hotkey bindings.

Most applications should depend on the `klinegp` facade, which re-exports this crate's public types alongside `klinegp-core`.

## Installation

```toml
[dependencies]
klinegp = "0.2.0"
gpui = "=0.3.0"
```

The host must use the same `gpui` version (`=0.3.0`) as this crate. This release is tested with Rust 1.100.0 on macOS arm64.

- API documentation: <https://docs.rs/klinegp-gpui>
- Guide and examples: <https://github.com/pengwow/KLineGP>
- Changelog: <https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md>

## License

Apache-2.0. See <https://github.com/pengwow/KLineGP/blob/main/LICENSE>.
