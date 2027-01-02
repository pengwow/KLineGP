---
title: Desenho e Overlays
description: Os 18 overlays integrados, semântica das âncoras, edição e encaixe, opções de estilo, barras de ferramentas, persistência JSON versionada do overlay_store, seleção, histórico e área de transferência.
---

# Desenho e Overlays

O KLineGP inclui 18 ferramentas Overlay integradas para desenhar sobre o gráfico. Cada Overlay é armazenado como âncoras em coordenadas de dados (tempo em milissegundos UTC mais preço em unidades brutas), nunca como pixels de tela, então permanece preso às barras corretas ao rolar, fazer zoom, redimensionar e prefixar histórico. A barra de ferramentas de desenho e o painel de estilo do Overlay selecionado são ativados explicitamente via `ChartConfig` e ficam desligados por padrão. Os marcadores de eventos são uma camada separada somente leitura e não são Overlays; nunca são gravados em `overlay_store`.

## Ferramentas integradas

`OverlayKind::ALL` lista as 18 ferramentas na ordem da barra de ferramentas. As contagens de âncoras correspondem a `OverlayKind::anchor_count()`; `Brush` tem comprimento variável (`is_freehand()`), as demais são fixas.

| Kind | Âncoras | Descrição |
|---|---|---|
| `TrendLine` | 2 | Segmento de tendência entre duas âncoras. |
| `Ray` | 2 | Raio que começa na primeira âncora e se estende pela segunda. |
| `HorizontalLine` | 1 | Linha horizontal no preço da âncora através da área de plotagem principal. |
| `VerticalLine` | 1 | Linha vertical no tempo da âncora através da área de plotagem principal. |
| `Rect` | 2 | Retângulo alinhado aos eixos; suporta `fill`. |
| `Fibonacci` | 2 | Níveis de extensão de Fibonacci (0, 0.618, 1, 1.272, 1.618, 2.618); suporta `fill` e rótulos de porcentagem. |
| `FibRetracement` | 2 | Níveis de retração de Fibonacci (0, 0.236, 0.382, 0.5, 0.618, 0.786, 1); suporta `fill` e rótulos de porcentagem. |
| `HorizontalRay` | 2 | Raio horizontal: começa na primeira âncora, a segunda âncora escolhe esquerda ou direita. |
| `HorizontalSegment` | 2 | Segmento horizontal: preço da primeira âncora, extensão horizontal entre os tempos das duas âncoras. |
| `VerticalRay` | 2 | Raio vertical: começa na primeira âncora, a segunda âncora escolhe cima ou baixo. |
| `VerticalSegment` | 2 | Segmento vertical: tempo da primeira âncora, extensão vertical entre os preços das duas âncoras. |
| `StraightLine` | 2 | Linha infinita em ambas as direções, recortada na área de plotagem principal. |
| `PriceLine` | 1 | Linha de preço através da área de plotagem principal com uma etiqueta de valor formatada no eixo de preços. |
| `ParallelChannel` | 3 | Canal paralelo: as duas primeiras âncoras definem a linha de base, a terceira define a linha paralela; suporta `fill`. |
| `ParallelStraightLine` | 3 | Linhas retas paralelas: as duas primeiras âncoras definem a primeira linha infinita, a terceira define a paralela. |
| `Brush` | 1..=1024 | Pincel à mão livre: uma sequência contínua de âncoras de tempo/preço, sem alças por ponto; o traço inteiro pode ser arrastado, bloqueado, ocultado ou excluído. |
| `SimpleAnnotation` | 1 | Anotação de texto: ponto de âncora, linha guia e texto sem fundo; linha única, até 160 caracteres. |
| `SimpleTag` | 1 | Etiqueta: ponto de âncora, linha guia e uma etiqueta arredondada com fundo na cor do tema; linha única, até 160 caracteres. |

Em `HorizontalRay` e `VerticalRay`, a segunda âncora só escolhe a direção (à direita ou coincidente significa direita para raios horizontais; abaixo ou coincidente significa para baixo para raios verticais). `ParallelChannel` e `ParallelStraightLine` recebem suas três âncoras em ordem: as duas primeiras definem a direção, a terceira posiciona a linha paralela.

