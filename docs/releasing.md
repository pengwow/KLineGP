# KLineGP 发布流程

workspace 内的所有 crate 共用同一个版本；crates.io 发布清单是 `klinegp-core`、`klinegp-agg`、`klinegp-gpui`、`klinegp`、`klinegp-tui` 五个公开 crate（见 [`scripts/publish_crates.sh`](../scripts/publish_crates.sh)）；`klinegp-cli` 保持 `publish = false`，只作为仓库内二进制分发。发布由 [`.github/workflows/release.yml`](../.github/workflows/release.yml) 手动触发：GitHub → Actions → **Release** → **Run workflow**。

## 一次性准备：crates.io Trusted Publishing

0.1.0 已经由本地 `cargo publish` 首次发布。后续发布使用 crates.io Trusted Publishing（OIDC，短期 token，不在仓库里保存长期 `CARGO_REGISTRY_TOKEN`）。需要给 `klinegp-core`、`klinegp-gpui`、`klinegp` 三个已有 crate 各配置一次；`klinegp-agg` 与 `klinegp-tui` 需要先完成一次手动首次发布再配置（见下文）：

1. 打开 <https://crates.io/crates/klinegp-core/settings>，进入 **Trusted Publishing** → **Add** → **GitHub**：
   - Repository owner：`pengwow`
   - Repository name：`KLineGP`
   - Workflow filename：`release.yml`
   - Environment：留空
2. 对 <https://crates.io/crates/klinegp-gpui/settings> 与 <https://crates.io/crates/klinegp/settings> 重复同样的配置。
3. 仓库不需要 `CARGO_REGISTRY_TOKEN` secret；workflow 用 OIDC 换取有效期 30 分钟的 token。一次认证覆盖同一 repository / workflow 下所有配置了 Trusted Publishing 的 crate。

如果这三个 crate 没有全部配置，认证步骤会在推送提交和 tag 之前失败，不会留下「已推送版本但没有发布」的状态。

### `klinegp-agg` 的首次发布

`klinegp-agg` 是 0.10.0 新增的公开 crate，依赖 `klinegp-core`。与 `klinegp-tui` 相同，crates.io 的 Trusted Publishing 只适用于已经发布过的 crate（首次发布需要 API token），所以它需要一次手动首次发布，之后才能加入 OIDC 流程：

1. 先让 `klinegp-core` 的目标版本发布到 crates.io（`klinegp-agg` 依赖它）；从包含目标版本的 `main` 或 tag 检出代码。
2. 在维护者本机终端执行 `cargo login`，按提示输入具有发布权限的 crates.io API token。不要把 token 写入仓库、聊天或 CI 日志。
3. 在仓库根目录执行 `cargo publish -p klinegp-agg --locked`。
4. 首次发布成功后，打开 <https://crates.io/crates/klinegp-agg/settings> → **Trusted Publishing**，按上面的字段（owner `pengwow`、repo `KLineGP`、workflow `release.yml`、environment 留空）添加配置。

发布脚本把 `klinegp-agg` 排在 `klinegp-core` 之后、`klinegp-gpui` 之前：如果 agg 首次发布尚未完成，流程会先发布 `klinegp-core`，再在 `klinegp-agg` 处停住。补完上面四步后，用 `bump=keep` 重跑，已发布的 crate 会被跳过，继续后续 crate 并创建 GitHub Release。

### `klinegp-tui` 的首次发布

`klinegp-tui` 是 0.5.0 新增的公开 crate。crates.io 的 Trusted Publishing 只适用于已经发布过的 crate（首次发布需要 API token），所以它需要一次手动首次发布，之后才能加入 OIDC 流程：

1. 先让 `klinegp-core` 的目标版本发布到 crates.io（`klinegp-tui` 依赖它）；从包含目标版本的 `main` 或 tag 检出代码。
2. 在维护者本机终端执行 `cargo login`，按提示输入具有发布权限的 crates.io API token。不要把 token 写入仓库、聊天或 CI 日志。
3. 在仓库根目录执行 `cargo publish -p klinegp-tui --locked`。
4. 首次发布成功后，打开 <https://crates.io/crates/klinegp-tui/settings> → **Trusted Publishing**，按上面的字段（owner `pengwow`、repo `KLineGP`、workflow `release.yml`、environment 留空）添加配置。

