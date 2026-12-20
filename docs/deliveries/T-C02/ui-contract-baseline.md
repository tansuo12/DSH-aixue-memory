# DAO 记忆 UI 契约与本地化基线（T-C02）

| 项 | 值 |
|---|---|
| 任务 | T-C02 前端 UI 线契约与本地化基线清单（契约冻结） |
| 责任角色 | 前端（dsh-frontend），单角色 |
| 基线包 | `@deepseek-ai/dsh-client-ui-dao-memory` v0.3.0-rc.2（`package.json`） |
| 基线提交 | `f0218723…`（历史非官方 TS 包快照所记录的 DSH 基线提交） |
| 历史非官方 TS 包快照 | `dao-rust-handoff-2026-12-19.zip`，sha256 `bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c` |
| 意图澄清 | v8；文件名 `dao-rust-intent-clarification-2026-12-19.md`；引用时点 2026-12-20（该时点快照 sha256 `eb4547ade449f9e155d7c16073d4730c8cb08a8718ad1e489687f74feb538469`，78194 字节） |
| 冻结方法 | 静态阅读 + `grep`/`sed` 计数；**未构建、未运行测试**（本机 Node v22.23.4 < 24.9 构建要求） |
| 用途 | T-I20（React UI 版本化 RPC 适配）实现依据；T-V02（独立静态验证）检查表 |

> **v8 引用口径**：版本号 + 文件名 + 引用时点（2026-12-20）；上表哈希仅为该时点快照。文档正文引用 v8 时以团队共享 `rust-rewrite/docs/` 的当前件为准，**v8 后续版本更新不构成本文档漂移**。

本清单只冻结“现状事实”，不提出产品取舍。凡与 v8/方案 A 不一致之处，在第 16.4 节单列并上报 dsh-eng-manager。

---

## 1. 冻结计数（可复核）

| 项 | 数量 | 复核方式（在包根目录执行） |
|---|---|---|
| wire 类型（`src/types.ts` 导出接口/别名） | **47**（22 interface + 25 type） | `grep -cE '^export (interface|type) ' src/types.ts` |
| `@Remote` 方法（`src/index.ts`） | **30** | `grep -c '^  @Remote$' src/index.ts` |
| 宿主配置键（`Config`） | **4** | `grep -cE '^    [a-zA-Z]+: z\.number\(\)\.default' src/index.ts` |
| 管理对话框标签页 | **5** | `grep -c "manager.tabs\." src/client/DaoMemoryManager.tsx` |
| 设置分组 | **10** | `grep -c "title: 'group\." src/client/settings-fields.ts` |
| 设置字段 | **102** | `sed -n '/DAO_SETTING_GROUPS/,$p' src/client/settings-fields.ts \| grep -c 'path: \['` |
| 整体配置预设 | **3**（每个 37 个路径值） | `grep -c "^    id: '" src/client/settings-fields.ts` |
| 面板/管理 locale key（`daoMemoryPanel`） | **162** | `sed -n '/^export const zh = {/,/^} satisfies/p' src/client/locales.ts \| grep -c "^  '"` |
| 设置页 locale key（`daoMemorySettings`） | **156** | `sed -n '/^export const settingsZh = {/,/^} as const/p' src/client/locales/settings.ts \| grep -c "^  '"` |
| 注册语言数（面板 ns） | **8** | `grep -oE "(zh\|en\|ja\|es\|fr\|de\|ru\|pt)" src/client/mount.ts \| sort -u \| wc -l` |
| 注册语言数（设置 ns） | **2**（zh、en） | 见 §11.2 |
| spec 文件 | **6** | `ls tests/*.spec.*` |
| spec 用例（`it(`） | **118** | `cat tests/*.spec.* \| grep -c '^\s*it('` |
| `src/` 文件 | **17** | `find src -type f \| wc -l` |
| `src/client/` TS/TSX | **10** | `find src/client -name '*.ts*' \| wc -l` |

配置键复核实跑（解压包 `packages/experimental/client-ui-dao-memory` 内，2026-12-20）：

```text
$ grep -cE '^    [a-zA-Z]+: z\.number\(\)\.default' src/index.ts
4
$ grep -nE '^    [a-zA-Z]+: z\.number\(\)\.default' src/index.ts | cut -d: -f1,2
264:    maxCandidates
265:    maxMemories
266:    maxBackfillFacets
267:    reviewAlertThreshold
```

（命令命中 4 个键；默认值不复述，以 T-C01 §5.5 为唯一权威。）

各 spec 用例数：`panel.host.spec.ts` 46、`manager.client.spec.tsx` 22、`panel.client.spec.tsx` 18、`panel.mount.client.spec.ts` 16、`settings.client.spec.tsx` 13、`manager.store.client.spec.ts` 3。

冻结文件 sha256（解压后相对包根）：

```text
10358bfc3a14a7239b92adf8df8dd1ea079d6edfc8c176bd7c61eaf2cac156e1  src/types.ts
7ff0b85725b2d82ac9ef883afcf9654c8a6b3b6aaddcd71af29cd3f2e383af9c  src/index.ts
aa7a2567156cc895d40d159a18cb0550b4d880fb2d85396cf65edc600ebd96dd  src/client/locales.ts
f5430caee0051a93432c1cb3dc9fac418bf996ab7b1d359fabd343c26c49970b  src/client/locales/settings.ts
42fc221e767f7a1096a0bc6faf2969060b4963f7bfa7f171bea0308a233d55a2  src/client/settings-fields.ts
209018d305765b8194af981f9065af7cf2c067137080e82cc3eda2d16d2e07d0  src/client/mount.ts
d2eb29284c3208d7957c58b06031f1c09203def3a7779ae54e058e8205319f96  src/client/manager.ts
daece601b28544c06e2c84ed7901dd27138c913889444dbe0242d10df20adf7c  src/client/DaoMemoryManager.tsx
fafa26fc45e6c6466be369102b329df35777ca978ab04fe4607bd7a6fcfcf109  src/client/DaoMemorySettings.tsx
3ae8a319c8ad19b3ab79c6f847ba92a9bd0697cc562886fb682b03ae669b7d99  src/client/DaoMemoryPanelCard.tsx
f5de37525ba60f36173b1c9f1ffafc1940645c90fb5e82dc576b45c4aa7ee2c3  src/client/MemoryForm.tsx
cbebc32986aec22794518d24aad86043df7fb9956146a3c125eb9bbaf67519f0  tests/manager.client.spec.tsx
f1c3a4b8514d2f6079aee4b92f50139d466460ee387831855d53e52c9d4aa7d4  tests/manager.store.client.spec.ts
8b154284dbe9509880b2c5031818b56429f13ce86ed8755c468d12f99c634e9e  tests/panel.client.spec.tsx
25b820332b6397e50671b8fa573f52f5cb5484b1e99718028c8c4671d9088f6b  tests/panel.host.spec.ts
6b95ef3db592043b38c5a54d9c4d17b6851f48a394c380ae6a1e5c35552d138a  tests/panel.mount.client.spec.ts
bba66118b0af9e38ed34c2c2a51d58d3483da310eb2a4e5a39b9ef7df325d60f  tests/settings.client.spec.tsx
562f6456baba34b2fd11ea7d5d67a43b19ebe1f50e35ef26e48238ff063074c6  package.json
```

---

## 2. 硬约束（冻结）

### C1 React UI 保持 TypeScript

- React 19 + TSX 组件保留，不在 Rust 重写 React；现有 `src/client`、CSS Modules、8 语言字典、6 spec 全部保留。
- 证据：`package.json` 依赖 `react ^19.3.1`、`react-dom ^19.3.1`；`src/client/*.tsx` 10 个 TS/TSX 文件。

### C2 版本化 RPC

- 目标：以现有 `src/types.ts` 线类型为原型，定义**版本化、传输无关**的 DTO/RPC 契约；插件形态经 DSH Remote 桥接，独立形态提供等价最小客户端适配层与本地 RPC（方案 A §2.3）。
- **现状差距（本基线事实）**：当前 Remote 无协议版本字段、无版本协商；跨进程消息体只有 `{ ok, value }` / `{ ok:false, code }` 两种信封，方法参数即裸位置参数。T-I20 引入版本号时，下列 30 个方法须保持**方法签名不变、`{ok,value}` / `{ok:false,code}` 信封兼容、参数保持原语义**（不得改为“省略尾参”语义，见 §4）；逐字等价的范围**仅限 §4 已列明的固定中文 `changeReason` 串**（§4 补充冻结点）。**不承诺整体字节级相等**——JSON 键序、空白与未列明字段的字节形态不在约束内（2026-12-20 裁定 §4）。
- 冻结点：**方法名、参数顺序、可选参数必须显式传参**（生成式 Remote 以“声明参数个数”计数，`manager.ts` 对 `memories` 显式传 `undefined, undefined, undefined, 0`）。版本化改造不得改成“省略尾参”。

### C3 不新增运行时 npm 依赖

- 现状 `dependencies` 仅 2 项：`@deepseek-ai/dsh-typert-protocol`、`@deepseek-ai/schemastery`（均为 workspace 协议包）。
- 冻结：T-I20 不得向 `dependencies` 增加第三方运行时包；新增仅限 `devDependencies`（构建/测试）且需在依赖清单中单列理由（v8 第 48 条）。
- 复核：`sed -n '/"dependencies"/,/}/p' package.json` 期望 2 项（纯文本命令，与 §15 S14 同一口径，不需 Node）。

### C4 浏览器不传 scope，错误码是契约

- 所有 Remote 在宿主侧从 `ctx.daoMemory.scope` 取值；无绑定时一律 `MEMORY_SCOPE_UNBOUND`；客户端请求体不含 scope（`src/types.ts` 无 scope 字段，`src/index.ts` 无 scope 入参）。
- 错误码稳定、与文案解耦：UI 只按 `code` 选 key 并回填 `{code}`，不解析文案（见 §10）。

---

## 3. wire 类型（47，逐项）

### 3.1 总表

