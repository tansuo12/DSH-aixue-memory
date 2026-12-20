# T-B03 DSH 最新基线重核 — 验证报告

| 项 | 内容 |
|---|---|
| 任务卡 | T-B03「DSH 最新基线重核」（任务图 `dao-rust-task-graph-routing-2026-12-19.md` §5.2.1，sha256 `2d2a7bafb54284637a098ecfdc829e69211cd7070fdeae8fa2d36be71162670f`，88858B，已核对一致） |
| 责任角色 | 测试 `<历史工作区旧ID>` |
| 执行时间 | 2026-12-20 07:44–08:00 +08:00 |
| 唯一主交付物 | `docs/deliveries/T-B03/dsh-baseline-recheck.md`（交付副本 `docs/deliveries/T-B03/dsh-baseline-recheck.md`） |
| 结论 | **不通过项 0；外部不可达项 1（D-B03-01，需用户/上游裁定，不阻塞本卡交付）**；官方最新与参考提交为**同一提交**，提交/文件差异为 0；行为验收基线仍以历史非官方 TS 包快照为准，未发生任何静默替换 |

---

## 1. 结论摘要

1. **官方最新 DSH = 参考提交**：公开官方仓库 `deepseek-ai/deepseek-harness` 的 `master` 顶端为 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`，与任务卡指定的参考提交 `9e7a095…` 为同一 40 位 SHA；`merge-base` 等于自身，双向 `rev-list` 计数均为 0，全部 51 个 tag 均可从该提交到达，仓库内不存在该提交之外的引用（`rev-list --all --not HEAD --count = 0`）。因此「最新 vs 参考」的提交/文件差异为 **0**。
2. **历史非官方 TS 包快照（9 个 TS 包）在公开仓库不存在**：`packages/experimental/` 共 83 个包，`dao` 命中 0；历史非官方 TS 包快照（9 个 TS 包）路径逐一 `git cat-file -e` 全部 ABSENT；`docs/plans` 目录 ABSENT，`docs/subsystems/dao-memory.md` ABSENT（该目录本身存在 219 篇子系统文档）。故「历史非官方 TS 包快照相关 spec/工具/配置」在参考提交上没有可逐行比对的实体，只能以**宿主依赖面**核对（见 §5.3、§5.4）。 【外部历史】
3. **宿主依赖面完整且无缺失**：历史非官方 TS 包快照（9 个 TS 包）声明的 46 个宿主导包在参考提交全部存在（版本均为 `0.3.0-rc.4`，0 缺失）；源码中 53 个具名导入符号分属 20 个宿主导包，逐一在参考提交中存在（0 缺失）。
4. **行为接口无漂移证据**：`RemoteResult` 信封在 `dsh-v0.3.0-rc.1`→`-rc.4`→`HEAD` 完全一致（`packages/typert/protocol/src/types.ts:130-132`）；`typert/protocol` 包自 rc.2 至 HEAD 仅 `package.json` 版本行 1 处变化。`defineTool`、`tools.register`、`slots.register/inject`、`locale.register`、`configForms.whileServed`、`appendPluginRecord` 等被调用接口在参考提交均存在。
5. **历史非官方 TS 包快照源提交仍不可达**：历史非官方 TS 包快照 MANIFEST 记录源提交 `f021872327827989da576a8d7e58def98444ec55`（`D:\deepseek`，2026-12-18T21:41:56+08:00）在公开仓库不可得（`git fetch` exit 128 `not our ref`，commit 页面 HTTP 404）。该提交比公开 `master` 顶端晚 1 天，属未公开历史；不影响本卡结论，但**行为基线不得因此切换到公开最新**。
6. **基线声明（强制）**：行为验收基线仍以历史非官方 TS 包快照压缩包 `dao-rust-handoff-2026-12-19.zip` 为准（sha256 `bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c`）；官方最新仅作差异参考。**禁止静默替换**；如需切换基准，必须升级用户裁定。
7. **Windows**：本卡未涉及 Windows 实机，相关项标「未实测/不阻塞」。

---

## 2. 用例与执行结果

| 用例 | 目的 | 执行命令（只读） | 结果 |
|---|---|---|---|
| TC-01 | 记录官方最新提交/版本/标签/时间/URL | `git ls-remote --heads origin`；`git rev-parse HEAD`；`git log -1`；`git tag` | 通过（§3） |
| TC-02 | 记录官方发行口径（npm） | `curl https://registry.npmjs.org/@deepseek-ai%2Fdsh` | 通过（§3.3，含 258 提交差异说明） |
| TC-03 | 参考提交完整 SHA 与最新关系 | `git merge-base`、双向 `git rev-list --count`、`git tag --no-merged HEAD`、`git rev-list --all --not HEAD --count` | 通过：同一提交、零分叉（§3.2） |
| TC-04 | 提交级差异 | `git diff --name-only/-shortstat 9e7a095..HEAD` | 通过：0 提交、0 文件（§4.1） |
| TC-05 | 历史非官方 TS 包快照在参考提交的存在性 | 9 次 `git cat-file -e HEAD:packages/experimental/<pkg>` | 通过：9/9 ABSENT（§5.2） |
| TC-06 | 历史非官方 TS 包快照宿主依赖存在性 | 解析 9 个 `package.json` 三档依赖，对照 `HEAD` 树 471 个宿主包清单 | 通过：46/46 存在，0 缺失（§5.3） |
| TC-07 | 历史非官方 TS 包快照导入符号存在性 | `node evidence/check-host-symbols.mjs`（源码具名导入提取 + 参考提交快照匹配） | 通过：53/53 存在，0 缺失（§5.4） 【外部历史】 |
| TC-08 | 关键行为接口结构核对 | 读取 `typert/protocol/src/types.ts` 于 rc.1/rc.2/rc.3/rc.4/HEAD；`git diff --stat 3c8592f5 HEAD -- packages/typert/protocol` | 通过：信封结构未变（§5.5） |
| TC-09 | 历史非官方 TS 包快照源提交可达性 | `git fetch --depth 1 origin f0218723…`；`git cat-file -t`；commit 页面 | 不可达（exit 128 / HTTP 404），记录见 §6、D-B03-01 |
| TC-10 | 历史非官方 TS 包快照完整性 | `sha256sum dao-rust-handoff-2026-12-19.zip`；解压核对历史非官方 TS 包快照 270 文件 / 80 spec | 通过（§7） |

