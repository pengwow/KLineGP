---
title: Versões e compatibilidade
description: Política de versões, as mudanças incompatíveis de ChartEvent e Layer em 0.2.0, novas APIs de marcadores de eventos e etapas de atualização.
---

# Versões e compatibilidade

O KLineGP segue o versionamento semântico. A versão atual é `0.2.0` (2026-12-25); a primeira versão pública foi `0.1.0` (2026-12-22). Como a versão ainda está abaixo de 1.0, uma versão menor pode incluir mudanças incompatíveis de API. Esta página lista o que mudou em `0.2.0`, quais mudanças quebram o código-fonte e como atualizar um host.

## Política de versões

- As versões seguem `SemVer`. Antes de `1.0.0`, versões menores podem incluir mudanças incompatíveis de API, e versões de correção são reservadas para fixes.
- A versão atual é `0.2.0` (lançada em 2026-12-25); a primeira versão pública é `0.1.0` (lançada em 2026-12-22).
- O histórico de versões e as notas por versão ficam no [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) do repositório.
- As assinaturas de API da versão lançada são publicadas em [docs.rs/klinegp](https://docs.rs/klinegp) e [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Compatibilidade do 0.3 (não publicado)

A próxima versão menor (0.3, não publicada) introduz as seguintes mudanças no nível do código-fonte. A versão publicada atual continua sendo `0.2.0`.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` e `Period` agora são `#[non_exhaustive]`. Correspondências exaustivas no código downstream devem adicionar um braço curinga (`_`).
- `Period` adiciona `Second1`, `Second5`, `Second15`, `Second30`, `Year1` e `Custom(PeriodSpec)`, junto com os novos tipos públicos `PeriodSpec { unit: PeriodUnit, span: u32 }` e `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`. Valores JSON de período existentes como `"Min1"` continuam legíveis; períodos personalizados usam o formato externo com tag `{"Custom":{"unit":"Minute","span":2}}`. Como `Custom(PeriodSpec)` carrega dados, `Period` deixou de ser um enum sem campos: conversões inteiras como `period as u8` não compilam mais. Substitua-as por um `match` explícito (como o mapeamento `tag` abaixo), `label()` ou serde.
- `DisplayOptions` ganha `volume_precision: Option<u8>` entre `price_precision` e `group_thousands`. Qualquer literal de estrutura completo deve adicionar o campo ou usar `..Default::default()`. O mesmo vale para padrões de desestruturação exaustivos: adicione o campo ou use `..`.
- `SymbolMeta` é exportado do crate core e da fachada, e a visualização adiciona `set_symbol_meta(meta, cx)` e `symbol_meta()`. `set_symbol_meta` limita ambos os campos de precisão a `0..=12`; um valor normalizado igual retorna `false` sem invalidar o cache de cena, incrementar `ui_revision` ou notificar. Uma alteração invalida o cache, incrementa `ui_revision` e notifica. `set_data` e um `switch_symbol` bem-sucedido limpam os metadados, `switch_period` os preserva, e uma troca de símbolo que falha por falta de loader os mantém inalterados. `SymbolMeta::display_name` afeta apenas o resumo de acessibilidade. `DisplayOptions::with_symbol_meta` é o único ponto de mesclagem: a precisão do símbolo tem prioridade e as opções globais servem de fallback.
- `ChartConfig` ganha dois campos `bool` no final: `zoom_enabled` e `scroll_enabled`, ambos com padrão `true`. Literais de estrutura completos devem adicionar ambos os campos ou usar `..Default::default()` (ou outra base como `ChartConfig::single_pane()`); padrões de desestruturação exaustivos devem adicioná-los ou usar `..`. Ambos podem ser alternados em tempo de execução pelos getters e setters da visualização sem repintar. `PaneInsert` e os novos métodos de painel, Overlay e viewport são APIs aditivas; a versão JSON de `overlay_store` não muda.
- `ChartEvent` (já `#[non_exhaustive]`) acrescenta quatro variantes após `RealtimeStatusChanged`: `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` e `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, com o novo tipo público `ViewportActionKind { Zoom, Scroll }`. Correspondências existentes com um braço curinga continuam compilando, e os sete tipos de evento existentes mais `RealtimeStatusChanged` mantêm sua semântica e ordem relativa. `set_pane_height_ratio` agora emite `PanesChanged` em caso de sucesso. Chamadas programáticas `zoom_at_*` e `scroll_*` (incluindo `scroll_to_real_time`) agora emitem `ViewportAction` após `VisibleRangeChanged` quando o viewport muda de fato; `set_viewport` continua emitindo apenas `VisibleRangeChanged`. Sem mudanças em Cargo, versão ou `overlay_store`.

Exemplo de migração:

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let effective = display.with_symbol_meta(Some(&SymbolMeta {
    price_precision: Some(4),
    ..Default::default()
}));
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let label = period.label();
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

## Mudanças incompatíveis em 0.2.0

A versão `0.2.0` acrescenta a camada de marcadores de eventos somente leitura, o que introduz duas mudanças incompatíveis em nível de código-fonte para o código a jusante que faz correspondência exaustiva:

- `ChartEvent` ganha duas novas variantes, `MarkersChanged` e `MarkerInteractionChanged`. Um `match` exaustivo a jusante sobre `ChartEvent` deve acrescentar ramos para ambas as variantes ou um ramo curinga.
- `Layer` ganha uma nova variante `Marker`. Um `match` exaustivo a jusante sobre `Layer` deve acrescentar um ramo `Layer::Marker`. Os balões de marcador são desenhados em `Layer::Marker`, enquanto as linhas líder permanecem em `Layer::Overlay` e os cartões de detalhe em `Layer::Tooltip`.
- A ordem de despacho dos eventos é estendida, não reordenada: os cinco tipos de evento originais mantêm sua ordem relativa, e os dois eventos de marcadores são acrescentados depois de `OverlayToolChanged`, primeiro `MarkersChanged` e depois `MarkerInteractionChanged`. O instantâneo de eventos armazena apenas a revisão dos marcadores e os IDs de interação de marcadores.

## Adicionado em 0.2.0

- Tipos e auxiliares de marcadores somente leitura exportados tanto de `klinegp-core` quanto da fachada `klinegp`: `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` e `Point`), `MarkerSide` (`Above` e `Below`), `MarkerStyle` (índice de paleta do tema 0..8), `MarkerDetail` e `MarkerError`, além de `validate_markers` e dos auxiliares de layout e teste de acerto para balões, cartões e quadros.
- Novas APIs de marcadores da visualização:

| Método da visualização | Comportamento |
|---|---|
| `markers` | Retorna os marcadores atuais na ordem do host; vazio até o host enviar uma lista. |
| `replace_markers` | Valida e substitui de forma transacional a lista completa de marcadores; uma lista idêntica não faz nada. |
| `clear_markers` | Limpa os marcadores mais o estado de hover e de detalhe fixado. |
| `hovered_marker` | ID do marcador exibindo um resumo de hover no momento, se houver. |
| `active_marker` | ID do marcador cujo cartão de detalhes está fixado, se houver. |
| `dismiss_marker_detail` | Fecha apenas o cartão de detalhes fixado sem alterar a lista de marcadores. |

- A bancada de gráfico único do `preview-web` mostra marcadores de exemplo sintéticos de propriedade do host, rotulados como "Example markers · not strategy signals" / "示例标记，非策略信号". A visualização em matriz e a prévia de desktop permanecem inalteradas.
- `0.2.0` também acrescenta itens públicos do eixo de preços para viewports estreitos, incluindo `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle` e auxiliares de construção de cena com o sufixo `_with_style`. A lista completa está no CHANGELOG e em docs.rs.

## Etapas de atualização

1. Atualize as versões das dependências. Use `klinegp = "0.2.0"` e fixe `gpui = "=0.3.0"`; um host que só precisa do núcleo de cálculo pode depender apenas de `klinegp-core = "0.2.0"`.
2. Corrija as correspondências exaustivas sobre `ChartEvent` acrescentando as duas variantes de marcadores (ou um ramo curinga), e acrescente um ramo `Layer::Marker` a qualquer correspondência exaustiva sobre `Layer`.
3. Se você não usa marcadores de eventos, nenhuma outra mudança é necessária: você não recebe eventos nem primitivas de cena novos, e o comportamento existente de `SimpleAnnotation` / `SimpleTag`, das ferramentas de desenho, do editor de estilo, da barra de ferramentas agrupada, do JSON de `overlay_store` v1 e do `TooltipFormatter` permanece inalterado.
4. Se quiser adotar os marcadores, leia [Marcadores de eventos](markers.md) e [Eventos](events.md), envie os dados com `replace_markers` e lembre-se de que os marcadores são dados de exibição somente leitura que não são escritos em `overlay_store`.
5. Consulte o CHANGELOG e docs.rs para a lista completa de adições. O JSON de `overlay_store` v1 não requer migração.

A correção da correspondência exaustiva para `ChartEvent` é assim:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibilidade e plataforma

- Conjunto de ferramentas: Rust 1.100.0 com edition 2024. O GPUI está fixado em `gpui = "=0.3.0"`.
- Verificação do ambiente de lançamento: apenas macOS arm64; outras plataformas não foram verificadas.
- Licença: Apache-2.0.
- Persistência: o JSON de `overlay_store` v1 não mudou e não requer migração.

## Antes de 0.1.0

Não existia API pública anterior, então não há compromisso de migração para versões anteriores a `0.1.0`.

## Relacionado

- [Primeiros passos](getting-started.md) — instalar `0.2.0` e corresponder ao conjunto de ferramentas fixado.
- [Capacidades](capabilities.md) — a superfície completa de recursos e os limites conhecidos.
- [Marcadores de eventos](markers.md) — modelo de dados, validação, interação e limites dos marcadores.
- [Eventos](events.md) — cargas úteis de `ChartEvent`, ordem de despacho e assinaturas.
