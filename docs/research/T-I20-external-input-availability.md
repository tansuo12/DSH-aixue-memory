# T-I20 剩余范围外部输入与环境只读取证报告

| 项 | 值 |
|---|---|
| 任务 | 只读取证 T-I20 剩余范围（TS Host Remote、React UI、locale、6 spec、本地 RPC 最小客户端）的外部输入与环境 |
| 角色 | dsh-ai-researcher（外部机制评估） |
| 日期 | 2026-12-21（Asia/Shanghai） |
| 工作区基线 | `/workspace/DSH-aixue-memory-6cus1myx`，main `cc336336d8bcb0636edce60260898868243b2b6e` |
| 取证方式 | 只读命令；官方仓库与团队仓库只读克隆到 `/tmp/dsh-official`、`/tmp/dsh-dao` 取证；未改工作区既有文件、未新增依赖、未提交/推送 |
| 官方固定快照 | `deepseek-ai/deepseek-harness` HEAD `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`（`2026-12-17T19:31:37+08:00`），tag `dsh-v0.3.0-rc.4` = `22a53e17f6b4c38096bfa655da76c46f2f9887b3` |

> 说明：本报告只记录本次实际命令与文件取证结果；未执行项、文件不存在项均显式标「未找到/未验证」。历史材料名称按 `docs/rust-rewrite/dsh-official-baseline.md` §4 口径称为「历史非官方 TS 包快照」。

---

## 1. 四项结论摘要

