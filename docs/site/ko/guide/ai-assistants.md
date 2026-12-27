---
title: AI 어시스턴트와 LLM
description: "대규모 언어 모델과 AI 코딩 어시스턴트를 위한 기계 판독 가능 진입점: llms.txt, 전체 Markdown, 페이지별 Markdown, KLineGP skill."
---

# AI 어시스턴트와 LLM

이 페이지는 대규모 언어 모델과 AI 코딩 어시스턴트를 위한 기계 판독 가능 진입점을 정리합니다. 모든 산출물은 기존 가이드에서 자동 생성되며 같은 버전으로 배포됩니다.

## 사용 가능한 산출물

| 산출물 | URL | 대상 |
|---|---|---|
| 인덱스 | `https://pengwow.github.io/KLineGP/llms.txt` | 웹 기반 LLM과 에이전트 |
| 전체 텍스트 | `https://pengwow.github.io/KLineGP/llms-full.txt` | 긴 컨텍스트 모델 |
| 페이지별 Markdown | `https://pengwow.github.io/KLineGP/llms/getting-started.md` | 필요할 때만 가져오기 |
| Skill | `https://pengwow.github.io/KLineGP/ai/skills/klinegp/SKILL.md` | IDE 코딩 어시스턴트 |

## 대규모 언어 모델용

- 먼저 <a href="../llms.txt">llms.txt</a> 인덱스를 읽고, 필요할 때만 `llms/` 아래의 단일 페이지를 가져오세요. 긴 컨텍스트 모델일 때만 <a href="../llms-full.txt">llms-full.txt</a>를 사용합니다.
- 모든 언어는 같은 접두사 아래에 자체 세트를 제공합니다: `/zh/`, `/ja/`, `/ko/`, `/de/`, `/fr/`, `/es/`, `/pt-br/`. 예를 들어 <a href="../llms/getting-started.md">getting-started.md</a>는 현재 언어로 연결됩니다.
- 인덱스는 llmstxt.org 구성을 따릅니다: 제목, 요약, 설명이 포함된 그룹 링크, 그리고 선택적인 Optional 섹션.

```text
https://pengwow.github.io/KLineGP/llms.txt
https://pengwow.github.io/KLineGP/llms-full.txt
https://pengwow.github.io/KLineGP/llms/getting-started.md
https://pengwow.github.io/KLineGP/zh/llms.txt
https://pengwow.github.io/KLineGP/zh/llms-full.txt
```

## AI 코딩 어시스턴트용

- Skill의 동작 계층은 <a href="../../ai/skills/klinegp/SKILL.md">SKILL.md</a>입니다: 트리거 조건, 철칙, 작업 라우팅, 최소 패턴, 반례, 검증 단계를 담고 있습니다. `references/` 폴더에는 오프라인 영어 기술 문서 24편이 있습니다. 스크립트 없는 순수 Markdown입니다.
- 설치 방법: 디렉터리를 어시스턴트의 skills 폴더(`~/.claude/skills/klinegp` 또는 프로젝트의 `.claude/skills/klinegp`)로 복사하거나 사이트 경로 `ai/skills/klinegp`에서 다운로드합니다. 다른 어시스턴트는 프로젝트 규칙이나 스킬로 불러올 수 있습니다.
- 버전 정보: 문서와 skill은 `0.2.0`, `gpui = "=0.3.0"`, Rust `1.100.0`(edition 2024)에 대응합니다.

```sh
mkdir -p ~/.claude/skills
cp -R docs/site/skills/klinegp ~/.claude/skills/klinegp
```

## 프롬프트 템플릿

아래 프롬프트를 채팅 또는 코딩 어시스턴트에 복사하면 코드를 쓰기 전에 인덱스나 skill을 먼저 읽도록 지시할 수 있습니다:

```text
Before writing or changing any KLineGP code, read https://pengwow.github.io/KLineGP/llms.txt (or the local skill at skills/klinegp/SKILL.md and its references/). Do not invent KLineGP types, signatures or configuration fields; use only what those files document. KLineGP is version 0.2.0 and requires gpui = "=0.3.0" with Rust 1.100.0. After editing, run cargo check and the relevant tests, and report any remaining errors.
```

## 버전과 신뢰 경계

- 문서와 산출물은 KLineGP `0.2.0`에 대응합니다. API 시그니처는 docs.rs와 skill references를 기준으로 합니다. 버전 차이는 [버전과 호환성](migration.md)을 참고하세요.
- AI가 생성한 코드는 `cargo check`와 관련 테스트로 검증한 뒤에 신뢰해야 합니다.
- 문서와 데모는 결정적 합성 데이터를 사용합니다. KLineGP는 실시장 피드나 매칭 엔진을 제공하지 않습니다.

## 유지 관리

- llms 산출물은 `docs:build` 시 페이지 Markdown에서 자동 생성됩니다. skill references는 `npm --prefix docs/site run ai:sync`로 생성됩니다. 생성 파일을 직접 편집하지 말고, 가이드를 바꾼 뒤 동기화를 다시 실행하고 결과를 커밋하세요.
