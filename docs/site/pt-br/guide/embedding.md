---
title: Incorporação
description: Monte a KLineChartView em um host GPUI, configure painéis e temas, injete dados, escute os eventos do gráfico e persista Overlays.
---

# Incorporação

O KLineGP é incorporado como uma entidade GPUI dentro de uma aplicação que possui a janela. O host cria o `Entity<KLineChartView>`, mantém-no em seu próprio estado e o monta em seu layout a partir de `Render`. O KLineGP pinta o gráfico nos limites que recebe.

## Host mínimo

O host cria a janela e o `Entity` e, em seguida, monta a entidade do gráfico em seu layout dentro de `Render`. Um exemplo mínimo de montagem:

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

A mesma configuração controla o estilo do gráfico, os indicadores iniciais, a barra de ferramentas opcional de Overlays e o painel de estilo do Overlay selecionado, a formatação de exibição, o idioma, os formatadores de ticks e de tooltips, as sobrescritas de tema e os atalhos de teclado. Muitos campos também podem ser alterados por métodos em tempo de execução da visualização.

## Dados

O host fornece todos os dados de mercado. Para começar com dados vazios, construa uma `Series` vazia, passe-a para `KLineChartView::new` e injete as barras carregadas com `set_data` quando estiverem prontas.

`Series` aceita barras fechadas, uma barra em formação, uma coluna opcional de volume financeiro e resumos de escala automática. `Period` fornece os períodos fixos, com todos os horários em milissegundos UTC.

Para carregamento incremental de histórico, o `DataLoader` oferece carregamento assíncrono com tickets de requisição e gerações para rejeitar respostas obsoletas, solicitações automáticas de páginas mais antigas perto da borda esquerda, estados de carregamento, falha e nova tentativa, além de troca de símbolo e período. `push_tick` mescla um tick enviado pelo host à barra em formação ou o transforma em uma nova barra; a fonte upstream é responsável por alinhar os ticks aos intervalos de período. O KLineGP não inclui feed de dados de mercado nem ciclo de vida de assinatura — o host integra o seu próprio e chama as APIs do loader e de envio de ticks.

## Tema e idioma

O argumento `Theme` escolhe a paleta do gráfico: `Theme::dark()` ou `Theme::light()`. `Locale` escolhe os textos da própria interface do gráfico: `Locale::ZhCn` para chinês simplificado ou `Locale::EnUs` para inglês. Ambos pertencem ao gráfico e são controlados pelo host — por exemplo, chamando `set_theme` ou `set_locale` em tempo de execução. `ThemeOverrides` aplica sobrescritas parciais de tokens e pode redefini-las; `DisplayOptions` abrange precisão de exibição, agrupamento de milhares e deslocamentos de fuso horário.

## Eventos do gráfico

`ChartEvent` e `ChartEventListener` cobrem sete tipos de mudança de estado: intervalo visível (`VisibleRangeChanged`), cursor em cruz (`CrosshairChanged`), lista de Overlays (`OverlaysChanged`), seleção atual (`SelectionChanged`), ferramenta de desenho ativa (`OverlayToolChanged`), lista de marcadores (`MarkersChanged`) e interação com marcadores (`MarkerInteractionChanged`). Os cinco tipos originais mantêm sua ordem relativa; os dois eventos de marcadores são acrescentados depois de `OverlayToolChanged`, e o estado de referência de um novo listener é o estado atual (o histórico não é reproduzido). Um listener aceita transmissão síncrona compartilhada de vários callbacks na ordem de registro, remoção por ID de assinatura e limpeza; a visualização expõe APIs de assinatura dinâmica com semântica de estado de referência.

Na branch `main`, para a próxima versão 0.2.0 (ainda não lançada), a visualização também aceita uma camada somente leitura de marcadores de eventos no painel de preços principal. Chame `KLineChartView::replace_markers` com uma lista completa de valores `ChartMarker` (validação transacional via `ChartMarker::validate` / `validate_markers`; uma lista idêntica não tem efeito), `clear_markers` para retirá-la e `markers()` para lê-la de volta na ordem do host. Os marcadores usam `MarkerAnchor::Bar` ou `MarkerAnchor::Point` com `MarkerSide::Above` / `MarkerSide::Below`; um `MarkerDetail` opcional acrescenta um resumo ao passar o mouse e um cartão de detalhes fixado ao clicar, e um cartão de marcador aberto suprime o tooltip de OHLC até ser fechado. Os marcadores são somente para exibição e ficam separados de `Overlay`, da barra de ferramentas de desenho e de `overlay_store`; consulte [Capacidades](capabilities.md) para ver o comportamento e os limites completos.

## Persistência de Overlays

`klinegp::overlay_store` converte uma lista de Overlays em JSON versionado. `serialize_overlays` valida e grava a versão atual `OVERLAY_FORMAT_VERSION` (1); `deserialize_overlays` rejeita versões desconhecidas, Overlays inválidos e IDs duplicados. Os Overlays mantêm no documento suas âncoras em coordenadas de dados e seus estilos.

## Próximos passos

- [Capacidades](capabilities.md) — a lista completa de recursos e os limites conhecidos.
- [Demo Web](web-demo.md) — a prévia no navegador e sua compilação local.
- [Guia da prévia Web](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) e [Guia da prévia para desktop](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — as duas prévias do repositório e seus controles.
