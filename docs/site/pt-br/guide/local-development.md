---
title: Desenvolvimento local
description: Estrutura do repositório, comandos de verificação locais, builds de prévia, portas de desempenho, fluxo do site de documentação e convenções de commit.
---

# Desenvolvimento local

Esta página descreve como trabalhar no repositório: o layout de crates e demos, os comandos de verificação locais que espelham a CI, o fluxo do site de documentação, como construir as prévias, como executar as portas de desempenho e as convenções de commit usadas para alterações.

## Estrutura do repositório

| Caminho | Papel |
|---|---|
| `crates/klinegp-core` | Núcleo de cálculo puro; não deve depender do GPUI. |
| `crates/klinegp-gpui` | Adaptador GPUI 0.3: `KLineChartView`, o elemento personalizado, pintor, cache de texto e entrada. |
| `crates/klinegp` | Fachada unificada mais `overlay_store`. |
| `demo/preview-web` | Prévia estática do GPUI Web em seu próprio workspace Cargo. |
| `demo/preview-tui-web` | Prévia TUI do navegador em seu próprio workspace Cargo, compilada de `klinegp-tui` (com o recurso `app`) para WebAssembly. |
| `demo/preview-desktop` | Prévia de área de trabalho em seu próprio workspace Cargo. |
| `demo/preview-data` | Dados de mercado sintéticos determinísticos e o indicador `CHANNEL` compartilhados pelas duas prévias. |
| `docs/site` | Centro de documentação VitePress; subprojeto npm independente sem arquivos npm na raiz do repositório. |
| `scripts` | `bench_gate.sh`, `frame_gate.sh`, `fullview_gate.sh`, `bump_version.py`, `publish_crates.sh` e `p17b_workloads.sh`. |
| `.github/workflows` | Fluxos de CI, Pages e release. |

## Verificações locais