## Criação e edição

### Interruptores da barra de ferramentas

Toda a interface de barra de ferramentas e painéis é ativada explicitamente via `ChartConfig`:

| Campo | Padrão | Efeito |
|---|---|---|
| `overlay_toolbar` | `false` | Desenha a barra de ferramentas Overlay com quebra de linha acima do gráfico (30 px lógicos por linha). |
| `overlay_toolbar_groups` | `false` | Junto com `overlay_toolbar`, dobra as 18 ferramentas de desenho em quatro grupos suspensos. |
| `theme_toggle` | `false` | Junto com `overlay_toolbar`, adiciona um botão de alternância de tema ao final da barra de ferramentas. |
| `overlay_style_editor` | `false` | Mostra o painel de edição de estilo no canto superior direito da área do gráfico enquanto um Overlay está selecionado. |

### API programática

| Método | Comportamento |
|---|---|
| `create_overlay(kind, anchors, cx) -> Result<OverlayId, OverlayError>` | Cria um Overlay concluído com âncoras de dados, atribui um ID novo, usa o estilo padrão (desbloqueado, visível) e retorna o ID. Uma falha de validação não altera nada. |
| `overlays() -> &[Overlay]` | Todos os Overlays na ordem de desenho. |
| `overlay(id) -> Option<&Overlay>` | Busca um Overlay por ID. |
| `selected_overlay() -> Option<OverlayId>` | ID do Overlay selecionado no momento. |
| `select_overlay(id, cx) -> bool` | Seleciona um Overlay visível. |
| `delete_selected_overlay(cx) -> bool` | Exclui o Overlay selecionado, a menos que esteja bloqueado. |
| `remove_overlay(id, cx) -> bool` | Exclui o Overlay com o ID informado, a menos que esteja bloqueado. Um ID desconhecido ou objeto bloqueado retorna `false` sem efeitos colaterais. Excluir o Overlay selecionado limpa a seleção; a ferramenta de desenho ativa é mantida, qualquer rascunho de desenho em andamento é descartado, os estados transitórios do ponteiro e o cursor em cruz são redefinidos e o menu agrupado aberto é fechado. O restante da limpeza é igual a `delete_selected_overlay`. |
| `set_overlay_locked(id, locked, cx) -> bool` | Bloqueia ou desbloqueia; objetos bloqueados não podem ser arrastados, ter o estilo alterado nem excluídos. |
| `set_overlay_visible(id, visible, cx) -> bool` | Mostra ou oculta; objetos ocultos não são desenhados nem testados quanto a acerto. Ocultar o objeto selecionado limpa a seleção. |
| `clear_overlays(cx) -> bool` | Remove à força todos os Overlays (incluindo os bloqueados) e limpa a seleção e a ferramenta ativa. |
| `replace_overlays(overlays, cx) -> Result<(), OverlayError>` | Substitui toda a lista de forma atômica (o caminho de importação); uma falha de validação deixa o estado atual inalterado. |
| `set_overlay_tool(Option<OverlayKind>, cx) -> bool` | Ativa uma ferramenta de desenho de uso único, ou `None` para voltar ao modo de seleção. |
| `active_overlay_tool() -> Option<OverlayKind>` | A ferramenta de desenho ativa, se houver. |

### Interação

- Uma ferramenta de desenho é colocada âncora por âncora: escolha uma ferramenta, coloque cada âncora por vez, e o Overlay é criado quando a contagem de âncoras necessária é atingida. Trocar ou cancelar a ferramenta descarta qualquer rascunho inacabado.
- O teste de acerto verifica primeiro as alças de âncora do Overlay selecionado e depois os corpos dos objetos em ordem inversa de desenho. Arrastar o objeto inteiro move todas as âncoras juntas, e as alças de âncora permitem editar âncoras individuais (o pincel não tem alças por ponto; o traço inteiro se move junto).
- Objetos bloqueados ainda podem ser selecionados e receber acerto no corpo, mas não podem ser arrastados, ter o estilo alterado nem excluídos.
- Objetos ocultos não são desenhados nem participam do teste de acerto.
- `overlay_hit_at(position)` e `overlay_handle_rects()` expõem a geometria de acerto e das alças para hosts que desenham seus próprios controles ou conduzem entrada automatizada.