发布脚本把 `klinegp-tui` 排在最后：如果首次发布尚未完成，流程会先推送 tag 并发布前四个 crate，再在 `klinegp-tui` 处停住。补完上面四步后，用 `bump=keep` 重跑，已发布的 crate 会被跳过，随后创建 GitHub Release。

## 触发参数

必须从 `main` 分支触发（workflow 会检查 `GITHUB_REF`）。

| 输入 | 取值 | 说明 |
| --- | --- | --- |
| `bump` | `patch` | `0.1.0` → `0.1.1` |
|  | `minor` | `0.1.0` → `0.2.0` |
|  | `major` | `0.1.0` → `1.0.0` |
|  | `keep` | 沿用 `Cargo.toml` 当前版本；不递增、不提交。已存在 tag 时恢复该版本的失败发布；缺少 tag 时为当前 `main` HEAD 补打 tag 后发布 |
| `dry_run` | `true` | 只跑检查、递增、提交与打包（提交只存在于临时 runner 上），不推送、不发布 |
| `extra_notes` | Markdown 字符串（可选） | 追加到自动生成的 `### Changes` 之后的附加说明（例如 `### Compatibility` 兼容性清单），同时写入 `CHANGELOG.md` 新版本段与 GitHub Release 说明 |

> `extra_notes` 包含多行 Markdown 时，请通过 API 或 `gh workflow run release.yml --ref main -f bump=minor -f extra_notes="$(cat notes.md)"` 传入；GitHub Actions 网页端的 string 输入框是单行的，直接粘贴多行内容会把换行折叠成空格。

## 一次成功运行会做什么

1. 运行与 `ci.yml` 对应的检查：fmt、三套严格 clippy（workspace、`gpui-test-support`、`klinegp-agg` 的 `iana-timezone`）、workspace 测试、`gpui-test-support` feature 测试与 `klinegp-agg` 的 `iana-timezone` feature 测试（使用 `--tests` 跑全部测试目标）、依赖守卫、发布脚本单测与文档站单元测试（`npm ci && npm run test:unit`）。
   发布任务运行在 `ubuntu-latest`，并安装与主 CI 相同的 Linux 系统依赖；真实窗口与性能门禁仍只在固定的 macOS arm64 基线机上执行。
2. 按 `bump` 同步版本：`Cargo.toml` 的 `[workspace.package] version`、`klinegp-agg` / `klinegp-gpui` / `klinegp` / `klinegp-tui` / `klinegp-cli` 的内部 path 依赖 pin、README 的当前版本引用、`Cargo.lock`、`CHANGELOG.md`（在顶部插入 `## [x.y.z] - UTC 日期` 与基于提交生成的 `### Changes`、可选 `extra_notes`，并追加 release link），以及文档站的当前版本槽位（8 语种 `getting-started` / `environment` / `faq` / `aggregation` / `migration` 的 `klinegp` / `klinegp-core` / `klinegp-agg` 安装 pin、`migration` 前 25 行当前版本 `` `x.y.z` ``、`skills/klinegp/SKILL.md` 的版本行与安装 pin，并通过 `node --input-type=module -e` 直接导入 `docs/site/scripts/ai-assets.mjs` 调用 `syncSkillReferences({ siteDir })` 重新生成提交的 `references/`）。若写盘或同步步骤失败，脚本会回滚所有已修改的版本、文档与 `skills/klinegp` 文件，不留下半递增状态。
3. `cargo metadata --locked` 校验锁文件，并在**版本递增之后**再次运行文档站 `npm run test:unit` 校验新 pin 与 `references/` 一致性（因为推送使用 `GITHUB_TOKEN` 不会触发后续 CI）。
4. `patch` / `minor` / `major` 提交 `chore(release): vX.Y.Z` 并打 annotated tag `vX.Y.Z`；`keep` 不递增、不提交，缺少 tag 时为当前 HEAD 补打 tag。
5. `cargo package --workspace --no-verify` 检查 workspace 各包都能打包。
6. 用 Trusted Publishing 认证后推送 `main` 与 tag。
7. 依次发布 `klinegp-core` → `klinegp-agg` → `klinegp-gpui` → `klinegp` → `klinegp-tui`（[`scripts/publish_crates.sh`](../scripts/publish_crates.sh)；crates.io 上已存在的版本会跳过）。`klinegp-agg` 与 `klinegp-tui` 必须已经完成首次发布并配置 Trusted Publishing。
8. 创建 GitHub Release：说明取上一个 tag 到 `vX.Y.Z^` 之间的提交标题、可选 `extra_notes` 与 compare 链接。

