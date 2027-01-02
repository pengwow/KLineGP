---
title: Primeiros passos
description: Instale o KLineGP, use as versões fixadas de Rust e GPUI, crie a primeira janela ou gráfico de terminal e conheça os exemplos.
---

# Primeiros passos

O KLineGP é um motor de gráficos financeiros nativo em Rust de alto desempenho, com renderização para GPUI e terminal TUI. É uma biblioteca que você incorpora à sua própria aplicação: o host é responsável pela janela ou terminal, pelos dados e pelo layout, enquanto o KLineGP fornece a visualização do gráfico, os indicadores, as ferramentas de desenho e a construção da cena.

O workspace contém seis crates:

- `klinegp` — a fachada unificada. Reexporta as camadas core e GPUI e oferece persistência JSON versionada de Overlays.
- `klinegp-core` — o núcleo de computação pura: dados, coordenadas, indicadores, ferramentas de desenho e construção de cena. Não depende do GPUI e pode ser usado isoladamente para dados, indicadores e cenas.
- `klinegp-agg` — o crate independente de agregação de ticks em OHLCV: entrada `TradeTick`, buckets de múltiplos `Period`, limites de calendário opcionais de fuso horário/DST e histórico carregado por seed. Depende apenas de `klinegp-core` e não tem dependência de GPUI, TUI ou rede; consulte [Agregação de ticks](aggregation.md).
- `klinegp-gpui` — o adaptador para GPUI 0.3: preparação offscreen, pintura, cache de texto e adaptação de entrada.
- `klinegp-tui` — o rasterizador ratatui para as cenas core compartilhadas, com paletas truecolor/256/16/mono e geometria de subcélulas Braille; o recurso opcional `app` fornece o estado de terminal independente da plataforma, as ações de teclado e a reprodução de ticks sintéticos ao CLI nativo e à demo no navegador.
- `klinegp-cli` — o loop de terminal nativo instalado como binário `klinegp`, com entrada CSV/sintética e instantâneas `--once` / `--ansi`.

## Requisitos

- **Rust 1.101.0** — o repositório fixa o toolchain em [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml), usa a edição 2024 e inclui rustfmt e clippy.
- **GPUI 0.3.0, exatamente** — um host que depende diretamente da biblioteca de gráficos deve usar o mesmo `gpui 0.3.0` que o `klinegp-gpui`; fixe a versão com `gpui = "=0.3.0"`.
- **Uma sessão de desktop** — os exemplos com janela real exigem uma sessão de desktop disponível.

## Instalação

