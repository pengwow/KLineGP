---
title: Exemplos e receitas
description: Índice de exemplos executáveis e receitas copiáveis para carregamento de dados, Overlays, indicadores personalizados, eventos, temas e exportação SVG.
---

# Exemplos e receitas

Esta página indexa os exemplos executáveis do repositório e reúne receitas curtas e copiáveis para tarefas comuns do host. Os exemplos ficam em `crates/klinegp-gpui/examples/` e geralmente são iniciados com `cargo run --release -p klinegp-gpui --example <name>` (remova `--release` para depuração em desenvolvimento). Eles executam inteiramente com dados sintéticos determinísticos; nenhum se conecta a um feed de mercado ou implementa um terminal de negociação.

## Índice de exemplos

| Exemplo | O que mostra | Sinalizadores comuns e notas |
|---|---|---|
| `basic_candles` | Ponto de entrada de janela real com 100.000 barras sintéticas de um minuto. | Suporta `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, `--frame-bench` (porta de quadro em janela real P8) e outros modos. |
| `loader_demo` | Carregamento assíncrono de histórico com `DataLoader`, paginação automática e nova tentativa após falha. | `--delay-ms`, `--run-secs`, `--auto-retry`. |
| `realtime_feed` | Envios de ticks em tempo real a 100 tick/s de dados sintéticos. | `--duration-secs`, `--ticks-per-sec`. |
| `p6_overlay_demo` | Desenho e edição de Overlays. | `basic_candles --p6-demo --showcase` é a combinação de demonstração. |
| `custom_indicator` | Menor indicador personalizado em tempo de compilação (`HighLowChannelDef` / `CHANNEL`, janela padrão 20, intervalo 2–240). | `cargo run -p klinegp-gpui --example custom_indicator`. |
| `p0_spike` | Sonda GPUI inicial autocontida para 100.000 candles sintéticos; não chama a API pública da biblioteca e não é código de produção. | `--autodrive`, `--probes`. |
| `p7_bench` | Benchmark offline de construção de cena de núcleo puro (P7). | `--json`, `--write-baseline`, `--baseline`. |
| `p8_scale_bench` | Sonda de estresse de cena headless de 1M barras (não ligada às portas de CI). | `--json`, `--write-baseline`, `--baseline` opcional. |
| `p10_fullview_bench` | Benchmark de trabalho de quadro de visualização completa de 1M (P10). | `--present-probe` exige o recurso `p17-present-probe`. |
| `p17b_workloads` | Cargas de trabalho complementares de janela real: zoom, tempo real e ampla. | `--workload` com `zoom`, `realtime` ou `wide`. |
| `realtime_subscription` | Demonstração em janela real de `DataLoader::subscribe` após `set_loader` + `load_latest`, envios de `RealtimeUpdate::Bar`, chamadas `stop_realtime` e impressão das transições `RealtimeStatusChanged` via `subscribe_chart_events`. | `--run-secs`, `--interval-ms`; encerra sozinho após alguns segundos. |
| `showcase_0_3` | Tour pelos recursos de host 0.3 em janela real: `Period` personalizado (`PeriodSpec`/`PeriodUnit`), assinatura de ticks com `restart_realtime`/`stop_realtime`, `SymbolMeta` via `set_symbol_meta`, `create_overlay`/`remove_overlay`, `create_indicator_pane` com altura/maximização/remoção de painéis, chaves de zoom/scroll, `push_bar` e contagem dos eventos `RealtimeStatusChanged`, `PanesChanged`, `ViewportAction`, `CandleBarClicked` e `PaneDividerDragged`. | Encerra sozinho após cerca de cinco segundos e imprime logs `[showcase-0.3]`. Sem acesso à rede. |
| `custom_extensions_0_4` | Dois `KLineChartView` compartilhando um `IndicatorCatalog`: estilos por saída, desenho `Step`/`Band`, instantâneos de indicadores, eventos de atalhos personalizados, filtragem em lote de desenhos e formatação de números grandes. | `cargo run -p klinegp-gpui --example custom_extensions_0_4`; usa dados sintéticos internos; foque um gráfico antes de pressionar `b` / `Ctrl+C`. |

Observe que a porta de regressão P8 executa a carga de trabalho de janela real `basic_candles --frame-bench`; `p8_scale_bench` é uma sonda de estresse de cena headless de 1M barras separada e não está ligada às portas de CI.

## Receitas

Os trechos abaixo são esboços do lado do host: `view` é uma `KLineChartView` criada com um `ChartConfig` dentro de uma entidade GPUI, `cx` é seu contexto, e `loaded_series` / `tick` são variáveis ilustrativas. As assinaturas correspondem ao código-fonte do crate; a semântica completa dos dados está em [Integração de dados](data-integration.md).

### 1. Início com série vazia, injeção de dados e ticks

```rust
let series = Series::new("DEMO", Period::Min1);
// Create the view from an empty Series; replace it when data arrives.
view.set_data(loaded_series, cx);
// Realtime tick: a valid update only marks the view dirty and never calls cx.notify();
// the host triggers the redraw after applying the tick.
let outcome = view.push_tick(tick)?;
cx.notify();
```

`Series::new("DEMO", Period::Min1)` cria uma série vazia, `set_data` troca a série carregada e `tick` é um valor `Tick`. `push_tick` retorna `Result<TickOutcome, SeriesError>`; atualizações válidas apenas marcam a visualização como suja (dirty), de modo que o host chama `cx.notify()` depois de aplicar o tick.

### 2. Salvando e restaurando Overlays

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

`serialize_overlays` e `deserialize_overlays` vêm da fachada `overlay_store` (reexportada pelo crate `klinegp`) e envelopam a lista num documento versionado com `OVERLAY_FORMAT_VERSION = 2`. `serialize_overlays` escreve v2; `deserialize_overlays` aceita as versões `1` e `2` (`1..=2`) e converte dados v1 para v2 na próxima gravação. `replace_overlays` valida toda a lista antes de substituí-la, de modo que um envelope ou Overlay inválido deixa o estado atual do gráfico intacto.

### 3. Registrando e criando um indicador personalizado

```rust
view.register_indicator(Arc::new(HighLowChannelDef))
    .expect("valid custom indicator definition");
