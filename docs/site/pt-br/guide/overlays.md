---
title: Desenho e Overlays
description: Os 18 Overlays integrados, semântica das âncoras, edição e encaixe, opções de estilo, barras de ferramentas e persistência JSON versionada do overlay_store.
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
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }` (`Solid` padrão; JSON `"solid"` / `"dashed"` / `"dotted"`, leitura aceita também `"Solid"` / `"Dashed"` / `"Dotted"`). `Dotted` desenha `Dash { on: 1.5, off: 3.0 }` (SVG `stroke-dasharray="1.5 3"`). Todo `match` externo neste enum `#[non_exhaustive]` precisa de braço `_`. |
| `fill` | `bool` | Padrão `true`; apenas `Rect`, `Fibonacci`, `FibRetracement` e `ParallelChannel` o usam. |
| `show_labels` | `bool` | Padrão `true`; apenas `Fibonacci` e `FibRetracement` o usam. |

`set_overlay_style(id, style, cx) -> bool` valida e aplica um novo estilo; um estilo inválido, ID desconhecido ou objeto bloqueado retorna `false` sem alterar o estado. `set_overlay_text(id, text, cx) -> bool` atualiza o texto de um Overlay textual desbloqueado; o texto deve ser não vazio, de linha única e com no máximo 160 caracteres.

`OverlayColor::resolve(theme)` resolve `Palette(index)` para `theme.series_palette[index % 8]` (protegido contra estouro) e devolve `Custom(color)` sem alteração. `OverlayColor::validate()` rejeita `Palette(index)` com `index >= 8` como `OverlayError::InvalidColorIndex`; o RGBA de `Custom` é livre e o preenchimento mantém sua regra fixa de alfa. O antigo `color_index: 0` equivale a `color: OverlayColor::Palette(0)`. Utilitários hex: `parse_hex_color(&str) -> Result<Color, HexColorError>` remove espaços das pontas e aceita só `#RRGGBB` (alfa 255) ou `#RRGGBBAA` em hex ASCII, devolvendo `HexColorError::InvalidFormat` nos demais casos (seguro com UTF-8 multibyte); `format_hex_color(Color) -> String` devolve `#RRGGBB` em maiúsculas ignorando o alfa.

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

Com `ChartConfig::overlay_style_editor` ativado, selecionar um Overlay mostra o painel de estilo no canto superior direito. Ele mede `316 × 166` px lógicos (`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`, altura alterada de `132` para `166`) com margem `8` e fica oculto quando a área disponível é menor que `332 × 182` ou enquanto o diálogo de parâmetros está aberto.

- O painel tem 18 controles de ação (`controls.len() == 18`, `Close` por último): 8 amostras de paleta, 3 botões de estilo de linha de mesma largura (`Solid` / `Dashed` / `Dotted`), 3 larguras predefinidas (`1.5`, `3.0`, `6.0`), preenchimento, rótulos percentuais e redefinir. `OverlayStyleEditorAction::SetCustomColor(Color)` aplica cor personalizada; `SetLineWidth(width)` aceita qualquer valor finito em `0.5..=8.0` e devolve `false` para NaN ou fora da faixa. Controles não aplicáveis ou de objetos bloqueados ficam desabilitados.
- A caixa hex inferior (`OverlayStyleEditorLayout::hex_input_rect`) foca o gráfico ao clicar e começa com buffer vazio. Ela aceita `#RRGGBB` ou `#RRGGBBAA` (Enter acrescenta `#` se faltar). Enter válido confirma e sai do modo de entrada; entrada inválida deixa a borda vermelha, continua no modo de entrada e não altera o Overlay. Backspace apaga e limpa o erro, Escape cancela. Durante a entrada, Delete e setas são consumidos para não apagar nem mover o Overlay. Clicar em outro botão, fechar o painel, mudar a seleção, abrir o diálogo de parâmetros ou encolher a janela até ocultar o painel sai do modo de entrada. Em objetos bloqueados a caixa hex fica translúcida e não clicável.
- Auxiliares do host: `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` devolve `Err` (sem mudar estado) em formato inválido, `Ok(false)` sem seleção, com objeto bloqueado ou cor inalterada, e `Ok(true)` ao aplicar cor nova. As consultas somente leitura `overlay_style_hex_input_rect()` e `overlay_style_hex_input_state() -> Option<(&str, bool)>` (`(buffer, tem_erro)`) devolvem `None` quando o painel está oculto, nunca buffers antigos.

