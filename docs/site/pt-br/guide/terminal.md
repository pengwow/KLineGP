---
title: TUI de terminal
description: "Análise de terminal somente leitura com klinegp-tui e a CLI klinegp: instalação, controles, Overlays e Marker fornecidos pelo host, atualizações tick/bar, compatibilidade e limites."
---

# TUI de terminal

`klinegp-tui` é o segundo renderizador: mapeia a mesma cena `klinegp-core` para um `ratatui_core::Buffer`. Ative o recurso `app` para `TuiApp`, `Input`, `PointerInput`, estado de reprodução e auxiliares de dados determinísticos; o crate `klinegp-cli` do repositório envolve esse estado em um loop de terminal crossterm instalado como o binário `klinegp`. Nenhuma semântica de gráfico é reimplementada no terminal: viewport, escalas de eixo, legendas, mira, Overlays, Marker e testes de acerto vêm de `ChartState`, `compose_chart_scene` e das funções de acerto do core.

## Matriz de suporte somente leitura

| Área | Suportado | Limite |
| --- | --- | --- |
| Renderização de cena | Mesma cena core: dois painéis (principal + volume), MA(20)/MA(60)/VOL, candles, eixos, legendas, LOD, paletas truecolor/256/16/mono e texto com suporte a CJK | Renderizador somente leitura; sem semântica de gráfico específica de terminal |
| Mira e tooltip | Teclado `H`/`L`/`K`/`J` e `c`, hover do ponteiro; valores de legenda e tooltip vêm da cena compartilhada | Somente leitura; sem tooltip fixo |
| Fusos horários | `TuiApp::time_zone()` / `set_time_zone(zone)` no nível do gráfico (padrão `ChartTimeZone::fixed(TimeZoneOffset::UTC)`); rótulos de eixos, bolhas e horas do tooltip são resolvidos por timestamp com um deslocamento fixo, um `TimeZoneResolver` do host ou o resolvedor IANA condicionado à feature | Sem seletor interativo de fuso horário, sem flag de CLI e sem persistência de workspace; o próximo quadro renderizado reconstrói sua cena com a nova zona |
| Overlays | Lista fornecida pelo host via `replace_overlays`; seleção com clique ou `set_selected_overlay` | Sem criação, arraste, edição de âncora ou texto nem persistência no terminal |
| Marker de evento | Lista fornecida pelo host via `replace_markers`; a 0.8.0 dispõe e faz teste de acerto de marcadores em cada painel efetivo via `layout_marker_frame_panes`, renderiza formas `Bubble`/`Dot`/`Flag` e cores de paleta ou RGBA personalizadas pela cena compartilhada do core, e atualiza o estado de hover para marcadores com `detail` (sem resumo nem cartão de hover visível) | Sem cartão de detalhe fixo, fixação, edição ou navegação de marcadores por teclado |
| Navegação de marcadores por teclado e vinculação de visualizações | Não suportado | `PreviousMarker`/`NextMarker` e `ChartLinkGroup` existem apenas no GPUI; a TUI não tem navegação de marcadores por `HotkeyAction` nem vinculação de grupo |
| Persistência de marcadores | Apenas no lado do host: o JSON v1 de `klinegp::marker_store` está disponível para o host | Não integrada à CLI/TUI; o host valida, guarda e reenvia marcadores com `replace_markers` |
| Mouse | Mover passa sobre a mira ou uma forma de marcador (um Dot também é acertado quando seu retângulo de 8px se sobrepõe à célula); clique esquerdo seleciona um Overlay | Sem edição por arraste, zoom com roda nem interação completa de mouse |
| Controles | Reproduzir/pausar, velocidade 1×/4×/16×, tema escuro/claro, ciclo de nove períodos, redefinir, deslocar, ampliar, acompanhar | Reprodução sintética apenas na CLI; o host possui os dados reais |
| Atualizações do host | `apply_tick` e `apply_bar` delegam ao `Series` e ressincronizam indicadores | O host alinha ticks aos buckets de barra e possui o fluxo |
| Instantâneos | `--once` e `--ansi` mantêm os bytes de 0.5.0 com as opções padrão | `--play`/`--speed` são rejeitados com `--csv` |

## Instalação e execução

`klinegp-tui` é publicado no crates.io. `klinegp-cli` tem `publish = false`; execute-o a partir de um clone do repositório (binário `klinegp`).