### Encaixe

Ao colocar ou arrastar âncoras, a visualização encaixa posições de tela em coordenadas de dados usando `SnapOptions`:

| Campo | Padrão | Significado |
|---|---|---|
| `snap_ohlc` | `true` | Encaixa verticalmente no open/high/low/close da barra mais próxima dentro de `tolerance_px`. |
| `price_step` | `Some(1.0)` | Encaixa o preço no múltiplo mais próximo do passo; `Some(1.0)` significa preços inteiros e `None` desativa. |
| `bar_center` | Por tipo de ferramenta | Encaixa o tempo no `ts` de início da barra mais próxima; a família de linhas horizontais/verticais vale `true` por padrão e as outras ferramentas `false` (mapeamento de tempo contínuo). |
| `crosshair` | `None` | Alvo opcional de cursor em cruz; maior prioridade dentro da tolerância, adotando tanto seu tempo quanto seu preço. |
| `tolerance_px` | `8.0` | Tolerância compartilhada de distância em tela para o encaixe em OHLC, passo de preço e cursor em cruz, em px lógicos. |

`SnapOptions::for_kind(kind)` constrói os padrões por ferramenta: ferramentas de âncoras fixas recebem encaixe em OHLC mais passos de preço inteiros (com `bar_center = true` para a família de linhas horizontais e verticais), enquanto `Brush` desliga tanto o encaixe em OHLC quanto o encaixe no passo de preço para que o traço arrastado mantenha seu caminho bruto. A prioridade de encaixe é cursor em cruz (dentro da tolerância) → valor OHLC mais próximo → passo de preço mais próximo → preço bruto.

### Dados estruturados

`Overlay` é o modelo serializável armazenado no estado do gráfico:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `OverlayId` | Identificador estável; novos Overlays recebem IDs crescentes a partir de 1. |
| `kind` | `OverlayKind` | Tipo de ferramenta, que determina a contagem de âncoras e a geometria. |
| `anchors` | `SmallVec<[DataPoint; 2]>` | Âncoras em coordenadas de dados (`DataPoint { time_ms: f64, price: f64 }`, ambas finitas); ferramentas fixas exigem exatamente `anchor_count()` âncoras, `Brush` aceita de 1 a 1024. |
| `text` | `Option<String>` | Obrigatório para `SimpleAnnotation` e `SimpleTag` (linha única não vazia, no máximo 160 caracteres); deve estar ausente em todas as outras ferramentas. |
| `style` | `OverlayStyle` | Aparência (veja abaixo). |
| `locked` | `bool` | Estado de bloqueio. |
| `visible` | `bool` | Visibilidade. |

### Exemplo de criação

```rust
let id = view
    .create_overlay(
        OverlayKind::TrendLine,
        [
            DataPoint { time_ms: 1_704_067_200_000.0, price: 100.0 },
            DataPoint { time_ms: 1_704_153_600_000.0, price: 112.5 },
        ],
        cx,
    )
    .expect("valid anchors");
```

`create_overlay` valida a contagem de âncoras, a finitude das âncoras e o estilo antes de inserir qualquer coisa; em caso de falha, o estado, a seleção e a ferramenta ativa permanecem inalterados. Ferramentas de texto (`SimpleAnnotation`, `SimpleTag`) começam com o texto de marcador `"Text"` e depois são atualizadas com `set_overlay_text`.

## Estilo

`OverlayStyle` controla a aparência de cada Overlay:

| Campo | Tipo | Regra e padrão |
|---|---|---|
| `color` | `OverlayColor` | `Palette(u8)` (`0..8` na `series_palette` de 8 cores, padrão `Palette(0)`) ou `Custom(Color)` (qualquer RGBA sRGB). JSON: `{"palette":0}` ou `{"custom":{"r":1,"g":2,"b":3,"a":128}}`. |
| `line_width` | `f64` | Largura da linha em px lógicos, `0.5..=8.0`; padrão `1.5`. |
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }` (`Solid` padrão; JSON `"solid"` / `"dashed"` / `"dotted"`, leitura aceita também `"Solid"` / `"Dashed"` / `"Dotted"`). `Dotted` usa `Dash { on: 1.5, off: 3.0 }` (SVG `stroke-dasharray="1.5 3"`). Todo `match` externo neste enum `#[non_exhaustive]` precisa de um braço `_`. |
| `fill` | `bool` | Padrão `true`; apenas `Rect`, `Fibonacci`, `FibRetracement` e `ParallelChannel` o usam. |
| `show_labels` | `bool` | Padrão `true`; apenas `Fibonacci` e `FibRetracement` o usam. |

