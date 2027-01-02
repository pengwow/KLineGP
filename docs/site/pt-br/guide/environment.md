---
title: Ambiente e plataformas
description: Requisitos de versão da cadeia de ferramentas e do GPUI, plataformas verificadas, sinalizadores de recursos, requisitos de navegador da prévia Web e ferramentas de construção.
---

# Ambiente e plataformas

Esta página reúne os requisitos de ambiente para usar e construir o KLineGP: as versões fixadas de Rust e GPUI, as plataformas realmente verificadas, sinalizadores de recursos opcionais, requisitos de navegador para a prévia Web e as ferramentas de construção usadas pelo site de documentação e pelas prévias.

## Cadeia de ferramentas e versões de dependências

- Rust `1.101.0` é fixado por `rust-toolchain.toml`, com edition 2024 e os componentes rustfmt e clippy incluídos.
- O GPUI é fixado exatamente: `gpui = "=0.3.0"`. Um host que depende diretamente da biblioteca de gráficos deve usar a mesma versão do GPUI.
- Um host de janela nativa também precisa de `gpui_platform` fixado em `=0.3.0` com o mesmo conjunto de recursos dos exemplos do repositório: `default-features = false` e recursos `["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"]`.
- As guardas de dependências de CI impõem que a árvore de dependências de `klinegp-core` não contenha gpui, que haja um único `gpui 0.3.0` e que não exista versão duplicada de gpui.

## Dependências

Para um host que depende da fachada e abre uma janela nativa, o bloco de dependências fica assim:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }
```

Hosts que precisam apenas de dados, indicadores e construção de cena podem depender de `klinegp-core` sem GPUI e sem host de janela nativa.

## Plataformas e sessões de área de trabalho

- As verificações de lançamento e a publicação no crates.io são executadas em Linux x86_64 (`ubuntu-latest`) com as mesmas verificações de formatação, clippy, testes do workspace, testes headless do GPUI, proteção de dependências e documentação do portão principal da CI; a verificação de janelas reais e as baselines de desempenho continuam limitadas ao `macOS arm64`.
- O gate principal de CI (`fmt-clippy-tests-deps`) é executado em Linux x86_64 (`ubuntu-latest`): `cargo fmt --all -- --check`, clippy para o workspace e para `klinegp-gpui` com `gpui-test-support`, `cargo test --workspace --all-targets`, os alvos de teste headless do GPUI com `gpui-test-support`, as guardas de dependências e os testes unitários do script de release.
- A CI também inclui uma matriz multiplataforma para Linux x86_64 (`ubuntu-latest`) e Windows x86_64 (`windows-latest`): `cargo check --workspace --all-targets`, `cargo test -p klinegp-core --all-targets` e testes headless com `cargo test -p klinegp-gpui --features gpui-test-support` (o mesmo conjunto de alvos headless do GPUI que o gate principal).
- O executor Linux instala as dependências de compilação do GPUI `build-essential`, `pkg-config`, `libfontconfig-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libxcb1-dev`, `libxkbcommon-x11-dev`, `libx11-xcb-dev`, `libxcb-randr0-dev`, `libxcb-xfixes0-dev`, `libvulkan1` e `mesa-vulkan-drivers`; o executor Windows usa as ferramentas MSVC C++ e o Windows SDK pré-instalados.
- Janelas reais e portas de desempenho não são executadas no Linux/Windows.
- Os exemplos de janela real e as portas de desempenho P8/P10 exigem uma sessão de área de trabalho conectada e desbloqueada.
- Números medidos em executores de CI hospedados não podem ser comparados diretamente com linhas de base de máquina fixa.

## Sinalizadores de recursos

| Recurso | Efeito | Padrão |
|---|---|---|
| `gpui-test-support` | Apenas para testes: habilita o suporte a GPUI `TestAppContext` por meio de `gpui/test-support`. | Desligado; nunca faz parte da árvore de dependências de produção. |
| `p17-present-probe` | Sonda de diagnóstico opcional de intervalo de quadro present/vsync do P17A; habilita `gpui/profiler`. | Desligado; não é habilitado pelas portas P7/P8/P10 e não altera a produção nem a saída das portas. |

## Ambiente da prévia Web

- A prévia Web é uma compilação estática do GPUI Web para `wasm32-unknown-unknown`.
- Destina-se a navegadores de área de trabalho que suportam `WebGPU` ou `WebGL2`.
- Todos os dados de mercado são dados sintéticos determinísticos; a prévia não precisa de backend nem de chave de API.
- A primeira tela mostra apenas um pôster; após clicar em iniciar, o script de prévia e o WASM são carregados sob demanda.
- O modo incorporado `?embed=1&lang=en|zh` oculta a barra superior original e fixa um viewport lógico de `1280×596`.
- Abaixo de 960 px ou com um ponteiro grosso, o terminal da página inicial da documentação e a prévia incorporada alternam para o layout de toque; a Demo completa em si não tem layout de toque e fica em `/preview-web/`.

## Ferramentas de construção

- O site de documentação usa `Node 22` e `VitePress 1.6.4` apenas em tempo de compilação. A raiz do repositório não tem `package.json` nem `node_modules`, e o Node nunca entra no tempo de execução nem no grafo de dependências do Cargo.
- Construir a prévia Web precisa do alvo `wasm32-unknown-unknown`, de `Trunk 0.22.2` e de `wasm-bindgen-cli 0.2.130`, alinhados com `Cargo.lock`.
- A prévia de área de trabalho é um workspace Cargo independente, iniciado com `cargo run --manifest-path demo/preview-desktop/Cargo.toml`.

## Ambiente de linha de base de desempenho

As portas de regressão usam uma máquina de linha de base fixa `macOS arm64` (`Apple M4`) e a regra de `15%` P95: uma porta bloqueia quando o P95 atual está acima do P95 de linha de base multiplicado por 1.15. As definições completas de medição estão em [Desempenho](performance.md) e em `docs/benchmark.md` do repositório.

## Limites

- As verificações de lançamento são executadas em Linux x86_64 (`ubuntu-latest`); a verificação de janelas reais e desempenho continua limitada ao `macOS arm64`, e a CI de Linux/Windows não representa verificação de janelas reais ou desempenho.
- A prévia Web destina-se a navegadores de área de trabalho e não promete SLA para dispositivos móveis nem toque.
- O primeiro carregamento do WASM é relativamente grande, por isso uma rede lenta pode levar um tempo perceptível.

## Relacionado

- [Primeiros passos](getting-started.md) — instalar o crate e construir a primeira janela.
- [Desempenho](performance.md) — cargas de trabalho, a regra 15% P95 e comandos das portas.
- [Demo Web](web-demo.md) — a prévia no navegador e o modo incorporado.
- [Desenvolvimento local](local-development.md) — verificações locais, builds de prévia e comandos do site de documentação.
- [Versões e compatibilidade](migration.md) — histórico de versões e notas de compatibilidade.
