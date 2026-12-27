---
title: Marcadores de eventos
description: Marcadores de eventos somente leitura de propriedade do host — modelo de dados ChartMarker, validação, layout, interação e limites.
---

# Marcadores de eventos

A camada de marcadores de eventos desenha anotações opcionais somente leitura que o host possui e fornece. Os marcadores são dados de exibição desenhados no painel de preços principal. Eles são totalmente separados de `Overlay`, da barra de ferramentas de desenho e de `overlay_store`, e não carregam semântica integrada de compra, venda, ordem ou estratégia.

## Posicionamento

- O host possui os dados dos marcadores e passa uma lista completa para a visualização. Nada é exibido até que o host chame `replace_markers`.
- Os marcadores são dados de exibição puros e nunca entram na lista de `Overlay`, nas ferramentas de desenho nem em `overlay_store`.
- Os marcadores são desenhados apenas no painel de preços principal. Painéis de indicadores, painéis de volume e outros painéis não renderizam marcadores.
- A visualização nunca aloca IDs de marcador, reescreve a lista, ordena-a nem a persiste; o host atribui os IDs e mantém sua própria ordem.

## Modelo de dados

`ChartMarker` é a unidade de dados. Seus campos são:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `MarkerId` | Identificador estável atribuído pelo host (`MarkerId(pub u64)`); deve ser único dentro da lista. |
| `anchor` | `MarkerAnchor` | Onde o balão se fixa: no ponto máximo ou mínimo de uma barra, ou em um ponto exato de tempo e preço. |
| `label` | `String` | Texto curto mostrado dentro do balão. |
| `style` | `MarkerStyle` | Seleção de cor da paleta do tema. |
| `detail` | `Option<MarkerDetail>` | Texto estruturado opcional para o resumo ao passar o mouse e o detalhe fixado; marcadores sem detalhe não são interativos. |

`MarkerAnchor` escolhe um de dois modos de fixação:

| Variante | Campos | Significado |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | Fixa-se à máxima ou à mínima da barra cujo timestamp é exatamente `time_ms`. Se nenhuma barra na `Series` atual tiver esse timestamp exato, o marcador é ignorado apenas naquele quadro. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | Fixa-se a um ponto exato de tempo contínuo e preço usando a escala de preços principal. |

Tipos de apoio:

