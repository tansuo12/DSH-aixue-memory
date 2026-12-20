# T-G20 治理复核报告 — 后端契约基线与 UI 契约基线（契约冻结文档）

| 项 | 值 |
|---|---|
| 任务 | T-G20 治理复核（记忆/协议/双形态/UI 阶段的文档基线治理；只发现、不修复） |
| 责任角色 | 合规（dsh-consistency-governor） |
| 日期 | 2026-12-20 |
| 复核性质 | 文档事实与熵治理；**不做实现验证**（未构建、未运行 TS spec；运行时等价性归 T-V20/T-V30） |
| 被审 1 | `docs/deliveries/T-C01/contract-baseline.md`（126015 B / 1264 行，sha256 `cf97e317…f5f0748`） |
| 被审 2 | `docs/deliveries/T-C02/ui-contract-baseline.md`（69215 B / 949 行，sha256 `5facb1d0…8bb8d9c`） |
| 结论 | **不干净：1 项阻塞、11 项非阻塞**。两份基线的可核验事实（计数、契约集合、指纹、追溯表）与历史非官方 TS 包快照一致；问题集中在「与 2026-12-20 裁定记录的同步」与「引用证据链精度」 |

---

## 1. 结论

1. **契约事实层干净**：143 项结构性/集合性自动核对全部通过——历史非官方 TS 包快照文件数、80 个 spec 追溯表、9 服务、12+6 工具、40 个 `MEMORY_*`、21 个治理拒绝码、4 个 ADR 拒绝码、10 个 `EMBEDDING_*`、各包配置字段数与默认值、UI 47 个 wire 类型、30 个 `@Remote` 方法、162/156/141/21 条 locale key、102 个设置字段、3×37 预设值、118 条 spec 用例、host spec 28/30 覆盖、18 个文件指纹。上述事实均在历史非官方 TS 包快照源码中逐项复现。
2. **与裁定记录的同步不完整**：T-C02 未随 2026-12-20 裁定更新（裁定记录 §7 只同步了 v8 与任务图），其 §13 仍要求 T-I20/T-V20 **补做** `reject`/`rebuildVectorIndex` 的 host 直接断言，与裁定 §6「仅标注证据强度、不扩大测试范围、留待用户决定」直接冲突。**这是唯一阻塞项（G20-01）**。
3. **引用证据链有 24 处未按文档自定路径约定解析**（2 处路径不存在、1 处指向错误包的内容、7 处同名多候选、15 处裸文件名），且 T-C01 自带自检脚本以 basename 兜底解析，因此其「全量存在性校验」实际未暴露这些引用（G20-03～G20-08）。
4. **未发现**：六项已裁定边界的相反表述、旧版本号 1.97 / 旧哈希 f4a60fff / arm64 残留、`EmbeddingVector` 作为存在类型、两份基线之间的错误码/类型/默认值/locale 口径冲突、越界定义他人交付范围的行为变更（除 G20-01 的测试范围扩张外）。
5. 全部发现均未由本报告修复；被审文件与共享目录未被修改（复核前后 sha256 一致）。

---

## 2. 范围与方法

### 2.1 被审对象、基准与完整性校验

| 文件 | 声明 sha256 | 复核 sha256 | 结论 |
|---|---|---|---|
| T-C01 `contract-baseline.md` | `cf97e31717474bc05f78ab191048b1b44cd28fbe92d669cc8aa59a08bf5f0748` | 同 | 一致，126015 B / 1264 行 |
| T-C02 `ui-contract-baseline.md` | `5facb1d042e08831356702f795bf13f5dcf78699e5e13c8749113fa22cbb8d9c` | 同 | 一致，69215 B / 949 行 |
| v8 意图澄清 | `40a0eeb6…da1604e` | 同 | 一致，77010 B |
| 任务图 | `67407891…d2b75b2f` | 同 | 一致，68015 B |
| T-C02 裁定记录 | `5d0b476e…f63c15f` | 同 | 一致，11237 B |
| 历史非官方 TS 包快照压缩包 | T-C02 头声明 `bcee2666…83163c` | 同 | 一致 |

历史非官方 TS 包快照解压至工作区副本 `governance/T-G20/handoff/`（283 文件：历史非官方 TS 包快照 270 + `docs/` 11 + 根 README + MANIFEST；`MANIFEST.json.files` 计 282 项，与 v8 §4.1/§0.3 一致）。**未写回共享目录。** 【外部历史】

### 2.2 检索方法与命令（全部只读）

