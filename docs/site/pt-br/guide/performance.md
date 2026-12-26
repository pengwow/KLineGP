---
title: Desempenho
description: O que as verificações de desempenho P7, P8 e P10 medem, como funciona a regra de regressão de 15% no P95 e quais são as cargas de trabalho fixas por trás delas.
---

# Desempenho

As verificações de desempenho do KLineGP são checagens de regressão do próprio gráfico. Elas executam cargas de trabalho sintéticas fixas e comparam um P95 atual com uma linha de base capturada na mesma máquina. Não são comparações entre bibliotecas, promessas de FPS nem SLA de dispositivos móveis ou multiplataforma.

## O que as verificações medem

- **P7 — P95 de construção de cena offline no núcleo puro.** A métrica `scene_build_us`, executada sem janela, cobre apenas a construção de cena no núcleo puro: layout, sincronização e cálculo de indicadores, escala automática, ticks, painéis, candles, indicadores, eixos, legenda, Overlays e `SceneBuilder::finish()`. Roda sem janela GPUI e exclui pintura e codificação do GPUI, apresentação, vsync e o intervalo de quadros da janela. A carga fixa é de 100,000 barras sintéticas de um minuto em um viewport lógico de 1280×720, com quatro painéis, cinco vinculações de indicadores, sete Overlays, 30 quadros de aquecimento e 600 quadros amostrados.
- **P8 — P95 de trabalho por quadro em janela real para a carga de 100k.** `frame_work_us` cobre a construção da cena mais a pintura e a codificação do GPUI, mas não a apresentação, o vsync nem o intervalo de quadros da GPU. A carga fixa é de 100,000 barras sintéticas de um minuto em uma janela real de 1280×720, com os quatro painéis padrão, cinco vinculações de indicadores, sete Overlays e uma varredura de pan de 420 quadros conduzida pelo exemplo de janela real `basic_candles --frame-bench`.
- **P10 — P95 de trabalho por quadro em janela real para a carga de visão completa de 1M.** Esta verificação usa a mesma métrica `frame_work_us` sobre 1,000,000 de barras sintéticas de um minuto com `bar_width = 0.001` (totalmente afastado, com todas as barras visíveis), com quatro painéis, cinco indicadores, sete Overlays e uma varredura de 420 quadros conduzida por `p10_fullview_bench`. A carga fixa de visão completa exercita o caminho Column LOD; as notas completas descrevem essa carga e as sondagens posteriores de LOD, resumos em blocos e cache.

P9, P11 e investigações posteriores, assim como as outras sondagens (incluindo as cargas de 1M sem janela, zoom, tempo real e janela alternativa), não são apresentadas aqui como novos resultados. Leia-as nas [notas completas de benchmark](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Linhas de base e a regra de 15%

As linhas de base são específicas de cada máquina e são geradas na máquina fixa de linha de base macOS arm64 (Apple M4). Alterar a CPU, o sistema operacional, o toolchain ou uma dependência-chave exige novas linhas de base naquela máquina. P8 e P10 também exigem uma sessão gráfica real, autenticada e desbloqueada. Números de runners hospedados não são diretamente comparáveis com execuções locais de linha de base.

Uma verificação bloqueia quando o P95 atual está acima do P95 da linha de base multiplicado por `(1 + 0.15)`: mais de 15% acima da linha de base. As verificações não afrouxam os limites automaticamente. Os scripts relatam separadamente uma incompatibilidade de máquina ou uma linha de base inválida, em vez de forçar o resultado silenciosamente.

`frame_work_us` exclui a apresentação na GPU e o vsync, portanto não comprova uma taxa de quadros de ponta a ponta. Os resultados pertencem ao ambiente fixo e à carga fixa em que foram capturados, não a outro hardware, outras cargas ou alvos móveis e multiplataforma.

## Executando as verificações

Os arquivos JSON de linha de base são locais e ignorados pelo git em `docs/benchmarks/`. Gere-os primeiro na máquina de destino, atualize-os após uma troca de máquina ou de sistema operacional e, em seguida, execute as verificações:

```sh
# Regenerate on the fixed baseline machine
# after an OS or hardware change
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# Run the 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

Os scripts de verificação são [bench_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/bench_gate.sh), [frame_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/frame_gate.sh) e [fullview_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/fullview_gate.sh). P7 usa [p7_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs), P8 usa [basic_candles.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) e P10 usa [p10_fullview_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs). As definições completas das cargas, os detalhes de medição e as sondagens posteriores estão nas [notas de benchmark](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).
