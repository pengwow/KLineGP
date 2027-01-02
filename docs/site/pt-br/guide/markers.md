---
title: Marcadores de eventos
description: Marcadores de eventos somente leitura de propriedade do host — painéis ChartMarker, formas Bubble/Dot/Flag, JSON do marker_store, estatísticas de layout, validação e navegação por teclado.
---

# Marcadores de eventos

A camada de marcadores de eventos desenha anotações opcionais somente leitura que o host possui e fornece. Os marcadores são dados de exibição: cada `ChartMarker` nomeia o painel a que pertence por `pane` (padrão `PaneId(0)`, o painel de preços principal), então um marcador pode se fixar ao painel principal ou a qualquer painel de indicador/volume no layout efetivo. Eles são totalmente separados de `Overlay`, da barra de ferramentas de desenho e de `overlay_store`, e não carregam semântica integrada de compra, venda, ordem ou estratégia.

## Posicionamento

- O host possui os dados dos marcadores e passa uma lista completa para a visualização. Nada é exibido até que o host chame `replace_markers`.
- Os marcadores são dados de exibição puros e nunca entram na lista de `Overlay`, nas ferramentas de desenho, em `overlay_store` nem em `workspace_store`.
- Um marcador é desenhado apenas quando seu `pane` existe no layout efetivo, tem uma área de plotagem válida e tem um `PriceScale` primário. Painéis desconhecidos, painéis ocultados ao maximizar outro painel e painéis sem escala de preços primária são ignorados nesse quadro (veja [Estatísticas de layout](#estatisticas-de-layout)).
- A visualização nunca aloca IDs de marcador, reescreve a lista, ordena-a nem a persiste; o host atribui os IDs e mantém sua própria ordem.

## Modelo de dados

`ChartMarker` é a unidade de dados. Seus campos são:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `MarkerId` | Identificador estável atribuído pelo host (`MarkerId(pub u64)`); deve ser único dentro da lista. |
| `pane` | `PaneId` | Painel ao qual o marcador pertence; `PaneId(0)` é o painel de preços principal. `ChartMarker::new` define `PaneId(0)`; `with_pane(pane)` altera isso. |
| `anchor` | `MarkerAnchor` | Onde o marcador se fixa: no ponto máximo ou mínimo de uma barra, ou em um ponto exato de tempo e preço. |
| `label` | `String` | Texto curto mostrado dentro das formas Bubble/Flag; para Dot não é desenhado, mas continua sendo o fallback do título do cartão de detalhe. |
| `style` | `MarkerStyle` | Cor (`OverlayColor`) e forma (`MarkerShape`). |
| `detail` | `Option<MarkerDetail>` | Texto estruturado opcional para o resumo ao passar o mouse e o detalhe fixado; marcadores sem detalhe não são interativos. |

`MarkerAnchor` escolhe um de dois modos de fixação:

| Variante | Campos | Significado |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | Fixa-se à máxima ou à mínima da barra cujo timestamp é exatamente `time_ms`. Se nenhuma barra na `Series` atual tiver esse timestamp exato, o marcador é ignorado apenas naquele quadro. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | Fixa-se a um ponto exato de tempo contínuo e preço usando a escala de preços primária do painel. |

Tipos de apoio:

- `MarkerSide::{Above, Below}` coloca o marcador acima ou abaixo da âncora; uma âncora `Bar` usa a máxima da barra para `Above` e sua mínima para `Below`.
- `MarkerStyle { color: OverlayColor, shape: MarkerShape }` seleciona a cor e a forma. `MarkerStyle::default()` é `OverlayColor::Palette(0)` com `MarkerShape::Bubble`. `MarkerStyle::validate()` aceita `OverlayColor::Palette(index)` com `index < 8` e qualquer RGBA `OverlayColor::Custom(Color)`; um índice de paleta fora do intervalo mapeia para `MarkerError::InvalidColorIndex { color_index }`. O campo legado `color_index: u8` foi removido na 0.8.0 — use `color: OverlayColor::Palette(n)`.
- `MarkerShape::{Bubble, Dot, Flag}`: `Bubble` (padrão) é o rótulo em cápsula arredondada; `Dot` é um ponto fixo 8×8 na âncora; `Flag` é um rótulo retangular compacto com preenchimento. Veja [Layout e prevenção de colisões](#layout-e-prevencao-de-colisoes) para a geometria e as regras de prevenção.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` contém o texto do cartão. Um `title` ausente recai no `label` do marcador; um `summary` ausente usa a primeira entrada de `lines`; pelo menos um item de texto deve estar presente.

`ChartMarker::new(id, anchor, label)` constrói e valida um marcador com `pane: PaneId(0)`, estilo padrão e sem detalhe. `with_pane`, `with_style` e `with_detail` anexam esses valores; `validate()` verifica cada campo.

## Limites de validação

| Regra | Limite |
|---|---|
| ID do marcador | Único dentro da lista; IDs duplicados falham com `MarkerError::DuplicateId`. |
| Rótulo do balão | Texto de uma única linha, não vazio e sem caracteres de controle, com no máximo 32 caracteres. |
| Título do detalhe | No máximo 64 caracteres. |
| Resumo do detalhe | No máximo 120 caracteres. |
| Linhas do detalhe | No máximo 8 entradas, cada uma com no máximo 160 caracteres. |
| Cor | `MarkerStyle::color` deve passar em `OverlayColor::validate()`: `Palette(index)` exige `index < 8`, caso contrário `MarkerError::InvalidColorIndex { color_index }`; RGBA `Custom` é sempre aceito. |
| Números da âncora | `time_ms` e `price` devem ser finitos; caso contrário, `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` valida cada marcador e rejeita IDs duplicados, retornando o primeiro erro. Os erros podem identificar campos por `MarkerTextField::{Label, Title, Summary, DetailLine}` e `MarkerAnchorField::{TimeMs, Price}`. O campo `pane` não é validado por `validate_markers`: `MarkerError` não ganha variante de painel, e o layout ignora painéis indisponíveis no layout efetivo.

| Variante de `MarkerError` | Significado |
|---|---|
| `DuplicateId { id }` | O mesmo `MarkerId` aparece mais de uma vez na lista. |
| `InvalidLabel` | O rótulo está vazio, contém apenas espaços, tem várias linhas ou contém caracteres de controle. |
| `InvalidDetail` | O detalhe não contém texto, tem uma linha em branco ou com caracteres de controle, ou tem linhas demais. |
| `TextTooLong { field, max_chars }` | Um campo de texto excede seu limite de caracteres. |
| `InvalidColorIndex { color_index }` | O índice de paleta é 8 ou maior. |
| `NonFiniteAnchor { field }` | Uma coordenada da âncora não é finita. |

## Envio e validação

| Método da visualização | Comportamento |
|---|---|
| `replace_markers(markers, cx)` | Valida primeiro a lista completa com `validate_markers` e retorna `Result<(), MarkerError>`. Em caso de falha, os marcadores antigos, o estado de interação, o cache e os eventos permanecem inalterados. Uma lista idêntica não faz nada. Em caso de sucesso, a revisão dos marcadores aumenta; IDs em hover ou fixados sobrevivem apenas se o ID ainda existir e ainda tiver um `MarkerDetail`, e um marcador fixado existente limpa o marcador em hover. |
| `clear_markers(cx)` | Limpa todos os marcadores mais o estado de hover e fixado; retorna `false` quando a lista já está vazia. |
| `markers()` | Retorna os marcadores atuais na ordem do host; vazio até `replace_markers` ser chamado. |
| `marker_layout_stats()` | Retorna `MarkerLayoutStats` da cena construída mais recentemente; valores padrão antes de qualquer cena ser construída (`KLineChartView` do GPUI). |
| `hovered_marker()` | ID do marcador exibindo um resumo de hover no momento, ou `None`. |
| `active_marker()` | ID do marcador cujo cartão de detalhes está fixado, ou `None`. |
| `dismiss_marker_detail(cx)` | Fecha apenas o cartão de detalhes fixado; retorna `false` quando nenhum marcador está fixado. Não modifica a lista de marcadores nem define um marcador em hover. |

- A validação é transacional: a visualização calcula e valida a lista inteira antes de tocar em qualquer estado, então um único marcador inválido rejeita todo o envio.
- A visualização mantém a ordem do host e nunca realoca nem reordena IDs.
- Um envio bem-sucedido invalida o cache da cena, solicita uma repintura e emite os eventos de marcadores apropriados.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide, MarkerStyle, OverlayColor, PaneId};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_pane(PaneId(1))
.with_style(MarkerStyle {
    color: OverlayColor::Palette(3),
    shape: MarkerShape::Flag,
})
.with_detail(MarkerDetail {
    title: Some("Q4 earnings".to_owned()),
    summary: Some("Revenue beat guidance".to_owned()),
    lines: vec![
        "Revenue +12% year over year".to_owned(),
        "Guidance raised".to_owned(),
    ],
});

view.replace_markers(vec![marker], cx).expect("valid markers");
```

## Layout e prevenção de colisões

`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)` dispõe cada painel efetivo; `layout_marker_frame` e `layout_marker_bubbles` permanecem invólucros de painel único para `PaneId(0)`. Todas as coordenadas estão em pixels lógicos locais à cena.

- **Bubble** (padrão): texto de 12px, altura de 22px, preenchimento esquerdo/direito de 8px, raio de canto de 11px, um espaço de 8px até a âncora e uma linha líder de 1px. O rótulo é centralizado no x da âncora e limitado a 4px dentro da área de plotagem horizontalmente; o topo Above é `anchor.y - 8 - 22`, o topo Below é `anchor.y + 8`. Bubble é uma forma de rótulo e participa da prevenção.
- **Dot**: um ponto fixo `8 × 8` (raio 4) centralizado na projeção da âncora. Não desenha texto nem linha líder, não evita nem empurra outras formas, e seu retângulo de acerto é a caixa delimitadora do ponto. Seu `label` ainda é obrigatório e é usado como fallback do título do cartão de detalhe.
- **Flag**: um rótulo retangular compacto, altura de 18px, preenchimento esquerdo/direito de 6px, raio de canto de 2px, centralizado no x da âncora e limitado a 4px dentro da área de plotagem horizontalmente; usa o mesmo espaço de 8px e a mesma linha líder de 1px da âncora ao rótulo que Bubble. Flag é uma forma de rótulo e participa da prevenção.
- Constantes de geometria exportadas por `klinegp-core`: `MARKER_DOT_DIAMETER` (8.0), `MARKER_FLAG_HEIGHT` (18.0), `MARKER_FLAG_PAD_X` (6.0), `MARKER_FLAG_RADIUS` (2.0), `MARKER_BUBBLE_HEIGHT` (22.0), `MARKER_BUBBLE_PAD_X` (8.0), `MARKER_BUBBLE_RADIUS` (11.0), `MARKER_ANCHOR_GAP` (8.0), `MARKER_STACK_GAP` (4.0), `MARKER_EDGE_MARGIN` (4.0) e `MARKER_LEADER_WIDTH` (1.0).
- A prevenção é agrupada por `(pane, side)`: marcadores em painéis diferentes nunca colidem, e cada painel se divide em grupos `Above` e `Below`. As formas de rótulo (Bubble e Flag) são posicionadas uma a uma na **ordem da lista do host**; quando um retângulo intersecciona um já posicionado, ele é empurrado para longe da âncora até se livrar ou exceder o recuo de 4px da área de plotagem. Para alturas iguais, cada passo equivale à altura da própria forma mais `MARKER_STACK_GAP` (26px para Bubble, 22px para Flag); com alturas mistas, a borda externa do bloqueador é a base: topo Above = `blocker.top - MARKER_STACK_GAP - own height`, topo Below = `blocker.bottom + MARKER_STACK_GAP`, mantendo pelo menos 4px entre vizinhos. Um marcador sem espaço é ignorado nesse quadro (`no_slot`); ele nunca troca de lado nem move uma forma já posicionada. Dot não evita nem bloqueia outras formas, então pontos e rótulos podem se sobrepor.
- Um rótulo mais largo que `plot.width - 2 × 4px` é ignorado e contado como `too_wide`.
- `MarkerFrameLayout.bubbles` mantém seu nome e contém toda forma de marcador posicionada: ordenadas pela ordem efetiva dos painéis, depois pela ordem da lista do host dentro de cada painel (a forma não reordena marcadores). `hit_marker_bubble` pesquisa essa lista em ordem reversa, então a forma visualmente mais ao topo vence. O teste de acerto usa o layout final, então os retângulos de desenho e de acerto nunca divergem.
- No máximo um cartão de detalhe é disposto por quadro; o ativo vence o de hover. O cartão é posicionado dentro da área de plotagem do painel proprietário com as regras existentes (14px à direita da forma, à esquerda quando não cabe, depois limitado a margem de 6px), e sua cor de destaque/borda usa o `OverlayColor` resolvido do marcador; dimensionamento e truncamento de texto não mudam.
- Os motivos de ignorar são por quadro e nunca modificam a lista do host. Prioridade por marcador: `unknown_pane` (painel fora do layout efetivo ou sem `PriceScale` primário) → `missing_bar` (âncora Bar sem timestamp exato / dados ausentes) → `non_finite_anchor` (projeção não finita) → `outside_plot` (âncora fora da área de plotagem do painel) → apenas formas de rótulo: `too_wide` → `no_slot`.

## Estatísticas de layout

`MarkerLayoutStats` é produzido a cada quadro e exposto como `MarkerFrameLayout.stats`; `KLineChartView::marker_layout_stats()` retorna as estatísticas da cena construída mais recentemente (valores padrão antes de qualquer cena).

| Campo | Significado |
|---|---|
| `total` | Marcadores na lista do host. |
| `placed` | Formas posicionadas neste quadro. |
| `skipped` | Marcadores ignorados neste quadro. |
| `bubbles` / `dots` / `flags` | Formas posicionadas por forma. |
| `skipped_unknown_pane` | Painel ausente do layout efetivo ou sem escala primária. |
| `skipped_missing_bar` | Âncora Bar sem timestamp exato ou com dados ausentes. |
| `skipped_non_finite_anchor` | Projeção/conversão não finita (incluindo um viewport não finito). |
| `skipped_outside_plot` | Âncora fora da área de plotagem do seu painel; um `bar_width` finito não positivo também é classificado aqui. |
| `skipped_too_wide` | Forma de rótulo mais larga que o recuo da área de plotagem permite. |
| `skipped_no_slot` | Nenhuma posição de prevenção dentro da área de plotagem. |
| `max_stack_depth` | Maior número de formas de rótulo posicionadas com sucesso em um `(pane, side)`, incluindo a primeira; 0 sem formas de rótulo. É uma contagem de posicionamento, não uma afirmação sobre a profundidade da cadeia de colisão. |

- Invariantes para todo quadro: `total == placed + skipped`, `skipped == sum of skipped_* fields`, e `placed == bubbles + dots + flags`.
- Ciclo de vida: `layout_marker_frame*` anexa as estatísticas a `MarkerFrameLayout.stats`; `BuiltScene.marker_layout` as armazena em cache com a cena. `replace_markers`/`clear_markers` e mudanças de viewport não redefinem as estatísticas; elas se atualizam após a próxima pré-pintura bem-sucedida. Uma mudança de layout que limpa o cache de cena retorna valores padrão até essa cena ser reconstruída.

## Interação

- Apenas marcadores com um `MarkerDetail` são interativos. Marcadores sem detalhe ainda desenham, mas ignoram o hover e o clique.
- Passar o mouse sobre um marcador interativo posicionado mostra um cartão de resumo; o retângulo de acerto é o retângulo final da forma (a caixa delimitadora do ponto para Dot). Um clique esquerdo fixa o marcador e abre o cartão completo com título, resumo e cada linha de detalhe.
- Clicar em outro marcador interativo troca o marcador fixado. Clicar no marcador fixado atualmente o desfixa e retorna ao hover.
- Um clique dentro do cartão é consumido e mantém o cartão aberto. Um clique fora ou `Escape` fecha o cartão fixado.
- Enquanto um cartão de marcador está visível, o tooltip OHLC é suprimido; após o fechamento do cartão, o `TooltipFormatter` original retorna.
- Sair com o ponteiro ou perder o foco limpa apenas o hover e mantém o marcador fixado.
- Quando um marcador é removido, perde seu detalhe ou não pode ser desenhado (ignorado, fora da tela ou sem espaço), o estado inválido de hover ou fixado é limpo sem reescrever a lista do host.
- **Navegação por teclado** (GPUI): `HotkeyAction::PreviousMarker` e `HotkeyAction::NextMarker` são vinculados a `[` e `]` por padrão entre teclas não modificadas. O conjunto navegável são os marcadores posicionados no layout atual (qualquer forma, qualquer painel) que carregam um `MarkerDetail`; eles são ordenados por tempo da âncora de forma ascendente com empates seguindo a ordem da lista do host, com envoltura em ambas as extremidades. Com um marcador ativo dentro do conjunto, Anterior/Próximo move-se para seu vizinho; sem um (ou quando o marcador ativo está obsoleto ou não está no conjunto), Próximo seleciona o primeiro e Anterior o último. Selecionar define `active_marker`, limpa `hovered_marker` e emite o evento `MarkerInteractionChanged` existente uma vez; não grava no histórico nem altera o viewport ou os Overlays. Sem alvo, a tecla não é consumida. Cartões fixados seguem as regras existentes de cartão/cessão de entrada (`marker_cards_allowed`); veja [Interação e atalhos](interaction.md).

## Persistência: `marker_store`

`klinegp::marker_store` (também reexportado na raiz do crate `klinegp`) converte uma lista completa de marcadores em JSON versionado e de volta. É um codec puro: não realiza E/S de arquivos, não carrega automaticamente e nunca chama `replace_markers` em uma visualização.

- `MARKER_FORMAT_VERSION = 1`; o documento é `{"version":1,"markers":[...]}` com um objeto por `ChartMarker` usando os campos `id`, `pane`, `anchor`, `label`, `style` e `detail`. Formas JSON: âncoras `{"bar":{"time_ms":...,"side":"above"}}` ou `{"point":{"time_ms":...,"price":...,"side":"below"}}`; estilo `{"color":{"palette":2},"shape":"bubble"}` ou `{"color":{"custom":{"r":...,"g":...,"b":...,"a":...}},"shape":"dot"}`; lados e formas usam snake_case (`above`/`below`, `bubble`/`dot`/`flag`).
- API pública: `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` com `new` e `validate`, `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` e `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`; `index` é a posição baseada em zero em `markers`.
- Estritude: apenas `version == 1` é aceito (`0` e `2+` retornam `UnsupportedVersion`); campos desconhecidos são rejeitados em todos os níveis (envelope, marcador, estilo, detalhe e dentro das cargas de `MarkerAnchor`), assim como rótulos de enum desconhecidos e campos ausentes. A validação corresponde ao `overlay_store`: versão primeiro, depois uma única passagem sobre `markers` que valida o marcador em seu índice baseado em zero e verifica seu id contra entradas anteriores; a primeira falha vence (`InvalidMarker { index, source }` ou `DuplicateId { index, id }` para a entrada posterior). `serialize_markers` valida primeiro; qualquer falha retorna `Err` e nenhuma lista parcial ou JSON.
- O `marker_store` v1 é um formato novo sem versões mais antigas para migrar. `overlay_store` v1/v2 permanecem inalterados, `workspace_store` grava a v2 e continua lendo a v1, e os marcadores não fazem parte dos instantâneos do workspace.

## Regras de cessão

A interação dos marcadores cede a interações de maior prioridade:

- Uma ferramenta de desenho ativa, objetos ou handles de Overlay e qualquer sessão ativa de desenho ou arraste.
- Arraste de divisores entre painéis, um diálogo de parâmetros aberto e o painel de estilo dos Overlays.
- Um menu de barra de ferramentas agrupada expandido.

Enquanto qualquer um deles estiver ativo, o hover é limpo e os cliques passam para o caminho normal de teste de acerto. O diálogo de parâmetros e a entrada hexadecimal do painel de estilo consomem a entrada de teclado antes dos atalhos, então `[`/`]` não navegam enquanto estiverem ativos; com o menu de barra de ferramentas agrupada expandido, a navegação de marcadores ainda seleciona um marcador ativo quando existe um alvo, mas o cartão fixado permanece oculto enquanto `marker_cards_allowed` for falso (diálogo de parâmetros, menu agrupado ou painel de estilo aberto), correspondendo às regras existentes de cessão de cartão.

## Eventos

As mudanças de marcadores são relatadas por duas variantes de `ChartEvent`:

- `MarkersChanged { markers: Vec<ChartMarker> }` dispara quando `replace_markers` ou `clear_markers` muda de fato a lista; a carga útil carrega os novos campos (`pane`, `style.color`, `style.shape`).
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` dispara quando o estado de hover ou fixado muda, incluindo a navegação por teclado.

Consulte [Eventos](events.md) para cargas úteis, ordem de despacho e APIs de assinatura. Hosts que nunca chamam `replace_markers` não recebem eventos de marcadores. Grupos de vinculação nunca trocam marcadores, marcadores ativos ou cartões.

## Limites

- Os marcadores são somente leitura: não há criação, edição, arraste ou exclusão de marcadores a partir do gráfico.
- Os marcadores podem ter como alvo qualquer painel no layout efetivo, mas a ancoragem usa apenas o eixo de preços primário desse painel; eixos Y secundários não ancoram marcadores. Painéis ocultados ao maximizar outro painel são ignorados no quadro.
- Apenas as três formas integradas estão disponíveis (`Bubble`, `Dot`, `Flag`); não há formas personalizadas, ícones, imagens, texto rico ou animações, e Dot intencionalmente não desenha texto de rótulo.
- As cores são `OverlayColor::Palette(index)` para a `series_palette` de 8 cores ou RGBA `OverlayColor::Custom(Color)`.
- A navegação por teclado (`[`/`]`), os cartões de resumo de hover e os cartões de detalhe fixados existem apenas no GPUI; a TUI acompanha o estado de hover de marcadores sem desenhar um cartão de resumo de hover, e não tem cartão de detalhe fixo, navegação de marcadores por teclado nem vinculação `ChartLinkGroup` (veja [Terminal TUI](terminal.md)). Não há foco com Tab, semântica de acessibilidade por marcador nem API programática de abrir/selecionar.
- Os marcadores não são escritos em `overlay_store` nem em `workspace_store`. Após a `Series` mudar, o host deve reenviar os marcadores segundo a semântica de tempo; âncoras obsoletas são ignoradas no quadro. Use `marker_store` (lado do host) se a persistência for necessária.
- O texto do cartão usa larguras estimadas e truncamento, sem rolagem; marcadores densos podem ser ignorados nas bordas da área de plotagem.

## Relacionado

- [Eventos](events.md) — os 16 eventos do gráfico e como os eventos de marcadores são despachados.
- [Desenho e Overlays](overlays.md) — objetos desenhados pelo usuário, separados dos marcadores somente leitura.
- [Capacidades](capabilities.md) — a superfície completa de recursos e os limites globais.
- [Referência da API View](api-view.md) — os métodos agrupados de marcadores e `marker_layout_stats()` em `KLineChartView`.
- [Interação e atalhos](interaction.md) — vinculações padrão `[`/`]` e vinculação `ChartLinkGroup`.
