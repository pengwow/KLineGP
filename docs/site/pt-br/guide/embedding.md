---
title: Incorporação
description: Monte a KLineChartView em um host GPUI, configure painéis e tema, injete dados, escute os eventos e persista Overlays, com links para os guias temáticos.
---

# Incorporação

O KLineGP é incorporado como uma entidade GPUI dentro de uma aplicação que possui a janela. O host cria a `Entity<KLineChartView>`, mantém-na em seu próprio estado e a monta em seu layout a partir de `Render`; o KLineGP pinta o gráfico dentro dos limites recebidos.

## Host mínimo

O host cria a janela e a `Entity` e, em seguida, monta a entidade do gráfico em seu layout dentro de `Render`. Exemplo mínimo de montagem:

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(
                series,
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

Este exemplo apenas monta a entidade. Uma aplicação real ainda precisa criar sua janela de plataforma e a aplicação dentro de `gpui_platform::application()` e posicionar o host em seu layout. Para uma janela executável que faz isso, consulte o [exemplo `basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs).

## Configuração

`ChartConfig::default()` monta o layout de análise com quatro painéis: gráfico principal, volume, MACD e RSI. `ChartConfig::single_pane()` mantém os demais padrões, mas usa um único painel principal sem indicadores vinculados.

A mesma configuração controla o estilo do gráfico, os indicadores iniciais, a barra de ferramentas e o painel de estilo opcionais de Overlays, a formatação de exibição, o idioma, os formatadores, as sobrescritas de tema e os atalhos de teclado. Todos os campos e padrões estão em [Configuração e layout](api-config.md); os métodos em tempo de execução, em [Referência da API View](api-view.md).

## Dados

O host fornece todos os dados de mercado. Para começar com dados vazios, construa uma `Series` vazia, passe-a para `KLineChartView::new` e injete as barras carregadas com `set_data` quando estiverem prontas.

Para carregamento incremental de histórico, o `DataLoader` oferece carregamento assíncrono com tickets e gerações de requisição, solicitações automáticas de páginas mais antigas perto da borda esquerda, além de estados de carregamento, falha e nova tentativa. `push_tick` mescla um tick enviado pelo host à barra em formação ou o transforma em uma nova barra. O KLineGP não inclui feed de dados de mercado nem cliente de rede. O host integra o próprio feed e chama as APIs do loader, de envio de ticks e de envio de barras; também pode implementar `DataLoader::subscribe`, depois do que a visualização gerencia automaticamente a sessão de assinatura em tempo real. As APIs de loader, ticks, envio de barras e paginação estão em [Integração de dados](data-integration.md).

## Tema e idioma

O argumento `Theme` escolhe a paleta do gráfico: `Theme::dark()` ou `Theme::light()`. `Locale` escolhe os textos da própria interface do gráfico: `Locale::ZhCn` para chinês simplificado ou `Locale::EnUs` para inglês. Ambos pertencem ao gráfico e são controlados pelo host — por exemplo, chamando `set_theme` ou `set_locale` em tempo de execução.

`ThemeOverrides`, `DisplayOptions`, `ChartStyle` e os formatadores são descritos em [Temas e aparência](theming.md) e [Eixos e formatação](axes-and-formatting.md).

## Indicadores e Overlays

Os indicadores têm guias próprios: [Indicadores](indicators.md) cobre os 27 indicadores integrados, as alternâncias de saída na legenda, os diálogos de parâmetros e a vinculação a eixos Y; [Indicadores personalizados](custom-indicators.md) cobre os indicadores Rust em tempo de compilação. Overlays, a barra de ferramentas de desenho, o painel de estilo e `overlay_store` estão em [Desenho e Overlays](overlays.md).

## Eventos e marcadores

`ChartEvent` tem 16 variantes: `ChartEventListener` entrega os dez eventos de lote de estado (incluindo `HistoryChanged`) e os eventos de gesto/ação, além do `CustomHotkey` independente e dos dois eventos modais de edição de texto do host, com transmissão síncrona na ordem de registro, remoção por ID de assinatura e um estado de referência do novo listener definido como o estado atual. A lista de variantes, as cargas e a ordem de despacho estão em [Eventos](events.md).

Desde a versão 0.2.0, a visualização também aceita uma camada somente leitura de marcadores de eventos e, desde a 0.8.0, `ChartMarker.pane` tem como alvo qualquer painel no layout efetivo (padrão `PaneId(0)`, o painel de preços principal) com formas `Bubble`/`Dot`/`Flag` e cores `OverlayColor`. Chame `KLineChartView::replace_markers` com uma lista completa de valores `ChartMarker`, retire-a com `clear_markers` e leia-a de volta com `markers()`; `marker_layout_stats()` informa contagens de ignorados por quadro. Os marcadores são somente para exibição e ficam separados de `Overlay`, da barra de ferramentas de desenho e de `overlay_store`; o modelo de dados, o layout, a persistência em `marker_store` e as regras de interação estão em [Marcadores de eventos](markers.md).

## Persistência de Overlays

`klinegp::overlay_store` transforma uma lista de Overlays em JSON versionado. `serialize_overlays` valida e grava a versão atual `OVERLAY_FORMAT_VERSION` (`2`); `deserialize_overlays` aceita as versões `1` e `2` (`1..=2`) e rejeita outras versões, Overlays inválidos e IDs duplicados. O formato JSON está descrito em [Desenho e Overlays](overlays.md).

## Próximos passos

- [Capacidades](capabilities.md) — o mapa de recursos e os limites globais.
- [Demo Web](web-demo.md) — a prévia no navegador e sua compilação local.
- [Guia da prévia Web](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) e [Guia da prévia para desktop](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — as duas prévias do repositório e seus controles.