| 类型 | 种类 | 用途 | 生产端 | 消费端 |
|---|---|---|---|---|
| `WakeTelemetryView` | interface | 唤醒计数器投影 | `wakeTelemetry()` | 管理对话框页脚 |
| `MemoryValue` | type（5 分支判别联合） | 可编辑值形状 | 客户端表单 / 宿主读回 | 表单、列表 |
| `CandidateView` | interface | 候选项行 | `list()` | 卡片、Candidates 标签 |
| `MemoryView` | interface | 活动记忆行 | `memories()` | Memories 标签、编辑表单 |
| `MemoryDraft` | interface | 新建/编辑入参 | 表单 | `create`/`update` |
| `PanelRefusal` | interface | 拒绝信封 | 全部 Remote | 全部 UI |
| `CandidateList` | type | `list` 结果 | `list()` | 卡片、管理器 store |
| `ConfirmResult` | type | 单条确认/驳回/删除结果 | `confirm`/`reject`/`deleteMemory` | 卡片、管理器 |
| `VectorIndexRebuildResult` | type | 向量索引重建结果 | `rebuildVectorIndex()` | 设置页 |
| `RuntimeEmbedding` | interface | 已生效 embedding 路由 | `runtimeInfo()` | 设置页（供核对） |
| `RuntimeInfoResult` | type | 已生效实例身份 | `runtimeInfo()` | 设置页重载判定 |
| `MemoryPage` | interface | 一页活动记忆 | `memories()` | 管理器 store |
| `MemoryList` | type | `memories` 结果 | `memories()` | 管理器 |
| `MemoryMutation` | interface | 写入身份 | `create`/`update` | 管理器 |
| `MemoryMutationResult` | type | 写入结果 | `create`/`update` | 表单、管理器 |
| `EmbeddingTestResult` | type | 探针结果 | `testEmbedding()` | 设置页 |
| `EmbeddingTestDraft` | interface | 未保存的探针草稿（16 字段全可选） | 设置页 | `testEmbedding()` |
| `BatchItemResult` | interface | 批量单项结果 | 批量方法 | 管理器 |
| `BatchResult` | type | 批量结果 | `confirmMany`/`rejectMany`/`deleteMany` | 管理器 |
| `TagCount` | interface | 标签及计数 | `tags()` | Memories 过滤、Tags 标签 |
| `TagList` | type | `tags` 结果 | `tags()` | 管理器 |
| `TagMutationOutcome` | interface | 标签改写结果 | `renameTag`/`deleteTag` | 管理器 |
| `AliasView` | interface | 一个 facet 的唤醒名 | `aliases()` | Memories 别名块 |
| `AliasList` | type | 别名列表结果 | `aliases()` | 管理器 |
| `AliasRetireResult` | type | 退役行数 | `retireAlias()` | 管理器 |
| `AliasBackfillResult` | type | 补齐计数 | `backfillAliases()` | 管理器 |
| `ReviewAlert` | interface | 评审队列告警 | `reviewAlert()` | Candidates 标签 |
| `ReviewAlertResult` | type | 告警结果 | `reviewAlert()` | 管理器 store |
| `WakeTelemetryResult` | type | 计数器结果 | `wakeTelemetry()` | 管理器 |
| `ForgettingProposalView` | interface | 遗忘提议 | `forgettingProposals()` | Forgetting 标签 |
| `ForgettingProposalList` | type | 提议列表结果 | `forgettingProposals()` | 管理器 store |
| `ForgettingConfirmationValue` | interface | 执行结果值 | `confirmForgetting()` | 管理器 |
| `ForgettingConfirmResult` | type | 执行结果 | `confirmForgetting()` | 管理器 |
| `ForgettingDismissResult` | type | 忽略结果 | `dismissForgetting()` | 管理器 |
| `P2StatusView` | interface | P2 可计数状态（10 项） | `p2Status()` | P2 标签摘要 |
| `P2StatusResult` | type | P2 状态结果 | `p2Status()` | 管理器 store |
| `DreamProposalView` | interface | 梦提议 | `p2DreamProposals`/`proposeP2Dream`/`decideP2Dream` | P2 标签 |
| `P2DreamList` | type | 梦提议列表 | `p2DreamProposals()` | P2 标签 |
| `P2DreamResult` | type | 单条梦提议结果 | `proposeP2Dream`/`decideP2Dream` | P2 标签 |
| `P2DreamDraft` | interface | 梦提议入参 | P2 表单 | `proposeP2Dream()` |
| `ExperienceFeedbackKindView` | type（5 字面量） | 反馈类型 | P2 表单 | `recordP2Feedback()` |
| `P2FeedbackDraft` | interface | 反馈入参 | P2 表单 | `recordP2Feedback()` |
| `ExperienceFeedbackView` | interface | 已记录反馈 | `recordP2Feedback()` | P2 标签 |
| `P2FeedbackResult` | type | 反馈结果 | `recordP2Feedback()` | P2 标签 |
| `P2MaintenanceOutcomeView` | interface | 维护结果（ran/skipped/failed） | `runP2Maintenance()` | P2 标签 |
| `P2MaintenanceResult` | type | 维护结果信封 | `runP2Maintenance()` | P2 标签 |
| `TagMutationResult` | type | 标签改写信封 | `renameTag`/`deleteTag` | 管理器 |

### 3.2 字段级清单

| 类型 | 字段（类型） |
|---|---|
| `WakeTelemetryView` | `wakes: number`；`fallbackRate: number`（`semanticFallbacks/semanticAttempts`，通道未跑时为 0）；`embeddingCalls: number`。注意：宿主快照实际字段更多，wire 视图只投影 3 项。 |
| `MemoryValue` | `{type:'text',text}` \| `{type:'number',number,unit}` \| `{type:'boolean',boolean}` \| `{type:'enum',value}` \| `{type:'ref',ref}`（全部 `readonly`） |
| `CandidateView` | `status:'candidate'\|'review'`；`memoryId`；`revisionId`；`generation:number`；`subjectId`；`facetId`；`kind:string`；`authority:string`；`preview:string`；`changeReason:string`；`sourceRefs:readonly string[]`；`observedAt:number`；`recordedAt:number`；`tags:readonly string[]` |
| `MemoryView` | `memoryId`；`revisionId`；`generation`；`status:'active'\|'candidate'`（当前列表恒为 `active`）；`subjectId`；`facetId`；`kind`；`authority`；`value:MemoryValue`；`preview`；`changeReason`；`observedAt`；`recordedAt`；`tags` |
| `MemoryDraft` | `subjectId`；`facetId`；`kind:'observation'\|'claim'`；`value:MemoryValue`；`changeReason`；`tags:readonly string[]`（≤8） |
| `PanelRefusal` | `ok:false`；`code:string` |
| `CandidateList` | `{ok:true,value:readonly CandidateView[]}` \| `PanelRefusal` |
| `ConfirmResult` | `{ok:true}` \| `PanelRefusal` |
| `VectorIndexRebuildResult` | `{ok:true,cleared:number,clearedAliasVectors:number}` \| `PanelRefusal` |
| `RuntimeEmbedding` | `enabled:boolean`；`provider:string`；`model:string`；`dimensions:number`；`baseUrl:string`（去凭据、去查询参数） |
| `RuntimeInfoResult` | `{ok:true,startedAt:number,embedding:RuntimeEmbedding}` \| `PanelRefusal` |
| `MemoryPage` | `memories:readonly MemoryView[]`；`total:number`（应用 limit 后本页匹配数）；`hasMore?:boolean` |
| `MemoryList` | `{ok:true,value:MemoryPage}` \| `PanelRefusal` |
| `MemoryMutation` | `memoryId`；`revisionId`；`generation` |
| `MemoryMutationResult` | `{ok:true,value:MemoryMutation}` \| `PanelRefusal` |
| `EmbeddingTestResult` | `{ok:true,dimensions:number,model:string,models:readonly string[]}` \| `{ok:false,code:string,message?:string}`（**第二分支没有 `PanelRefusal` 的 `ok:false` 单字段形态，message 可选**） |
| `EmbeddingTestDraft` | 全可选：`provider`；`model`；`baseUrl`；`apiKey`；`apiKeyEnv`；`dimensions`；`batchSize`；`timeoutMs`；`maxRetries`；`retryBaseDelayMs`；`cacheMaxEntries`；`cacheTtlMs`；`normalize`；`truncate:'left'\|'right'`；`azureDeployment`；`azureApiVersion` |
| `BatchItemResult` | `memoryId`；`ok:boolean`；`code?:string` |
| `BatchResult` | `{ok:true,value:readonly BatchItemResult[]}` \| `PanelRefusal` |
| `TagCount` | `tag`；`count` |
| `TagList` | `{ok:true,value:readonly TagCount[]}` \| `PanelRefusal` |
| `TagMutationOutcome` | `updated:number`；`failed:readonly BatchItemResult[]` |
| `AliasView` | `subjectId`；`facetId`；`text`；`lang`（BCP-47）；`kind`（preferred/alternative/transliteration/hidden 等字符串）；`status:'active'\|'candidate'`；`changeReason`；`createdAt` |
| `AliasList` | `{ok:true,value:readonly AliasView[]}` \| `PanelRefusal` |
| `AliasRetireResult` | `{ok:true,value:number}` \| `PanelRefusal` |
| `AliasBackfillResult` | `{ok:true,examined,proposed,skipped,failed}` \| `PanelRefusal` |
| `ReviewAlert` | `count`；`threshold`；`alert:boolean` |
| `ReviewAlertResult` | `{ok:true,value:ReviewAlert}` \| `PanelRefusal` |
| `WakeTelemetryResult` | `{ok:true,value:WakeTelemetryView}` \| `PanelRefusal` |
| `ForgettingProposalView` | `proposalId`；`memoryId`；`revisionId`；`subjectId`；`facetId`；`kind:'identity'\|'relationship'\|'preference'\|'observation'`；`action:'compress'\|'ask-consent'`；`reason:'active-use'\|'sourced'\|'low-access'\|'identity-needs-consent'`；`requiresConsent:boolean`；`createdAt` |
| `ForgettingProposalList` | `{ok:true,value:readonly ForgettingProposalView[]}` \| `PanelRefusal` |
| `ForgettingConfirmationValue` | `proposalId`；`action:'compress'\|'ask-consent'`；`memoryId`；`revisionId?`；`purged?` |
| `ForgettingConfirmResult` | `{ok:true,value:ForgettingConfirmationValue}` \| `PanelRefusal` |
| `ForgettingDismissResult` | `{ok:true}` \| `PanelRefusal` |
| `P2StatusView` | `contextNodes`；`semanticNodes`；`measures`；`scoreHistory`；`scoreDistributions`；`cognitionProfiles`；`decisionSteps`；`feedback`；`pendingDreams`；`approvedDreams`（均 number） |
| `P2StatusResult` | `{ok:true,value:P2StatusView}` \| `PanelRefusal` |
| `DreamProposalView` | `proposalId`；`summary`；`sourceRevisions:readonly string[]`；`status:'pending_approval'\|'approved'\|'rejected'`；`createdAt` |
| `P2DreamList` | `{ok:true,value:readonly DreamProposalView[]}` \| `PanelRefusal` |
| `P2DreamResult` | `{ok:true,value:DreamProposalView}` \| `PanelRefusal` |
| `P2DreamDraft` | `summary`；`sourceRevisions:readonly string[]` |
| `ExperienceFeedbackKindView` | `'correction'\|'reinforcement'\|'preference'\|'warning'\|'procedure'` |
| `P2FeedbackDraft` | `kind:ExperienceFeedbackKindView`；`subjectId`；`body` |
| `ExperienceFeedbackView` | `kind`；`subjectId`；`body`；`createdAt` |
| `P2FeedbackResult` | `{ok:true,value:ExperienceFeedbackView}` \| `PanelRefusal` |
| `P2MaintenanceOutcomeView` | `ran:readonly string[]`；`skipped:readonly string[]`；`failed:readonly {kind,error}[]` |
| `P2MaintenanceResult` | `{ok:true,value:P2MaintenanceOutcomeView}` \| `PanelRefusal` |
| `TagMutationResult` | `{ok:true,value:TagMutationOutcome}` \| `PanelRefusal` |