```sh
cargo add klinegp-tui
cargo run -p klinegp-cli --release -- --rows 30 --cols 100 --play
cargo run -p klinegp-cli --release -- --once --cols 80 --rows 24
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
```

`--theme <dark|light>` escolhe o tema do gráfico; `--color` escolhe de forma independente a paleta do terminal. `--play` e `--speed <1x|4x|16x>` aplicam-se apenas a dados sintéticos e são rejeitados junto com `--csv`; `--once` e `--ansi` ainda imprimem apenas o quadro inicial. Uma sessão interativa só inicia quando stdin e stdout são ambos terminais.

## Teclas e mouse

- `Space` alterna a reprodução sintética; `s` percorre 1× → 4× → 16×; `t` alterna escuro/claro; `p` percorre os nove períodos de exibição; `r` redefine dados e viewport.
- `h`/`l`, `a`/`d` ou as setas deslocam; `+`/`=` e `-`/`_` ampliam em passos de uma célula; `f` acompanha a última barra; `q`, `Esc` ou `Ctrl-C` sai.
- `H`/`L`/`K`/`J` movem a mira uma barra visível para esquerda/direita ou uma célula para cima/baixo; `c` a limpa. Deslocar, ampliar, redefinir, trocar de período e atualizações do host limpam o foco obsoleto.
- O movimento do mouse mapeia o centro da célula para o painel principal: uma forma de marcador com `detail` tem prioridade sobre a mira; caso contrário, a mira encaixa na barra mais próxima. Marcadores Dot têm apenas 8px de largura, então quando o acerto pelo centro da célula não encontra marcador, a TUI também corresponde qualquer Dot cujo retângulo de acerto de 8px se sobrepõe estritamente à célula em hover — todo ponto visivelmente desenhado tem uma célula com hover, enquanto as áreas de acerto de Bubble/Flag continuam apenas pelo centro da célula. O clique esquerdo seleciona o Overlay mais alto sob o ponteiro e clicar em área vazia limpa a seleção. Sair da área ou perder o foco do terminal limpa o estado do ponteiro.

## Overlays e Marker fornecidos pelo host

O host possui ambas as listas; o app de terminal apenas valida, guarda e renderiza. `replace_overlays` delega ao `ChartState` e `replace_markers` valida com `validate_markers`; uma entrada rejeitada deixa intactas a lista anterior e o estado de hover. Ao substituir uma lista de Marker, o hover de um id que não existe mais ou não tem `detail` é descartado. Os marcadores podem ter como alvo qualquer painel no layout efetivo (padrão `PaneId(0)`); a TUI os dispõe com a entrada multi-painel do core e faz teste de acerto no layout final, então um painel ocultado ao maximizar outro painel não tem hover de marcador nesse quadro. As três formas e cores RGBA personalizadas renderizam pela mesma cena do core; terminais de poucas cores quantizam RGB personalizado conforme as regras existentes de modo de cor. A TUI acompanha o estado de hover de marcadores (`hovered_marker()`), mas não desenha nenhum resumo de hover visível; cartões de detalhe fixados, navegação de marcadores por teclado e vinculação de visualizações não são implementados na TUI.

```rust
use klinegp_core::{
    ChartMarker, DataPoint, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide,
    MarkerStyle, Overlay, OverlayColor, OverlayId, OverlayKind, PaneId, Period,
};
use klinegp_tui::{ColorMode, Input, PointerInput, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [DataPoint { time_ms: bar.ts as f64, price: bar.close }],
    )?;
    app.replace_overlays(vec![overlay])?;
    app.set_selected_overlay(Some(OverlayId(1)));
    app.replace_markers(vec![ChartMarker {
        id: MarkerId(7),
        pane: PaneId(0),
        anchor: MarkerAnchor::Bar { time_ms: bar.ts as f64, side: MarkerSide::Above },
        label: "CPI".to_owned(),
        style: MarkerStyle { color: OverlayColor::Palette(0), shape: MarkerShape::Flag },
        detail: Some(MarkerDetail { title: None, summary: None, lines: vec!["Consumer Price Index".to_owned()] }),
    }])?;
    app.handle_input(Input::CursorLeft);
    app.handle_pointer(PointerInput::Move { column: 40, row: 12 });
    Ok(())
}
```

## Atualizações dirigidas pelo host

