---
title: Primeiros passos
description: Instale o KLineGP 0.1.0, use as versões fixadas de Rust e GPUI e execute os primeiros exemplos.
---

# Primeiros passos

O KLineGP é um motor de gráficos de candles nativo em Rust para aplicações de desktop construídas com GPUI. É uma biblioteca que você incorpora à sua própria aplicação: o host é responsável pela janela, pelos dados e pelo layout, enquanto o KLineGP fornece a visualização do gráfico, os indicadores, as ferramentas de desenho e a construção da cena.

O workspace contém três crates:

- `klinegp` — a fachada unificada. Reexporta as camadas core e GPUI e oferece persistência JSON versionada de Overlays.
- `klinegp-core` — o núcleo de computação pura: dados, coordenadas, indicadores, ferramentas de desenho e construção de cena. Não depende do GPUI e pode ser usado isoladamente para dados, indicadores e cenas.
- `klinegp-gpui` — o adaptador para GPUI 0.3: preparação offscreen, pintura, cache de texto e adaptação de entrada.

## Requisitos

- **Rust 1.100.0** — o repositório fixa o toolchain em [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml), usa a edição 2024 e inclui rustfmt e clippy.
- **GPUI 0.3.0, exatamente** — um host que depende diretamente da biblioteca de gráficos deve usar o mesmo `gpui 0.3.0` que o `klinegp-gpui`; fixe a versão com `gpui = "=0.3.0"`.
- **Uma sessão de desktop** — os exemplos com janela real exigem uma sessão de desktop disponível.

## Instalação

O KLineGP `0.1.0` está publicado no [crates.io](https://crates.io/crates/klinegp) sob a licença Apache-2.0. Adicione a fachada e a dependência correspondente do GPUI ao `Cargo.toml` do host:

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

Para usar dados, indicadores e construção de cena sem GPUI, dependa apenas do `klinegp-core`:

```toml
[dependencies]
klinegp-core = "0.1.0"
```

Referência da API: [docs.rs/klinegp](https://docs.rs/klinegp) e [docs.rs/klinegp-core](https://docs.rs/klinegp-core). Histórico de versões: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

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

- [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) — o ponto de entrada da janela real; também oferece modos de CLI como `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check` e `--frame-bench`.
- [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) — carregamento de histórico e paginação automática.
- [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) — ticks em tempo real.
- [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) — desenho e edição de Overlays.
- [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) — o menor exemplo executável de indicador personalizado em Rust em tempo de compilação.

## Próximos passos

- [Incorporação](embedding.md) — monte a `KLineChartView` em um host GPUI, escolha um layout, injete dados e conecte eventos e persistência de Overlays.
- [Capacidades](capabilities.md) — carregamento de dados, estilos de gráfico, indicadores, Overlays, eixos, eventos e os limites atuais.
- [Demo Web](web-demo.md) — a prévia no navegador e como executá-la localmente.
- <a href="../../preview-web/" target="_blank" rel="noopener">Demo Web completa</a> — a prévia completa, com o cabeçalho GPUI e controles próprios.