**与 v8 的差异（事实）**：v8 第 38 条列举的 `EmbeddingVector` 在历史非官方 TS 包快照 `src/types.ts` 中**不存在**；embedding 线类型只有 `RuntimeEmbedding`、`EmbeddingTestDraft`、`EmbeddingTestResult`。见 §16.4 第 1 条。

---

## 4. Remote 方法（30）

宿主类 `DaoMemoryPanelController extends TypertRemoteService`，Remote 名 `daoMemoryPanel`；`static inject = ['daoMemory','daoMemoryAdmin','daoMemoryStore']`。**4 条方法不取 scope**：`runtimeInfo`、`rebuildVectorIndex`、`testEmbedding`（`src/index.ts:492`，只构造/探测 embedding 客户端）与 `wakeTelemetry`；其余 26 个方法都要求 scope，未绑定即 `MEMORY_SCOPE_UNBOUND`。其中 `memories` 经 `active()`、`confirmMany`/`rejectMany` 与 `deleteMany` 经 `readBatch()` 间接取 scope（方法体内不直接出现 `this.scope()`，但缺 scope 同样拒绝）。

| # | 方法（签名） | 作用 | 数据通道 | 拒绝码 | UI 调用方 |
|---|---|---|---|---|---|
| 1 | `list()` | 候选项 + 评审根，各限 `maxCandidates`，先候选后评审 | admin.listCandidates + admin.listReview | `MEMORY_SCOPE_UNBOUND` / 存储码 | 卡片（`refresh`）、管理器 store |
| 2 | `memories(query?, tag?, limit?, offset?)` | 活动记忆分页 + 过滤 | store.listActive | 同上 | 管理器 store |
| 3 | `tags()` | 活动 + 候选标签聚合 | listActive + listCandidates | 同上 | 管理器 store |
| 4 | `runtimeInfo()` | 已生效实例身份与 embedding 路由 | admin.readRuntime | admin 码 | 设置页 |
| 5 | `rebuildVectorIndex()` | 清空部署向量索引（不动记忆） | admin.rebuildVectorIndex | admin 码 | 设置页 |
| 6 | `testEmbedding(draft?)` | 探针（可用未保存草稿） | daoMemoryEmbedding / createEmbeddingClient | `EMBEDDING_DISABLED`、`EMBEDDING_CONFIG_INVALID`、`EMBEDDING_TEST_FAILED`、provider 透传码 | 设置页 |
| 7 | `confirm(memoryId)` | 单条确认 | admin.confirmCandidate | scope / admin 码 | 卡片 |
| 8 | `reject(memoryId)` | 单条驳回（erase 根） | admin.erase（reason 固定文案） | scope / admin 码 | 卡片 |
| 9 | `confirmMany(ids)` | 批量确认（≤100） | admin.confirmCandidate | `MEMORY_INPUT_INVALID`、scope；单项码 | 管理器 |
| 10 | `rejectMany(ids)` | 批量驳回（≤100） | admin.erase | 同上 | 管理器 |
| 11 | `aliases(subjectId, facetId)` | 一个 facet 的唤醒名 | admin.listAliases | `MEMORY_SCOPE_UNBOUND`、`MEMORY_INPUT_INVALID`、admin 码 | Memories 别名块 |
| 12 | `retireAlias(subjectId, facetId, text)` | 退役一个名称（同规范化形式整行退役） | admin.retireAlias | scope / admin 码 | 别名块 |
| 13 | `backfillAliases(langs, limit?)` | 为缺名 facet 提候选名称 | admin.backfillAliases | scope / admin 码 | Memories 工具栏 |
| 14 | `wakeTelemetry()` | 本实例唤醒计数 | admin.readWakeTelemetry | `MEMORY_TELEMETRY_DISABLED` | 管理器页脚 |
| 15 | `reviewAlert()` | 评审队列数量与阈值 | admin.listReview | scope / admin 码 | 管理器 store |
| 16 | `forgettingProposals()` | 待执行遗忘提议 | admin.listForgettingProposals | scope / admin 码 | Forgetting 标签 |
| 17 | `confirmForgetting(proposalId, consent?)` | 执行遗忘（`consent` 仅 `=== true` 时透传） | admin.confirmForgettingProposal | `MEMORY_INPUT_INVALID`、scope、admin 码 | Forgetting 标签 |
| 18 | `dismissForgetting(proposalId)` | 丢弃提议（不动记忆） | admin.dismissForgettingProposal | `MEMORY_INPUT_INVALID`、`MEMORY_NOT_FOUND`、scope | Forgetting 标签 |
| 19 | `p2Status()` | P2 可计数状态 | admin.readP2Status | scope、`MEMORY_DISABLED` 等 | P2 标签 |
| 20 | `p2DreamProposals()` | 梦提议列表 | admin.listDreamProposals | scope、`MEMORY_DISABLED` | P2 标签 |
| 21 | `proposeP2Dream(input)` | 提交梦提议 | admin.proposeDream | `MEMORY_INPUT_INVALID`（边界见 §5） | P2 标签 |
| 22 | `decideP2Dream(proposalId, decision)` | 批准/驳回梦提议 | admin.decideDreamProposal | `MEMORY_INPUT_INVALID` | P2 标签 |
| 23 | `recordP2Feedback(input)` | 记录一条经验反馈 | admin.recordExperienceFeedback | `MEMORY_INPUT_INVALID` | P2 标签 |
| 24 | `runP2Maintenance()` | 立即跑 P2 维护 | admin.runP2Maintenance | scope、admin 码 | P2 标签 |
| 25 | `create(draft)` | 新建活动记忆 | admin.commit | `MEMORY_INPUT_INVALID`、scope、admin 码 | 表单 |
| 26 | `update(memoryId, draft)` | 编辑活动记忆 | store.read + admin.commit | `MEMORY_INPUT_INVALID`、读码、`MEMORY_CONFLICT`（非 active） | 表单 |
| 27 | `deleteMemory(memoryId)` | 删除单条（活动或候选） | admin.erase | `MEMORY_INPUT_INVALID`、scope、admin 码 | 管理器 |
| 28 | `deleteMany(ids)` | 批量删除（上限 `maxMemories`） | admin.erase | 同 9 | 管理器 |
| 29 | `renameTag(from, to)` | 跨记忆重命名标签 | admin.commit + store.commitRevision（候选） | `MEMORY_INPUT_INVALID` | Tags 标签 |
| 30 | `deleteTag(tag)` | 跨记忆删除标签 | 同上 | `MEMORY_INPUT_INVALID` | Tags 标签 |

补充冻结点：

- `renameTag(from, to)` 当 `from === to` 时直接返回 `{ok:true,value:{updated:0,failed:[]}}`，不改写。
- `deleteMany` 的 id 上限用 `config.maxMemories`（不是 100）；`confirmMany`/`rejectMany` 用 `BATCH_LIMIT=100`。
- 写入语义（`create`）：`authority:'authoritative'`、`sourceRefs:['ui:dao-memory-manager']`、`producer:'dao-memory-ui'`、`producerVersion:'1'`、`observedAt:Date.now()`、`contentHash=sha256(JSON.stringify(value))`、`memoryId=randomUUID()`。
- `update` 保留头版本除受管字段外的一切（kind/authority/sourceRefs/tags 重写、observedAt 沿用）；值未变时沿用原 `contentHash`。
- **持久化文案即契约**：`reject` 写 `'用户在 DAO 记忆面板驳回候选'`，`rejectMany` 写 `'用户在 DAO 记忆面板批量驳回候选'`，`deleteMemory` 写 `'用户在 DAO 记忆管理中删除记忆'`，`deleteMany` 写 `'用户在 DAO 记忆管理中批量删除记忆'`，标签改写写 `` `标签管理：${source}` ``（截断 256）。Rust 侧必须逐字等价。
- `rewriteTag` 对候选走 `store.commitRevision`（`expectedGeneration = generation+1`、`rootStatus:'candidate'`、`supersedesRevisionId` 指向旧版、`relationType:'supersede'`、`relationRefs:[旧版]`），**绝不顺带确认候选**。
- 批量方法逐项执行，单项失败不中止；抛出异常映射为 `MEMORY_PANEL_UNAVAILABLE`。
- `readIds` 判空用 `trim()`，但**保留原始（未 trim）id**；单 id 长度上限 256。

---

## 5. 宿主配置与上限

`Config`（`schemastery`，4 个键，全部必须为正整数，构造期校验，否则抛 `dao-memory-panel: <key> must be a positive integer`）。4 个键的**默认值以 T-C01 §5.5 为唯一权威**（配置键与默认值的唯一权威处，2026-12-20 裁定 §8.1）；本节只记键名、UI 实际读取行为与校验条件，不复述默认值。

