---
title: AI 助手与大模型
description: "面向大语言模型与 AI 编码助手的机器可读入口：llms.txt、全文 Markdown、单页 Markdown 以及 KLineGP skill。"
---

# AI 助手与大模型

本页列出面向大语言模型与 AI 编码助手的机器可读入口。所有产物都由现有指南自动生成，并与同一版本一同发布。

## 可用产物

| 产物 | URL | 适用对象 |
|---|---|---|
| 索引 | `https://pengwow.github.io/KLineGP/llms.txt` | 网页端大模型与智能体 |
| 全文 | `https://pengwow.github.io/KLineGP/llms-full.txt` | 长上下文模型 |
| 单页 Markdown | `https://pengwow.github.io/KLineGP/llms/getting-started.md` | 按需抓取 |
| Skill | `https://pengwow.github.io/KLineGP/ai/skills/klinegp/SKILL.md` | IDE 编码助手 |

## 给大语言模型使用

- 优先读取 <a href="../llms.txt">llms.txt</a> 索引，只在需要时按需抓取 `llms/` 下的单页；仅在长上下文模型场景使用 <a href="../llms-full.txt">llms-full.txt</a>。
- 每种语言都在相同前缀下发布各自的一套：`/zh/`、`/ja/`、`/ko/`、`/de/`、`/fr/`、`/es/` 与 `/pt-br/`。例如 <a href="../llms/getting-started.md">getting-started.md</a> 会解析到当前语言。
- 索引遵循 llmstxt.org 结构：标题、摘要、带描述的分组链接以及可选的 Optional 分组。

```text
https://pengwow.github.io/KLineGP/llms.txt
https://pengwow.github.io/KLineGP/llms-full.txt
https://pengwow.github.io/KLineGP/llms/getting-started.md
https://pengwow.github.io/KLineGP/zh/llms.txt
https://pengwow.github.io/KLineGP/zh/llms-full.txt
```

## 给 AI 编码助手使用

- Skill 的行为层是 <a href="../../ai/skills/klinegp/SKILL.md">SKILL.md</a>：包含触发条件、铁律、任务路由、最小模式、反例与验证步骤；`references/` 目录包含 24 篇离线英文技术页。纯 Markdown，不含脚本。
- 安装方式：把目录复制到助手的 skills 目录（`~/.claude/skills/klinegp` 或项目级 `.claude/skills/klinegp`），或从站点路径 `ai/skills/klinegp` 下载。其他助手可将其作为项目规则或技能加载。
- 版本事实：文档与 skill 对应 `0.2.0`、`gpui = "=0.3.0"` 与 Rust `1.100.0`（edition 2024）。

```sh
mkdir -p ~/.claude/skills
cp -R docs/site/skills/klinegp ~/.claude/skills/klinegp
```

## 提示词模板

把下面的提示词复制到对话或编码助手中，要求它在写代码前先读索引或 skill：

```text
Before writing or changing any KLineGP code, read https://pengwow.github.io/KLineGP/llms.txt (or the local skill at skills/klinegp/SKILL.md and its references/). Do not invent KLineGP types, signatures or configuration fields; use only what those files document. KLineGP is version 0.2.0 and requires gpui = "=0.3.0" with Rust 1.100.0. After editing, run cargo check and the relevant tests, and report any remaining errors.
```

## 版本与可信边界

- 文档与产物对应 KLineGP `0.2.0`；API 签名以 docs.rs 与 skill references 为准。版本差异见[版本与兼容](migration.md)。
- AI 生成的代码必须经过 `cargo check` 与相关测试验证后才能采信。
- 文档与演示使用确定性合成数据；KLineGP 不提供实盘行情或撮合引擎。

## 维护说明

- llms 系列在 `docs:build` 时由页面 Markdown 自动生成；skill references 由 `npm --prefix docs/site run ai:sync` 生成。不要手工编辑生成文件；改动指南后重新运行同步并提交结果。