O host impulsiona dados ao vivo sem fluxo integrado. `apply_tick` aceita um `Tick` já alinhado a um bucket de barra, e `apply_bar` substitui ou rola a barra em formação com um `Bar` OHLCV completo; ambos retornam o resultado `Series` do core sem alterações. Somente uma mudança real pausa a reprodução sintética, ressincroniza indicadores e limpa a mira e o hover de Marker, preservando os Overlays, os Marker e o Overlay selecionado do host. Erros e resultados `Dropped` deixam intactos a revisão da série, os indicadores, o foco e o estado de reprodução. A CLI não adiciona entrada por stdin, FIFO ou rede, e `playback.ticks`/`rolled_bars` contam apenas ticks sintéticos.

```rust
use klinegp_core::{Bar, Period, Tick};
use klinegp_tui::{ColorMode, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let outcome = app.apply_tick(Tick { ts: bar.ts + 3_600_000, price: bar.close + 0.5, volume_delta: 1.0 })?;
    let _ = outcome;
    let outcome = app.apply_bar(
        Bar { ts: bar.ts + 7_200_000, open: 100.0, high: 101.0, low: 99.0, close: 100.5, volume: 12.0 },
        None,
    )?;
    let _ = outcome;
    Ok(())
}
```

## Tamanho, paletas e compatibilidade

- O tamanho mínimo do terminal é `30x12`; áreas menores mostram `terminal too small (need at least 30x12)` em vez de desenhar. Rótulos CJK largos são truncados na borda de recorte e células de continuação de glifos largos são ignoradas nos instantâneos de texto e ANSI.
- Cores de marcador: `OverlayColor::Custom` renderiza diretamente com truecolor; nos modos de 256 cores, 16 cores e monocromático é quantizado pelas regras existentes de paleta do terminal. Formas de marcador, seleção de painel e prevenção por painel vêm do layout compartilhado do core.
- `TuiApp` nunca cria um terminal, lê eventos ou toca arquivos, e nunca depende de GPUI ou crossterm. Somente `klinegp-cli` possui o ciclo de vida do terminal, a captura de mouse e o loop de eventos crossterm.
- Compatibilidade: `Input` agora é `#[non_exhaustive]` e ganhou `CursorLeft`, `CursorRight`, `CursorUp`, `CursorDown`, `ClearCursor`, `TogglePlayback`, `CycleSpeed`, `ToggleTheme` e `CyclePeriod`; `PointerInput` é uma nova enumeração pública. Um `match` a jusante sobre `Input` precisa de um braço curinga. Desde a 0.8.0, literais de `ChartMarker` precisam de `pane` e `MarkerStyle` usa `{ color: OverlayColor, shape: MarkerShape }`; veja [Versões e compatibilidade](migration.md). Os bytes de saída padrão de `--once`/`--ansi` permanecem idênticos a 0.5.0. Desde a 0.9.0 `TuiApp` ganha `time_zone()` e `set_time_zone(zone) -> bool`; `ChartConfig` e as visualizações do GPUI expõem o mesmo ajuste no nível do gráfico. Não há seletor de fuso horário nem flag de CLI, e a saída padrão em UTC fixo permanece inalterada.

## Não suportado (fora do escopo)

- Sem criação, arraste, alças, edição de âncora ou texto nem persistência de Overlays no terminal; os Overlays continuam pertencendo ao host e são persistidos por ele.
- Sem diálogo de parâmetros, sem cartão de detalhe de Marker fixo, sem navegação de marcadores por teclado (`[`/`]` existem apenas no GPUI), sem vinculação de visualizações por `ChartLinkGroup`, sem interação completa de arraste/roda e sem paridade de pixels com o GPUI. O `marker_store` não está integrado à CLI/TUI; os hosts podem usá-lo diretamente antes de chamar `replace_markers`. A TUI não tem seletor de fuso horário nem flag de CLI para fuso horário (os hosts definem um deslocamento fixo ou resolvedor personalizado via programação; consulte [Eixos e formatação](axes-and-formatting.md)).
- Sem dados de mercado integrados, sem fluxo em tempo real ou protocolo de negociação e sem troca de símbolo em tempo de execução na CLI. A demo TUI do navegador expõe o mesmo estado de aplicação somente leitura pelo próprio bridge de host.

Relacionado: [Capacidades](capabilities.md), [Primeiros passos](getting-started.md), [Desenho e Overlays](overlays.md), [Marcadores de evento](markers.md), [Interação e atalhos](interaction.md), [Versões e compatibilidade](migration.md), [Demo Web](web-demo.md).