let id = view
    .create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered indicator");
```

`register_indicator` armazena a definição no registro desta visualização e rejeita IDs duplicados ou metadados inválidos; `create_registered_indicator` constrói uma instância no painel informado e retorna seu `IndicatorId`. A implementação de `HighLowChannelDef` é mostrada em [Indicadores personalizados](custom-indicators.md) e em `examples/custom_indicator.rs`.

### 4. Assinando eventos do gráfico

```rust
let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::VisibleRangeChanged { bar_count, .. } = event {
        println!("bars: {bar_count}");
    }
});
view.unsubscribe_chart_events(subscription);
```

`subscribe_chart_events` anexa um callback e retorna um `ChartEventSubscriptionId` que `unsubscribe_chart_events` aceita de volta. Callbacks são executados de forma síncrona e não devem modificar a visualização; consulte [Eventos](events.md) para todas as variantes de evento e sua ordem.

### 5. Sobrescritas de tema e formatadores

```rust
let overrides = ThemeOverrides {
    up: Some(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF }),
    ..ThemeOverrides::new()
};
view.set_theme_overrides(overrides, cx);
```

`ThemeOverrides` carrega apenas os tokens que você deseja alterar; `..ThemeOverrides::new()` mantém todos os outros tokens no tema base. `set_theme_overrides` retorna `false` quando o valor é igual. `set_tick_formatters` e `set_tooltip_formatter` aceitam `AxisTickFormatters` e `TooltipFormatter`; consulte [Eixos e formatação](axes-and-formatting.md) e [Temas e aparência](theming.md).

### 6. Exportando SVG, trocando estilo e tema

```rust
let svg = view
    .export_svg(&SvgExportOptions::default())
    .expect("rendered scene");
std::fs::write("chart.svg", svg).expect("write svg");
view.set_chart_style(ChartStyle::CandleStroke, cx);
view.toggle_theme(cx);
```

`export_svg` transforma a cena pintada mais recentemente em uma string SVG autônoma e retorna `SvgExportError::NotRendered` antes da primeira pintura. `set_chart_style` alterna a forma do gráfico principal e `toggle_theme` alterna entre os temas base escuro e claro; nenhum deles reconstrói a entidade nem descarta dados.

## Limites

- Os exemplos usam apenas dados sintéticos determinísticos; não são um feed de mercado em tempo real nem um terminal de negociação.
- Os exemplos de benchmark servem a portas de regressão locais do repositório, não a comparações entre bibliotecas.
- Apenas os exemplos de janela real e as portas P8/P10 exigem uma sessão de área de trabalho disponível (e linhas de base de máquina fixa); `p7_bench` e `p8_scale_bench` são headless e não precisam de sessão de área de trabalho.

## Relacionado

- [Primeiros passos](getting-started.md) — instalar o crate e abrir uma primeira janela.
- [Integração de dados](data-integration.md) — semântica completa de `Series`, `DataLoader` e `Tick`.
- [Indicadores personalizados](custom-indicators.md) — a definição completa de `HighLowChannelDef`.
- [Desenho e Overlays](overlays.md) — criação, edição e persistência de Overlays.
- [Temas e aparência](theming.md) — tokens de tema e sobrescritas.
- [Eventos](events.md) — assinatura de eventos e variantes.
- [Referência da API View](api-view.md) — lista de métodos e tipos de retorno.