O KLineGP está publicado no [crates.io](https://crates.io/crates/klinegp) sob a licença Apache-2.0. Adicione a fachada e a dependência correspondente do GPUI ao `Cargo.toml` do host:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

Para usar dados, indicadores e construção de cena sem GPUI, dependa apenas do `klinegp-core`:

```toml
[dependencies]
klinegp-core = "0.10.0"
```

Para agregação de ticks em OHLCV independente dos renderizadores, dependa de `klinegp-agg = "0.10.0"`; ative sua feature `iana-timezone` quando os buckets de calendário devem seguir fusos IANA e regras de horário de verão. Consulte [Agregação de ticks](aggregation.md).

Referência da API: [docs.rs/klinegp](https://docs.rs/klinegp), [docs.rs/klinegp-core](https://docs.rs/klinegp-core) e [docs.rs/klinegp-agg](https://docs.rs/klinegp-agg). Histórico de versões: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

## A primeira janela

Um host mínimo constrói uma `Series` a partir de alguns `Bar` válidos, cria o gráfico dentro de `gpui_platform::application()` e o monta em uma entidade host que implementa `Render`. Os timestamps das barras estão em milissegundos UTC e aumentam estritamente; cada barra deve satisfazer `high >= max(open, close)`, `low <= min(open, close)` e `volume >= 0`:

```rust
use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use klinegp_core::{Bar, Period, Series, Theme};
use klinegp_gpui::{ChartConfig, KLineChartView};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl Render for ChartHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}

fn main() {
    // ts in UTC milliseconds, strictly increasing; high >= max(open, close), low <= min(open, close), volume >= 0.
    let bars = [
        Bar { ts: 1_704_067_200_000, open: 100.0, high: 101.2, low: 99.4, close: 100.8, volume: 1_200.0 },
        Bar { ts: 1_704_067_260_000, open: 100.8, high: 102.0, low: 100.1, close: 101.5, volume: 980.0 },
        Bar { ts: 1_704_067_320_000, open: 101.5, high: 101.9, low: 100.6, close: 101.0, volume: 1_450.0 },
    ];
    let series = Series::from_closed("DEMO", Period::Min1, bars).expect("valid bars");

    gpui_platform::application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(960.0), px(600.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| {
                // Hand the series and single-pane config to the view and mount it in the Render host.
                let chart = cx.new(|cx| {
                    KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
                });
                cx.new(|_cx| ChartHost { chart })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

Uma janela nativa real também precisa do `gpui_platform` fixado na mesma versão com os recursos usados pelos exemplos: `gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }`. Os exemplos de `klinegp-gpui` importam de `klinegp_core` e `klinegp_gpui`; um host que depende da fachada `klinegp` importa os mesmos tipos de `klinegp`. Para o ponto de entrada completo de janela real (barra de título, dados sintéticos e modos de CLI), consulte [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) e execute com `cargo run --release -p klinegp-gpui --example basic_candles`.

## Compilação e testes

Na raiz do repositório:

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

## Exemplos

Os exemplos executáveis ficam em `crates/klinegp-gpui/examples/`. Execute qualquer um deles com `cargo run --release -p klinegp-gpui --example <name>`; a seção anterior executa o `basic_candles`.

| Exemplo | Finalidade | Comando |
| --- | --- | --- |
| [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) | Ponto de entrada da janela real; também oferece modos como `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check` e `--frame-bench`. | `cargo run --release -p klinegp-gpui --example basic_candles` |
| [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) | Carregamento assíncrono do histórico, paginação automática e nova tentativa após falha. | `cargo run --release -p klinegp-gpui --example loader_demo` |
| [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) | Envio de ticks em tempo real. | `cargo run --release -p klinegp-gpui --example realtime_feed` |
| [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) | Desenho e edição de Overlays. | `cargo run --release -p klinegp-gpui --example p6_overlay_demo` |
| [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) | O menor indicador personalizado em Rust em tempo de compilação. | `cargo run --release -p klinegp-gpui --example custom_indicator` |
| [`p0_spike`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p0_spike.rs) | Protótipo inicial e validação. | `cargo run --release -p klinegp-gpui --example p0_spike` |
| [`p7_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs) | Benchmark offline de construção de cena no core puro. | `cargo run --release -p klinegp-gpui --example p7_bench` |
| [`p8_scale_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p8_scale_bench.rs) | Exemplo de carga de trabalho em escala de 100k. | `cargo run --release -p klinegp-gpui --example p8_scale_bench` |
| [`p10_fullview_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs) | Benchmark de visualização completa de 1M. | `cargo run --release -p klinegp-gpui --example p10_fullview_bench` |
| [`p17b_workloads`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p17b_workloads.rs) | Exemplo correspondente aos scripts de carga complementares. | `cargo run --release -p klinegp-gpui --example p17b_workloads` |

## Próximos passos

- [Incorporação](embedding.md) — monte a `KLineChartView` em um host GPUI, escolha um layout, injete dados e conecte eventos e persistência de Overlays.
- [Integração de dados](data-integration.md) — alimente o gráfico com `Series`, `DataLoader` e `Tick`, envie ticks e alterne símbolo ou período.
- [Indicadores personalizados](custom-indicators.md) — implemente, registre e configure indicadores personalizados em Rust em tempo de compilação.
- [Capacidades](capabilities.md) — carregamento de dados, estilos de gráfico, indicadores, Overlays, eixos, eventos e os limites atuais.
- [Demo Web](web-demo.md) — a prévia no navegador e como executá-la localmente.
- <a href="../../preview-web/" target="_blank" rel="noopener">Demo Web completa</a> — a prévia completa, com o cabeçalho GPUI e controles próprios.