Execute estes comandos na raiz do repositório antes de enviar alterações:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
cargo run --release -p klinegp-gpui --example basic_candles
```

Os quatro primeiros comandos espelham o trabalho de CI; a execução de testes com recursos cobre os testes de GPUI que precisam de `gpui-test-support`; o último comando abre o exemplo de janela real `basic_candles`.

## Testes e restrições

- `klinegp-core` deve permanecer desacoplado do GPUI, imposto por uma guarda de dependências de CI; apenas um `gpui 0.3.0` é permitido e versões duplicadas são rejeitadas; `gpui-test-support` é apenas para testes.
- As verificações do site de documentação consistem em testes unitários (incluindo a guarda de i18n e conteúdo em `docs-content.test.mjs`), a verificação do site (`check:site`) e os testes de navegador (`test:browser`, Playwright, que precisa de um Chrome local); são scripts npm paralelos.
- Os testes de navegador usam a saída mesclada `_site`; `assemble` mescla a compilação da documentação com `demo/preview-web/dist` e `demo/preview-tui-web/dist`.
- Os dois comandos `cargo clippy` usam `-D warnings`; `cargo fmt --all -- --check` é uma verificação de formatação e `cargo test` não nega avisos. As mesmas etapas são executadas novamente no fluxo de release.

## Site de documentação

O site de documentação em `docs/site` é um subprojeto npm independente construído com `Node 22` e `VitePress 1.6.4`. Instale primeiro suas dependências bloqueadas (`npm ci` dentro de `docs/site`) e depois use estes comandos na raiz do repositório:

```sh
npm --prefix docs/site ci
npm --prefix docs/site run docs:dev
npm --prefix docs/site run docs:build
npm --prefix docs/site run test:unit
npm --prefix docs/site run test:browser
npm --prefix docs/site run assemble
npm --prefix docs/site run check:site
```

Para adicionar uma página ao site de documentação:

1. Adicione o slug a `SECTIONS` em `docs/site/docs-map.mjs` mantendo `allSlugs()` em uma única ordem exclusiva.
2. Adicione Markdown isomórfico nos 8 diretórios de idioma: o título e o H1 correspondem ao título de i18n, `description` não está vazio, as contagens de cercas e blocos de código correspondem, e os links relativos apontam apenas para slugs existentes.
3. Adicione o título a `site.guideTopics` em `.vitepress/theme/i18n/*.mjs` na ordem de `allSlugs()`.
4. Adicione os tokens da página a `tests/unit/docs-content.test.mjs`.
5. Execute `test:unit`, `docs:build` e `test:browser`; as entradas da página inicial e os rótulos de tema derivam de `UI`, então as constantes de ponta a ponta não precisam mudar.

## Builds de prévia

- Prévia de área de trabalho: `cargo run --manifest-path demo/preview-desktop/Cargo.toml`.
- Desenvolvimento independente das prévias Web e TUI: `cd demo/preview-web && trunk serve` ou `cd demo/preview-tui-web && trunk serve`, que precisam de Trunk `0.22.2`, `wasm-bindgen-cli 0.2.130`, do alvo `wasm32-unknown-unknown` e de Rust `1.100.0`. Os builds de release são `trunk build --release --public-url /KLineGP/preview-web/` e `trunk build --release --public-url /KLineGP/preview-tui/`, com saídas no `dist/` de cada demo (não commitadas).
- Para verificar a página inicial da documentação e o iframe de mesma origem, use o fluxo de mesclagem unificado `_site`; não execute os servidores de desenvolvimento do VitePress e do Trunk ao mesmo tempo.

## Portas de desempenho

As linhas de base de cargas de trabalho fixas são geradas pelos scripts e ignoradas pelo Git em `docs/benchmarks/`. Elas só podem ser atualizadas na máquina de linha de base fixa após uma mudança de máquina, sistema operacional ou hardware.

```sh
# Update baselines (only on the fixed machine after an OS or hardware change)
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

A regra P7/P8/P10 é um limiar de regressão de `15%` P95; consulte [Desempenho](performance.md) e `docs/benchmark.md` para as definições completas. P8 e P10 precisam de uma sessão de GUI desbloqueada.

## Commit e colaboração

- Use prefixos Conventional Commit (`feat`, `fix`, `docs`, `refactor`, `test`, `chore`) e divida as alterações em 2 a 4 commits lógicos.
- Registros de engenharia apenas locais (notas de planejamento, registros de decisão de arquitetura, notas de pesquisa e arquivos de linha de base específicos da máquina) não são commitados; arquivos publicados como `docs/site/**` vão para o Git.
- O fluxo de release e o incremento de versão são descritos em `docs/releasing.md` e `CHANGELOG.md`; não há acordo de contribuidor separado, portanto o README e a CI são a referência.

## Limites

- Testes e portas locais dependem do ambiente fixo `macOS arm64`.
- Os testes de navegador exigem um Chrome local e a saída mesclada.
- As dependências Node do site de documentação são usadas apenas em tempo de compilação.

## Relacionado

- [Primeiros passos](getting-started.md) — instalar o crate e abrir uma primeira janela.
- [Ambiente e plataformas](environment.md) — requisitos de cadeia de ferramentas, sinalizadores de recursos e ferramentas de construção.
- [Desempenho](performance.md) — cargas de trabalho das portas e a regra 15% P95.
- [Exemplos e receitas](examples.md) — exemplos executáveis e receitas do host.
- [Capacidades](capabilities.md) — a superfície de recursos e os limites globais.
- [`CHANGELOG.md`](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) — histórico de versões.
- [`docs/benchmark.md`](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md) — notas completas de benchmark.
- [`docs/releasing.md`](https://github.com/pengwow/KLineGP/blob/main/docs/releasing.md) — fluxo de release.
- [`demo/preview-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) — guia da prévia Web.
 - [`demo/preview-tui-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-tui-web/README.md) — guia da prévia TUI do navegador.
- [`demo/preview-desktop/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — guia da prévia de área de trabalho.