| 键 | UI 实际读取行为 | 拒绝条件 |
|---|---|---|
| `maxCandidates` | `list()` 各来源上限、`reviewAlert` 读取上限 | ≤0 / 非安全整数 |
| `maxMemories` | `memories()` 页大小上限（含 `deleteMany` 批量上限） | 同上 |
| `maxBackfillFacets` | 一次补齐检查的 facet 上限 | 同上 |
| `reviewAlertThreshold` | 评审队列告警阈值（`count >= threshold`） | 同上 |

常量（`src/index.ts`）：

| 常量 | 值 | 用途 |
|---|---|---|
| `TAG_LIMIT` | 8 | 单记忆标签数上限 |
| `TAG_MAX_CHARS` | 32 | 单标签字符上限 |
| `BATCH_LIMIT` | 100 | 批量确认/驳回 id 上限 |
| `QUERY_MAX_CHARS` | 200 | 搜索串截断长度（`slice`） |
| `DEFAULT_MAX_MEMORIES` | 见 T-C01 §5.5 | `maxMemories` 默认值所用的代码常量（默认值不复述） |
| `DREAM_SUMMARY_MAX_CHARS` | 512 | 梦提议摘要上限（表单 `maxLength` 同值） |
| `DREAM_SOURCES_MAX` | 32 | 来源修订条数上限 |
| `DREAM_SOURCE_MAX_CHARS` | 256 | 单来源 id 上限 |
| `FEEDBACK_SUBJECT_MAX_CHARS` | 128 | 反馈主体上限（表单同值） |
| `FEEDBACK_BODY_MAX_CHARS` | 1024 | 反馈正文上限（表单同值） |

`reviewAlert()` 的 `count` 取 `listReview(scope, maxCandidates).length`，因此队列超过 `maxCandidates` 时该计数被截断（基线现状；告警判定用截断后的值）。

`MemoryValue` 边界：`text` 1–4096；`number` 有限数；`unit` 1–64；`enum` 1–128；`ref` 1–512。`MemoryDraft`：`subjectId`/`facetId` 1–128（trim 后），`changeReason` 1–256（trim 后）。

---

## 6. 分页与排序语义（现状，逐条冻结）

1. `memories()` 先按 `limit`（`min(limit, maxMemories)`，非安全整数或 ≤0 时回落到 `maxMemories`）与 `offset`（>0 且安全整数，否则 0）经 `store.listActive(scope, pageSize, start)` 取页，**再**在宿主侧过滤。
2. `tag` 为精确匹配（trim 后非空）；`query` 为小写包含匹配，字段集合固定为 `subjectId`、`facetId`、`formatValue(value)`、`changeReason`、`tags`，拼空格后 `toLowerCase`，截断 200 字符。
3. `total` = 本页**过滤后**匹配数（不是全库命中数）。
4. `hasMore` = 本页**过滤前**条数 === `pageSize`。因此可能出现“`hasMore:true` 但本页匹配数远小于页大小”的情况。
5. 客户端 `loadMore()` 用 `offset = 已显示条数`（过滤后计数）请求下一页，并按键去重追加。**在带过滤条件时，该偏移与宿主“过滤前分页”的口径不一致，可能跳过行**。这是基线现状，Rust 侧与 UI 适配**先按等价实现冻结**；是否修正只由 dsh-eng-manager 决策（见 §16.4 第 2 条）。
6. `tags()` 只聚合“第一页”数据：活动记忆取 `maxMemories` 上限的一页，候选取 `maxCandidates`；排序为 `count` 降序、同数按 `localeCompare` 升序。
7. 无全量排序、无游标；`MemoryPage.hasMore` 可选，缺省视为无更多（客户端用 `=== true` 判定）。

---

## 7. 刷新触发（无轮询）

| 触发 | 位置 | 行为 |
|---|---|---|
| 挂载后首次 | `mount.ts` 末尾 `void refresh()` | 读 `list()` |
| 会话活动 | `ctx.remote.$on('api-session/activity', …)` | 尾随去抖 **500 ms**（`ACTIVITY_DEBOUNCE_MS`），窗口内多次活动只读一次 |
| 连接代次变化 | `connection.generation.subscribe` | 立即 `refresh()` |
| 卡片确认/驳回成功 | `DaoMemoryPanelCard.run` 成功分支 | `refresh()` |
| 卡片刷新按钮 | 头部刷新 | 清错误 + `refresh()` |
| 管理器写操作成功 | `mount.ts` 包装的 `create/update/remove/confirm/reject/renameTag/deleteTag` | 写后 `refresh()` 候选快照 |
| 管理器打开/挂载 | `useEffect`（`actions.load`、`open`） | 重载 Tier A |
| P2 标签打开 | `tab === 'p2' && open` | `loadP2()` |
| P2 写操作后 | `reloadP2` | 重载 P2 |
| 手动重试 | 加载错误框“重试” | `load()` / `loadP2()` |

并发与顺序：`refresh()` 以 `seq` 版本令牌丢弃过期响应；重叠调用共享同一 in-flight Promise（`panel.mount.client.spec.ts` 用例 “dedupes overlapping refreshes into one in-flight read”）。`manager.ts` 的 `load`/`loadMore`/`loadP2` 各自单飞（`inFlight`/`moreInFlight`/`p2InFlight`）。

**无轮询**：`src` 中无 `setInterval`，`setTimeout` 仅两处（活动去抖 500 ms、设置页重载轮询 300 ms×10）。因此“无轮询行为等价”可作为静态断言项。

---

## 8. 五标签交互

标签顺序与文案 key：`memories`→`manager.tabs.memories`、`candidates`→`manager.tabs.candidates`、`tags`→`manager.tabs.tags`、`forgetting`→`manager.tabs.forgetting`、`p2`→`manager.tabs.p2`。标签计数分别为：活动记忆数、候选数、标签数、遗忘提议数、`pending_approval` 梦提议数。

| 标签 | 交互 | 二次确认 | 空态 key |
|---|---|---|---|
| Memories | 搜索、标签下拉过滤、标签 chip 反填过滤、新建、批量选择/全选、批量删除、分页“加载更多”、别名块（读取/退役/按语言补齐）、行内编辑、行内删除 | 行删除、批量删除 | `manager.empty.memories` / `manager.empty.search` |
| Candidates | 全选/单选、逐行确认/驳回、批量确认/驳回、评审告警条 | 无（单击即执行） | `manager.empty.candidates` |
| Tags | 重命名（行内输入 + 保存/取消）、删除（二次确认）、计数展示 | 删除 | `manager.empty.tags` |
| Forgetting | 执行压缩、需同意项二次点击后带 `consent:true` 执行、忽略 | 需同意项 | `manager.empty.forgetting` |
| P2 | 状态摘要、梦提议提交/批准/驳回、经验反馈提交、立即维护 | 无 | `manager.p2.emptyDreams` / `manager.p2.disabled` |

状态矩阵（管理对话框）：

| 状态 | 条件 | 呈现 |
|---|---|---|
| loading | `phase==='loading' && 列表为空` | `manager.loading` |
| empty | 就绪且列表为空 | 各标签空态 key |
| error | `phase==='error'` | `manager.loadFailed {code}` + `manager.retry`（`role=alert`） |
| ready | 就绪且有数据 | 列表 + 计数 + 提示条 |
| busy | 任一写操作进行中 | 全部相关按钮 `disabled`，单飞 |
| p2-disabled | `p2Phase==='disabled'`（`MEMORY_DISABLED`） | `manager.p2.disabled` 提示，不视为错误 |
| p2-error | `p2Phase==='error'` | `manager.loadFailed {code}` + 重试（仅 P2 区，不污染 Tier A） |

提示条（`notice`）：`status`（`role=status`）与 `alert`（`role=alert`）两态；批量结果用 `manager.batchDone {ok,failed}`，全成功为 status，否则 alert。

表单（`MemoryForm`）：字段 `subjectId`（≤128）、`facetId`（≤128）、`kind`（仅新建可选）、`valueType`（text/number/boolean/enum/ref）、值控件（`text` 4096、`unit` 64、`enum` 128、`ref` 512）、`changeReason`（≤256，默认 `用户手动记录`）、`tags`（逗号分隔）。校验顺序与 key：必填 → `manager.form.required`；值非法 → `manager.form.invalidValue`；>8 标签 → `manager.form.tooManyTags`；单标签 >32 → `manager.form.tagTooLong`；写入拒绝 → `manager.form.failed {code}`。`Cmd/Ctrl+Enter` 提交。

卡片（`conversation.input.dock`）：无候选且无错误时渲染 `null`；初始候选 >3 时折叠；行显示 `handleLabel(subjectId,facetId)`、`preview`、`triggerLabel(changeReason)`；确认按钮忙碌态显示 `busy`；错误按阶段本地化（见 §10）。

---

## 9. 设置页

### 9.1 分组（10 组，102 字段）

组顺序与标题 key：`group.basic`、`group.recall`、`group.semantic`、`group.cold`、`group.extraction`、`group.dedupe`、`group.background`、`group.p2`、`group.scope`、`group.embedding`。字段明细见附录 C。

### 9.2 整体策略预设（3）

`performance`、`balanced`（默认兜底）、`conservative`；每个预设含 37 个路径值，应用后 `strategy` 记为预设 id；任一字段手动修改即转为 `custom`。

### 9.3 保存与生效状态机（7 态）

`idle → saving → {applied | pending-restart | unverified | failed}`，另有 `saved` 中间态。

- 保存前先读 `runtimeInfo().startedAt` 作基线；`form.mutate(ops, revision)` 被拒即 `failed`。
- 无基线（宿主不支持身份读取）→ `unverified`，**不谎称已生效**。
- 轮询 `300 ms × 10` 次比较 `startedAt` 是否增大：增大 → `applied`；未增大 → `pending-restart`。
- `ops` 生成规则：boolean → `set(bool)`；secret 空串 → `unset`，非空 → `set`；number 空串 → `unset`，非法数字**跳过**；其他字符串空串 → `unset`；`strategy` 与已存值不同才追加；`ops` 为空则不发请求。
- 只读（`writable:false`）时全部控件禁用并显示 `readonly`；`loading`/`unavailable` 两种快照状态各自短文案。

### 9.4 embedding 辅助动作