- 全量引用抽取与解析：`tools/verify_refs.py`、`tools/audit_refs2.py`（正则 `(path):L?(\d+([-,]\d+)*)`，去围栏代码块；按文档 §路径约定严格解析，另做 basename 兜底对照）。
- 内容级核对：`tools/verify_content.py`（表内每个码/类型/键必须在其引用行内真实出现；集合双向比对；附录与源码键序列逐项比对）。
- 复跑被审文档自带自检：从 T-C01 §9.2 抽取脚本（按末围栏抽取，见 G20-08），`HANDOFF=… DOC=… python3 check_contract_baseline.py` → 输出与 §9.3 六行完全一致（`evidence_refs_checked=703`、`content_spot_checks=20`、各计数一致，exit=0）。
- 复跑 T-C02 §15 静态清单 S1–S20（S14 改用 `grep -A4 '"dependencies"'`）：S1–S13、S15–S20 全部与期望一致；S14 依赖 2 项一致。
- `sha256sum` 复算 18 个冻结指纹、zip 哈希；`wc -l`/`find`/`grep`/`sed` 统计行数、导出数、`@Remote` 计数、locale key 数、spec 用例数。
- 交叉核对：T-C02 §10 码集合 ⊆ T-C01 §6.1/§6.5；T-C01 §5.5 与 T-C02 §5 的 4 个 UI 配置默认值；T-C02 47 类型/30 方法与 `types.ts`/`index.ts`。

### 2.3 覆盖统计

| 维度 | 覆盖 | 结果 |
|---|---|---|
| 1 文档漂移（六项已裁定边界 + 版本口径） | T-C01 全文 + T-C02 全文 + v8/任务图/裁定的对应条目 | 边界本身无冲突；裁定的**同步缺失**见 G20-01/02 |
| 2 跨文档契约一致 | 错误码/拒绝码、wire 类型、Remote 方法、设置字段、locale key、中文数据串、协议版本化、分页语义 | 8 类全部一致（详见附录 B 34–42） |
| 3 死引用/失效引用 | T-C01 703 处 `path:line` **全量**解析；T-C02 1 处 `path:line` + 18 处包内路径 | 679 严格通过；24 处异常（G20-03～07）；T-C02 全通过 |
| 4 冗余与熵 | 重复维护点、废弃结论、旧版本/旧哈希 | 无废弃结论残留；3 处重复维护（G20-12） |
| 5 边界与归属 | 两份文档的职责描述、是否有未裁定行为变更入基线 | 1 处测试范围扩张（G20-01） |
| 6 脚本与声明一致性 | T-C01 自检脚本、T-C02 §15 的 20 项命令 | 2 处声明强于实现/自相矛盾（G20-08/09） |

抽样规模：内容级抽样 **48 处**（附录 B），其中 T-C01 27 处、T-C02 11 处、两者交叉引用 10 处；另 T-C01 自带 20 项 SPOT 全部复跑通过。

### 2.4 零命中声明（检索过什么、覆盖到哪）

以下结论为「零命中」，均附检索范围，**不得据此推断整体无漂移**：