- `MarkerSide::{Above, Below}` coloca o balão acima ou abaixo da âncora; uma âncora `Bar` usa a máxima da barra para `Above` e sua mínima para `Below`.
- `MarkerStyle { color_index: u8 }` indexa a `series_palette` de 8 cores do tema e deve estar em `0..8`; o padrão é 0.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` contém o texto do cartão. Um `title` ausente recai no `label` do marcador; um `summary` ausente usa a primeira entrada de `lines`; pelo menos um item de texto deve estar presente.

`ChartMarker::new(id, anchor, label)` constrói e valida um marcador com estilo padrão e sem detalhe. `with_style` e `with_detail` anexam estilo e detalhe; `validate()` verifica cada campo.

## Limites de validação

| Regra | Limite |
|---|---|
| ID do marcador | Único dentro da lista; IDs duplicados falham com `MarkerError::DuplicateId`. |
| Rótulo do balão | Texto de uma única linha, não vazio e sem caracteres de controle, com no máximo 32 caracteres. |
| Título do detalhe | No máximo 64 caracteres. |
| Resumo do detalhe | No máximo 120 caracteres. |
| Linhas do detalhe | No máximo 8 entradas, cada uma com no máximo 160 caracteres. |
| Índice de cor | `color_index < 8`; caso contrário, `MarkerError::InvalidColorIndex`. |
| Números da âncora | `time_ms` e `price` devem ser finitos; caso contrário, `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` valida cada marcador e rejeita IDs duplicados, retornando o primeiro erro. Os erros podem identificar campos por `MarkerTextField::{Label, Title, Summary, DetailLine}` e `MarkerAnchorField::{TimeMs, Price}`.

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
| `hovered_marker()` | ID do marcador exibindo um resumo de hover no momento, ou `None`. |
| `active_marker()` | ID do marcador cujo cartão de detalhes está fixado, ou `None`. |
| `dismiss_marker_detail(cx)` | Fecha apenas o cartão de detalhes fixado; retorna `false` quando nenhum marcador está fixado. Não modifica a lista de marcadores nem define um marcador em hover. |

- A validação é transacional: a visualização calcula e valida a lista inteira antes de tocar em qualquer estado, então um único marcador inválido rejeita todo o envio.
- A visualização mantém a ordem do host e nunca realoca nem reordena IDs.
- Um envio bem-sucedido invalida o cache da cena, solicita uma repintura e emite os eventos de marcadores apropriados.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, MarkerStyle};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_style(MarkerStyle { color_index: 3 })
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

- As métricas dos balões são fixas: fonte de 12px, altura de 22px, preenchimento esquerdo e direito de 8px, raio de canto de 11px, um espaço de 8px até a âncora, um espaço de empilhamento de 4px no mesmo lado, um recuo de 4px em relação às bordas da área de plotagem e uma linha líder de 1px.
- Os balões do mesmo lado são dispostos de forma determinística na ordem do host; quando um balão colidiria, os balões posteriores da lista se deslocam mais para fora.
- Um marcador é ignorado no quadro atual quando não há posição válida, a barra exata não existe, a âncora cai fora da área de plotagem ou o balão é mais largo que a área de plotagem. Ignorar nunca modifica a lista do host.
- Os balões evitam apenas outros balões. Eles podem sobrepor candles, linhas de indicadores, ticks dos eixos ou a legenda.
- O cartão de detalhes usa larguras de texto estimadas com quebra e truncamento; ele não rola. Sua largura máxima é `MARKER_CARD_MAX_WIDTH` (320 px lógicos), limitada ainda pela largura da área de plotagem.

## Interação

- Apenas marcadores com um `MarkerDetail` são interativos. Marcadores sem detalhe ainda desenham seus balões, mas ignoram o hover e o clique.
- Passar o mouse sobre um balão interativo mostra um cartão de resumo. Um clique esquerdo fixa o marcador e abre o cartão completo com título, resumo e cada linha de detalhe.
- Clicar em outro balão interativo troca o marcador fixado. Clicar no balão fixado atualmente o desfixa e retorna ao hover.
- Um clique dentro do cartão é consumido e mantém o cartão aberto. Um clique fora ou `Escape` fecha o cartão fixado.
- Enquanto um cartão de marcador está visível, o tooltip OHLC é suprimido; após o fechamento do cartão, o `TooltipFormatter` original retorna.
- Sair com o ponteiro ou perder o foco limpa apenas o hover e mantém o marcador fixado.
- Quando um marcador é removido, perde seu detalhe ou não pode ser desenhado, o estado inválido de hover ou fixado é limpo sem reescrever a lista do host.

## Regras de cessão

A interação dos marcadores cede a interações de maior prioridade:

- Uma ferramenta de desenho ativa, objetos ou handles de Overlay e qualquer sessão ativa de desenho ou arraste.
- Arraste de divisores entre painéis, um diálogo de parâmetros aberto e o painel de estilo dos Overlays.
- Um menu de barra de ferramentas agrupada expandido.

Enquanto qualquer um deles estiver ativo, o hover é limpo e os cliques passam para o caminho normal de teste de acerto.

## Eventos

As mudanças de marcadores são relatadas por duas variantes de `ChartEvent`:

- `MarkersChanged { markers: Vec<ChartMarker> }` dispara quando `replace_markers` ou `clear_markers` muda de fato a lista.
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` dispara quando o estado de hover ou fixado muda.

Consulte [Eventos](events.md) para cargas úteis, ordem de despacho e APIs de assinatura. Hosts que nunca chamam `replace_markers` não recebem eventos de marcadores.

## Limites

- Os marcadores são somente leitura: não há criação, edição, arraste ou exclusão de marcadores a partir do gráfico.
- Os marcadores são desenhados apenas no painel de preços principal; painéis de indicadores e outros painéis não são suportados.
- Ícones ou imagens, formas personalizadas, cores RGB arbitrárias, texto rico e animações não são suportados; apenas o índice da paleta de 8 cores está disponível.
- Não há navegação por teclado por marcador, foco com Tab ou semântica de acessibilidade, e os marcadores não podem ser abertos ou selecionados programaticamente.
- Os marcadores não são escritos em `overlay_store`. Após a `Series` mudar, o host deve reenviar os marcadores segundo a semântica de tempo; âncoras obsoletas são ignoradas no quadro.
- O texto do cartão usa larguras estimadas e truncamento, sem rolagem; marcadores densos podem ser ignorados nas bordas da área de plotagem.

## Relacionado

- [Eventos](events.md) — os sete eventos do gráfico e como os eventos de marcadores são despachados.
- [Desenho e Overlays](overlays.md) — objetos desenhados pelo usuário, separados dos marcadores somente leitura.
- [Capacidades](capabilities.md) — a superfície completa de recursos e os limites globais.
- [Referência da API View](api-view.md) — os métodos agrupados de marcadores em `KLineChartView`.