`preset.qwen`（填入 SiliconFlow 端点/Qwen3-Embedding-4B/1536 维/`SILICONFLOW_API_KEY`）、供应商导入（`embedding.import*`）、连接测试（`embedding.test*`，`EMBEDDING_REQUEST_FAILED` 追加 `embedding.networkHint`）、索引重建（`embedding.rebuild*`）。测试成功时：未手动改过维度则回填探针实际维度；未手动改过模型则回填首个匹配 `/embed/i` 的模型。

---

## 10. 错误码与本地化映射

| code | 产生位置 | UI 呈现（key） | 备注 |
|---|---|---|---|
| `MEMORY_SCOPE_UNBOUND` | 所有 scope 检查 | 卡片专属 `error.scopeUnbound`；管理器 `manager.loadFailed {code}` | 唯一有专属文案的码 |
| 其他任意码（列表） | `list()` | 卡片 `error.other {code}` | 回填码，不解析文案 |
| 其他任意码（确认） | 卡片 confirm | `error.confirm {code}` | |
| 其他任意码（驳回） | 卡片 reject | `error.reject {code}` | |
| `MEMORY_PANEL_UNAVAILABLE` | 客户端兜底（传输/抛出/缺省） | 并入对应阶段 key | `codeOf()` 兜底值 |
| `MEMORY_INPUT_INVALID` | 入参/草稿/标签/id 校验 | `manager.form.failed {code}` / `manager.*Failed {code}` / `manager.p2.failed {code}` | |
| `MEMORY_CONFLICT` | 编辑非 active 记忆 | `manager.form.failed {code}` | host 用例 “keeps a candidate out of the editor” |
| `MEMORY_NOT_FOUND` | 删除/忽略不存在项 | 批量 `batchDone` 或 `manager.*Failed {code}` | 单项级 |
| `MEMORY_TELEMETRY_DISABLED` | 未接线计数器 | 页脚整块隐藏（`telemetry === undefined`） | 不显示错误 |
| `MEMORY_DISABLED` | P2 运行时关闭 | P2 标签 `manager.p2.disabled`（非错误） | Tier A 不受影响 |
| `MEMORY_VECTOR_INDEX_UNAVAILABLE` | 设置页重建失败兜底 | `embedding.rebuildFailed {code}` | 客户端兜底 |
| `EMBEDDING_DISABLED` | 无 embedding 服务 | `embedding.testFailed {code}` | |
| `EMBEDDING_CONFIG_INVALID` | 草稿构造失败 | `embedding.testFailed {code}` | |
| `EMBEDDING_TEST_FAILED` | 探针异常兜底 | `embedding.testFailed {code}` | |
| `EMBEDDING_REQUEST_FAILED` | provider 透传 | `embedding.testFailed {code}` + `embedding.networkHint` | 唯一追加提示的码 |
| 存储/治理码（透传） | `daoMemoryAdmin`/`store` | 同上对应 key 回填码 | 码集合由 T-C01 冻结，本清单不复制 |

冻结规则：UI **不新增**码到文案映射；未知码一律“阶段文案 + 码”呈现，保证可上报。

---

## 11. 本地化基线

### 11.1 命名空间

- `daoMemoryPanel`（面板 + 管理器，`locales.ts`），`NS = 'daoMemoryPanel'`。
- `daoMemorySettings`（设置页，`locales/settings.ts`）。
- 两者都在 `mount.ts` 用 `ctx.locale.register(ns, dicts)` 注册，并用 `declare module` 扩 `LocaleNamespaceMap`。

### 11.2 语言覆盖事实（重要）

| namespace | key 数 | 注册语言 | 说明 |
|---|---|---|---|
| `daoMemoryPanel` | 162 | zh、en、ja、es、fr、de、ru、pt（8） | zh 定义 `DaoMemoryPanelKey`；en…pt 各显式 141 条 + 展开 `EN_TRIGGER_AND_HANDLE_COPY` 21 条 = 162 |
| `daoMemorySettings` | 156 | **zh、en（仅 2）** | `mount.ts` 只注册 `{zh: settingsZh, en: settingsEn}`，其余 6 语言走 locale 运行时回退 |
| `locale/*.json` | 每语言 2（`meta.title`/`meta.description`） | 8 个文件（de/en/es/fr/ja/pt/ru/zh） | 仅插件目录元数据，不含 UI 文案 |

**因此**：“8 语言文案”验收对象是面板/管理器命名空间；设置页现有 8 语言覆盖为 **2/8**。这是基线事实，T-I20/T-V20 的 8 语言断言应据此分域（见 §16.4 第 3 条）。

21 条共享键（7 个非中文语言均复用英文，非“缺失”）：`trigger.coldConsolidation`、`trigger.sessionSuffix`、`trigger.dedupeTrace`、`trigger.embeddingConfig`、`trigger.remember`、`trigger.manual`、`handle.user`、`handle.project`、`handle.dao-memory-plugin`、`handle.dao-memory`、`handle.deduplication`、`handle.cold`、`handle.course-material-folder`、`handle.vector-search`、`handle.display-language`、`handle.remote-repository`、`handle.embedding-config`、`handle.dedup-traces`、`handle.settings-ui`、`handle.embedding-settings`、`handle.trace-retention`。

### 11.3 文案相关的运行时映射

- `triggerLabel(reason)`：7 个机器触发串 → key（含中文 `用户手动记录` → `trigger.manual`），未知原因原样显示。
- `handleLabel(subjectId, facetId)`：15 个已知句柄段 → key（统计口径：`HANDLE_KEYS` 的条目数，`sed -n '/^const HANDLE_KEYS/,/^}/p' src/client/locales.ts | grep -cE "^  '"` → 15，与 §11.2 中 15 条 `handle.*` 共享键一一对应；`_` 归一为 `-`，大小写不敏感），未知段原样；输出 `subject.facet`。
- 状态/枚举标签：`kindLabel`（observation/claim，未知回退原样）、`dreamStatusLabel`、`forgettingKindLabel`、`forgettingReasonLabel`、`readFeedbackKind`（未知回填 `correction`）。

### 11.4 key 全集

- 面板/管理器 162 条：附录 A。
- 设置页 156 条：附录 B。

### 11.5 文案断言与测试映射

| 测试文件 | 用例数 | 文案断言方式 |
|---|---|---|
| `panel.client.spec.tsx` | 18 | 以 `zh` 字典绑定 `t`；断言 `title`、`refresh.aria`、`busy`、`error.scopeUnbound`、含码的 `error.*`、“uses the bound dictionary for copy, not a hardcoded string”、`trigger.*`/`handle.*` 本地化与未知值保留 |
| `manager.client.spec.tsx` | 22 | `makeTranslate(zh)`；断言各标签文案、`manager.reviewAlert`、`manager.p2.*`、`manager.forgetting.*`、`manager.tag.*`、`manager.batchDone` |
| `settings.client.spec.tsx` | 13 | `t = key => key`（键即文案），断言 `strategy.*`、`group.p2`、`embedding.rebuild*`、`readonly` 等 key 是否渲染 |
| `panel.mount.client.spec.ts` | 16 | 真实 `LocaleRuntime` 注册 8 语言字典；断言注入面与刷新，不逐字断言译文案 |
| `panel.host.spec.ts` | 46 | 不涉及文案，只断言 wire 值/码 |
| `manager.store.client.spec.ts` | 3 | 不涉及文案 |

### 11.6 v8 语言清单核对

v8 §1.1/§2 声明 8 语言 `zh、en、ja、es、fr、de、ru、pt`；`locales.ts` 导出顺序为 `zh,en,ja,es,fr,de,ru,pt`，`mount.ts` 注册同一集合——一致。`locale/*.json` 文件名集合亦一致。

---

## 12. standalone 形态需解耦的 DSH 客户端服务点

| 服务点 | 现用法（证据） | 独立形态替代要求 | 覆盖 spec |
|---|---|---|---|
| `remote`（`ctx.remote.$mount<TypertRemoteContribution>`） | 挂载生成的 Remote 贡献；`mount.ts` 卸载时先撤 UI 再 `unmountRemote()` | 本地 RPC 客户端的“安装/卸载”等价物；失败时不得留下半挂载 | `panel.mount.client.spec.ts`（withdraws the Remote…） |
| `remote.daoMemoryPanel`（`ctx.remote.daoMemoryPanel.*`） | 30 个方法经生成式 Remote 调用，返回 `RemoteResult<T>` 信封 | 必须保持 `{ok,value}`/`{ok:false,error:{code}}` 外层信封与位置参数顺序 | `panel.mount.client.spec.ts`、`manager.store.client.spec.ts` |
| `remote.$on('api-session/activity')` | 订阅会话活动，500 ms 去抖刷新 | 独立形态需等价活动源（会话/请求完成事件），否则须显式降级为“仅手动刷新”并记录 | `panel.mount.client.spec.ts`（refreshes once per debounced activity window） |
| `remote.llm.listConfigurableProviders()` | 设置页读取系统供应商目录 | 独立形态需本地配置源；失败时降级为空目录（现有 catch 行为） | `settings.client.spec.tsx`（以 mock 注入，非直测） |
| `slots`（`ctx.slots.inject/register`） | 三处挂载点：`conversation.input.dock`（order 5）、`sidebar.footer.action`（order 20）、`settings.section`（order 25，`whileServed(['dao-memory'])`） | 最小客户端壳需提供等价三挂载点与 props（`wide`、`useOpen`、`useManager`、`t`、`hooks`） | `panel.mount.client.spec.ts`（dock/manager 注册、dock 缺失仍挂 Remote） |
| `locale`（`ctx.locale.register/bind`） | 注册 2 命名空间并绑定 `t` | 需等价 i18n 运行时：命名空间注册、键缺失回退英文、`{name}` 插值 | `panel.mount.client.spec.ts`（含 locale 注册抛错路径） |
| `connection.generation` | 连接代次变化即刷新 | 独立形态需等价“重连/恢复”信号 | `panel.mount.client.spec.ts`（refreshes when the connection generation changes） |
| `configForms`（`ctx.get('configForms')?.get('dao-memory')`） | 设置页共享表单：`getSnapshot/subscribe/mutate`，配 `whileServed` | 需等价“可写配置文档”接口；缺失时整段设置页不注册（现有行为） | `settings.client.spec.tsx`（form mock） |
| `ui-primitives`（`Modal`、`Tooltip`、图标） | 对话框与入口按钮 | 需等价基础组件（含 `aria`/焦点/关闭语义） | `manager.client.spec.tsx`、`settings.client.spec.tsx` |
| `dsh-client-store`（`createSnapshotStore`） | 快照 store（panel、manager、open 标志） | 可直接保留（纯前端工具），或提供等价实现 | `manager.store.client.spec.ts`、`panel.mount.client.spec.ts` |
| `dsh-client-test-runtime`（`makeTranslate`、`responsiveHooks`） | 仅测试使用 | 独立形态测试需提供等价 harness | `manager.client.spec.tsx` |
| `cordis`（`Context`/`Service`/`ctx.effect`/`ctx.plugin`） | 生命周期、注入声明（`inject = ['remote','slots','locale','connection']`） | 需等价生命周期与依赖注入；`apply()` 必须保持“不返回需 boot 等待的 Promise” | `panel.mount.client.spec.ts`（does not return a promise that boot must await） |
| 宿主侧 `dsh-dao-memory`（`admin`/`store`/`embedding`/`tooling`）、`node:crypto`、`schemastery` | 仅 `src/index.ts`（Host Remote）使用，浏览器侧不引用 | 独立形态由 Rust 后端承担等价职责；TS 适配层不再引入 | `panel.host.spec.ts`（全部 46 条） |