`set_overlay_style(id, style, cx) -> bool` valida e aplica um novo estilo; um estilo inválido, ID desconhecido ou objeto bloqueado retorna `false` sem alterar o estado. `set_overlay_text(id, text, cx) -> bool` atualiza o texto de um Overlay textual desbloqueado; o texto deve ser não vazio, de linha única e com no máximo 160 caracteres.

`OverlayColor::resolve(theme)` mapeia `Palette(index)` para `theme.series_palette[index % 8]` e devolve `Custom(color)` sem alteração. `OverlayColor::validate()` rejeita `Palette(index)` com `index >= 8` como `OverlayError::InvalidColorIndex`; o RGBA de `Custom` é irrestrito e o preenchimento mantém sua regra fixa de alfa. O antigo `color_index: 0` equivale a `OverlayColor::Palette(0)`. `parse_hex_color(&str) -> Result<Color, HexColorError>` remove espaços das pontas e aceita ASCII `#RRGGBB` (alfa 255) ou `#RRGGBBAA`, senão `HexColorError::InvalidFormat` (seguro com UTF-8); `format_hex_color(Color) -> String` devolve `#RRGGBB` em maiúsculas ignorando o alfa.

```rust
use klinegp_core::{OverlayColor, OverlayLineStyle, OverlayStyle, format_hex_color, parse_hex_color};

let custom = parse_hex_color("#3366cc80")?;
assert_eq!(format_hex_color(custom), "#3366CC"); // ignores alpha
let style = OverlayStyle {
    color: OverlayColor::Custom(custom), // or OverlayColor::Palette(3)
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
assert!(style.validate().is_ok());
```

Com `ChartConfig::overlay_style_editor` ativado, selecionar um Overlay mostra o painel de estilo no canto superior direito. Ele mede `316 × 166` px lógicos (`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`, altura `166` em vez de `132`) com margem `8`, e fica oculto quando a área disponível do gráfico é menor que `332 × 182` ou enquanto o diálogo de parâmetros está aberto.

- O painel tem 18 controles de ação (`controls.len() == 18`, `Close` por último): 8 amostras de paleta, 3 botões de estilo de linha de mesma largura (`Solid` / `Dashed` / `Dotted`), 3 larguras predefinidas (`1.5`, `3.0`, `6.0`), preenchimento, rótulos percentuais e redefinir. `OverlayStyleEditorAction::SetCustomColor(Color)` aplica cor personalizada; `SetLineWidth(width)` aceita qualquer valor finito em `0.5..=8.0` e devolve `false` para NaN ou fora da faixa. Controles não aplicáveis e controles de objetos bloqueados ficam desabilitados.
- A caixa hex inferior (`OverlayStyleEditorLayout::hex_input_rect`) foca o gráfico ao clicar com buffer vazio e aceita `#RRGGBB` ou `#RRGGBBAA` (Enter acrescenta `#` se faltar). Enter válido confirma e sai do modo de entrada; entrada inválida deixa a borda vermelha, continua no modo de entrada e não altera o Overlay. Backspace apaga e limpa o erro; Escape cancela. Delete e setas são consumidos enquanto está ativo. Clicar em outro botão, fechar o painel, mudar a seleção, abrir o diálogo de parâmetros ou encolher a janela até ocultar o painel sai do modo de entrada. Objetos bloqueados mostram uma caixa hex translúcida e não clicável.
- `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` devolve `Err` (sem mudar estado) em formato inválido, `Ok(false)` quando não há seleção, o objeto está bloqueado ou a cor está inalterada, e `Ok(true)` ao aplicar uma cor nova. As consultas somente leitura `overlay_style_hex_input_rect()` e `overlay_style_hex_input_state() -> Option<(&str, bool)>` (`(buffer, has_error)`) devolvem `None` quando o painel está oculto (sem buffers antigos).