1. **六项已裁定边界无相反表述**：检索 `仅 x64|x64|macOS|1\.100\.1|rust-version|edition 2024|双形态并存|Q3=B|Q7=B|不设性能数值门槛`，覆盖 T-C01 全文（含 §0.1 L17–28 逐项核对：平台/工具链/`cargo test`/双形态/ADR 边界/持久化 B/性能 B/许可/等价验收）与 T-C02 全文（T-C02 不涉及平台与工具链，仅 L8–L10 引用 v8 哈希）。T-C01 §0.1 十行（L19–28）与 v8 §2.2/§3.12/§3.14/§3.15/§3.10/§3.13/§3.16 表述一致。
2. **废弃口径无残留**：`grep '1\.97'`（转义）= 0；`f4a60fff` = 0；`arm64` = 0（含自检脚本拼接禁词）；`EmbeddingVector` 仅在 T-C02 L211/L586 以「不存在」出现，T-C01 全文 0 次（未把 v8 纠偏对象当类型）。
3. **错误码/拒绝码无冲突**：T-C01 §6.1 40 行逐行断言「该码出现在其引用行内」全部通过；§6.2 21 行、§6.5 10 行同法通过；T-C02 §10 的 12 个码集合 ⊆ T-C01 已冻结词汇（自动化断言通过）。T-C02 采用「引用 T-C01 冻结码集合、不复制」（§10 末行），未产生第二权威。
4. **wire 类型/Remote 方法无漂移**：`types.ts` 导出 47（22 interface + 25 type），与 T-C02 §3.1、§3.2 双向集合相等；`@Remote` 30 个，名称与**顺序**与 T-C02 §4 表逐项一致；4 个不取 scope 的方法（`runtimeInfo`/`rebuildVectorIndex`/`testEmbedding`/`wakeTelemetry`）经方法体核对一致，`memories` 经 `active()` 间接取 scope 的说明亦成立。
5. **locale/设置无漂移**：面板 zh 162、en…pt 各显式 141 + 共享 21；设置 zh/en 各 156；附录 A/B 与源码键序列**逐项同序**相等；10 组 / 102 字段 / 3×37 预设值与源码一致；18 个冻结指纹全部一致。
6. **中文数据串无漂移**：4 条 `reason` 固定串（`src/index.ts:576/607/979/998`）与 `标签管理：${source}` + `.slice(0, 256)`（`:1065/:1103`）逐字核对一致；T-C02 §4 表述与裁定 §5 一致，T-C01 未复述该串（避免第二权威）。
7. **协议版本化与分页语义无冲突**：T-C02 §2 C2（现状无版本字段、新增字段并保持 30 签名与 `{ok,value}`/`{ok:false,code}`、禁止「省略尾参」）与裁定 §4、任务图 T-I20 验收 1 一致；§6 第 3–5 条与源码 `index.ts:429`（`hasMore` 用过滤前页大小）、`manager.ts:254–280`（`loadMore` 用过滤后已显示数作 offset）一致。
8. **80 spec 追溯表无遗漏**：T-C01 §7 的 80 行编号 1–80 连续、文件路径与历史非官方 TS 包快照实际 spec 列表**逐一相等**、无「待补」、实现/验证任务列齐全。

---

## 3. 发现清单

> 等级：**阻塞**＝不澄清会导致后续任务按错口径执行或验收范围变化；**非阻塞**＝事实可核验但表述/证据链需修正。
> 所有发现均未修复；修复须由原交付角色经 dsh-eng-manager 派单。

### G20-01（阻塞）T-C02 §13 仍要求补做 host 直接断言，与 T-C02 裁定 §6 冲突

- **位置**：T-C02 L510（§13 末段）。
- **证据**：原文「未在宿主 spec 直测的 2 个方法：`reject`…与 `rebuildVectorIndex`…T-I20/T-V20 **应补这两条等价断言**，不得沿用'已覆盖'的自述。」
  裁定记录 §6（L94–98）：「**记录并标注证据强度限制，不扩大测试/行为范围**」「如需补充直接 host 测试，属于新增测试范围，**留待用户决定/另行建任务，本次不擅自扩大**」；任务图 T-V20 验收 5 已改为「复核并标注…不得表述为直接 host 验证」（不含补测）。
- **影响**：T-I20 验收（任务图 L519–524）、T-V20 验收 5（L538）、v8 §3.7 第 40 条后冻结项（v8 L273–276）。若 T-I20/T-V20 按 T-C02 执行，将产生未经用户裁定的测试范围扩张，并可能与 T-V20「不得表述为直接 host 验证」的标注要求纠缠不清。
- **建议修复角色**：T-C02 作者（dsh-frontend）——按裁定改写为「标注证据强度限制，不新增直接 host 测试」；或由 dsh-eng-manager 明示以裁定为准、声明 T-C02 L510 失效。
- **是否阻塞**：**是**（T-I20/T-V20 放行前须澄清）。

### G20-02（非阻塞，须在 T-G10 前同步）T-C02 §16.4 三项「未决」已被 2026-12-20 裁定关闭

- **位置**：T-C02 L586（`EmbeddingVector`「需确认验收以哪个为准」）、L587（分页跳行「需派单决策」）、L588（「需确认是否要求补 6 语言…新增 936 条译文」）。
- **证据**：裁定 §1 已按源码修正类型、§2 已「冻结现状、记为已知缺陷、不在本次重写中修正」、§3 已裁定「分域验收（面板 8 / 设置 zh-en），不得对设置命名空间按 8 语言断言」；裁定 §7 明确「不改 T-C02 已交付任务卡」，故 T-C02 未同步。
- **影响**：T-V02 验收 1–4（任务图 L227–231）、T-V20 验收 2–4；读者/验证者按 T-C02 会把已关闭问题当未决，产生重复裁定或误判「未解决即不通过」。
- **建议修复角色**：T-C02 作者（dsh-frontend）加「2026-12-20 裁定已关闭，见裁定 §1–§3」指向；不改事实内容。
- **是否阻塞**：否（独立验证 T-V02 已按裁定口径执行，但文档熵需清零）。