解耦红线：**React 组件不得直接依赖 `ctx`**；现状所有组件只接收注入面（`InjectFace`）与 `t`，因此替换服务点只需重写 `mount.ts` 与 `manager.ts` 的接线层。

---

## 13. 六个 spec 的验证映射（118 条）

| spec | 用例 | 覆盖契约面 | 运行环境 |
|---|---|---|---|
| `panel.host.spec.ts` | 46 | 30 个 Remote 方法中 **28 个**的宿主行为、4 个配置键校验、拒绝码、写入语义、持久化文案 | node（cordis Context） |
| `manager.client.spec.tsx` | 22 | 五标签交互、批量、二次确认、分页、别名、计数器、评审告警、遗忘、P2 | jsdom + Testing Library |
| `panel.client.spec.tsx` | 18 | 卡片渲染/空态/错误本地化/忙碌/折叠/触发器与句柄本地化 | jsdom |
| `panel.mount.client.spec.ts` | 16 | 挂载、三挂载点注册、刷新触发、去抖、单飞、卸载、失败回滚、`apply()` 不阻塞 boot | jsdom |
| `settings.client.spec.tsx` | 13 | 策略预设、P2 组、自定义检测、生效/需重启/未验证、丢弃、索引重建、加载/不可用 | jsdom |
| `manager.store.client.spec.ts` | 3 | P2 独立加载、`MEMORY_DISABLED` 映射、Tier A 重载保留 P2、非 disabled 错误码 | node |

用例清单（名称逐条，供 T-V02 对齐）：

`panel.host.spec.ts`（46）：runtimeInfo→reports the applied instance identity and resolved embedding route；testEmbedding→reports the probed dimensions and discovered models / keeps a successful probe when model listing is unavailable / reports a disabled or failed embedding service / probes unsaved settings without a published embedding service / reports an invalid unsaved draft instead of EMBEDDING_DISABLED；list→maps candidates into panel views with a formatted value preview / lists review roots beside candidates with their own status / reports a refused review listing / refuses when no memory scope is bound / preserves a store refusal / passes maxCandidates as the list limit / rejects a non-positive maxCandidates at load；confirm→confirms a candidate in the bound scope / preserves a store refusal / refuses when no memory scope is bound；manager→filters memories by text and tag / paginates memories with offset and reports whether more may follow / deletes several memories and reports each outcome / aggregates tags over active and candidate memories / creates one memory with normalized tags / refuses an invalid draft and an oversized tag list / edits an active memory and keeps a candidate out of the editor / deletes a memory and reports batch outcomes / renames a candidate tag without confirming the candidate / renames and deletes a tag across active memories；alias management→maps the stored names of one facet onto the wire view / refuses an unbound scope, an empty handle and a store refusal / retires one name and reports the count / reports a refused retirement / bounds the backfill by the configured facet limit / reports a refused backfill and an unbound scope；wakeTelemetry→reads the counters the deployment wired / reports a deployment without counters；reviewAlert→reports the queue size and whether it reached the threshold / stays quiet below the threshold / reports a refused listing and an unbound scope / rejects a non-positive threshold at load；forgetting proposals→lists proposals for the bound scope only / passes consent only when requested and validates identifiers / dismisses within the bound scope and refuses unknown proposals / reports an unbound scope and a refused listing；P2 management→reads P2 status and dream proposals, mapping disabled refusals / validates and forwards dream proposals and decisions / validates and forwards experience feedback and immediate maintenance / refuses every P2 call when the scope is unbound。

`manager.client.spec.tsx`（22）：renders the sidebar entry and opens the dialog / lists active memories and filters by the search field / deletes selected memories only after a second confirmation / loads the next memory page from the list footer / batch confirms the selected candidates / creates a memory from the form / requires two clicks to delete a memory / renames a tag from the tag tab / shows a load failure and retries；wake names→loads the names of one facet and retires one / reports a facet that stores no names / reports a refused name listing / proposes names in the entered languages / shows the wake counters of the applied instance / hides the counter line when the deployment reports none；review alert→raises the notice when the review queue reaches the threshold / stays quiet below the threshold；forgetting proposals→compresses directly and gates consent-gated proposals behind a second click / dismisses a proposal and reports a localized refusal；P2 management→loads P2 state, shows the summary, and decides pending dreams / proposes dreams, records feedback, and runs immediate maintenance / shows the disabled hint and recovers from a P2 load error。

`panel.client.spec.tsx`（18）：renders nothing when there are no candidates / renders one row per candidate with its name, preview, and reason / calls confirm with the memory id and refreshes after success / calls reject with the memory id and refreshes after success / shows the reject error phase when a rejection is refused / opens the management dialog from the header / shows localized copy for MEMORY_SCOPE_UNBOUND after a refused confirm / shows the code for other refusals / shows a busy state while confirming and disables the controls / marks the refresh glyph decorative and localizes the refresh name / uses the bound dictionary for copy, not a hardcoded string / ignores a second confirm from the same batch / shows a read refusal even when the read returned no candidate / reports an unavailable Host when confirm rejects / clears a confirm error and refreshes on the refresh control / collapses a long candidate list and expands it from the header / localizes known machine triggers and preserves unknown reasons / localizes known subject and facet handles and preserves unknown ones。

`panel.mount.client.spec.ts`（16）：mounts the Remote and publishes the candidate snapshot to the card hook / registers the global manager entry beside the dock card / registers a stable dock entry even with no candidates (the card renders null) / publishes a refusal code to the hook when the read is refused / reports a Remote failure code through the hook / reports a rejected list call as an unavailable panel / refreshes once per debounced activity window / refreshes when the connection generation changes / keeps one stable dock entry across refreshes (no re-register storm) / dedupes overlapping refreshes into one in-flight read / maps confirm results and refreshes through the injected face / clears a pending debounce and releases its subscriptions on unload / keeps the Remote mounted when the input dock is unavailable / withdraws the Remote when the UI cannot register / mounts through the generated Remote contribution without blocking boot / does not return a promise that boot must await。

`settings.client.spec.tsx`（13）：renders the four strategy choices and selects balanced by default / fills the preset fields and persists the chosen strategy / renders the P2 settings group and saves P2 controls / records custom after a manual field edit and saves the edit / persists a custom choice even when no field changed / reports applied after the plugin instance changes / warns when the plugin never reloads / reports unverified when the Host cannot expose runtime identity / restores the saved strategy when drafts are discarded / keeps the settings presets in step with the host strategy table / clears the vector index through the injected action / reports a refused vector-index rebuild / shows loading and unavailable states without the form controls。

`manager.store.client.spec.ts`（3）：keeps P2 loading separate and maps MEMORY_DISABLED to the disabled state / loads P2 state, preserves it across a Tier A reload, and reloads after a P2 mutation / reports non-disabled P2 refusals as an error code。

**覆盖情况（静态统计，`grep -rhoE 'daoMemoryPanel\.\w+\(' tests/panel.host.spec.ts`）**：`panel.host.spec.ts` 直接调用 28 个方法——`aliases`、`backfillAliases`、`confirm`、`confirmForgetting`、`confirmMany`、`create`、`decideP2Dream`、`deleteMany`、`deleteMemory`、`deleteTag`、`dismissForgetting`、`forgettingProposals`、`list`、`memories`、`p2DreamProposals`、`p2Status`、`proposeP2Dream`、`recordP2Feedback`、`rejectMany`、`renameTag`、`retireAlias`、`reviewAlert`、`runP2Maintenance`、`runtimeInfo`、`tags`、`testEmbedding`、`update`、`wakeTelemetry`。

未在宿主 spec 直测的 2 个方法：`reject`（单条驳回）与 `rebuildVectorIndex`（索引重建）。二者只在 UI 层以注入替身间接覆盖（`panel.client.spec.tsx` 的 reject 路径、`settings.client.spec.tsx` 的 `rebuildIndex` 注入动作），**宿主实现无直接断言**。按 2026-12-20 裁定 §6，这两项的证据强度标注为「间接/有限」，验证报告不得表述为“host spec 已直接验证”或“30/30 全覆盖”；是否补充直接 host 测试属新增测试范围，**留待用户决定（可另行建任务），本次不扩大测试范围**。

---

## 14. 既有已知限制（行为基线，不得“顺手修复”）

来自 `README.md` “Known Limitations”：单实例单 scope；单页最多 `maxMemories`；候选只能在确认后编辑值；批量删除只作用于已加载且经本地过滤的行，删除后列表回第一页；活动驱动刷新（无后续活动的新候选需下一次触发才出现）；重载判定依赖 `runtimeInfo`（旧宿主报“已保存但未验证”）；别名逐 facet 读取；补齐是广度优先、按存储顺序、最多 `maxBackfillFacets`；计数器为进程生命周期、不持久化；P2 管理需 opt-in 运行时，关闭时全部 P2 调用 `MEMORY_DISABLED`。

这些限制在 Rust 重写与 UI 适配中应保持等价，除非 dsh-eng-manager 另立任务改变行为。

---

## 15. T-V02 静态检查清单