原始输出：`deliveries/T-B03/evidence/`（清单见 §9）。 【外部历史】

---

## 3. 官方最新 DSH 获取记录（TC-01/TC-02）

### 3.1 仓库与环境

| 项 | 值 |
|---|---|
| 仓库 URL | `https://github.com/deepseek-ai/deepseek-harness.git`（公开可达，仓库页 HTTP 200） |
| 获取方式 | `git clone --filter=blob:none --no-checkout https://github.com/deepseek-ai/deepseek-harness.git dsh-latest`（本机 `git 2.47.3`，经 `http://127.0.0.1:18080` 代理） |
| 获取时间 | 2026-12-20T07:44:00+08:00（克隆）；2026-12-20T07:54:40+08:00（复核 `ls-remote`） |
| 官方分支 | 仅 `refs/heads/master`（`git ls-remote --heads` 单行） |
| 官方最新提交 | `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` |
| 提交时间 | `2026-12-17T19:31:37+08:00` |
| 提交主题 | `Merge pull request #10732 from deepseek-harness/worktree-sync-release-dsh-0.3.0-0.3.0-rc.4-to-master` |
| 提交总数 / 树文件数 | 32052 / 26078 |
| 根清单版本 | `@deepseek-ai/dsh-root` `version: 0.3.0-rc.4`，`packageManager: pnpm@11.28.5`，`engines.node: ^24.22.3 || >=26.13.1` |
| 标签 | 51 个 tag（其中 1 个 annotated：`dsh-v0.2.1-alpha.2`，故 `ls-remote --tags` 输出 52 行）；**HEAD 无标签**；最近标签 `dsh-v0.3.0-rc.4` = `22a53e17f6b4c38096bfa655da76c46f2f9887b3`（2026-12-17T18:45:39+08:00），落后 HEAD **258** 个提交 |

原始输出：`evidence/baseline.log`。 【外部历史】

### 3.2 与参考提交的关系（TC-03）

```text
$ git merge-base HEAD 9e7a0955611d0ce6ad198b8b750cbb90ee1d120b
9e7a0955611d0ce6ad198b8b750cbb90ee1d120b
$ git rev-list --count 9e7a0955611d0ce6ad198b8b750cbb90ee1d120b..HEAD
0
$ git rev-list --count HEAD..9e7a0955611d0ce6ad198b8b750cbb90ee1d120b
0
$ git rev-list --all --not HEAD --count
0
$ git tag --no-merged HEAD
（空）
```