## Consulta e remoção em lote

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` tem `Default` tudo `None`; `matches(&Overlay) -> bool` faz E lógico dos campos `Some`. `view.overlay_ids(&filter) -> Vec<OverlayId>` devolve os ids correspondentes na ordem de desenho, sem efeitos colaterais.
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval` remove duplicatas pela primeira ocorrência e devolve `OverlayRemoval { removed, skipped_locked, skipped_unknown }`, cada lista na ordem da primeira entrada e sem repetições. Objetos bloqueados vão para `skipped_locked` e nunca são apagados à força; ids desconhecidos vão para `skipped_unknown`. Só quando `removed` não está vazio há uma única finalização, emitindo um único `OverlaysChanged` e no máximo um `SelectionChanged` (seleção limpa apenas se o Overlay selecionado foi removido), com `OverlaysChanged` antes de `SelectionChanged`. Entrada vazia ou tudo ignorado tem zero efeitos: sem revision, sem `notify`, sem eventos e sem limpar crosshair ou rascunho.
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval` obtém `overlay_ids(&filter)` e chama `remove_overlays`. Com `locked: None`, objetos bloqueados que casarem aparecem em `skipped_locked`; para remover só desbloqueados passe `OverlayFilter { locked: Some(false), ..Default::default() }`. Diferente deles, `clear_overlays` continua removendo à força todos os Overlays, inclusive bloqueados.

## Barra de ferramentas

- Com `overlay_toolbar = true` e `overlay_toolbar_groups = false` (o padrão), a barra de ferramentas é uma linha plana de 21 botões (22 quando `theme_toggle` está ativado): Selecionar, as 18 ferramentas, Excluir e Bloquear, além da alternância de tema opcional. Os botões quebram de linha conforme a largura disponível.
- Com `overlay_toolbar_groups = true`, as 18 ferramentas são dobradas em quatro grupos suspensos (Linhas, Níveis, Formas, Texto) e o nível superior mantém apenas Selecionar, os quatro grupos, Excluir, Bloquear e o botão de tema opcional.
- Em um menu de grupo expandido, ArrowDown / Tab avançam, ArrowUp / Shift+Tab voltam, Home / End saltam para as extremidades, Enter ou Space confirma a ferramenta realçada e Escape fecha o menu.
- Tanto a barra plana quanto a agrupada são opcionais; hosts que desenham sua própria interface podem acionar as mesmas ações programaticamente por `apply_overlay_toolbar_action`.

## Persistência com overlay_store

`klinegp::overlay_store` salva e restaura Overlays como JSON versionado que contém apenas coordenadas de dados e estilo, nunca pixels de tela ou índices de barras.

- `OVERLAY_FORMAT_VERSION` é `2`; `serialize_overlays` escreve `"version": 2`, `"color": {"palette": ...}` (sem `color_index` na saída v2) e estilos de linha snake_case `"solid"` / `"dashed"` / `"dotted"`. O campo de versão pertence ao envelope, não a cada Overlay.
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` valida primeiro cada Overlay e produz o envelope JSON; uma falha não produz saída parcial.
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` aceita versões `1..=2` (`1` e `2`). Versão `0` ou `> 2` devolve `UnsupportedVersion { found, expected: 2 }`. Na leitura v1, `color_index` vira `OverlayColor::Palette(...)` e `"Solid"` / `"Dashed"` também são lidos; se `color` e `color_index` existirem, `color` prevalece. O próximo `serialize_overlays` salva automaticamente no formato v2.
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

## Limites

- Sem registro de Overlays personalizados: as 18 ferramentas integradas são fixas; marcadores de eventos são uma camada separada e não são armazenados em `overlay_store`.
- Ferramentas de texto não têm editor dentro da tela, nem suporte a composição por IME, nem controle de fonte ou tamanho; o texto é texto simples de linha única, fixo em 12 px, até 160 caracteres.
- `Brush` contém no máximo 1024 âncoras e não tem alças por ponto, sensibilidade à pressão nem borracha.
- Sem seleção múltipla, cópia de estilo ou pilha de desfazer. Larguras devem ser finitas em `0.5..=8.0` (predefinições 1.5 / 3 / 6 do painel ou qualquer valor da faixa via `SetLineWidth` ou código); `OverlayColor::Custom` define RGBA livre, a opacidade do preenchimento continua fixa e não há controle separado de opacidade global.
- A barra de ferramentas agrupada não adiciona agrupamento personalizado, reordenação nem busca.
- Alterações de estilo, de texto e de bloqueio não são persistidas automaticamente; chame `serialize_overlays` quando o host quiser salvá-las.

## Relacionado

- [Capacidades](capabilities.md) — a superfície pública completa, incluindo a camada separada de marcadores de eventos.
- [Indicadores](indicators.md) — as instâncias de indicador que compartilham os painéis e os painéis de estilo.
- [Referência da API View](api-view.md) — tabelas de métodos agrupadas para as APIs de Overlay e barra de ferramentas.
- [Demo Web](web-demo.md) — a prévia no navegador que exercita as ferramentas de desenho de forma interativa.