前置：把历史非官方 TS 包快照解压到验证者自己的工作区（`unzip -q dao-rust-handoff-2026-12-19.zip -d handoff`），`cd handoff/packages/experimental/client-ui-dao-memory`。全部命令只需要 `bash` + `grep` + `sed` + `sha256sum`（macOS 用 `shasum -a 256`）；**不需要 Node（含 Node ≥24.9 构建链）、不构建、不跑测试**。

工作目录分两组，不要混用：**S1–S18 在包根**（`…/client-ui-dao-memory`，命令里的 `src/`、`tests/`、`package.json`、`locale/` 相对它）；**S19–S20 与包无关，读的是本文档**，先在任意 cwd 执行 `DOC=<已应用的本文档绝对路径>`（如 `<仓库根>/docs/rust-rewrite/ui-contract-baseline.md`）再运行，命令用 `"$DOC"`。

| # | 检查项 | 命令 | 期望 |
|---|---|---|---|
| S1 | wire 类型总数 | `grep -cE '^export (interface\|type) ' src/types.ts` | `47` |
| S2 | interface / type 分解 | `grep -cE '^export interface ' src/types.ts; grep -cE '^export type ' src/types.ts` | `22` / `25` |
| S3 | Remote 方法数 | `grep -c '^  @Remote$' src/index.ts` | `30` |
| S4 | 配置键与默认值 | `grep -nE '^    [a-zA-Z]+: z\.number\(\)\.default' src/index.ts` | 4 行（默认值以 T-C01 §5.5 为唯一权威，不在此重复取值） |
| S5 | 面板 key 数 | `sed -n '/^export const zh = {/,/^} satisfies/p' src/client/locales.ts \| grep -c "^  '"` | `162` |
| S6 | 7 语言显式 key 数 | 对 en/ja/es/fr/de/ru/pt 各执行 `sed -n "/^export const <lang> = {/,/^} satisfies/p" src/client/locales.ts \| grep -c "^  '"` | 各 `141` |
| S7 | 共享回退 key 数 | `sed -n '/^const EN_TRIGGER_AND_HANDLE_COPY = {/,/^} as const/p' src/client/locales.ts \| grep -c "^  '"` | `21`（141+21=162，8 语言齐备） |
| S8 | 设置 key 数 | `sed -n '/^export const settingsZh = {/,/^} as const/p' src/client/locales/settings.ts \| grep -c "^  '"`（en 同理） | `156` / `156` |
| S9 | 设置注册语言 | `grep -n 'dao-memory-settings: dictionaries' src/client/mount.ts` | 仅 `{ zh: settingsZh, en: settingsEn }`（2 语言，见 §11.2） |
| S10 | 设置分组/字段 | `grep -c "title: 'group\." src/client/settings-fields.ts`；`sed -n '/DAO_SETTING_GROUPS/,$p' src/client/settings-fields.ts \| grep -c 'path: \['` | `10` / `102` |
| S11 | 预设数与值数 | `grep -c "^    id: '" src/client/settings-fields.ts` | `3`（每项 37 值） |
| S12 | 五标签 | `grep -n "manager.tabs\." src/client/DaoMemoryManager.tsx` | 5 个 key |
| S13 | 无轮询 | `grep -rn 'setInterval' src \| wc -l`；`grep -rn 'setTimeout' src` | `0`；仅 mount 去抖与设置页重载轮询两处 |
| S14 | 运行时依赖未膨胀 | `sed -n '/"dependencies"/,/}/p' package.json`（纯文本，不需 Node） | 仅 `@deepseek-ai/dsh-typert-protocol`、`@deepseek-ai/schemastery` 2 项 |
| S15 | 测试用例数 | `cat tests/*.spec.* \| grep -c '^\s*it('` | `118`；分文件 46/22/18/16/13/3 |
| S16 | locale 元数据文件 | `ls locale/*.json \| wc -l` | `8` |
| S17 | 文件指纹 | `sha256sum src/types.ts src/index.ts src/client/locales.ts src/client/locales/settings.ts src/client/settings-fields.ts tests/*.spec.*`（macOS 用 `shasum -a 256` 同参数） | 与 §1 表一致 |
| S18 | 错误码集合 | `grep -rhoE "'(MEMORY\|EMBEDDING)_[A-Z_]+'" src \| sort -u` | 与 §10 表一致（含透传码由 T-C01 定义） |
| S19 | 本文附录 A 键数 | `awk '/^## 附录 A/{f=1} /^## 附录 B/{f=0} f' "$DOC" \| grep -c '^[a-z]'` | `162` |
| S20 | 本文附录 B 键数 | `awk '/^## 附录 B/{f=1} /^## 附录 C/{f=0} f' "$DOC" \| grep -c '^[a-z]'` | `156` |

判定规则：S1–S17 任一不符即“基线漂移”，本清单需更新或实现偏离；S18 的透传码以 T-C01 清单为准，不在此处扩展。

---

## 16. 交付物、补丁与手工步骤

### 16.1 文件清单

| 文件 | 说明 |
|---|---|
| `docs/deliveries/T-C02/ui-contract-baseline.md` | 本文件（唯一主交付物，新增文件，不改动任何既有文件） |
| `0001-docs-rust-rewrite-add-ui-contract-baseline.patch` | 由 `git diff --cached` 生成的 git 补丁（`new file mode`，无上下文依赖） |

补丁只新增 1 个文件，不触碰主仓库既有内容，因此对主仓库无冲突风险；`docs/rust-rewrite/` 不存在时 `git apply` 会自动创建目录。

### 16.2 应用命令

```bash
cd <DSH-DAO 仓库根>
git apply --check 0001-docs-rust-rewrite-add-ui-contract-baseline.patch
git apply --stat  0001-docs-rust-rewrite-add-ui-contract-baseline.patch
git apply         0001-docs-rust-rewrite-add-ui-contract-baseline.patch
```

（本任务不合并、不提交；合并与实测由用户执行。）

### 16.3 验证命令

```bash
# 应用后
test -f docs/deliveries/T-C02/ui-contract-baseline.md && echo present
git status --short          # 期望仅 1 个新增未跟踪/已暂存文件
grep -c '^## ' docs/deliveries/T-C02/ui-contract-baseline.md   # 章节数
```

### 16.4 风险与未决（报 dsh-eng-manager）

1. **v8 第 38 条列出 `EmbeddingVector`，历史非官方 TS 包快照 `src/types.ts` 无此类型**。本基线按实际文件冻结（embedding 线类型为 `RuntimeEmbedding`/`EmbeddingTestDraft`/`EmbeddingTestResult`）。**已裁定**（2026-12-20 裁定 `dao-rust-adjudication-t-c02-2026-12-20.md` §1）：确认为文档事实漂移，按源码修正，不引入新类型、不改变行为。
2. **`memories()` 的 `hasMore` 用过滤前页大小计算，而客户端 `loadMore()` 用过滤后已显示数作 offset**（§6 第 4–5 条）。带过滤条件时可跳过行。**已裁定**（2026-12-20 裁定 §2）：冻结现状、记为已知缺陷，不在本次重写中修正；行为等价验收保持现有计算与调用语义，是否修正留待用户后续单独决定。
3. **“8 语言文案”在设置页命名空间实为 2 语言**（§11.2）。**已裁定**（2026-12-20 裁定 §3）：分域验收——面板命名空间 8 语言，设置命名空间仅 zh/en；不得对设置命名空间按 8 语言断言，也不得把“8 语言”写成整个 UI 包所有命名空间的统一要求。
4. **版本化 RPC 现状为零**（§2 C2）：当前无协议版本号/协商字段。T-I20 需新增版本字段，同时保持 30 个方法签名与信封兼容；接口形状变更应按团队规范单独建任务验收。
5. **持久化 changeReason 文案是数据契约**（§4 补充冻结点）：4 条中文固定串与 `标签管理：{tag}` 前缀必须逐字保留，否则 Rust 侧写入后与历史数据不可比。
6. **本任务未运行测试**（Node v22.23.4 不满足 ≥24.9），所有结论为静态证据；运行时等价性由 T-I20/T-V20 在达标环境验证。

---

## 附录 A：`daoMemoryPanel` 162 keys（zh 定义序，一行一键）

```text
title
refresh
refresh.aria
confirm
confirm.aria
reject
reject.aria
manage
manage.aria
busy
error.scopeUnbound
error.other
error.confirm
error.reject
manager.button
manager.title
manager.reviewAlert
manager.source
manager.review
manager.close
manager.tabs.memories
manager.tabs.candidates
manager.tabs.tags
manager.tabs.forgetting
manager.empty.forgetting
manager.forgetting.hint
manager.forgetting.meta
manager.forgetting.compress
manager.forgetting.consent
manager.forgetting.consentArmed
manager.forgetting.consentBadge
manager.forgetting.dismiss
manager.tabs.p2
manager.p2.hint
manager.p2.disabled
manager.p2.summary
manager.p2.emptyDreams
manager.p2.dream.summaryPlaceholder
manager.p2.dream.sourcesPlaceholder
manager.p2.dream.propose
manager.p2.dream.approve
manager.p2.dream.reject
manager.p2.dream.status.pending_approval
manager.p2.dream.status.approved
manager.p2.dream.status.rejected
manager.p2.feedback.kind
manager.p2.feedback.subjectPlaceholder
manager.p2.feedback.bodyPlaceholder
manager.p2.feedback.record
manager.p2.maintenance.run
manager.p2.maintenance.done
manager.p2.required
manager.p2.failed
manager.forgetting.confirmed
manager.forgetting.dismissed
manager.forgetting.failed
manager.forgetting.kind.identity
manager.forgetting.kind.relationship
manager.forgetting.kind.preference
manager.forgetting.kind.observation
manager.forgetting.reason.identity-needs-consent
manager.forgetting.reason.low-access
manager.forgetting.reason.sourced
manager.forgetting.reason.active-use
manager.search
manager.search.aria
manager.filter.allTags
manager.filter.clear
manager.aliases
manager.aliases.failed
manager.aliases.empty
manager.aliases.loading
manager.aliases.retire
manager.aliases.retired
manager.aliases.backfill
manager.aliases.langs
manager.aliases.backfillDone
manager.telemetry
manager.create
manager.loading
manager.loadFailed
manager.empty.memories
manager.empty.search
manager.empty.candidates
manager.empty.tags
manager.selectAll
manager.selected
manager.loadMore
manager.deleteSelected
manager.deleteSelectedConfirm
manager.deleteSelectedFailed
manager.confirmSelected
manager.rejectSelected
manager.batchDone
manager.retry
manager.row.edit
manager.row.delete
manager.row.deleteConfirm
manager.row.confirm
manager.row.reject
manager.deleteFailed
manager.confirmFailed
manager.rejectFailed
manager.saved
manager.tag.hint
manager.tag.newName
manager.tag.rename
manager.tag.delete
manager.tag.deleteConfirm
manager.tag.renamed
manager.tag.deleted
manager.tag.failed
manager.form.createTitle
manager.form.editTitle
manager.form.subject
manager.form.facet
manager.form.kind
manager.form.valueType
manager.form.value
manager.form.unit
manager.form.reason
manager.form.tags
manager.form.cancel
manager.form.save
manager.form.saving
manager.form.required
manager.form.failed
manager.form.invalidValue
manager.form.tooManyTags
manager.form.tagTooLong
manager.kind.observation
manager.kind.claim
manager.value.text
manager.value.number
manager.value.boolean
manager.value.enum
manager.value.ref
manager.value.true
manager.value.false
manager.meta
manager.time
trigger.coldConsolidation
trigger.sessionSuffix
trigger.dedupeTrace
trigger.embeddingConfig
trigger.remember
trigger.manual
handle.user
handle.project
handle.dao-memory-plugin
handle.dao-memory
handle.deduplication
handle.cold
handle.course-material-folder
handle.vector-search
handle.display-language
handle.remote-repository
handle.embedding-config
handle.dedup-traces
handle.settings-ui
handle.embedding-settings
handle.trace-retention
```