判定：**参考提交 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` 与官方最新为同一提交**，既不是「最新为其后代」，也不是分叉；merge-base 即自身，双向差异提交数 0，无未并入 HEAD 的 tag，无游离于 HEAD 之外的引用。

### 3.3 版本口径说明（重要）

- Git 侧 `master` 顶端版本号仍是 `0.3.0-rc.4`，但已比 `dsh-v0.3.0-rc.4` 标签多 **258 个提交**（`git diff --shortstat 22a53e17 HEAD` = 2661 files changed, 52837 insertions(+), 51269 deletions(-)）。
- npm 发行口径：`dist-tags = {alpha: 0.3.0-alpha.1, latest: 0.3.0-rc.4, next: 0.3.0-rc.4}`，`0.3.0-rc.4` 发布于 `2026-12-17T12:17:16.542Z`，共 55 个已发布版本（`evidence/npm-info.txt`）。 【外部历史】
- 即「npm 最新发行」与「git master 顶端」是两个不同口径：前者落后 258 个未发版提交。本报告以**git master 顶端**为「官方最新」事实来源，并同时登记 npm 口径，避免后续任务引用时混淆。

---

## 4. 与参考提交的差异清单（TC-04）

### 4.1 提交层

| 项 | 结果 |
|---|---|
| `git diff --name-only 9e7a095… HEAD` | 0 文件 |
| 提交差异 | 0 个（同一提交） |
| 影响 | 无。参考提交即最新，本卡不存在需处置的提交级漂移 |

### 4.2 文件层

| 项 | 结果 |
|---|---|
| 差异文件数 | 0 |
| 历史非官方 TS 包快照目录（`packages/experimental/dao-*`、`client-ui-dao-memory`） | 9/9 在参考提交 ABSENT（公开仓库从未包含） |
| `docs/plans/` | ABSENT 【外部历史】 |
| `docs/subsystems/dao-memory.md` | ABSENT（`docs/subsystems` 目录存在，共 219 个文件） 【外部历史】 |
| `grep -ci dao`（全树文件名） | 0 |

原始输出：`evidence/presence.log`。 【外部历史】

---

## 5. 历史非官方 TS 包快照相关的 spec / 工具 / 配置 / 行为接口核对

因历史非官方 TS 包快照（9 个 TS 包）不在公开仓库，逐项核对采用两条证据链：
(a) **参考提交侧**：包路径、文档、宿主包、导入符号、被调用接口是否存在于 `9e7a095`；
(b) **宿主世代漂移侧**（仅作影响判断，不是与参考的差异）：历史非官方 TS 包快照声明的引擎下限 `>=0.3.0-rc.1 <0.4.0`、包版本 `0.3.0-rc.2`，用 `dsh-v0.3.0-rc.2`（`3c8592f5…`）→ HEAD 的变化量评估风险。

### 5.1 历史非官方 TS 包快照基线清单（历史非官方 TS 包快照侧实测）

| 包 | 历史非官方 TS 包快照路径 | npm 名 | 版本 | files | spec | 宿主依赖数 | Config 定义位置 |
|---|---|---|---|---|---|---|---|
| dao-memory | `packages/experimental/dao-memory` | `@deepseek-ai/dsh-dao-memory` | 0.3.0-rc.2 | 114 | 47 | 22 | `src/index.ts:523`（87 键） |
| dao-memory-store | `packages/experimental/dao-memory-store` | `@deepseek-ai/dsh-dao-memory-store` | 0.3.0-rc.2 | 27 | 7 | 4 | `src/index.ts:45`（9 键） |
| dao-memory-cold | `packages/experimental/dao-memory-cold` | `@deepseek-ai/dsh-dao-memory-cold` | 0.3.0-rc.2 | 24 | 9 | 5 | `src/index.ts:50`（6 键） |
| dao-substrate | `packages/experimental/dao-substrate` | `@deepseek-ai/dsh-dao-substrate` | 0.3.0-rc.2 | 20 | 6 | 5 | `src/index.ts:55`（7 键） |
| dao-agent-bundle | `packages/experimental/dao-agent-bundle` | `@deepseek-ai/dsh-dao-agent-bundle` | 0.3.0-rc.2 | 8 | 1 | 12 | — |
| dao-bundle | `packages/experimental/dao-bundle` | `@deepseek-ai/dsh-dao-bundle` | 0.3.0-rc.2 | 16 | 0 | 1 | — |
| client-ui-dao-memory | `packages/experimental/client-ui-dao-memory` | `@deepseek-ai/dsh-client-ui-dao-memory` | 0.3.0-rc.2 | 39 | 6 | 15 | `src/index.ts:263`（`static Config`，4 键，对应 T-C01 §5.5 的 UI 宿主 4 个配置键） |
| dao-memory-mcp | `packages/experimental/dao-memory-mcp` | `@deepseek-ai/dsh-dao-memory-mcp` | 0.3.0-rc.2 | 15 | 3 | 10 | `src/index.ts:60`（6 键） |
| dao-tier-b-preview | `packages/experimental/dao-tier-b-preview` | `@deepseek-ai/dsh-dao-tier-b-preview` | 0.3.0-rc.2 | 7 | 1 | 1 | — |
| **合计** | — | — | — | **270** | **80** | 46（去重） | — |

补充实测：`client-ui-dao-memory` 的 `@Remote` 装饰器计数 = **30**（`src/index.ts`）；`dao-memory/src/tool-specs.ts` 中 `dao_memory_*` 工具名 7 个（`search/get/object/facets/remember/forget/trace`），其余模型工具在 `src/tools.ts`、`src/p2-tools.ts` 注册（均经 `ctx.tools.register(defineTool(...))`）。工具与配置的权威登记处仍为 T-C01 §5.5，本报告只做存在性与接口可用性核对，不复述、不替换该清单。

原始数据：`evidence/handoff-packages.tsv`、`evidence/host-dep-check.tsv`。 【外部历史】

### 5.2 参考提交上的存在性（逐包）

| 核对路径（参考提交） | 结果 | 影响判断 |
|---|---|---|
| `packages/experimental/dao-memory` 等历史非官方 TS 包快照（9 个 TS 包）路径 | 全部 ABSENT | 无法在公开最新上运行原 TS 80 spec；行为验收只能依赖历史非官方 TS 包快照，符合本卡基线声明 |
| `docs/subsystems/dao-memory.md` / `.zh.md` / `.i18n.yaml` | ABSENT | 文档基线仍取历史非官方 TS 包快照；公开仓库的子系统文档机制存在，后续如需公开文档可从历史非官方 TS 包快照迁入 【外部历史】 |
| `docs/plans/2026-*-dao-*.md`（8 篇） | 目录 ABSENT | 同上，不影响 Rust 实现 【外部历史】 |

### 5.3 宿主依赖包存在性（46/46）

对历史非官方 TS 包快照（9 个 TS 包） `dependencies` + `peerDependencies` + `devDependencies` 中全部 `@deepseek-ai/*`（去重 46 个，排除历史非官方 TS 包快照（9 个 TS 包）自身）逐一对照参考提交 471 个宿主包：

| 结果 | 数量 | 示例路径（参考提交） |
|---|---|---|
| 存在且版本 `0.3.0-rc.4` | 46 | `@deepseek-ai/dsh-agent` → `packages/core/agent`；`dsh-typert-protocol` → `packages/typert/protocol`；`dsh-client-ui-slots` → `packages/client/ui-slots`；`dsh-client-test-runtime` → `packages/test-support/client-runtime` |
| 缺失 | **0** | — |

原始数据：`evidence/host-dep-unique.tsv`（46 行，全部 `present`）。 【外部历史】

### 5.4 导入符号存在性（53/53）

用 `evidence/check-host-symbols.mjs` 从历史非官方 TS 包快照源码提取具名导入（去子路径，剔除历史非官方 TS 包快照内引用），在参考提交对应宿主包源码中匹配导出声明： 【外部历史】

| 结果 | 数量 | 覆盖宿主包 |
|---|---|---|
| `OK` | 53 | 20 个（`cordis`、`dsh-agent`、`dsh-llm`、`dsh-session`、`dsh-session-store`、`dsh-storage-domain`、`dsh-tools`、`dsh-typert-protocol`、`dsh-brand`、`dsh-client-*`、`cordis-plugin-*` 等） |
| `SYMBOL_NOT_FOUND` | **0** | — |

代表性符号：`defineTool`/`ToolGuard`/`ToolRunContext`（`dsh-tools`）、`RemoteResult`/`Remote`/`TypertRemoteService`（`dsh-typert-protocol`）、`PropsLocale`/`PropsRuntime`/`InjectFace`（`dsh-client-ui-slots`）、`appendPluginRecord`/`pluginRecordOf`（`dsh-session-store`）、`defineDomain`/`domainTable`（`dsh-storage-domain`）、`createUserMessage`/`StreamChunk`（`dsh-llm`）。

> 证据强度限制：本项为**存在性**核对（符号在包内有导出声明），不等于语义等价或签名逐字一致；运行期验证受 §8 的 Node/pnpm 版本限制，本卡未执行。

原始数据：`evidence/host-symbol-check.tsv`、`evidence/host-symbol-check.log`。 【外部历史】

### 5.5 关键行为接口结构核对

| 接口 | 参考提交位置 | 差异摘要 | 影响 |
|---|---|---|---|
| Remote 信封 | `packages/typert/protocol/src/types.ts:130-132`（外层）；`client-ui-dao-memory/src/types.ts:102-106`（DAO 负载层） | 两层结构：外层 `RemoteResult<T> = {ok:true;value:T} \| {ok:false;error:RemoteFailure}`（错误码在 `error.code`）；DAO 负载层 `PanelRefusal = {ok:false; code:string}`。两层在 rc.1/rc.2/rc.3/rc.4/HEAD 均未变（外层逐字一致） | 无漂移。**澄清 O-B03-01**：T-C02 所写 `{ok:false,code}` 指 DAO 负载层，外层另有 `error.code` 包装；Rust sidecar（T-I17）设计时须保留两层，勿合并为单层 |
| `typert/protocol` 包整体 | 同上包 | rc.2→HEAD 仅 `package.json` 1 行版本变化（`git diff --stat`：`1 file changed, 1 insertion(+), 1 deletion(-)`） | 无接口漂移 |
| 工具注册 | `packages/core/tools/src/index.ts:168`（`register(tool: ToolDefinition)`）、`entries.ts:190` | 历史非官方 TS 包快照使用 `ctx.tools.register(defineTool({...}))`，该签名存在 | 无影响 |
| 槽位注册/注入 | `packages/client/ui-slots/src/client/index.ts:1222/1249/1268`（`register(options, component)`）；`packages/client/ui-renderer/src/client/registry.ts:222`（`inject(key, cb)`） | 与历史非官方 TS 包快照的 2 参调用形态一致 | 无影响 |
| 本地化注册 | `packages/client/locale/src/client/index.ts:403-404` | 重载同时支持 `(ns, dicts)` 与 `(ns, locale, dict)`，历史非官方 TS 包快照用前者 | 无影响 |
| 设置命名空间 | `packages/client/ui-settings/src/client/config-form.ts:308`（`whileServed`） | 存在，签名匹配历史非官方 TS 包快照调用 | 无影响 |
| 会话插件记录 | `packages/core/session-store/src/index.ts:156`（`appendPluginRecord`） | 存在 | 无影响 |

### 5.6 宿主世代漂移（影响判断用，非与参考的差异）

历史非官方 TS 包快照版本 `0.3.0-rc.2`、引擎下限 `>=0.3.0-rc.1 <0.4.0`。以 `dsh-v0.3.0-rc.2` 为世代代理，量测到 HEAD 的变化：

| 范围 | 变化文件 | 变化提交 |
|---|---|---|
| 46 个宿主依赖包 | 213 | 55 |
| 其中 20 个「被导入符号」所在包 | 77 | — |
| 全部仓库（rc.4→HEAD） | 2661 | 258 |

需要关注的具体文件（rc.2→HEAD）：

| 文件 | 差异摘要 | 影响判断 |
|---|---|---|
| `packages/core/agent/src/index.ts` | 50 行改动：**移除 `AgentRegistry.register(agent)`**，并改写相关注释 | 历史非官方 TS 包快照中 `agents.register(` 命中 **0**，当前不直接影响；但 T-I19 适配层若以 `register` 建模，须避免该已移除 API（改用 `create`/`createFromData` 路径） |
| `packages/core/session/src/types.ts` | +1 行（事件类型面小幅增加） | 低风险；反序列化/事件投影实现需按最新事件面复核 |
| `packages/storage/storage-domain/src/domain.ts`、`packages/core/tools/src/json-schema.ts` | 各约 11/15 行改动（文档与实现微调） | 低风险；`defineDomain`/`domainTable`、`defineTool` 符号仍存在 |
| `packages/client/ui-renderer/src/client/registry.ts`、`packages/client/ui-settings/src/client/contract/slots.ts` | 12/11 行改动 | UI 适配层（T-I20）需以最新槽位契约复核，非阻塞 |
| `packages/test-support/client-runtime/src/*`（6 个 src 文件） | `access.ts`、`assembly/bundle-roster.ts`、`assembly/remote-default-responses.ts`、`assembly/remote-proxies.ts`、`index.ts`、`snapshot.ts` 变化（另有 README/package.json） | 影响 UI 测试替身写法；T-V20 前需以实测为准 |

> 说明：历史非官方 TS 包快照 MANIFEST 记录的源提交 `f0218723…`（2026-12-18）**晚于**公开 HEAD（2026-12-17），因此上述 rc.2→HEAD 量测只是「世代代理」，不能替代与 `f0218723…` 的真实差分；真实差分需用户提供该提交或内部仓库（见 §6、D-B03-01）。

---

## 6. 不可达 / 失败项（原始记录）

| 项 | 命令 | 退出码 | 原始输出摘录 | 影响 |
|---|---|---|---|---|
| 历史非官方 TS 包快照源提交不可达 | `git fetch --depth 1 origin f021872327827989da576a8d7e58def98444ec55` | 128 | `远程错误：upload-pack: not our ref f021872327827989da576a8d7e58def98444ec55`（英文原文 `fatal: remote error: upload-pack: not our ref …`） | 无法与 DAO 真实基线逐提交比对；须升级用户裁定（D-B03-01） |
| 同上（对象存在性） | `git cat-file -t f0218723…` | 128 | `致命错误：git cat-file: could not get object info` | 同上 |
| 同上（Web 页面） | `curl -o /dev/null -w '%{http_code}' …/commit/f0218723…` | 0 | `commit_page_http=404` | 同上；仓库页 `repo_page_http=200` |
| GitHub API（补充核查） | `curl https://api.github.com/repos/.../commits/f0218723…` | 0（HTTP 403） | `API rate limit exceeded for 45.78.224.221` | 第三方限流，非结论依据；已用 git/页面证据替代 |
| 宿主 TS 运行 | 未执行 | — | 本机 `Node v22.23.4`、`pnpm 10.12.4`，低于宿主要求 `node ^24.22.3 || >=26.13.1`、`pnpm@11.28.5` | 本卡只做静态核对；运行期验证归 T-B00/T-V 系列云主机任务（D-B03-03） |

原始输出：`evidence/unreachable.log`、`evidence/env.txt`。 【外部历史】

---

## 7. 基线声明与完整性

- **行为验收基线：历史非官方 TS 包快照压缩包 `dao-rust-handoff-2026-12-19.zip`（sha256 `bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c`），解压后历史非官方 TS 包快照 270 文件 / 80 个 spec（77 `.spec.ts` + 3 `.spec.tsx`），与 MANIFEST 记录一致（含 `source.commit=f0218723…`、`latestCommitAt=2026-12-18T21:41:56+08:00`）**。
- 官方最新 DSH（`9e7a095…`）**仅作差异参考**；本卡未替换任何夹具、向量、spec 或契约口径。
- 若需把行为基准切换到官方最新：须先由用户裁定，并同步修订 T-C01/T-C02 契约与所有 V 系列验收条件；在此之前任何「以公开最新为准」的替换均视为违约。

---

## 8. 复现命令与手工步骤

### 8.1 复现（Linux x64，只读）

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
# 1) 取官方最新（不检出工作树，避免写入 DSH 源）
git clone --filter=blob:none --no-checkout https://github.com/deepseek-ai/deepseek-harness.git dsh-latest
cd dsh-latest
git ls-remote --heads origin
git rev-parse HEAD                      # 期望 9e7a0955611d0ce6ad198b8b750cbb90ee1d120b
git log -1 --format='%H%n%cI%n%s'

# 2) 与参考提交关系
git merge-base HEAD 9e7a0955611d0ce6ad198b8b750cbb90ee1d120b   # 期望等于自身
git rev-list --count 9e7a0955611d0ce6ad198b8b750cbb90ee1d120b..HEAD  # 期望 0
git rev-list --count HEAD..9e7a0955611d0ce6ad198b8b750cbb90ee1d120b  # 期望 0
git rev-list --all --not HEAD --count   # 期望 0
git tag --no-merged HEAD                # 期望空

# 3) 历史非官方 TS 包快照与文档存在性
for p in dao-memory dao-memory-store dao-memory-cold dao-substrate dao-agent-bundle \
         dao-bundle client-ui-dao-memory dao-memory-mcp dao-tier-b-preview; do
  git cat-file -e "HEAD:packages/experimental/$p" 2>/dev/null && echo "$p PRESENT" || echo "$p ABSENT"
done
git cat-file -e HEAD:docs/subsystems/dao-memory.md 2>/dev/null && echo PRESENT || echo ABSENT

# 4) 历史非官方 TS 包快照校验与解压
sha256sum dao-rust-handoff-2026-12-19.zip   # 期望 bcee2666bcf9…
unzip -q dao-rust-handoff-2026-12-19.zip -d dao-rust-handoff
find dao-rust-handoff/packages/experimental -name '*.spec.ts*' | wc -l   # 期望 80

# 5) 宿主依赖与导入符号（需先按 §8.2 生成映射）
node evidence/check-host-symbols.mjs
awk -F'\t' 'NR>1 && $4!="present"' evidence/host-dep-unique.tsv   # 期望无输出

# 6) 不可达复核
git fetch --depth 1 origin f021872327827989da576a8d7e58def98444ec55; echo "exit=$?"   # 期望 128
curl -sS -o /dev/null -w 'commit_page_http=%{http_code}\n' \
  https://github.com/deepseek-ai/deepseek-harness/commit/f021872327827989da576a8d7e58def98444ec55  # 期望 404
```

### 8.2 宿主包名→路径映射（符号核对的前置）

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
# 在 dsh-latest 内生成 471 个 @deepseek-ai 包的 name/path/version 表
git ls-tree -r --name-only HEAD | grep -E '(^|/)package\.json$' > /tmp/pkgjsons.txt
node -e '
const {execFileSync}=require("child_process"),fs=require("fs");
const out=[];
for(const p of fs.readFileSync("/tmp/pkgjsons.txt","utf8").trim().split("\n")){
  let j; try{ j=JSON.parse(execFileSync("git",["show","HEAD:"+p],{maxBuffer:1e7}).toString()); }catch{ continue; }
  if(j.name&&j.name.startsWith("@deepseek-ai/")) out.push([j.name,p,j.version||""].join("\t"));
}
fs.writeFileSync("/tmp/hostpkgs.tsv",out.join("\n")+"\n");'
# 再按 evidence/host-dep-unique.tsv 的 path 列导出宿主快照供符号匹配：
# git archive HEAD <dirs...> | tar -x -C dsh-host-snapshot
```

### 8.3 交付物应用方式

- **独立文件（推荐）**：把 `dsh-baseline-recheck.md` 放到目标搭仓的 `docs/deliveries/T-B03/dsh-baseline-recheck.md`；无需其它改动。
- **补丁**：`T-B03.patch` 为新增文件补丁，在目标仓库根执行 `git apply --check T-B03.patch && git apply T-B03.patch`。
- 手工步骤：仅需保证 `docs/rust-rewrite/` 目录存在；`evidence/` 为旁证，入仓可选（本卡按独立交付，未编入补丁）。 【外部历史】

---

## 9. 交付文件清单

| 文件 | 说明 |
|---|---|
| `docs/deliveries/T-B03/dsh-baseline-recheck.md` | 唯一主交付物（本报告） |
| `deliveries/T-B03/T-B03.patch` | 新增上文件的 `git apply` 干净补丁 【外部历史】 |
| `deliveries/T-B03/FILES.tsv` | 交付清单（路径/字节/sha256） 【外部历史】 |
| `deliveries/T-B03/SHA256SUMS.txt` | 校验清单 【外部历史】 |
| `deliveries/T-B03/evidence/baseline.log` | 仓库、HEAD、根清单、tag 原始输出 【外部历史】 |
| `deliveries/T-B03/evidence/ancestry.log` | 祖先/分叉/merge-base 判定原始输出 【外部历史】 |
| `deliveries/T-B03/evidence/unreachable.log` | 源提交不可达与页面/API 证据 【外部历史】 |
| `deliveries/T-B03/evidence/presence.log` | 历史非官方 TS 包快照与 DAO 文档存在性 【外部历史】 |
| `deliveries/T-B03/evidence/drift.log` | rc.4→HEAD、rc.2→HEAD 漂移量测 【外部历史】 |
| `deliveries/T-B03/evidence/host-dep-check.tsv`、`host-dep-unique.tsv` | 75 行明细 / 46 行去重宿主依赖核对 【外部历史】 |
| `deliveries/T-B03/evidence/host-symbol-check.tsv`、`.log` | 53 个导入符号核对结果 【外部历史】 |
| `deliveries/T-B03/evidence/host-packages-at-HEAD.tsv` | 参考提交 471 个宿主包 name/path/version 【外部历史】 |
| `deliveries/T-B03/evidence/handoff-packages.tsv` | 历史非官方 TS 包快照文件/spec/配置/依赖统计 【外部历史】 |
| `deliveries/T-B03/evidence/imported-host-changes-rc2-to-HEAD.txt` | 20 个被导入宿主包的变化文件清单 【外部历史】 |
| `deliveries/T-B03/evidence/npm-info.txt`、`env.txt`、`collect.sh`、`check-host-symbols.mjs` | 发行口径、环境、采集与分析脚本 【外部历史】 |

---

## 10. 缺陷与风险

| 编号 | 类型 | 描述 | 复现步骤 | 处置建议 |
|---|---|---|---|---|
| D-B03-01 | 外部阻塞（升级） | 历史非官方 TS 包快照源提交 `f0218723…` 在公开仓库不可得，无法做与真实 DAO 基线的逐提交差分 | §8.1 第 6 步 | 报 dsh-eng-manager：请用户提供该提交或内部仓库镜像；在此之前真实差分标「不可达」，不得以公开最新替代基线 |
| O-B03-01 | 澄清（非缺陷） | Remote 为两层信封：外层 typert `{ok:false,error:{code}}`，DAO 负载层 `{ok:false,code}`；T-C02 的 `{ok:false,code}` 指负载层，两者不矛盾 | §5.5 第一行；`client-ui-dao-memory/src/client/mount.ts:177-181` | 无修复动作；T-I17 sidecar 设计须保留两层结构 |
| D-B03-03 | 环境限制 | 本机 Node `v22.23.4`、pnpm `10.12.4`，不满足宿主 `node ^24.22.3 \|\| >=26.13.1`、`pnpm@11.28.5`，故未运行宿主 TS 构建/测试 | `node --version`；根 `package.json` | 运行期验证归云主机任务（T-B00/T-V 系列）；本卡不阻塞 |
| R-B03-01 | 口径风险 | git master 顶端比 npm 最新发行 `0.3.0-rc.4` 多 258 个提交且版本号不变 | §3.3 | 后续任务引用「官方最新」时必须写明是 git SHA 还是 npm 版本 |
| R-B03-02 | 基线时序风险 | DAO 目标提交（2026-12-18）晚于公开 HEAD（2026-12-17），可能依赖未公开宿主能力 | MANIFEST `source.latestCommitAt` vs `git log -1` | 同 D-B03-01；在取得内部提交前，不得据此推断「公开最新已覆盖 DAO 所需接口」 |
| R-B03-03 | 接口漂移风险 | rc.2→HEAD 期间 `AgentRegistry.register` 被移除、`core/session` 事件面与 UI 槽位契约有改动（历史非官方 TS 包快照未使用 `register`，当前无直接命中） | §5.6 | T-I19/T-I20 适配层开发前按最新接口复核；不得沿用已移除 API |

**未通过项**：0（验收条件 1–5 均已给出可复查证据；不可达项按验收条件 2 要求记录命令/退出码/stderr 摘录与影响）。

---

## 11. 声明

- 本报告全部结论基于本次独立执行的命令原始输出，未引用任何实现者自述。
- 对官方 DSH 仅执行只读命令（`clone --no-checkout`、`ls-remote`、`rev-parse`、`log`、`diff`、`cat-file`、`tag`、`archive`），未修改其工作树、未提交、未推送。
- 未修改主仓库根、未合并、未写入任何密钥或个人数据；历史非官方 TS 包快照解压目录只读引用。
- Windows 相关项：未涉及、未实测、不阻塞。

[Context: 使用率约 62%；本卡已交付并完成自检，后续如需与 `f0218723…` 真实差分，建议待用户提供内部提交后另开增量任务，并在新上下文中仅携带本报告 §5.6 与 D-B03-01 结论。]