## Consulta e remoção em lote

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` tem padrão tudo `None`; `matches(&Overlay)` faz E lógico de todos os campos `Some`. `view.overlay_ids(&filter) -> Vec<OverlayId>` devolve os ids correspondentes na ordem de desenho, somente leitura.
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval` remove duplicatas pela primeira ocorrência e devolve `OverlayRemoval { removed, skipped_locked, skipped_unknown }`, cada lista na ordem da primeira entrada e sem repetições. Ids bloqueados vão para `skipped_locked` (nunca são apagados à força); ids desconhecidos vão para `skipped_unknown`. Só quando `removed` não está vazio uma única finalização emite um único `OverlaysChanged` e no máximo um `SelectionChanged` (seleção limpa apenas se o Overlay selecionado foi removido), com `OverlaysChanged` antes de `SelectionChanged`. Chamadas vazias ou totalmente ignoradas têm zero efeitos colaterais (sem mudança de revision, `notify`, eventos ou limpeza de cursor em cruz/rascunho).
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval` resolve `overlay_ids(&filter)` e depois chama `remove_overlays`. Com `locked: None`, objetos bloqueados que casarem aparecem em `skipped_locked`; para remover só desbloqueados passe `OverlayFilter { locked: Some(false), ..Default::default() }`. Diferente desses métodos, `clear_overlays` continua removendo à força todos os Overlays, inclusive os bloqueados.

## Barra de ferramentas

- Com `overlay_toolbar = true` e `overlay_toolbar_groups = false` (o padrão), a barra de ferramentas é uma linha plana de 21 botões (22 quando `theme_toggle` está ativado): Selecionar, as 18 ferramentas, Excluir e Bloquear, além da alternância de tema opcional. Os botões quebram de linha conforme a largura disponível.
- Com `overlay_toolbar_groups = true`, as 18 ferramentas são dobradas em quatro grupos suspensos (Linhas, Níveis, Formas, Texto) e o nível superior mantém apenas Selecionar, os quatro grupos, Excluir, Bloquear e o botão de tema opcional.
- Em um menu de grupo expandido, ArrowDown / Tab avançam, ArrowUp / Shift+Tab voltam, Home / End saltam para as extremidades, Enter ou Space confirma a ferramenta realçada e Escape fecha o menu.
- Tanto a barra plana quanto a agrupada são opcionais; hosts que desenham sua própria interface podem acionar as mesmas ações programaticamente por `apply_overlay_toolbar_action`.

## Persistência com overlay_store

`klinegp::overlay_store` salva e restaura Overlays como JSON versionado que contém apenas coordenadas de dados e estilo, nunca pixels de tela ou índices de barras.

- `OVERLAY_FORMAT_VERSION` é `2`; `serialize_overlays` escreve `"version": 2`, `"color": {"palette": ...}` (sem `color_index` na saída v2) e estilos de linha snake_case `"solid"` / `"dashed"` / `"dotted"`. O campo de versão pertence ao envelope, não a cada Overlay.
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` valida primeiro cada Overlay e produz o envelope JSON; uma falha não produz saída parcial.
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` aceita versões `1..=2` (`1` e `2`). Versão `0` ou `> 2` devolve `UnsupportedVersion { found, expected: 2 }`. Na leitura v1, `color_index` vira `OverlayColor::Palette(...)` e `"Solid"` / `"Dashed"` são aceitos; se `color` e `color_index` existirem, `color` prevalece. O próximo `serialize_overlays` salva o formato v2 atualizado.
- Os erros são `OverlayEnvelopeError::Json`, `UnsupportedVersion { found, expected }`, `InvalidOverlay { index, source }` e `DuplicateId { index, id }`, de modo que versões desconhecidas, Overlays inválidos e IDs duplicados são rejeitados em vez de silenciosamente reparados.

No JSON v2, `OverlayId` é um número e `kind` mantém strings de variante como `"TrendLine"`, enquanto `line_style` é snake_case e `color` é um objeto; `text` aparece só em ferramentas de texto:

```json
{
  "version": 2,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color": { "palette": 0 },
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true
      },
      "locked": false,
      "visible": true
    }
  ]
}
```

Uma ida e volta de salvar/restaurar são três chamadas:

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

Persistir o texto JSON (um arquivo, uma coluna de banco de dados, configurações do host) é responsabilidade do host; `overlay_store` não realiza E/S.

## Seleção, marquee e arraste em grupo

- A seleção é ordenada pela ordem de desenho. `selected_overlays()` devolve todos os ids selecionados, enquanto `selected_overlay()` é o id primário (o último selecionado, ou o objeto que exibe as alças). Objetos ocultos nunca são selecionados; os ids candidatos são deduplicados e filtrados para objetos visíveis.
- `select_overlays(ids, primary, cx)` substitui a seleção atomicamente; `toggle_overlay_selection(id, cx)` alterna um objeto visível; `clear_overlay_selection(cx)` e `select_all_overlays(cx)` fornecem seleção em massa. Cada um retorna se o estado mudou.
- Segure o modificador primário da plataforma (Command no macOS, Control nas demais) e clique em um Overlay para alterná-lo sem iniciar um arraste. Shift+arrastar sobre a área de plotagem vazia desenha um marquee e seleciona os Overlays visíveis que intersectam o retângulo ao soltar; um marquee vazio limpa a seleção. Um clique simples na área vazia ainda limpa a seleção.
- Arrastar qualquer objeto selecionado e desbloqueado move todo o grupo selecionado pelo mesmo delta de tempo/preço encaixado; membros bloqueados permanecem fixos. As alças de âncora continuam disponíveis para edição de objetos individuais.
- Edições em massa: `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected` e `delete_selected_overlays`. Patches de estilo alteram apenas os campos fornecidos; objetos bloqueados são ignorados onde aplicável. Bloquear, ocultar ou excluir objetos selecionados atualiza a seleção primária (recuando para o último id selecionado ou `None`).

## Desfazer, refazer e transações

- Toda mutação de Overlay que altera o estado registra histórico fora de uma transação: criação, exclusão, arraste de âncora, desenho, estilo, texto, bloqueio, visibilidade, mudanças de seleção causadas por essas operações, edições em massa, cortar/colar/duplicar e restauração do workspace (que limpa o histórico).
- `history_depth()` devolve `(undo, redo)`; `can_undo()` / `can_redo()` consultam a disponibilidade; `undo(cx)` / `redo(cx)` restauram Overlays e seleção; `clear_edit_history(cx)` descarta ambas as pilhas. `ChartConfig::history_capacity` tem padrão `DEFAULT_HISTORY_CAPACITY` (100); `0` desativa o registro enquanto ainda permite edições diretas.
- Edições de vários passos do host chamam `begin_edit_transaction()` e depois `commit_edit_transaction(cx)` para agrupar todas as mudanças em uma única entrada de desfazer, ou `cancel_edit_transaction(cx)` para restaurar o instantâneo anterior à transação. Arrastes de ponteiro, desenho e gestos de marquee usam o mesmo mecanismo de transação.
- `undo` e `redo` devolvem false e não mudam nada enquanto um diálogo de parâmetros está aberto, uma edição de texto aguarda o host, existe uma sessão de ponteiro ativa ou transação de gesto, ou um divisor de painel está sendo arrastado. Novas edições limpam a pilha de refazer. Mudanças reais emitem `OverlaysChanged` e/ou `SelectionChanged`, mais `HistoryChanged` quando a profundidade das pilhas muda.

## Área de transferência, deslocamentos e duplicação

- `copy_selected_overlays()` devolve `Option<OverlayClipboard>` para a seleção atual (incluindo objetos bloqueados ou ocultos) sem alterar o histórico; sem seleção, devolve `None`. A cópia na visualização também é a fonte do atalho de colar.
- `cut_selected_overlays(cx)` copia e exclui a seleção atomicamente apenas quando todos os objetos selecionados estão desbloqueados e a seleção não está vazia; uma seleção mista com bloqueados devolve `None` com zero efeitos colaterais. `paste_overlays(&clipboard, offset, cx)` valida todo o conteúdo primeiro, aloca ids novos após o máximo atual, preserva âncoras relativas, estilo, texto e visibilidade, desbloqueia as cópias, seleciona-as (o primário é o último id novo) e registra uma entrada de histórico. `duplicate_selected_overlays(cx)` copia e cola com um deslocamento de tempo fixo, independente do cursor em cruz.
- Opções de `PasteOffset`: `None` mantém as âncoras inalteradas; `Data { time_ms, price }` desloca cada âncora pelo mesmo delta finito (resultados não finitos ou com estouro são rejeitados); `Auto` usa o cursor em cruz principal quando presente, mapeando o centro da caixa delimitadora das âncoras do clipboard para o tempo e o preço do cursor em cruz; sem cursor em cruz, desloca em 10 × o espaçamento mediano das barras fechadas adjacentes, recuando para `Period::nominal_ms() × 10` quando há menos de duas barras e devolvendo `OverlayClipboardError::InsufficientBarSpacing` para períodos semana/mês/ano sem intervalo nominal. Qualquer falha deixa estado, seleção e histórico intactos.
- `OverlayClipboard { version, overlays }` usa `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`; `OverlayClipboard::new` rejeita listas vazias, Overlays inválidos e ids duplicados, preservando os ids originais no conteúdo. Pela fachada, `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` produzem e analisam o envelope JSON e devolvem `ClipboardEnvelopeError` para erros de JSON, versão, lista vazia, Overlay inválido ou id duplicado; campos legados de Overlay v1, como `color_index`, continuam legíveis.
- O JSON do clipboard é gerenciado pelo host: o host pode passá-lo pelo clipboard do sistema ou armazenamento e colar nesta ou em outra visualização. Colar em uma visualização com um id máximo diferente ainda aloca ids novos. O slot de cópia interno não é persistido e não faz parte dos instantâneos do workspace.

## Edição de texto e o portão de IME

O spike de IME da 0.7.0 não concluiu a verificação real de IME CJK nas plataformas suportadas, então o portão de IME falhou e a versão traz o fallback modal do host em vez de um editor embutido apenas ASCII.

- `begin_overlay_text_edit(id, cx)` aceita apenas um `SimpleAnnotation` ou `SimpleTag` existente, visível e desbloqueado; caso contrário, devolve false sem efeitos colaterais. Em caso de sucesso, define um estado de edição aguardando o host, bloqueia desfazer/refazer e gestos na tela, e emite `OverlayTextEditRequested { overlay, current_text }`. Clicar duas vezes em um Overlay textual usa a mesma entrada.
- O host edita com qualquer controle de entrada modal (incluindo seu próprio tratamento de IME) e chama `commit_overlay_text_edit(id, text, cx)` ou `cancel_overlay_text_edit(cx)`. O commit valida com `validate_overlay_text` e `Overlay::validate` (não vazio, linha única sem caracteres de controle, no máximo 160 escalares Unicode; quebras de linha são rejeitadas) e grava via `ChartState::set_overlay_text`, registrando uma entrada de histórico. O sucesso limpa o estado de edição e emite `OverlaysChanged` antes de `OverlayTextEditClosed { overlay, committed: true }`; texto inválido, objeto oculto/bloqueado ou id incompatível devolvem false e mantêm o estado de edição. Confirmar o texto atual fecha com `committed: false` e sem histórico. Cancelar nunca grava e emite `OverlayTextEditClosed { overlay, committed: false }`.
- Escape, clique fora (qualquer clique do mouse na tela), exclusão/ocultação/bloqueio do objeto e restauração bem-sucedida do workspace cancelam automaticamente a edição e emitem exatamente um `OverlayTextEditClosed { committed: false }`. A perda de foco não cancela a edição, pois o modal do host normalmente abre em sua própria janela e recebe o foco; o host encerra a sessão com commit ou cancelamento. Uma restauração de workspace com falha mantém o estado de edição. Enquanto aguarda, outros gestos de teclado, roda e ponteiro são bloqueados; `editing_overlay_text()` devolve o id alvo.
- O texto continua sendo texto simples de linha única em 12 px fixos; não há rich text, várias linhas ou controle de fonte/tamanho. As regras de `Overlay::validate` não mudaram.

## Instantâneos do workspace

`klinegp::workspace_store` captura e restaura o workspace editável como JSON versionado (`WORKSPACE_FORMAT_VERSION = 2`, versão do documento de overlay aninhado `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`). A versão 2 armazena o fuso horário do gráfico como `WorkspaceTimeZone` (`fixed` ou `iana`); documentos v1 continuam legíveis (`display.timezone_minutes` é mapeado para um fuso fixo) e são regravados como v2. Ler ou aplicar um fuso IANA requer a feature `iana-timezone`.

- `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` inclui Overlays, instâncias e configurações de indicadores, layout de painéis (proporções de altura e eixos Y), `chart_style`, opções de `display`, `time_zone` e `theme_overrides`. Resolvedores personalizados retornam `WorkspaceError::UnsupportedTimeZone`. Exclui dados de mercado, viewport, auto-follow, seleção, ferramenta ativa, hover/fixar marcador, locale, hotkeys, `SymbolMeta` e estrutura de janela.
- `serialize_workspace(&envelope) -> Result<String, WorkspaceError>` e `deserialize_workspace(&str) -> Result<WorkspaceEnvelope, WorkspaceError>` validam o envelope completo estritamente; campos desconhecidos, versões sem suporte, Overlays inválidos, ids duplicados e valores inválidos são rejeitados sem resultado parcial.
- `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy }) -> Result<RestoreReport, WorkspaceError>` restaura atomicamente. `RestoreStrategy::Strict` (padrão) rejeita qualquer inconsistência; `RestoreStrategy::SkipUnknown` ignora apenas definições de indicadores personalizados não registradas e as relata em `RestoreReport.skipped_indicators`; um indicador ignorado ainda referenciado por um painel ou layout é um erro. Qualquer falha de validação/construção deixa a visualização intacta. O sucesso substitui os campos do workspace, limpa seleção, ferramenta ativa, diálogo de parâmetros, entrada de estilo, hover/fixar de marcador, cursor em cruz, transitórios de interação e histórico de edição, cancela uma edição de texto pendente e mantém dados de série, viewport, auto-follow, tema base, locale, hotkeys e marcadores do host.

## Limites

- Sem registro de Overlays personalizados: as 18 ferramentas integradas são fixas; marcadores de eventos são uma camada separada e não são armazenados em `overlay_store`.
- A edição de texto é o fallback modal do host na 0.7.0 porque o portão de IME não passou; não há editor embutido na tela nem composição por IME. O texto é texto simples de linha única, fixo em 12 px, até 160 caracteres, sem controle de fonte ou tamanho.
- `Brush` contém no máximo 1024 âncoras e não tem alças por ponto, sensibilidade à pressão nem borracha.
- Larguras de linha devem ser finitas em `0.5..=8.0` (predefinições 1.5 / 3 / 6 do painel, ou qualquer valor da faixa via `SetLineWidth` ou código); `OverlayColor::Custom` define RGBA personalizado, enquanto a opacidade do preenchimento continua fixa e não há controle separado de opacidade global.
- O histórico de desfazer fica apenas em memória (capacidade padrão 100, não persistido nos instantâneos do workspace); não há atalhos padrão de Desfazer/Refazer, então hosts chamam `undo`/`redo` diretamente.
- A barra de ferramentas agrupada não adiciona agrupamento personalizado, reordenação nem busca.
- Alterações de estilo, edições de texto e mudanças de bloqueio não são persistidas automaticamente; chame `serialize_overlays` ou `capture_workspace` quando o host quiser salvá-las.

## Relacionado

- [Capacidades](capabilities.md) — a superfície pública completa, incluindo a camada separada de marcadores de eventos.
- [Indicadores](indicators.md) — as instâncias de indicador que compartilham os painéis e os painéis de estilo.
- [Referência da API View](api-view.md) — tabelas de métodos agrupadas para as APIs de Overlay e barra de ferramentas.
- [Demo Web](web-demo.md) — a prévia no navegador que exercita as ferramentas de desenho de forma interativa.