注：最后 21 条（`trigger.*`、`handle.*`）在 en/ja/es/fr/de/ru/pt 中由 `EN_TRIGGER_AND_HANDLE_COPY` 展开提供，值均为英文；因此各非中文语言“显式 141 + 共享 21 = 162”。

## 附录 B：`daoMemorySettings` 156 keys（zh 定义序，仅 zh/en 注册）

```text
nav
title
strategy.performance
strategy.performanceHint
strategy.balanced
strategy.balancedHint
strategy.conservative
strategy.conservativeHint
strategy.custom
strategy.heading
strategy.customHint
strategy.note
embedding.isolationNote
intro
save
discard
saved
applied
unverified
pendingRestart
applyNote
failed
loading
unavailable
readonly
advanced
embedding.note
group.basic
group.recall
group.cold
group.extraction
group.dedupe
group.background
group.p2
group.scope
group.embedding
field.enabled
field.configured
field.autoRecall
preset.qwen
preset.qwenHint
field.wakeOnToolResults
field.writeConfirmation
field.vectorIndexPath
field.pointerEnabled
field.toolsEnabled
field.capabilityMode
field.trace
field.autoWrite
field.extractFromSession
field.topK
field.halfLifeMs
field.hotLimit
field.maxRecallItems
field.maxRecallBytes
field.maxRecallPerTurn
field.maxExpandedBytes
field.maxEvidenceHits
field.coldEnabled
field.coldRecallEnabled
field.coldRecallMaxItems
field.coldRecallMaxBytes
field.coldRecallMinScore
field.coldRecallPerTurn
field.coldRecallTrigger
field.relationExpansion
field.coldSessionScope
field.coldSessionLimit
field.extractionProvider
field.extractionModel
field.consolidationProvider
field.consolidationModel
field.extractionTimeoutMs
field.suffixIdleMs
field.suffixMaxMessages
field.suffixMaxChars
field.coldConsolidationEnabled
field.coldConsolidationPolicy
field.coldConsolidationMinScore
field.coldConsolidationMaxCandidates
field.coldConsolidationDedupe
field.coldConsolidationDedupeThreshold
field.candidateDedupeSimilarity
field.candidateDedupeSemantic
field.candidateDedupeSemanticThreshold
field.knownFactsLimit
field.knownFactsMaxChars
group.semantic
field.wakeSemantic
field.wakeSemanticGateRank
field.wakeSemanticMinSimilarity
field.wakeSemanticRrfK
field.wakeSemanticTimeoutMs
field.wakeSemanticMaxAliases
field.wakeSemanticCacheEntries
field.wakeSemanticCrossScriptMinSimilarity
field.aliasVectorIndexPath
field.aliasVectorCacheEntries
field.usageCounterPath
field.usageWeight
field.workerIntervalMs
field.workerBatchSize
field.workerLeaseMs
field.metabolismIntervalMs
field.forgettingEnabled
field.forgettingCompressAfterMs
field.p2Enabled
field.p2ExpansionTools
field.p2Attention
field.p2DreamEnabled
field.p2StatePath
field.p2MaxMemories
field.p2RefreshIntervalMs
field.p2BackgroundIntervalMs
field.p2PprDamping
field.p2PprReverseWeight
field.p2SemanticWeight
field.p2CooccurrenceWeight
field.p2RecencyWeight
field.p2SourceTrustWeight
field.p2TaskRelevanceWeight
field.tenantId
field.workspaceId
field.ownerId
field.embeddingEnabled
field.embeddingProvider
field.embeddingModel
field.queryInstruction
field.embeddingBaseUrl
field.embeddingApiKey
field.embeddingApiKeyEnv
embedding.import
embedding.importNone
embedding.importHint
embedding.test
embedding.testing
embedding.testOk
embedding.models
embedding.testFailed
embedding.rebuild
embedding.rebuilding
embedding.rebuildHint
embedding.rebuildOk
embedding.rebuildFailed
embedding.networkHint
field.embeddingDimensions
field.embeddingBatchSize
field.embeddingTimeoutMs
field.embeddingMaxRetries
field.embeddingRetryBaseDelayMs
field.embeddingCacheMaxEntries
field.embeddingCacheTtlMs
field.embeddingNormalize
field.embeddingTruncate
field.embeddingAzureDeployment
field.embeddingAzureApiVersion
```

## 附录 C：设置字段全表（10 组 / 102 字段）

格式：`路径（控件, 默认值 | 选项）`；控件 `b`=boolean、`n`=number、`s`=string、`e`=enum、`k`=secret。

**group.basic（11）** `enabled(b,true)` `autoRecall(b,true)` `wakeOnToolResults(b,false)` `writeConfirmation(e,auto|confirm|review)` `vectorIndexPath(s)` `pointerEnabled(b,true)` `toolsEnabled(b,false)` `capabilityMode(e,off|enforced)` `trace(e,off|shadow)` `autoWrite(b,true)` `extractFromSession(b,true)`

**group.recall（8）** `topK(n)` `halfLifeMs(n)` `hotLimit(n)` `maxRecallItems(n)` `maxRecallBytes(n)` `maxRecallPerTurn(n)` `maxExpandedBytes(n)` `maxEvidenceHits(n)`

**group.semantic（12）** `wakeSemantic(b,false)` `wakeSemanticGateRank(n)` `wakeSemanticMinSimilarity(n)` `wakeSemanticRrfK(n)` `wakeSemanticTimeoutMs(n)` `wakeSemanticMaxAliases(n)` `wakeSemanticCacheEntries(n)` `wakeSemanticCrossScriptMinSimilarity(n)` `aliasVectorIndexPath(s)` `aliasVectorCacheEntries(n)` `usageCounterPath(s)` `usageWeight(n)`

**group.cold（10）** `coldEnabled(b)` `coldRecallEnabled(b)` `coldRecallMaxItems(n)` `coldRecallMaxBytes(n)` `coldRecallMinScore(n)` `coldRecallPerTurn(n)` `coldRecallTrigger(e,hot-empty-or-weak|always)` `relationExpansion(e,off|one-hop)` `coldSessionScope(e,current|workspace|all)` `coldSessionLimit(n)`

**group.extraction（8）** `extractionProvider(s)` `extractionModel(s)` `consolidationProvider(s)` `consolidationModel(s)` `extractionTimeoutMs(n)` `suffixIdleMs(n)` `suffixMaxMessages(n)` `suffixMaxChars(n)`

**group.dedupe（11）** `coldConsolidationEnabled(b)` `coldConsolidationPolicy(e,off|review|candidate)` `coldConsolidationMinScore(n)` `coldConsolidationMaxCandidates(n)` `coldConsolidationDedupe(e,exact|lexical)` `coldConsolidationDedupeThreshold(n)` `candidateDedupeSimilarity(n)` `candidateDedupeSemantic(b)` `candidateDedupeSemanticThreshold(n)` `knownFactsLimit(n)` `knownFactsMaxChars(n)`

**group.background（6）** `workerIntervalMs(n)` `workerBatchSize(n)` `workerLeaseMs(n)` `metabolismIntervalMs(n)` `forgettingEnabled(b,false)` `forgettingCompressAfterMs(n)`

**group.p2（15）** `p2Enabled(b,false)` `p2ExpansionTools(b,true)` `p2Attention(b,true)` `p2DreamEnabled(b,true)` `p2StatePath(s)` `p2MaxMemories(n)` `p2RefreshIntervalMs(n)` `p2BackgroundIntervalMs(n)` `p2PprDamping(n)` `p2PprReverseWeight(n)` `p2SemanticWeight(n)` `p2CooccurrenceWeight(n)` `p2RecencyWeight(n)` `p2SourceTrustWeight(n)` `p2TaskRelevanceWeight(n)`

**group.scope（3）** `scope.tenantId(s)` `scope.workspaceId(s)` `scope.ownerId(s)`

**group.embedding（18）** `embedding.enabled(b,false)` `embedding.provider(e,openai|azure-openai|ollama|cohere，默认 openai)` `queryInstruction(s)` `embedding.model(s,text-embedding-3-small)` `embedding.baseUrl(s,https://api.openai.com/v1)` `embedding.apiKey(k)` `embedding.apiKeyEnv(s,DSH_DAO_EMBEDDING_API_KEY)` `embedding.dimensions(n,1536)` `embedding.batchSize(n,64)` `embedding.timeoutMs(n,30000)` `embedding.maxRetries(n,2)` `embedding.retryBaseDelayMs(n,250)` `embedding.cacheMaxEntries(n,1000)` `embedding.cacheTtlMs(n,300000)` `embedding.normalize(b,true)` `embedding.truncate(e,left|right)` `embedding.azureDeployment(s)` `embedding.azureApiVersion(s)`

字段数合计：11+8+12+10+8+11+6+15+3+18 = 102。