### G20-03（非阻塞）`agent-bundle/cordis.patch.yml` 路径不存在（应为 `dao-agent-bundle/`）

- **位置**：T-C01 L176（P2 快照依据）、L177（遗忘提议依据）。
- **证据**：历史非官方 TS 包快照内无 `packages/experimental/agent-bundle/`；实际文件为 `dao-agent-bundle/cordis.patch.yml`（另有 `dao-bundle/`、`dao-memory-mcp/` 同名文件）。`audit_refs2.py` 判定 `NO-SUCH-FILE`；自检脚本因 basename 兜底将其解析到同名的 3 个候选之一而漏检。
- **影响**：T-V01 验收 2（抽查依据行号真实存在）、T-G10 验收 1（零命中范围）；§4.5 两条持久化事实的溯源链断裂（事实本身经 `dao-agent-bundle/cordis.patch.yml:27,32` 复核成立）。
- **建议修复角色**：T-C01 作者（dsh-backend）。

### G20-04（非阻塞）冷索引状态游标的证据指向错误包，内容不匹配

- **位置**：T-C01 L155 第二处引用。
- **证据**：原文把「`(recordedAt, revisionId)` 复合游标与 `generation`」的依据写作 `dao-memory-store/src/contracts.ts:216-225`；该区间实际是 `RevisionRecord` 的 `generation/schemaVersion/kind/authority/value/knower…` 字段。对应内容在 `dao-memory-cold/src/contracts.ts:214-225`（`coldStateSchema`：`lastRecordedAt`、`lastRevisionId`、`generation`）。
- **影响**：T-V01/T-G10 抽查若按行号读原文会得出「引用不成立」；T-V12 冷检索契约的事实来源被误导。
- **建议修复角色**：T-C01 作者（dsh-backend）。

### G20-05（非阻塞）7 处同名多候选引用，按 §路径约定无法唯一定位

- **位置/证据**：T-C01 L42 `package.json:4`（9 个候选）；L700 `types.ts:102-110`（3 个候选：substrate/memory/client-ui）；L718 `cordis.patch.yml:8-44`（3 个候选）；L718、L721 `tests/index.spec.ts:74-115` / `:15-33`（2 个候选：mcp、tier-b）；L721 `src/index.ts:33`（多候选）；L741 `service.ts:137-139`（2 个候选：memory、cold）。
- **影响**：独立验证者无法按字面唯一解析；T-V01 验收 1–2 的「差异数=0」结论依赖验证者自行猜测包名。
- **建议修复角色**：T-C01 作者（dsh-backend）。

### G20-06（非阻塞）15 处裸文件名引用违反文档自定路径约定，另有 2 处区间精度偏差

- **位置/证据**：T-C01 L109 `tools.ts:1-7`、L168/L169 `vector-index-file.ts:…`、L197 `wake-scoring.ts:42`/`suffix.ts:56,58`/`p2-terminal.ts:356-358`、L427 `strategy.ts:9-10,90-209`/`strategy.ts:211-273`、L700 `locales.ts:32`、L720 `tests/packaging.spec.ts:14-34`、L722 `strategy.ts:218-273`/`tests/strategy.spec.ts:7-53`、L723 `tests/settings.client.spec.tsx:78`、L743 `settings-fields.ts:255-280`、L745 `settings-fields.ts:229-243`。均无 `<pkg>/` 前缀，与 §路径约定（L11「`<pkg>/...` 均指 `packages/experimental/<pkg>/...`」）不符；经 basename 唯一匹配后内容成立。
  区间精度：L700 `types.ts:102-110` 应为 102–107（`PanelRefusal` 到 `}`，108 起为 `CandidateList` 注释）；L748 `client-ui-dao-memory/src/index.ts:378-1026` 未涵盖 `deleteTag` 方法体（起于 1026，止于约 1055）。
- **影响**：T-V01 复核成本与误判风险；不影响事实正确性。
- **建议修复角色**：T-C01 作者（dsh-backend）。

### G20-07（非阻塞）输入文档路径与自定 `docs/` 约定冲突

