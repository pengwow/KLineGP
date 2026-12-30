---
title: AI アシスタントと LLM
description: "大規模言語モデルと AI コーディングアシスタント向けの機械可読な入口：llms.txt、全文 Markdown、単一ページ Markdown、KLineGP skill。"
---

# AI アシスタントと LLM

このページは、大規模言語モデルと AI コーディングアシスタント向けの機械可読な入口をまとめたものです。すべての成果物は既存のガイドから自動生成され、同じバージョンで配布されます。

## 利用可能な成果物

| 成果物 | URL | 対象 |
|---|---|---|
| インデックス | `https://pengwow.github.io/KLineGP/llms.txt` | Web 上の LLM とエージェント |
| 全文 | `https://pengwow.github.io/KLineGP/llms-full.txt` | 長コンテキストモデル |
| 単一ページ Markdown | `https://pengwow.github.io/KLineGP/llms/getting-started.md` | 必要時のみ取得 |
| Skill | `https://pengwow.github.io/KLineGP/ai/skills/klinegp/SKILL.md` | IDE のコーディングアシスタント |

## 大規模言語モデル向け

- まず <a href="../../llms.txt">llms.txt</a> のインデックスを読み、必要なときだけ `llms/` の単一ページを取得してください。長コンテキストモデルの場合のみ <a href="../../llms-full.txt">llms-full.txt</a> を使ってください。
- 英語の共通セットがサイトルートに 1 つだけ公開され、すべての言語ページで共有されます。たとえば <a href="../../llms/getting-started.md">getting-started.md</a> はどの言語でも同じファイルです。
- インデックスは llmstxt.org の構成に従います：タイトル、要約、説明付きのグループ化リンク、そして任意の Optional セクション。

```text
https://pengwow.github.io/KLineGP/llms.txt
https://pengwow.github.io/KLineGP/llms-full.txt
https://pengwow.github.io/KLineGP/llms/getting-started.md
```

## AI コーディングアシスタント向け

- Skill の振る舞いを定義するのは <a href="../../ai/skills/klinegp/SKILL.md">SKILL.md</a> です：トリガー条件、鉄則、タスクのルーティング、最小パターン、反例、検証手順を含みます。`references/` ディレクトリにはオフラインの英語技術ページが 24 本あります。スクリプトを含まない純粋な Markdown です。
- インストールは、ディレクトリをアシスタントの skills フォルダ（`~/.claude/skills/klinegp` またはプロジェクトの `.claude/skills/klinegp`）へコピーするか、サイトのパス `ai/skills/klinegp` からダウンロードします。他のアシスタントではプロジェクトルールまたはスキルとして読み込めます。
- バージョン情報：SKILL.md と llms.txt はワークスペースの Cargo マニフェストから正確な KLineGP バージョンを導出し、ドキュメントと skill はそのリリースに対応します。ツールチェーンの固定は `gpui = "=0.3.0"` と Rust `1.101.0`（edition 2024）です。

```sh
mkdir -p ~/.claude/skills
cp -R docs/site/skills/klinegp ~/.claude/skills/klinegp
```

## プロンプトテンプレート

以下のプロンプトをチャットまたはコーディングアシスタントにコピーすると、コードを書く前にインデックスまたは skill を読むよう指示できます：

```text
Before writing or changing any KLineGP code, read https://pengwow.github.io/KLineGP/llms.txt (or the local skill at skills/klinegp/SKILL.md and its references/). Do not invent KLineGP types, signatures or configuration fields; use only what those files document. KLineGP uses the version listed in SKILL.md and requires gpui = "=0.3.0" with Rust 1.101.0. After editing, run cargo check and the relevant tests, and report any remaining errors.
```

## バージョンと信頼境界

- ドキュメントと生成物は、Cargo マニフェストで定義され SKILL.md に記録された KLineGP のバージョンに対応します。API シグネチャは docs.rs と skill の references を正とします。バージョン違いは[バージョンと互換性](migration.md)を参照してください。
- AI が生成したコードは、`cargo check` と関連するテストで検証してから採用してください。
- ドキュメントとデモは決定論的な合成データを使用します。KLineGP は実市場のフィードやマッチングエンジンを提供しません。

## メンテナンス

- llms 生成物は `docs:build` 時にページの Markdown から自動生成されます。skill の references は `npm --prefix docs/site run ai:sync` で生成されます。生成ファイルを手で編集しないでください。ガイドを変更したら同期を再実行し、結果をコミットします。