> 推送使用 `GITHUB_TOKEN`；GitHub 不会为它触发的 push 再创建 CI run，所以发布 workflow 内部运行了与 CI 相同的检查。修改 `ci.yml` 的检查步骤时请同步修改 `release.yml`。

## 半途失败与恢复

crates.io 的已发布版本不能覆盖（只能 yank），所以发布流程把认证放在推送之前，并支持用同一版本重试：

- 在认证之前失败（检查、打包等）：远端没有变化，直接重跑即可。
- 认证失败：提交 / tag 只留在临时 runner 上，远端没有变化；确认 Trusted Publishing 配置后重跑。
- `klinegp-agg` / `klinegp-tui` 首次发布尚未完成：认证与前序 crate 可能已经成功并推送 tag，发布会在尚未完成首次发布的 crate 处失败（`klinegp-agg` 停在 `klinegp-core` 之后，`klinegp-tui` 停在最后）。按对应「首次发布」小节完成手动发布并配置 Trusted Publishing，再用 `bump=keep` 重跑。
- 已推送提交与 tag、但某个 crate 发布失败（例如网络或限流）：选 `bump=keep` 重跑。已有 tag 时 `HEAD` 必须就是该 tag 的提交；如果版本已提交到 `main` 但还没有 tag，`bump=keep` 会在当前 `HEAD` 补打 tag 并继续。脚本会跳过已存在的 crate 版本，继续剩余 crate。
- GitHub Release 创建失败：同样用 `bump=keep` 重跑；已经存在的 Release 会跳过。

`keep` 不递增也不改文件，所以恢复发布时不要手动改版本号或移动 tag。

## CHANGELOG 与文档版本约束

- **`CHANGELOG.md` 不要保留 `## [Unreleased]` 段**：发布脚本总是把新版本段插到第一个 `## [` 之前，遇到 `[Unreleased]` 会直接报错拒绝发布。预发布说明请先写进 PR 描述；发版时由发布脚本根据上一个 tag 到 HEAD 的提交标题生成 `### Changes`。详细的 `Compatibility`（或补充 `Added`）说明通过 `release.yml` 的 `extra_notes` 输入传入（会自动排在 `### Changes` 之后并同时进入 GitHub Release），或本地手动递增时写进 `--notes-file` 文件一并传入。`migration.md` 等指南里也不能留「下一版本尚未发布」的过时表述。
- **文档版本漂移防线**：`ci.yml` 的 `docs-unit` 任务、`pages.yml` 的 `build-docs` 和 `release.yml` 都会执行 `npm run test:unit`。其中单测会校验 8 语种安装 pin、`migration` 当前版本槽位与 `SKILL.md` 版本行都和 `Cargo.toml` workspace 版本一致，并要求 `references/` 与页面渲染结果字节一致；正文中的能力描述尽量使用「当前发布版本」这类 timeless 表述，避免硬编码版本号。

## 本地预览 / 运行版本递增

```sh
printf '### Changes\n\n- ...\n' > /tmp/notes.md
python3 scripts/bump_version.py minor --dry-run --notes-file /tmp/notes.md
python3 scripts/bump_version.py minor --notes-file /tmp/notes.md
```

`--dry-run` 只校验并输出下一个版本，不写文件。脚本会拒绝以下情况：workspace 与内部依赖 pin 版本不一致、Cargo.lock 中找不到每个 workspace package 的唯一一条记录、除历史验证记录之外仍有未处理的旧版本引用。

测试：`python3 -m unittest scripts/test_bump_version.py`（`ci.yml` 中也会运行）。