- **位置**：T-C01 L8–L10（输入文档 v8 / 方案 A / 任务图）。
- **证据**：§路径约定称「`docs/...` 指历史非官方 TS 包快照内 `docs/...`」；历史非官方 TS 包快照 `docs/` 仅 11 份历史文档（`docs/plans/*` 8 + `docs/subsystems/*` 3），**不含** `dao-rust-intent-clarification-2026-12-19.md`、`dao-rust-proposal-2026-12-19.md`、`dao-rust-task-graph-routing-2026-12-19.md`（后三者在团队共享 `rust-rewrite/docs/`）。`audit_refs2.py` 按约定解析判 `NO-SUCH-FILE`。 【外部历史】
- **影响**：T-V01/T-V02 在不持有团队 docs 的环境按约定无法取得基准文档；跨环境复核不可复现。
- **建议修复角色**：T-C01 作者（dsh-backend）；或在文档中明确「团队 docs 与历史非官方 TS 包快照 docs 两类前缀」。

### G20-08（非阻塞）T-C01 自检脚本「存在性校验」强于实际严格度，且代码块不可按常规围栏抽取

- **位置**：T-C01 §9.2（L814 声明、L1126–1137 `resolve()`）、§9.4 第 1 条（L1244）。
- **证据**：① §9.2/L814 称脚本做「`path:line` 存在性、行号范围与区间起止行非空检查」，但 `resolve()` 对未知前缀回落到「按 basename 在整包索引中查找」，因此 L176/L177 的不存在路径、7 处同名多候选均被判通过；本次严格解析暴露 24 处异常（占 3.4%）。② 脚本正文含 `re.sub(r"```.*?```", …)`，普通「首个 \```python 到下一个 \```」抽取会截断并报 `SyntaxError`；须按末围栏抽取才能复跑（复跑成功且输出与 §9.3 完全一致）。
- **影响**：T-V01 验收 1/3、T-G10 验收 1（「零命中也要给检查命令范围」）的证据强度；其它角色复跑成本。
- **建议修复角色**：T-C01 作者（dsh-backend）——明确「存在性按 basename 兜底」或收紧为严格解析；为脚本更换不含围栏字面量的实现。

### G20-09（非阻塞）T-C02 §15 前置声明与内部命令自相矛盾

- **位置**：T-C02 L524（「全部命令只需要 `bash`+`grep`+`sed`+`shasum`，**不需要 Node ≥24.9**」）、L541（S14 首选命令 `node -e …`）、L544（S17 `shasum -a 256`）。
- **证据**：S14 给的主命令是 `node -e`，仅在括号内提供 `grep -A4 '"dependencies"'` 备选；S17 的 `shasum` 在本次 Linux 环境不可用（实际使用 `sha256sum`）。
- **影响**：T-V02 复跑者可能因缺 Node/`shasum` 自判「环境不满足」；成功标准第 47 条（独立验证）的可执行性表述失真。
- **建议修复角色**：T-C02 作者（dsh-frontend）。

### G20-10（非阻塞）T-C01 把「用户已锁定」的依赖/`unsafe` 上限表述为「建议值」

- **位置**：T-C01 L30。
- **证据**：原文「任务图 T-I10/T-V10 引用了方案 A §7 的依赖/`unsafe` 检查建议值（…）。最终以用户锁定口径与任务图验收条件为准。」任务图 §2 标题为「依赖/`unsafe` **硬上限（用户已锁定）**」，T-I10 验收 1 直接以「≤10/≤14/≤60、UI 新增 npm 依赖 0、`unsafe` 0」为通过条件。
- **影响**：T-I10/T-V10 的依赖门槛权威性表述被软化（同段虽让位于锁定口径）；v8 §3.11 第 48 条依赖审计、任务图 T-I10 验收 1。可能被后续角色解读为「可协商的建议值」。
- **建议修复角色**：T-C01 作者（dsh-backend）。

### G20-11（非阻塞）T-C02「字节级兼容」强于裁定口径

- **位置**：T-C02 L89（§2 C2）。
- **证据**：原文「30 个方法的方法名、参数顺序、返回信封与拒绝码必须保持**字节级兼容**」；裁定 §4 的口径是「方法签名不变、`{ok,value}`/`{ok:false,code}` 信封兼容、参数保持原语义、不得改成省略尾参」。对 JSON 信封而言「字节级」不可实现（键序/空白无约束），易被 T-V20 当成逐字节相等断言。
- **影响**：T-V20 验收 2（信封兼容检查）、v8 §3.7 第 38 条。
- **建议修复角色**：T-C02 作者（dsh-frontend）。

### G20-12（非阻塞，熵）同一事实多处维护，当前口径一致

- **位置/证据**：
  - 4 个 UI 宿主配置键与默认值：T-C01 §5.5（L370–379）与 T-C02 §5（L267–274）双处维护，值一致（20/500/20/5）。
  - 包文件数与体量：T-C01 §0.3（L41）、§1（L49–59）、§9.1（L792–810）三处维护，值与历史非官方 TS 包快照一致。
  - 固定中文数据串：v8 §3.7、裁定 §5、T-C02 §4（L258）、任务图 T-I20/T-V20 四处维护（T-C01 未复述，属正确取舍）。
- **影响**：后续任一事实变化需多点同步；当前无口径不一，属熵累积预警。涉及成功标准第 3/58 条与 T-V01/T-V20 的比对基准选择。
- **建议修复角色**：dsh-eng-manager（指定唯一权威处；建议 UI 配置与 wire 契约以 T-C02 为权威、T-C01 仅引用）。

---

## 4. 阻塞项汇总

| 编号 | 阻塞原因 | 解除条件 | 受影响任务/条目 |
|---|---|---|---|
| G20-01 | T-C02 §13 要求补做 `reject`/`rebuildVectorIndex` host 直接断言，与裁定 §6「不扩大范围、留待用户决定」冲突 | T-C02 作者按裁定改写该段，或 manager 书面确认「以裁定为准，T-C02 L510 不执行」 | T-I20、T-V20（验收 5）、v8 §3.7 第 40 条冻结项、任务图 T-V20 |

另需注意（未达阻塞但必须在阶段门前清零）：G20-02（裁定同步缺失）、G20-03/G20-04（证据链错指）应在 **T-G10 复核前**修正，否则 T-G10 的「零命中范围」声明与 T-C01 的「全量存在性校验」将不成立。

---

## 5. 建议回归验证范围

1. **T-V02 重跑（限定项，不需全量）**：核对 T-C02 §16.4 是否已按裁定改写（G20-01/02）、§13 是否删除「应补断言」表述、§15 前置声明是否与 S14/S17 自洽（G20-09）。验收 1–4。
2. **T-V01 增量复核**：对 G20-03～G20-07 修正后的 24 处引用做**严格路径解析**抽查（≥10 处即可定位该类），并确认 `agent-bundle/` 前缀与冷索引游标证据已改指；验收 2。无需重做 80 spec 追溯表与错误码双向比对（本次 143 项自动核对全部通过，可复用）。
3. **T-V20 执行前口径确认**：以任务图 T-V20 验收 5「标注证据强度、不得表述为直接 host 验证」为准；若用户另行批准补测，须先建独立任务（G20-01）。
4. **T-G10 / T-G20 重扫范围（不扩大）**：T-C01 §4.5、§8.2、§9.2/§9.4；T-C02 §2 C2、§13、§15、§16.4。其余章节本次已全量核对，可从「待扫」降为「抽样复核」。
5. **无需回归**：不涉及实现行为，故不触发 T-I* 的实现返工；T-V30/用户实测不受本报告影响（本报告未对运行时等价性作任何结论）。

---

## 6. 局限与未覆盖

1. 未运行任何 TS spec、未构建、未安装依赖；「行为等价」不在本报告结论范围内（任务边界：测试角色负责行为，治理只答事实漂移与熵）。
2. 未核对 T-C01 §5.10 策略预设表的全部 37×3 数值与 `strategy.ts` 逐格比对（只核对 preset 数量、字段集合与 UI 侧 37 值一致性）；未逐条核对 `dao-memory` 103 字段的每个默认值常量（核对了表内抽样与全部行号存在性/非空，未核对每个默认值语义）。
3. 未核对 T-C02 §9.3 七态状态机、§3.2 每个字段的类型细节（只核对类型名集合与数量）。
4. 未对 `docs/plans/*` 11 份历史文档做漂移比对（不属于本次两份基线的直接基准）。 【外部历史】
5. 未核对共享目录其它交付物（`T-C01-contract-baseline.patch`、`T-C02` 补丁内容）；补丁是否与 md 一致属交付物一致性，未在本次范围内展开。

---

## 附录 A：复核脚本与关键输出

脚本（只读，位于工作区）：`governance/T-G20/tools/verify_refs.py`、`verify_content.py`、`audit_refs2.py`；历史非官方 TS 包快照副本 `governance/T-G20/handoff/`。 【外部历史】

```text
# 1) T-C01 自带自检复跑（脚本按末围栏抽取）
$ HANDOFF=…/handoff DOC=…/tmp/contract-baseline.md python3 check_contract_baseline.py
OK: T-C01 static checks passed
packages=9 services=9 model_tools=12 mcp_tools=6
config: dao-memory=103+16 store=9 cold=6 substrate=7 ui=4 mcp=6+17 tier-b=0
codes: MEMORY=40 governance=21 refusal=4 embedding=10
specs=80 trace_rows=80 evidence_refs_checked=703 content_spot_checks=20
exit=0
（与 T-C01 §9.3 声明完全一致）

# 2) 严格引用解析
$ python3 tools/audit_refs2.py
## T-C01: refs=703 {'OK': 679, 'AMBIGUOUS': 4, 'WRONG-PREFIX': 15, 'NO-SUCH-FILE': 5}
## T-C02: refs=1 {'NO-SUCH-FILE': 1}   # src/index.ts:492，包内上下文成立（testEmbedding 定义行）
（T-C02 另有 18 处包内路径引用，去重后全部存在，缺失 0）

# 3) 结构与集合核对
$ python3 tools/verify_content.py
checks=143 problems=0
（含 §6.1 40 码逐行出现在引用行、§6.2 21 码、§6.5 10 码、§7 80 行与实际 spec 列表逐一相等、
  §1 九包文件数、T-C02 47 类型/30 方法/附录 A·B 与源码键序列/附录 C 102 字段/3×37 预设/118 用例/
  host spec 28 方法集合、T-C02 §10 ⊆ T-C01 码表、4 个 UI 默认值跨文档一致）

# 4) 指纹与哈希
$ sha256sum <18 个 T-C02 冻结文件>   # 与 T-C02 §1 逐项一致
$ sha256sum dao-rust-handoff-2026-12-19.zip  # bcee2666…83163c，与 T-C02 头一致
```

## 附录 B：48 处抽样核对明细

| # | 文档·位置 | 被核事实 | 结果 |
|---:|---|---|---|
| 1 | T-C01 L69 / `dao-memory/src/index.ts:1364` | `ctx.provide('daoMemory'` | 一致 |
| 2 | T-C01 L70 / `:1417` | `ctx.provide('daoMemoryAdmin'` | 一致 |
| 3 | T-C01 L71 / `:1430` | `ctx.provide('daoMemoryEmbedding'` | 一致 |
| 4 | T-C01 L72 / `:1457` | `ctx.provide('daoWorkingMemory'` | 一致 |
| 5 | T-C01 L73 / `dao-memory-store/src/index.ts:113` | `ctx.provide('daoMemoryStore'` | 一致 |
| 6 | T-C01 L74 / `dao-memory-cold/src/index.ts:93` | `ctx.provide('daoMemoryCold'` | 一致 |
| 7 | T-C01 L75 / `client-ui/src/index.ts:274` | `super(ctx, 'daoMemoryPanel'` | 一致 |
| 8 | T-C01 L76 / `dao-substrate/src/index.ts:112` | `ctx.provide('daoSubstrate'` | 一致 |
| 9 | T-C01 L77 / `dao-tier-b-preview/src/index.ts:35` | `ctx.provide('daoTierBPreview'` | 一致 |
| 10 | T-C01 L90 / `dao-memory/src/index.ts:2061-2065` | `toolsEnabled` 门控与 scope 要求 | 一致（行号存在且为工具注册段） |
| 11 | T-C01 L94 / `tool-specs.ts:35-43` | `search` 7 参数（query 必填…limit） | 一致 |
| 12 | T-C01 L98 / `tool-specs.ts:65-76` | `remember` 10 参数含 `changeReason`* | 一致 |
| 13 | T-C01 L112 / `tool-handlers.ts:296,496,509,927` | `MEMORY_COLD_SEARCH_FAILED` 等 4 码 | 一致（码出现在引用行） |
| 14 | T-C01 L130 / `dao-memory-mcp/src/server.ts:109-130` | `callsOf` 仅转发子集参数 | 一致（原文复核） |
| 15 | T-C01 L138 / `dao-memory-store/src/domain.ts:49-62` | domain 名/v12/`[11,10,9]`/六表 | 一致 |
| 16 | T-C01 L148 / `memory-store.ts:304-327,977-1055` | 擦除协议三段与检查点 | 一致（区间存在且非空） |
| 17 | T-C01 L154 / `dao-memory-cold/src/sqlite-store.ts:28-32` | 三表 DDL | 一致 |
| 18 | T-C01 L156 / `sqlite-store.ts:23,313,314` | `BUSY_TIMEOUT_MS=5_000`、`WAL`/`NORMAL`/`busy_timeout` | 一致 |
| 19 | T-C01 L168 / `vector-index.ts:18-40` | `version: 2`、`dimensions: number\|null` | 一致 |
| 20 | T-C01 L169 / `alias-vector-index.ts:22-40` | `version: 1`、scope+alias 键 | 一致 |
| 21 | T-C01 L176-177 / `agent-bundle/cordis.patch.yml:27,32` | P2 快照/遗忘提议默认路径 | **路径不存在（G20-03）**；改按 `dao-agent-bundle/` 复核内容成立 |
| 22 | T-C01 L155 / `dao-memory-store/src/contracts.ts:216-225` | 冷索引 `(recordedAt, revisionId)` 游标 | **内容不符（G20-04）**；正确位置 `dao-memory-cold/src/contracts.ts:214-225` |
| 23 | T-C01 L201-209 / `index.ts:524-532` | 9 个召回/展开预算默认值 | 一致 |
| 24 | T-C01 L297-302 / `index.ts:620-625` | `strategy`/`toolsEnabled`/`capabilityMode`/`scope` | 一致 |
| 25 | T-C01 L308-323 / `index.ts:627-644` | embedding 16 子字段与行号 | 一致 |
| 26 | T-C01 L325 / `index.ts:626-645` | `truncate` 不在 Config schema | 一致（与 §10.2 互相印证） |
| 27 | T-C01 L541-561 / `governance.ts:14-36` | 21 个 `ViolationCode` 逐条 | 一致 |
| 28 | T-C01 L567-571 / `rust-kernel-contract.spec.ts:8-11,29,43-56` | 四入口与四拒绝码、顺序 | 一致 |
| 29 | T-C01 L577-590 / `embedding.ts:260…733` | 10 个 `EMBEDDING_*` | 一致 |
| 30 | T-C01 L602-681 / §7 表 | 80 spec 名称与顺序 | 一致（逐一相等） |
| 31 | T-C01 L42 / `package.json:4` | 包版本/许可/engines | 内容成立但**引名歧义（G20-05）** |
| 32 | T-C01 L700 / `types.ts:102-110` | `PanelRefusal` | 内容成立；**应为 102–107（G20-06）** |
| 33 | T-C01 L741 / `service.ts:137-139` | `setSource` 清除语义 | 内容成立但**引名歧义** |
| 34 | T-C02 L22 / `src/types.ts` | 47 导出（22+25） | 一致 |
| 35 | T-C02 L23 / `src/index.ts` | 30 个 `@Remote` | 一致 |
| 36 | T-C02 L29-30 / `locales.ts`、`locales/settings.ts` | 162 / 156 | 一致 |
| 37 | T-C02 L31-32 / `mount.ts` | 面板 8 语言、设置 2 语言 | 一致（L115/L117） |
| 38 | T-C02 L52 / 六个 spec | 46/22/18/16/13/3 = 118 | 一致 |
| 39 | T-C02 L57-74 / 18 个指纹 | 文件 sha256 | 18/18 一致 |
| 40 | T-C02 L217 / `src/index.ts:492` | `testEmbedding` 定义行 | 一致（包内上下文） |
| 41 | T-C02 L258 / `src/index.ts:1065,1103` | `标签管理：${source}` + `.slice(0,256)` | 一致 |
| 42 | T-C02 L270-274 / T-C01 §5.5 | 4 个 UI 配置默认值 20/500/20/5 | 两文档一致 |
| 43 | T-C02 L424-431 / 源码 | 面板 162（141+21×7）、设置 2/8 | 一致 |
| 44 | T-C02 L487-492 / 六个 spec | 运行环境与用例数 | 一致 |
| 45 | T-C02 L508 / `panel.host.spec.ts` | 直接调用 28 方法名单 | 一致（集合相等） |
| 46 | T-C02 L510 / 同左 | 「未直测 `reject`/`rebuildVectorIndex`」 | 事实一致；**处置要求与裁定冲突（G20-01）** |
| 47 | T-C02 §10 / T-C01 §6.1·6.5 | 12 个码 ⊆ 冻结词汇 | 一致 |
| 48 | 交叉：T-C02 §1 复核命令 vs T-C01 §9.1 | 配置字段 4 / 103+16 / 9 / 6 / 7 / 6+17 | 两文档一致 |

---

[Context: 已用约 74%；状态摘要：T-G20 已完成两份基线的全量引用解析（703+19 处）、143 项结构与集合核对、48 处内容抽样、18 项指纹与 4 项哈希复算，产出 1 阻塞 + 11 非阻塞发现；后续若继续执行 T-G10/T-G30，建议新开上下文并只携带本报告路径与「G20-01 阻塞、G20-03/04 需在 T-G10 前清零」两项结论；压缩建议：无需保留本轮的历史非官方 TS 包快照全文与源码片段，仅保留 `governance/T-G20/tools/*.py` 与报告。] 【外部历史】