1. **官方 DSH UI Remote/slot/config 契约：可用（静态证据齐全）**。按仓库基线 `docs/rust-rewrite/dsh-official-baseline.md:13-14` 固定到 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` / tag `dsh-v0.3.0-rc.4`，本次实测 `git ls-remote` 与快照内容一致。官方 UI 参照面 `apps/web/`、`apps/desktop/`、`packages/client/`（实测 67 个 `ui-*` 包）、`packages/extensions/ui-cordis/` 存在；Remote（`packages/typert/protocol`）、slot（`packages/client/ui-slots`、`ui-renderer`）、config（`packages/client/ui-settings`）、locale 运行时（`packages/client/locale`）均可在固定快照中给出精确 `文件:行`。但官方快照中 DAO 相关路径为 **0**，**不包含**任何 DAO 实现、6 个 DAO spec 或 DAO locale 源文件。
2. **历史 9 个 TS 包、6 个 spec（118 用例）、locale 源材料：全部未找到/未验证**。工作区仓库 main、全部远端分支与历史均无 `.ts/.tsx`、`.spec.*`、`package.json`、`locale` 文件；本沙箱全盘未找到 `dao-rust-handoff-2026-12-19.zip`、`client-ui-dao-memory` 或 6 个 spec 文件；官方基线固定快照中 9 个包路径全部 ABSENT、DAO 6 个 spec 精确路径全部 ABSENT、DAO locale 源路径全部 ABSENT；9 个历史包的 npm 名称在 `registry.npmjs.org` 实测全部 HTTP 404。仅文档（T-C01/T-C02/T-B01/T-B03 等）保留名称、计数、哈希与契约描述；历史快照压缩包 sha256 无法核验。
3. **本沙箱 Node/pnpm 实测：Node `v22.23.4`、npm `10.9.9`、pnpm `10.12.4`、corepack `0.36.0`**。相对「Node ≥24.9」存在缺口（22.23.4 < 24.9），同时低于官方 DSH 根清单 `engines.node: "^24.22.3 || >=26.13.1"`（`package.json:8-9`）；pnpm `10.12.4` 低于官方 `packageManager: "pnpm@11.28.5"`（`package.json:7`）。沙箱内无 `tsc/tsx/vitest/esbuild/tsdown/oxlint`，无 `package.json`/`node_modules`/TS 源文件（`rustc`/`cargo` 也不在 PATH）。**TS 构建/测试不具备条件**（未执行）。
4. **R-02/R-05/R-06/R-07 输入可用性**：
   - **R-02 TS Host Remote：BLOCKED（完整实现与行为验收）；仅「契约/骨架层」可在另行裁定后开工**。可用官方 Remote 契约 + T-C02 冻结契约 + PR #3 Rust `dao-ui-host`（未合并）；缺历史 `client-ui-dao-memory` 的 `src/index.ts`、`src/types.ts`、`package.json` 与宿主依赖，缺 TS 构建/测试环境，且 C-01/C-02/C-03/C-06 契约边界未定。
   - **R-05 React UI：BLOCKED（缺 React UI 源文件 + 构建环境不达标）**。仅 T-C02 UI 行为契约与官方 slot/locale/config 契约可用；缺 React TS/TSX 组件、CSS Modules、`settings-fields.ts`、历史 `package.json` 与 6 spec。
   - **R-06 locale：缺材料 → 行为等价 BLOCKED**。仅键清单（面板 162 / 设置 156）与官方 locale 运行时契约可用；缺 `locales.ts`、`locales/settings.ts`、`locale/*.json` 及全部实际译文/元数据值。
   - **R-07 6 spec：BLOCKED（缺 6 个 spec 源文件 / 118 用例）**。仅 T-C02 §13 的文件名、用例数、用例名与哈希清单可用；6 个文件不存在，不能运行或据此声称行为等价。

**排期红线**：不得以 `@deepseek-ai/dsh-client-ui-dao-memory`、`packages/experimental/client-ui-dao-memory` 或历史快照为已存在前提排期；官方仓库无此路径，npm 实测 404，历史压缩包不在本环境。若另立新实现，必须使用新包名/路径/manifest 裁定并固定官方快照 `9e7a095…` / `dsh-v0.3.0-rc.4`。

---

## 2. 官方 DSH UI Remote / slot / config 契约（固定版本与精确路径）

### 2.1 固定坐标与实测

| 项 | 实测结果 | 与仓库基线对照 |
|---|---|---|
| 官方仓库 | `https://github.com/deepseek-ai/deepseek-harness.git` | `dsh-official-baseline.md:9` |
| `git ls-remote --heads origin` | `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b refs/heads/master` | 与 `dsh-official-baseline.md:13` 一致 |
| 快照 `git log -1` | `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b 2026-12-17T19:31:37+08:00` | 与 `dsh-official-baseline.md:13` 一致 |
| tag `dsh-v0.3.0-rc.4` | `22a53e17f6b4c38096bfa655da76c46f2f9887b3` | 与 `dsh-official-baseline.md:14` 一致 |
| 根 `package.json` | `"version": "0.3.0-rc.4"`（:3）、`"packageManager": "pnpm@11.28.5"`（:7）、`"engines": {"node": "^24.22.3 || >=26.13.1"}`（:8-9） | 与 `T-B03/dsh-baseline-recheck.md:58` 一致 |
| 许可 | `LICENSE` 首行 `MIT License`，`Copyright (c) 2026 DeepSeek` | 与 `dsh-official-baseline.md:11` 一致 |

### 2.2 UI 参照面路径（固定快照 `9e7a095…`）

| 路径 | 实测 | 证据 |
|---|---|---|
| `apps/web/` | 存在（含 `package.json`、`src`、`vite.config.ts` 等） | `git ls-tree --name-only FETCH_HEAD:apps/web`；基线 `dsh-official-baseline.md:25` |
| `apps/desktop/` | 存在（含 `src`、`renderer`、`package.json` 等） | `git ls-tree --name-only FETCH_HEAD:apps/desktop`；基线 `:26` |
| `packages/client/` | 存在，`ui-*` 包实测 **67** 个 | `git ls-tree --name-only FETCH_HEAD:packages/client \| grep -c '^ui-'` → 67；基线 `:27` |
| `packages/extensions/ui-cordis/` | 存在（`package.json` 版本 `0.3.0-rc.4`，`src/client/index.ts` 等） | `git ls-tree`；基线 `:28` |
| `packages/experimental/` | 83 个包，`dao` 命中 **0** | `git ls-tree --name-only FETCH_HEAD:packages/experimental`；基线 `:67` |
| 全树 `dao` 命中 | **0** | `git ls-tree -r --name-only FETCH_HEAD \| grep -ci dao` → 0 |

### 2.3 Remote 契约（Host 标注 + Client 挂载 + 结果信封）

| 契约面 | 精确路径（固定快照内） | 文件:行证据 |
|---|---|---|
| 结果信封 `RemoteResult<T>` | `packages/typert/protocol/src/types.ts` | `:130-132`：`{ok:true,value:T} \| {ok:false,error:RemoteFailure}` |
| 错误映射/错误码/失败类型 | `packages/typert/protocol/src/types.ts` | `:103-113`（`RemoteErrorDetailsMap`、`RemoteErrorCode`）、`:119-121`（`RemoteFailure`） |
| Remote 贡献 `TypertRemoteContribution` | `packages/typert/protocol/src/types.ts` | `:527-532`（`package`、`descriptors`） |
| Client Remote 能力 `TypertClientRemote` | `packages/typert/protocol/src/types.ts` | `:620-637`；`$mount(contribution): Promise<TypertDisposer>` 在 `:626`；`$on(event, listener)` 在 `:636` |
| Host 服务基类 `TypertRemoteService` / `bindTypertRemote` | `packages/typert/protocol/src/index.ts` | `:236-264`（`bindTypertRemote`、`TypertRemoteService` 构造器） |
| `@Remote` 装饰器 | `packages/typert/protocol/src/index.ts` | `:282-317`（无参/名称/选项重载与实现） |
| `@RemoteScope` 装饰器 | `packages/typert/protocol/src/index.ts` | `:369-396` |
| 标记读取 `remoteMethods(service)` | `packages/typert/protocol/src/index.ts` | `:404-408` |
| 协议包版本 | `packages/typert/protocol/package.json` | `"version": "0.3.0-rc.4"` |
| Remote 装配入口（示例） | `packages/api/remotes/src/client/index.ts` | 头部导入各包 `/remote` 生成贡献；包 `packages/api/remotes/package.json` 版本 `0.3.0-rc.4` |
| 客户端使用示例 | `packages/extensions/ui-cordis/src/client/index.ts` | `:78-83` 使用 `ctx.remote.$on(...)`；`:86-87` 使用 `ctx.slots.inject/register` |

### 2.4 Slot 契约

| 契约面 | 精确路径 | 文件:行证据 |
|---|---|---|
| `SlotMap` / `SlotFactoryMap` / `LocaleNamespaceMap` 声明合并入口 | `packages/client/ui-slots/src/client/index.ts` | `:26`、`:29`、`:43` |
| `PropsLocale<N>` | `packages/client/ui-slots/src/client/index.ts` | `:93` |
| `PropsRuntime<...>`（含 InjectFace / locale / render 组合） | `packages/client/ui-slots/src/client/index.ts` | `:255-262`、`:601-648` |
| `register(options, component)` 两个重载与实现 | `packages/client/ui-slots/src/client/index.ts` | `:1222-1238`、`:1249-1266`、`:1268` |
| `SlotRegistry extends Service` | `packages/client/ui-renderer/src/client/registry.ts` | `:133` |
| `inject(key, callback)` | `packages/client/ui-renderer/src/client/registry.ts` | `:222-282` |
| `_register` / `register` | `packages/client/ui-renderer/src/client/registry.ts` | `:489-504`、`:756-761` |
| `conversation.input.dock` 槽位声明 | `packages/client/ui-conversation/src/client/contract/slots.ts` | `:342`（`kind:'list'; scope:'session'`） |
| `sidebar.footer.action` 槽位声明 | `packages/client/ui-sidebar/src/client/contract/slots.ts` | `:89`（`kind:'list'; scope:'root'`） |
| `settings.section` 槽位声明 | `packages/client/ui-settings/src/client/contract/slots.ts` | `:75`（`kind:'list'; scope:'root'`）；`:18-21` 声明 `settings.section.view` 及其 `children: {'settings.section': {kind:'list'; scope:'root'}}` |
| `ui-slots` / `ui-renderer` 包版本 | `packages/client/ui-slots/package.json`、`packages/client/ui-renderer/package.json` | 均为 `"version": "0.3.0-rc.4"` |

### 2.5 Config 契约

| 契约面 | 精确路径 | 文件:行证据 |
|---|---|---|
| 配置表单快照 `ConfigFormSnapshot<T>` | `packages/client/ui-settings/src/client/config-form-types.ts` | `:10-34`（`status: 'loading' \| 'ready' \| 'unavailable'`、`value/base/user/revision/writable`） |
| 配置表单接口 `ConfigForm<T>` | `packages/client/ui-settings/src/client/config-form-types.ts` | `:40-93`（`getSnapshot` :43、`subscribe` :49、`mutate` :60、`set`、`unset`） |
| `ConfigFormController` | `packages/client/ui-settings/src/client/config-form.ts` | `:50-134`（`getSnapshot` :89、`subscribe` :98、`mutate` :129） |
| `ConfigForms extends Service` | `packages/client/ui-settings/src/client/config-form.ts` | `:236-327`（`get(entryId)` :284、`whileServed(namespaces, register)` :308） |
| 设置 schema 服务 | `packages/client/ui-settings/src/client/schema.ts` | `:4-6`（`SchemaNode`）、`:46`（`SettingsSchemaService`）、`:56`（`rehydrate`）、`:66`（`validate`） |
| Host `Config`（schemastery） | `packages/client/ui-settings/src/index.ts` | `:16`：`export const Config = z.object({...})` |
| locale Host `Config` | `packages/client/locale/src/index.ts` | `:23`：`export const Config = z.object({...})` |
| `ui-settings` / `locale` 包版本 | `packages/client/ui-settings/package.json`、`packages/client/locale/package.json` | 均为 `"version": "0.3.0-rc.4"` |

### 2.6 Locale 运行时契约（官方）

| 契约面 | 精确路径 | 文件:行证据 |
|---|---|---|
| `LocaleRuntime` | `packages/client/locale/src/client/index.ts` | `:166` |
| `register`（命名空间+多语言字典 / 单语言重载） | `packages/client/locale/src/client/index.ts` | `:390-441`（重载 :403、实现 :404） |
| `bind(ns)` 绑定 `t` | `packages/client/locale/src/client/index.ts` | `:452-468` |
| `translate` 回退与 `{name}` 插值 | `packages/client/locale/src/client/index.ts` | `:470-478`（fallback chain 查找，`:476` 插值） |
| 内置 8 语言注册示例 | `packages/client/locale/src/client/index.ts` | `:586-587`（`zh,en,ja,es,fr,de,ru,pt`） |
| 官方 locale 文件（注意：是 DSH UI 自身资源） | `packages/client/locale/locale/*.json`、`src/locales/*.ts` | 8 个 `locale/{de,en,es,fr,ja,pt,ru,zh}.json` 与 8 个 `src/locales/*.ts` + `settings.ts`；**不是** DAO 记忆插件 locale 源 |

> 静态核对范围说明：以上为固定快照源码的文件:行静态证据；未在官方 DSH 中执行构建或测试（环境不达标，见 §4）。

---

## 3. 历史 9 个 TS 包 / 6 个 spec / locale 源材料可用性

### 3.1 可用性总表

| 类别 | 期望位置/名称 | 工作区仓库（main 及全部分支/历史） | 本沙箱历史快照 | 官方基线 `9e7a095…` | 结论 |
|---|---|---|---|---|---|
| 历史非官方 TS 包快照（9 个 TS 包） | `dao-rust-handoff-2026-12-19.zip` 内 `packages/experimental/*` | 无（TS/spec/package.json 命中 0） | 未找到 zip/解压目录（全盘搜索 0） | 9 个包路径全部 ABSENT；全树 `dao` 命中 0 | **未找到/未验证**（zip sha256 无法核验） |
| 6 个 spec（118 用例） | `packages/experimental/client-ui-dao-memory/tests/*.spec.*` | 无 | 未找到 6 个 spec 文件 | 6 个精确路径全部 ABSENT | **未找到/未验证**（仅文档记录文件名/用例数/用例名/哈希） |
| locale 源材料 | `src/client/locales.ts`、`src/client/locales/settings.ts`、`locale/*.json` | 无 | 未找到 | 3 类路径全部 ABSENT | **未找到/未验证**（仅 T-C02 键清单与计数） |

### 3.2 9 个历史非官方 TS 包

名称来自 `docs/rust-rewrite/dsh-official-baseline.md:52-62`（原始清单见 `docs/deliveries/T-C01/contract-baseline.md` §1）。实测：

| # | 包目录（快照内 `packages/experimental/…`） | npm 名 | 仓库 | 历史快照 | 官方基线 | npm registry |
|---:|---|---|---|---|---|---|
| 1 | `dao-memory-store` | `@deepseek-ai/dsh-dao-memory-store` | 无 | 未找到 | ABSENT | HTTP 404 |
| 2 | `dao-memory-cold` | `@deepseek-ai/dsh-dao-memory-cold` | 无 | 未找到 | ABSENT | HTTP 404 |
| 3 | `dao-substrate` | `@deepseek-ai/dsh-dao-substrate` | 无 | 未找到 | ABSENT | HTTP 404 |
| 4 | `dao-memory` | `@deepseek-ai/dsh-dao-memory` | 无 | 未找到 | ABSENT | HTTP 404 |
| 5 | `dao-bundle` | `@deepseek-ai/dsh-dao-bundle` | 无 | 未找到 | ABSENT | HTTP 404 |
| 6 | `dao-agent-bundle` | `@deepseek-ai/dsh-dao-agent-bundle` | 无 | 未找到 | ABSENT | HTTP 404 |
| 7 | `client-ui-dao-memory` | `@deepseek-ai/dsh-client-ui-dao-memory` | 无 | 未找到 | ABSENT | HTTP 404 |
| 8 | `dao-memory-mcp` | `@deepseek-ai/dsh-dao-memory-mcp` | 无 | 未找到 | ABSENT | HTTP 404 |
| 9 | `dao-tier-b-preview` | `@deepseek-ai/dsh-dao-tier-b-preview` | 无 | 未找到 | ABSENT | HTTP 404 |

补充事实：
- 历史快照压缩包 sha256 记录为 `bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c`（`docs/deliveries/T-C02/ui-contract-baseline.md:9`），**文件不在本沙箱，sha256 未验证**。
- 历史快照记录的源提交 `f021872327827989da576a8d7e58def98444ec55` 本次复测仍不可达：`git fetch --depth 1 origin f0218723…` 退出码 128（`upload-pack: not our ref`），GitHub commit 页面 HTTP 404；与 `docs/deliveries/T-B03/dsh-baseline-recheck.md:19,211` 记录一致。
- `T-B03` 记录 9 个历史包在官方参考提交全部 ABSENT（`dsh-baseline-recheck.md:16,141`）；本次以固定快照 `9e7a095…` 逐包 `git cat-file -e` 复测，结果一致（9/9 ABSENT）。
- 历史包统计（文件数/spec 数/宿主依赖数）仅见 `T-B03` §5.1 文档表；本次无法从源文件复核，标「未验证」。

### 3.3 6 个 spec（118 用例）

名称、用例数来自 `docs/deliveries/T-C02/ui-contract-baseline.md:35-36,54,485-512`。

| spec 文件 | 用例数 | 仓库 | 历史快照 | 官方基线精确路径 | 可用内容 |
|---|---:|---|---|---|---|
| `panel.host.spec.ts` | 46 | 无 | 未找到 | ABSENT | 仅 T-C02 §13 用例名与覆盖说明 |
| `manager.client.spec.tsx` | 22 | 无 | 未找到 | ABSENT | 仅 T-C02 §13 用例名与覆盖说明 |
| `panel.client.spec.tsx` | 18 | 无 | 未找到 | ABSENT | 仅 T-C02 §13 用例名与覆盖说明 |
| `panel.mount.client.spec.ts` | 16 | 无 | 未找到 | ABSENT | 仅 T-C02 §13 用例名与覆盖说明 |
| `settings.client.spec.tsx` | 13 | 无 | 未找到 | ABSENT | 仅 T-C02 §13 用例名与覆盖说明 |
| `manager.store.client.spec.ts` | 3 | 无 | 未找到 | ABSENT | 仅 T-C02 §13 用例名与覆盖说明 |
| **合计** | **118** | — | — | 6/6 ABSENT | — |

补充事实：
- 官方仓库存在**同名不同包**的 spec（例如 `packages/api/session-controller/tests/manager.client.spec.ts`、`packages/experimental/timeline/tests/panel.client.spec.tsx`、`packages/experimental/timeline/tests/settings.client.spec.tsx` 等），但它们不是 DAO 的 6 个 spec，不能替代或计入 118 用例。
- T-C02 §1 记录 6 个 spec 的 sha256（`ui-contract-baseline.md:70-75`），因文件缺失，**哈希未验证**；用例内容与运行结果**未验证**。

### 3.4 locale 源材料

| 源材料 | 期望路径（历史包内） | 仓库 | 历史快照 | 官方基线 | 可用内容 |
|---|---|---|---|---|---|
| 面板/管理器字典 `locales.ts` | `src/client/locales.ts` | 无 | 未找到 | ABSENT | T-C02 §11.2 记录 162 key、8 语言（zh/en/ja/es/fr/de/ru/pt；en…pt 各显式 141 + 共享 21）；附录 A 仅键名清单，**无译文值** |
| 设置页字典 `settings.ts` | `src/client/locales/settings.ts` | 无 | 未找到 | ABSENT | T-C02 §11.2 记录 156 key、仅 zh/en 注册；附录 B 仅键名清单，**无译文值** |
| 插件元数据 | `locale/{de,en,es,fr,ja,pt,ru,zh}.json`（8 文件） | 无 | 未找到 | ABSENT | T-C02 §11.2 仅记录每语言 2 key（`meta.title`/`meta.description`），**元数据值未找到** |

补充事实：
- 官方 `packages/client/locale/locale/*.json`（8 个）与 `src/locales/*.ts` 是 DSH UI 自身的 locale 资源，**不是** DAO 记忆插件的 locale 源材料，不能替代。
- T-C02 §4 记录 4 条持久化中文固定串与 `标签管理：{tag}` 前缀、§10 记录错误码映射、§11.3 记录 `triggerLabel`/`handleLabel` 等映射，这些是**部分固定契约文本**；完整 8 语言字典与 156 条设置文案的译文未在仓库/环境找到，**未验证**。

---

## 4. 本沙箱 Node/pnpm 实测与 TS 构建/测试条件

### 4.1 实测版本

| 组件 | 实测命令 | 输出 | 路径 |
|---|---|---|---|
| Node | `node --version` / `node -p process.execPath` | `v22.23.4` / `/usr/local/bin/node` | `/usr/local/bin/node` |
| npm | `npm --version` | `10.9.9` | `/usr/local/bin/npm` |
| pnpm | `pnpm --version` | `10.12.4` | `/usr/local/bin/pnpm` → `/opt/trae/package-managers/node_modules/.bin/pnpm` |
| corepack | `corepack --version` | `0.36.0` | `/usr/local/bin/corepack` |
| OS | `uname -srm`；`/etc/os-release` | `Linux 6.18.5 x86_64`；`Debian GNU/Linux 13 (trixie)` | — |
| Rust | `command -v rustc cargo` | 均 ABSENT（不在 PATH） | — |

### 4.2 与要求的缺口

| 要求 | 来源 | 本沙箱 | 缺口 |
|---|---|---|---|
| Node ≥ 24.9 | `docs/deliveries/T-C02/ui-contract-baseline.md:11,595` 记录「Node v22.23.4 < 24.9 构建要求」 | `v22.23.4` | **不满足**：22.23.4 < 24.9 |
| Node `^24.22.3 \|\| >=26.13.1` | 官方 DSH 根 `package.json:8-9`；`T-B03:58`；`T-B01:434` | `v22.23.4` | **不满足**（22.x 不在范围内） |
| pnpm `11.28.5` | 官方 DSH 根 `package.json:7`（`packageManager`）；`T-B03:58` | `10.12.4` | **不满足**：10.12.4 < 11.28.5 |
| Node 24 安装目录 | 本沙箱 `find / -xdev -maxdepth 4 -type d -name 'node-v24*'` / `find /opt /usr/local /home/trae -maxdepth 4 -type f -name node` | 仅 `/usr/local/bin/node`（v22.23.4） | 未找到 Node 24 安装 |

> 对照：`docs/deliveries/T-B01/env-baseline.md:18,48-50,126` 记录上一台主机曾安装 Node `v24.24.0`、npm `11.21.3`、pnpm `10.12.4`；本沙箱当前 Node 为 `v22.23.4`，与 T-C02/T-B03 记录的受限环境一致，并非 T-B01 主机环境。

### 4.3 TS 构建/测试条件

| 条件 | 实测 | 结论 |
|---|---|---|
| TypeScript 工具链（`tsc/tsx/vitest/esbuild/tsdown/oxlint`） | `command -v` 全部 ABSENT | 缺 |
| 项目清单/依赖 | 工作区无 `package.json`、无 `node_modules`；main 全树 `.ts/.tsx` 0 个 | 缺 |
| 6 个 spec 源文件 | 全盘未找到 | 缺 |
| Node 版本 | `v22.23.4` < 24.9（且低于官方 `^24.22.3 \|\| >=26.13.1`） | 不满足 |
| pnpm 版本 | `10.12.4` < 官方 `11.28.5` | 不满足 |
| 网络只读取证 | `git ls-remote` 成功；GitHub HTTP 200；`registry.npmjs.org` HTTP 200 | 可用于只读取证，不等于构建条件 |

**结论：本沙箱 TS 构建/测试不具备条件，未执行构建或测试。** 即使提供历史快照，仍需先解决 Node 版本（≥24.9，建议按官方 `^24.22.3 || >=26.13.1`）、pnpm 版本（11.28.5）以及 devDependencies 安装（React/Testing Library/vitest 等；本次任务禁止新增依赖，未安装）。

---

## 5. R-02 / R-05 / R-06 / R-07 输入可用性结论

> 说明：以下按「外部输入与环境」判定；不涉及实现方案取舍。历史材料名称与来源按 `dsh-official-baseline.md` 口径，不作为官方参照。

| 项 | 输入可用性判定 | 可用输入（实际路径/证据） | 缺失材料 | 说明 / 不可排期事项 |
|---|---|---|---|---|
| **R-02 TS Host Remote** | **BLOCKED（完整实现与行为验收）**；仅「契约/类型骨架层」可在另行裁定后开工 | ① 官方 Remote 契约：`packages/typert/protocol/src/types.ts:130-132,527-532,620-637`、`src/index.ts:236-264,282-317,369-396`（固定快照 `9e7a095…`）；② 仓库内 `docs/deliveries/T-C02/ui-contract-baseline.md` §3/§4/§5/§10（47 wire 类型、30 方法、4 配置键、固定中文串、错误码）；③ PR #3 分支 `trae/agent-i20-ui-host`（`883ec02`，未合并）Rust crate `crates/adapters/dao-ui-host` 及实现报告 §8；④ `T-B03` 已核对官方 46 个宿主导包在 `9e7a095…` 存在（仅存在性，未安装） | ① 历史 `client-ui-dao-memory/src/index.ts`（`daoMemoryPanel` 30 方法 Host Remote 桥接）、`src/types.ts`、`package.json`（`T-C02:7,56-77` 记录其哈希但文件未找到）；② 历史包宿主依赖与构建配置；③ TS 构建/测试环境（Node/pnpm/工具链/依赖）；④ C-01/C-02/C-03/C-06 契约边界未定（见 PR #3 报告 §8 与团队交接 T-I20） | 官方仓库无 `client-ui-dao-memory`（ABSENT）；npm 404；不得以旧包名/旧路径排期。若按 T-C02 + 官方契约新建 TS Host Remote，需要先裁定新包名/路径/manifest（C-08）及与 Rust `dao-ui-host` 的传输契约（C-01/C-02/C-03/C-06），且无法在本沙箱构建/测试。 |
| **R-05 React UI** | **BLOCKED（缺源文件 + 环境不达标）** | ① `T-C02` §1/§2/§7/§8/§9/§11/§12（UI 计数、五标签交互、刷新触发、设置页 10 组/102 字段/3 预设、错误码映射、解耦点）；② 官方 slot 契约 `packages/client/ui-slots/src/client/index.ts:26,93,255,622,1222-1268`、`ui-renderer/src/client/registry.ts:133,222,489,504,756-761` 及 `conversation.input.dock`/`sidebar.footer.action`/`settings.section` 声明（`ui-conversation/.../slots.ts:342`、`ui-sidebar/.../slots.ts:89`、`ui-settings/.../slots.ts:18-21,75`）；③ 官方 `packages/client/ui-primitives/` 存在于固定快照（未安装）；④ 官方 `ui-cordis` 示例 `packages/extensions/ui-cordis/src/client/index.ts:86-87` | ① 历史 `src/client` React TS/TSX 源文件（T-C02 §1 记 10 个 TS/TSX；哈希表含 `mount.ts`、`manager.ts`、`DaoMemoryManager.tsx`、`DaoMemorySettings.tsx`、`DaoMemoryPanelCard.tsx`、`MemoryForm.tsx`、`settings-fields.ts` 等）、CSS Modules；② 历史 `package.json`（依赖 `react ^19.3.1`、`react-dom ^19.3.1` 等，`T-C02:86`）与 `ui-primitives` 使用方式；③ 6 个 spec；④ TS 构建/测试环境 | 官方快照只有 DSH 自身 UI 组件与槽位/配置契约，没有 DAO 记忆 UI 源码；不得用旧包名或假设 `client-ui-dao-memory` 存在排期。可在新包名下按 T-C02 + 官方契约重建，但需先裁定 C-08 manifest、UI 视觉/文案来源与验收方式。 |
| **R-06 locale** | **缺材料 → 行为等价 BLOCKED**；仅键清单与官方运行时契约可用 | ① 官方 locale 运行时契约：`packages/client/locale/src/client/index.ts:166,390-441,452-478,586-587`（注册、绑定、回退、插值）；② `T-C02` §11.2 计数与语言域（面板 162 key/8 语言，设置 156 key/zh+en，`locale/*.json` 8 文件）、§11.4 附录 A/B 键清单、§10 错误码映射、§4 固定中文串 | ① `src/client/locales.ts`（面板/管理器完整字典）；② `src/client/locales/settings.ts`（设置页字典）；③ `locale/*.json` 8 个元数据文件；④ 8 语言实际译文与 156 条设置译文、元数据值（文档只有键名，没有值） | 官方 `packages/client/locale/locale/*.json` 与 `src/locales/*.ts` 是 DSH 自身 locale 资源，不是 DAO 字典，不能替代。若重建，需新写译文并接受与历史文案不等价；`T-C02` §11.5 的文案断言（如 panel/manager/settings spec）也因 spec 缺失无法验证。 |
| **R-07 6 spec** | **BLOCKED（缺 6 个 spec 源文件 / 118 用例）** | ① `T-C02` §1/§13/§15：6 个文件名、分文件用例数（46/22/18/16/13/3=118）、用例名清单、文件 sha256 清单、S1-S20 静态检查清单；② `T-C02` §13 覆盖映射（含 `reject`/`rebuildVectorIndex` 为间接覆盖的裁定说明） | ① 6 个 spec 源文件本体：`panel.host.spec.ts`、`manager.client.spec.tsx`、`panel.client.spec.tsx`、`panel.mount.client.spec.ts`、`settings.client.spec.tsx`、`manager.store.client.spec.ts`；② 历史快照压缩包；③ 运行环境（Node ≥24.9、pnpm、devDependencies） | 官方仓库同名文件属于其他包，不是 DAO spec；6 个精确路径全部 ABSENT。仅凭用例名无法复原断言与夹具，不能宣称 118 用例已验证/可运行。 |

---

## 6. 成本、风险与需要用户决策的点

### 6.1 需要用户/manager 决策

1. **是否提供历史非官方 TS 包快照压缩包** `dao-rust-handoff-2026-12-19.zip`（记录 sha256 `bcee2666…`）。提供后可核验 sha256 与 6 spec/locale/9 包源文件；但按 `dsh-official-baseline.md:72-74,95-99`，它只能作为历史契约输入，不能作为官方对照或新任务排期依据。
2. **若不提供历史快照**：是否将 R-02/R-05/R-06/R-07 改判为「基于 T-C02 冻结契约 + 官方固定快照的新建实现」，并接受：① 无法与历史 6 spec/译文逐项对齐；② 需要重新定义新包名/路径/manifest（C-08）与验收标准（不能沿用 118 用例/8 语言原文案作为已完成证据）。
3. **环境决策**：是否为 TS 任务准备达标环境——Node 升级到 ≥24.9（建议直接满足官方 `^24.22.3 || >=26.13.1`）、pnpm 升级到 `11.28.5`、允许安装 TS devDependencies（React 19/Testing Library/vitest 等）与必要的官方 DSH 宿主包。当前沙箱不具备条件。
4. **契约边界决策**：R-02/R-05 落码前需定 C-01（30 方法接入 sidecar/RemoteBridge）、C-02（两套 RPC 线格式）、C-03（4 键配置两套实现）、C-06（UiHost 生产装配），以及 C-08（插件 manifest）与新包命名/路径；否则 TS Host Remote 与 React UI 无法确定接线面。
5. **固定快照口径**：后续引用官方接口应固定 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` 或 tag `dsh-v0.3.0-rc.4`（`22a53e17…`）；若需更新快照，按 `dsh-official-baseline.md:15` 另行记录新 commit/tag 与变更说明。

### 6.2 风险

- **排期风险**：若按旧包名 `@deepseek-ai/dsh-client-ui-dao-memory` / 路径 `packages/experimental/client-ui-dao-memory` 排期，会落到不存在的包与路径（npm 404、官方 ABSENT、本沙箱无快照）。
- **证据风险**：官方仓库存在同名不同包的 spec 文件，易被误当 DAO 6 spec；`T-C02` 记录的哈希只能证明历史快照时点，当前无法复核。
- **环境风险**：本沙箱 Node/pnpm 低于要求，且无 TS 工具链/依赖；任何「已构建/已测试」表述在本环境均不成立。
- **契约风险**：官方 Remote 为两层信封（外层 `RemoteResult` + DAO 负载层 `PanelRefusal`，见 `T-B03:175` O-B03-01），新 TS Host Remote 与 Rust `dao-ui-host` 接线时需保持两层与位置参数语义；C-02/C-09 等冲突未定前直接落码可能返工。

---

## 7. 取证命令与原始输出摘要

> 以下命令均为只读；官方/团队仓库仅克隆到 `/tmp` 取证，未改工作区既有文件、未提交/推送。

### 7.1 官方快照

```text
$ timeout 20 git ls-remote --heads https://github.com/deepseek-ai/deepseek-harness.git
9e7a0955611d0ce6ad198b8b750cbb90ee1d120b	refs/heads/master

$ timeout 60 git ls-remote --tags origin 'dsh-v0.3.0-rc.4*'
22a53e17f6b4c38096bfa655da76c46f2f9887b3	refs/tags/dsh-v0.3.0-rc.4

$ # /tmp/dsh-official: git init + remote add + fetch --filter=blob:none --depth 1 origin 9e7a095…
$ git log -1 --format='%H%n%cI%n%s' FETCH_HEAD
9e7a0955611d0ce6ad198b8b750cbb90ee1d120b
2026-12-17T19:31:37+08:00
Merge pull request #10732 from deepseek-harness/worktree-sync-release-dsh-0.3.0-0.3.0-rc.4-to-master

$ git ls-tree --name-only FETCH_HEAD:packages/client | grep -c '^ui-'
67
$ git ls-tree --name-only FETCH_HEAD:packages/experimental | wc -l
83
$ git ls-tree --name-only FETCH_HEAD:packages/experimental | grep -ci dao
0
$ git ls-tree -r --name-only FETCH_HEAD | grep -ci dao
0
$ git ls-tree --name-only FETCH_HEAD:apps
cli desktop-host desktop-publisher desktop plugin-market-generator web

$ grep -nE '"version"|"packageManager"|"engines"|"node"' package.json
3:  "version": "0.3.0-rc.4",
7:  "packageManager": "pnpm@11.28.5",
8:  "engines": {
9:    "node": "^24.22.3 || >=26.13.1"
```

### 7.2 9 个历史包 / 6 spec / DAO locale 在官方快照的缺失

```text
$ for p in dao-memory dao-memory-store dao-memory-cold dao-substrate dao-agent-bundle \
           dao-bundle client-ui-dao-memory dao-memory-mcp dao-tier-b-preview; do
    git cat-file -e "FETCH_HEAD:packages/experimental/$p" 2>/dev/null && echo "$p PRESENT" || echo "$p ABSENT"
  done
dao-memory ABSENT
dao-memory-store ABSENT
dao-memory-cold ABSENT
dao-substrate ABSENT
dao-agent-bundle ABSENT
dao-bundle ABSENT
client-ui-dao-memory ABSENT
dao-memory-mcp ABSENT
dao-tier-b-preview ABSENT

$ for f in manager.client.spec.tsx manager.store.client.spec.ts panel.client.spec.tsx \
           panel.host.spec.ts panel.mount.client.spec.ts settings.client.spec.tsx; do
    git cat-file -e "FETCH_HEAD:packages/experimental/client-ui-dao-memory/tests/$f" 2>/dev/null \
      && echo "$f PRESENT" || echo "$f ABSENT"
  done
manager.client.spec.tsx ABSENT
manager.store.client.spec.ts ABSENT
panel.client.spec.tsx ABSENT
panel.host.spec.ts ABSENT
panel.mount.client.spec.ts ABSENT
settings.client.spec.tsx ABSENT

$ for f in src/client/locales.ts src/client/locales/settings.ts locale/zh.json locale/en.json; do
    git cat-file -e "FETCH_HEAD:packages/experimental/client-ui-dao-memory/$f" 2>/dev/null \
      && echo "$f PRESENT" || echo "$f ABSENT"
  done
src/client/locales.ts ABSENT
src/client/locales/settings.ts ABSENT
locale/zh.json ABSENT
locale/en.json ABSENT
```

### 7.3 团队仓库与全盘搜索

```text
# 工作区仓库（main，HEAD cc33633）
$ git ls-tree -r --name-only HEAD | grep -E '\.(ts|tsx)$|\.spec\.|package\.json$|locale' | wc -l
0
$ find . -path ./.git -prune -o \( -name '*.ts' -o -name '*.tsx' -o -name '*.spec.*' \
    -o -name 'package.json' -o -name 'dao-rust-handoff*' \) -print
（空）

# /tmp/dsh-dao（tansuo12/DSH-aixue-memory 只读克隆，全部分支/历史）
$ # 对所有 refs/remotes/origin 统计 .ts/.tsx/.spec./package.json/locale 文件
total=0
$ git log --all --name-only --pretty=format: --diff-filter=A -- '*.ts' '*.tsx' '*.spec.*' 'package.json'
（空）

# 本沙箱全盘（排除 /proc /sys /dev）
$ find / ... \( -iname 'dao-rust-handoff*' -o -iname 'panel.host.spec*' \
    -o -iname 'client-ui-dao-memory' \) -print
（空）
$ find / -xdev \( -iname 'dao-rust-handoff*' -o -iname 'panel.host.spec*' \
    -o -iname 'manager.client.spec*' -o -iname 'client-ui-dao-memory' -o -iname 'dao-memory-store' \) -print
（空）
```

### 7.4 npm 注册表状态

```text
$ for p in dsh-client-ui-dao-memory dsh-dao-memory-store dsh-dao-memory-cold dsh-dao-substrate \
           dsh-dao-memory dsh-dao-bundle dsh-dao-agent-bundle dsh-dao-memory-mcp dsh-dao-tier-b-preview; do
    curl -sS -o /dev/null -w '%{http_code}' "https://registry.npmjs.org/@deepseek-ai%2F$p"; done
dsh-client-ui-dao-memory: HTTP 404
dsh-dao-memory-store: HTTP 404
dsh-dao-memory-cold: HTTP 404
dsh-dao-substrate: HTTP 404
dsh-dao-memory: HTTP 404
dsh-dao-bundle: HTTP 404
dsh-dao-agent-bundle: HTTP 404
dsh-dao-memory-mcp: HTTP 404
dsh-dao-tier-b-preview: HTTP 404

# 对照：官方契约包可查询到（未安装）
dsh-typert-protocol: HTTP 200
dsh-client-ui-slots: HTTP 200
dsh-client-locale: HTTP 200
dsh-client-ui-settings: HTTP 200
```

### 7.5 环境

```text
$ node --version
v22.23.4
$ node -p "process.version + ' | ' + process.execPath"
v22.23.4 | /usr/local/bin/node
$ npm --version
10.9.9
$ pnpm --version
10.12.4
$ corepack --version
0.36.0
$ for b in tsc tsx vitest esbuild tsdown oxlint; do command -v $b || echo "$b ABSENT"; done
tsc ABSENT
tsx ABSENT
vitest ABSENT
esbuild ABSENT
tsdown ABSENT
oxlint ABSENT
$ for b in rustc cargo; do command -v $b || echo "$b ABSENT"; done
rustc ABSENT
cargo ABSENT
$ find / -xdev -maxdepth 4 -type d -name 'node-v24*'
（空）
```

### 7.6 历史源提交可达性

```text
$ timeout 40 git fetch --depth 1 origin f021872327827989da576a8d7e58def98444ec55
致命错误：远程错误：upload-pack: not our ref f021872327827989da576a8d7e58def98444ec55
fetch_exit=128
$ curl -sS -o /dev/null -w 'commit_page_http=%{http_code}\n' \
    https://github.com/deepseek-ai/deepseek-harness/commit/f021872327827989da576a8d7e58def98444ec55
commit_page_http=404
```

### 7.7 PR #3 范围披露（只读取证）

分支 `origin/trae/agent-i20-ui-host`（head `883ec02`，未合并 main）中 `docs/deliveries/T-I20/T-I20-impl-report.md` §8（`:226-233`）明确：

- `:229-232`：仍为外部依赖、未在本分支交付：① `client-ui-dao-memory` 的 `daoMemoryPanel` Host Remote 30 方法桥接（`src/index.ts`）与 `src/types.ts` TS 类型层；② React UI 壳、五标签交互、设置页、`ui-primitives`、locale 字典（panel 162 key / 8 语言，settings 156 key / zh+en 2 语言）与 6 个 spec（118 用例）；③ 独立形态最小客户端适配层与本地 RPC（T-C02 §12 全部解耦点）。
- `:233`：本仓库无 `.ts/.tsx/.js/.jsx/package.json`。

---

## 8. 未验证项清单（显式）

1. 历史快照压缩包 `dao-rust-handoff-2026-12-19.zip` 的存在性与 sha256 `bcee2666…`：文件未找到，**未验证**。
2. 9 个历史 TS 包的源文件、package.json、依赖与行为：**未找到/未验证**；仅文档记录存在。
3. 6 个 spec（118 用例）的内容、哈希与运行结果：**未找到/未验证**；未运行。
4. DAO locale 的完整译文、8 语言字典与 `locale/*.json` 元数据值：**未找到/未验证**。
5. TS 构建与测试：本沙箱 Node `v22.23.4` < 24.9、pnpm `10.12.4` < `11.28.5`，无 TS 工具链/项目/依赖，**未执行**。
6. 官方 DSH 仓库完整构建/测试：未执行（Node/pnpm 不达标且未安装依赖）；官方契约仅做固定快照静态 `文件:行` 核对。
7. 历史源提交 `f0218723…` 的内容：不可达（fetch exit 128、commit 页面 404），**未验证**。
8. Windows 相关环境：未涉及、未实测。

---

## 9. 关联文档

- 官方基线：`docs/rust-rewrite/dsh-official-baseline.md`
- UI 契约与本地化基线：`docs/deliveries/T-C02/ui-contract-baseline.md`
- 环境基线：`docs/deliveries/T-B01/env-baseline.md`
- 官方基线重核：`docs/deliveries/T-B03/dsh-baseline-recheck.md`
- 契约基线（9 包清单出处）：`docs/deliveries/T-C01/contract-baseline.md`
- PR #3 实现报告（分支 `trae/agent-i20-ui-host`）：`docs/deliveries/T-I20/T-I20-impl-report.md` §8
