# DSH-DAO Rust 重写合成夹具清单（T-B02）

## 0. 文档元信息

| 项 | 值 |
|---|---|
| 任务 | T-B02：合成旧数据夹具（责任角色：后端） |
| 唯一主交付物 | `fixtures/rust-rewrite-synthetic/`（生成脚本、夹具文件、两次 SHA-256 清单）+ `docs/deliveries/T-B02/fixtures-manifest.md` |
| 生成脚本 | `fixtures/rust-rewrite-synthetic/generate.py`（仅 Python 标准库，离线可重跑） |
| 合成夹具根目录 | `fixtures/rust-rewrite-synthetic/synthetic/` 【外部历史】 |
| 固定随机种子 | `20261219` |
| 夹具文件数 | 93 个载荷夹具 + `index.json` + `.synthetic-fixtures.json` = 95 个文件 |
| 合成目录总字节数 | 723,787 bytes |
| schema 依据 | 历史非官方 TS 包快照压缩包 `dao-rust-handoff-2026-12-19.zip`（解压只读参考，未修改） |
| 平台与实测 | Linux x86_64 实测两次运行一致；Windows 未实测（显式标注、不阻塞） |
| 数据声明 | 全部为合成夹具；无真实旧数据、个人数据、密钥或未脱敏日志 |
| 依赖声明 | 不依赖分页缺陷裁定、不依赖 `reject`/`rebuildVectorIndex` 补测裁定、不依赖 DSH 基线与真实旧数据 |

## 1. 结论与覆盖范围

- 已覆盖任务要求的全部类别：**v9–v12 账本六表**（roots / revisions / ingest / erasure_rules / facet_schemas / aliases，含版本差异）、**erasure**、**outbox**、**别名向量**、**冷索引三表**（documents / reviews / state，实际 SQLite 文件）、**工作记忆与 summaries**、**向量 / 别名向量**、**P2 快照**、**agent-state**、**forgetting proposals**，并补充输入中列出的 **usage-counter**。
- 每个类别均含**正常样例**与**边界样例**：边界覆盖 schema 上下限、可选字段缺省、状态机全枚举、空集合、旧格式兼容、多语言/全角归一化等。
- 损坏样例覆盖四类损坏：**截断**（文件级/行值级）、**版本错误**（domain/文档/快照/文件版本）、**非法 JSON**、**越界字段**；每项在 §6 逐条写明预期错误码或拒绝行为与预期读取结果（成功 / 拒绝 / 可重建 / 不可读）。
- 确定性已实测：同一固定种子连续两次生成，文件集合相同（95 个），`manifests/sha256-run1.txt` 与 `manifests/sha256-run2.txt` 字节一致，`diff` 退出码 0。

## 2. 目录结构、放置路径与文件清单

仓库放置路径（相对仓库根）：

```
fixtures/rust-rewrite-synthetic/
├── generate.py                         # 确定性生成脚本（仅标准库）
├── synthetic/                          # 合成夹具根（可整体作为只读夹具根）
│   ├── .synthetic-fixtures.json        # 合成目录标记（防误覆盖真实夹具）
│   ├── index.json                      # 机读夹具索引（含每条 sha256/bytes/预期结果）
│   ├── ledger/                         # v9–v12 natural/boundary 逻辑六表账本
│   ├── erasure/                        # erasure 场景
│   ├── outbox/                         # outbox 状态机场景
│   ├── cold/                           # cold-natural.sqlite / cold-boundary.sqlite
│   ├── working-memory/                 # natural|boundary/{documents,summaries}/<sha256>.json
│   ├── vector-index/                   # v2 natural/boundary + legacy v1
│   ├── alias-vector/                   # v1 natural/boundary
│   ├── usage-counter/                  # natural/boundary
│   ├── p2/                             # natural / boundary-empty / boundary-minimal
│   ├── agent-state/                    # natural / boundary
│   ├── forgetting-proposals/           # natural / boundary
│   └── corrupted/                      # 各类别损坏样例（按类别子目录）
└── manifests/
    ├── sha256-run1.txt                 # 第 1 次生成后 95 个文件的 SHA-256 清单
    ├── sha256-run2.txt                 # 第 2 次生成后 95 个文件的 SHA-256 清单
    └── verification-log.txt            # 两次校验命令与原始输出记录
docs/deliveries/T-B02/fixtures-manifest.md  # 本文档
```

真实夹具预留路径（本任务不创建、不写入）：

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```
fixtures/rust-rewrite-real/             # 真实旧数据夹具专用目录，自带 index.json 与 manifest.sha256
```

### 2.1 关键文件 SHA-256（本次交付）

| 文件 | SHA-256 |
|---|---|
| `fixtures/rust-rewrite-synthetic/generate.py` | `355942e035759d51cb3d340f9ad5462871d6af39d488fcb85f984769359d9031` |
| `fixtures/rust-rewrite-synthetic/synthetic/index.json` | `3d704eb8eda551b74e70a6c1692d10e8c861c2945cc0c402ba0177e7f9e32c81` 【外部历史】 |
| `fixtures/rust-rewrite-synthetic/manifests/sha256-run1.txt` | `007b3d2f0195a5450ed77d69c8186d8aa7659c17a7eb344292bb279e836b9b14` 【外部历史】 |
| `fixtures/rust-rewrite-synthetic/manifests/sha256-run2.txt` | `007b3d2f0195a5450ed77d69c8186d8aa7659c17a7eb344292bb279e836b9b14` 【外部历史】 |
| `fixtures/rust-rewrite-synthetic/manifests/verification-log.txt` | `f2f147f9780fac504d31abc00f71b4ed34db78cc8c85118639652c54db0b1b35` 【外部历史】 |
| `synthetic/ledger/ledger-v12-natural.json` | `ea214581c6697abfe418448c81d1b8c35459e78f76cf666442e860ee55d29bf9` |
| `synthetic/cold/cold-natural.sqlite` | `d4200b7232dd842b9e29ec95a172a934a4381969bb81bc9c006cf5d66bf8ad1e` |
| `synthetic/p2/p2-natural.json` | `f47eab903e5c3aae2a17eca768c76d627f398a84d3dcfaf0aaa2a12645c51636` |
| `synthetic/corrupted/ledger/version-8.json` | `a6a8a60265188cd62eaf3f4fe48cc53e6981a4bb3846cea6241cb2306cdab1bf` |

## 3. 生成、复现与确定性校验（两次命令与输出）

### 3.1 复现命令

```bash
cd fixtures/rust-rewrite-synthetic
python3 generate.py --out synthetic --manifest manifests/sha256-run1.txt
python3 generate.py --out synthetic --manifest manifests/sha256-run2.txt
diff -u manifests/sha256-run1.txt manifests/sha256-run2.txt
```

### 3.2 两次实际执行输出（已保存在 `manifests/verification-log.txt`）

第 1 次：

```text
generated 95 files in <历史工作区>/fixtures/rust-rewrite-synthetic/synthetic
wrote manifest <历史工作区>/fixtures/rust-rewrite-synthetic/manifests/sha256-run1.txt (95 entries)
```

第 2 次（重新生成，脚本先写临时目录再替换自身合成目录）：

```text
generated 95 files in <历史工作区>/fixtures/rust-rewrite-synthetic/synthetic
wrote manifest <历史工作区>/fixtures/rust-rewrite-synthetic/manifests/sha256-run2.txt (95 entries)
```

校验命令与输出：

```text
$ diff -u manifests/sha256-run1.txt manifests/sha256-run2.txt
(无输出，exit 0)

$ sha256sum manifests/sha256-run1.txt manifests/sha256-run2.txt generate.py
007b3d2f0195a5450ed77d69c8186d8aa7659c17a7eb344292bb279e836b9b14  manifests/sha256-run1.txt
007b3d2f0195a5450ed77d69c8186d8aa7659c17a7eb344292bb279e836b9b14  manifests/sha256-run2.txt
355942e035759d51cb3d340f9ad5462871d6af39d488fcb85f984769359d9031  generate.py

$ cd synthetic && sha256sum -c ../manifests/sha256-run1.txt
# 95 行全部为 ': OK'，exit 0，无失败项
```

### 3.3 确定性机制

- 随机数仅用于生成合成向量，固定 `random.Random(20261219)`；所有时间戳/标识均为固定常量，不读取系统时间、主机名、PID、环境变量或网络。
- 输出先写入同父目录临时目录，完成后整体替换；临时路径不进入夹具内容（SQLite 文件也不记录路径）。
- 冷索引 SQLite 文件由 Python 标准库 `sqlite3` 按固定建表与插入顺序生成；实测两次文件字节一致。
- 生成脚本拒绝 `--seed` 不等于 `20261219` 的调用；拒绝向路径含 `rust-rewrite-real` 的目录写入；拒绝替换无 `.synthetic-fixtures.json` 标记的非空目录。

## 4. 格式约定、来源 schema 与版本差异

### 4.1 格式约定

| 类别 | 落盘格式 | 说明 |
|---|---|---|
| ledger / erasure / outbox | `logical-tables-v1` JSON 包装（`domain`/`domainVersion`/`tables` 或 `table`/`records`） | 历史非官方 TS 包快照未包含外部 `@deepseek-ai/dsh-storage-domain` 源码，无法伪造其物理 `per-record` JSON 分片布局；因此给出**按契约键映射的逻辑表转储**。表键严格按 `memory-store.ts` 的 `keySegment`/`rootKey`/`revisionKey`/`erasureKey`/`facetSchemaKey`/`aliasKey` 和 `operationIdFor` 计算，可直接插入适配层。 |
| cold | 真实 SQLite 3 文件 | 三表 `documents(key,value)`、`reviews(key,value)`、`state(key,value)`，value 为 JSON 文本，与 `sqlite-store.ts` 的 `SCHEMA` 一致。 |
| working-memory / summaries / p2 / agent-state / forgetting-proposals | 与源码 `write*` 一致的直接 JSON 文件（2 空格缩进 + 换行） | 可直接作为对应 loader 的输入文件。 |
| vector-index / alias-vector / usage-counter | 与 `JSON.stringify` 一致的紧凑 JSON 文件 | 可直接作为对应 index/counter 构造函数的路径输入。 |
| 工作记忆文件命名 | `<sha256(sessionId) hex>.json`（`workingMemoryId` 去掉 `wm-` 前缀） | documents 位于 `<dir>/<hex>.json`，summaries 位于 `<dir>/summaries/<hex>.json`；sessionId 为 `session-synth-alpha` / `session-synth-beta` / `session-synth-gamma`。 |

### 4.2 来源 schema 文件与行号总表

| 历史非官方 TS 包快照 schema 文件 | 关键行号 | 覆盖内容 |
|---|---|---|
| `packages/experimental/dao-memory-store/src/contracts.ts` | 40-44 scope；61-137 枚举/值/knower/confidence/derivation；177-187 root；207-278 revision；283-335 ingest；338-344 erasure；349-401 alias/facet；406-424 错误码 | 六表记录契约与全部枚举/长度/时间边界 |
| `packages/experimental/dao-memory-store/src/domain.ts` | 22-48 版本历史注释；49-62 `daoMemoryDomainSpec`（version 12, compatibleVersions [11,10,9], 六表） | v9–v12 语义与版本差异 |
| `packages/experimental/dao-memory-store/src/memory-store.ts` | 141-144 operationIdFor；155-221 键编码；340-347 readNow；413-435 readObject；570-614 scanRevisions；681-731 commit；764-1026 outbox；981-1026 erasure/reconcile；1193-1245 purge | 键规则、读取/擦除/outbox/reconcile 行为与错误码 |
| `packages/experimental/dao-memory-store/src/governance.ts` | 14-36 violationCode；89-131 按 kind 的写治理；161-197 写检查 | 越界/违规拒绝码与约束 |
| `packages/experimental/dao-memory-store/src/alias.ts` | 9-20 NFKC/小写/空白归一化与 BCP-47 子集 | 别名 normalized 与语言边界 |
| `packages/experimental/dao-memory-cold/src/contracts.ts` | 28-89 coldDocument；92-191 parseColdDocument；194-233 review/state | 冷文档/评审/水位契约 |
| `packages/experimental/dao-memory-cold/src/sqlite-store.ts` | 28-33 三表 SCHEMA；113-162 decode/decodeDocument；203-353 open/读写面 | 冷库三表格式、损坏/截断解码行为 |
| `packages/experimental/dao-memory-cold/src/errors.ts` | 10-15 ColdErrorCode | `MEMORY_COLD_*` 错误码 |
| `packages/experimental/dao-memory-cold/src/service.ts` | 230-240 indexFailure；315-355 open；346-355 错误映射 | 打开/对账失败码映射 |
| `packages/experimental/dao-memory/src/working-memory.ts` | 18-19 version；34-161 文档结构；278-300 路径；339-375 parse；593-667 observe；949-1031 sweep | 工作记忆读取/隔离重建/清理 |
| `packages/experimental/dao-memory/src/working-memory-consolidation.ts` | 63-86 Summary；156-193 build；447-453 writeSummary | summaries 结构与路径 |
| `packages/experimental/dao-memory/src/vector-index.ts` | 18-38 文件 v2；61-73 cosine；93-200 load/search/legacy | 向量索引 v2 与 legacy v1 |
| `packages/experimental/dao-memory/src/vector-index-file.ts` | 17-23 read；49-96 VectorFileIndex；106-115 matchesVectorSpace | 容错读取与向量空间校验 |
| `packages/experimental/dao-memory/src/alias-vector-index.ts` | 22-40 文件 v1；66-154 load/get/put/remove | 别名向量索引 |
| `packages/experimental/dao-memory/src/usage-counter.ts` | 23-27 文件；44-148 load/save（107-129 容错读取） | usage-counter 文件与损坏容忍 |
| `packages/experimental/dao-memory/src/p2-runtime.ts` | 35-62 快照；102-142 文件/空状态；786-910 记录读取；918-949 readSnapshot | P2 快照结构与校验/版本拒绝 |
| `packages/experimental/dao-memory/src/p2-terminal.ts` | 16-34 context；161-174 semantic；477-568 2C 表；695-796 cognition/dream | P2 节点/2C/认知/梦结构 |
| `packages/experimental/dao-memory/src/forgetting-proposals.ts` | 15-20 记录；38-66 load/save | 遗忘提议 JSON 文件加载/拒绝 |
| `packages/experimental/dao-memory/src/admin.ts` | 628-649 ForgettingProposal；662-683 条目校验；1209-1244 加载集成 | 提议条目字段与无效条目跳过语义 |
| `packages/experimental/dao-substrate/src/state.ts` | 13-27 版本/空状态；128-170 解析；178-205 读写 | agent-state 结构与损坏拒绝 |
| `packages/experimental/dao-substrate/src/types.ts` | 251-277 AgentState | agent-state 字段 |

### 4.3 v9–v12 账本版本差异覆盖

| domain 版本 | 兼容读取 | 版本新增/差异 | 夹具体现 |
|---|---|---|---|
| v9 | 当前 v12 通过 `compatibleVersions: [11,10,9]` 读取 | revision 增加可选 `evidenceSnapshot` 与 `tags`；无别名表；根状态无 `review`；无 `objectType` | `ledger-v9-natural/boundary.json`：保存 evidenceSnapshot/tags、aliases 表为空、不含 review/objectType |
| v10 | 同上 | 新增 `aliases` 表（主体/facet 的多语言称呼与生命周期）；既有表保持 v9 记录 | `ledger-v10-natural/boundary.json`：别名 active/candidate/retired、空 facetKey、NFKC 全角归一化、max 长度；仍无 review/objectType |
| v11 | 同上 | 新增根状态 `review`（宿主裁决前不可召回/候选确认）；v10 构建拒绝该值 | `ledger-v11-natural/boundary.json`：含 `mem-desk-review` / `mem-boundary-review` review 根；无 objectType |
| v12 | 当前版本；v9–v11 介质不重写读取 | revision/candidate 可选 `objectType`；facet schema 可见性投影（defaultVisible/visibilityLayer/sensitivity）；缺省保持默认可见 | `ledger-v12-natural/boundary.json`：带/不带 objectType 记录并存、candidate objectType、facet schema 可见性边界 |

## 5. 正常与边界夹具清单

说明：`来源 schema` 列给出历史非官方 TS 包快照内文件与行号；路径均相对于 `fixtures/rust-rewrite-synthetic/synthetic/`。每条的完整证书（sha256、bytes、场景与预期读取结果）也保存在 `synthetic/index.json`。 【外部历史】

### 5.1 账本（v9–v12，六表）

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `ledger/ledger-v10-boundary.json` | boundary | 成功 | dao-memory-store/src/contracts.ts:40-44(scope),61-137(enums/value/knower/confidence/derivation),177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-389(alias),392-401(facet); domain.ts:22-62(version v9-v12); memory-store.ts:141-221(keys) | domain v10；Boundary six-table ledger. v10: alias table added; existing tables keep v9 records; no review status; no objectType; max tags=8/32 chars, text=4096, empty/256-char erasure reason, 8 staged candidates, 4 aliases, retired alias, superseded/retracted/deleted/expired roots, stance/episodeRef/procedureRef; alias boundaries present. | 成功加载并读取：所有边界值都满足 schema 上限；validTo=10 与 expiresAt=60 的 revision 在固定当前时间不可见（queryHot/readObject 过滤）；deleted/retracted/superseded 根不进入 active 列表；v10+ 别名按 active/candidate/retired 生命周期过滤，retired 不参与匹配。 |
| `ledger/ledger-v10-natural.json` | normal | 成功 | dao-memory-store/src/contracts.ts:40-44(scope),61-137(enums/value/knower/confidence/derivation),177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-389(alias),392-401(facet); domain.ts:22-62(version v9-v12); memory-store.ts:141-221(keys) | domain v10；Normal six-table ledger. v10: alias table added; existing tables keep v9 records; no review status; no objectType | 成功加载并读取：domain 版本 10 在 compatibleVersions 范围内；六表均按 schema 校验通过；read/readHistory/readObject/queryHot/scanRevisions/listReview(若 v11+)/listAliases(若 v10+) 可用；v9+ evidenceSnapshot/tags 原样保留；未重写旧记录。 |
| `ledger/ledger-v11-boundary.json` | boundary | 成功 | dao-memory-store/src/contracts.ts:40-44(scope),61-137(enums/value/knower/confidence/derivation),177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-389(alias),392-401(facet); domain.ts:22-62(version v9-v12); memory-store.ts:141-221(keys) | domain v11；Boundary six-table ledger. v11: review root status added; v10 media still readable; no objectType; max tags=8/32 chars, text=4096, empty/256-char erasure reason, 8 staged candidates, 4 aliases, retired alias, superseded/retracted/deleted/expired roots, stance/episodeRef/procedureRef; alias boundaries present. | 成功加载并读取：所有边界值都满足 schema 上限；validTo=10 与 expiresAt=60 的 revision 在固定当前时间不可见（queryHot/readObject 过滤）；deleted/retracted/superseded 根不进入 active 列表；v10+ 别名按 active/candidate/retired 生命周期过滤，retired 不参与匹配。 |
| `ledger/ledger-v11-natural.json` | normal | 成功 | dao-memory-store/src/contracts.ts:40-44(scope),61-137(enums/value/knower/confidence/derivation),177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-389(alias),392-401(facet); domain.ts:22-62(version v9-v12); memory-store.ts:141-221(keys) | domain v11；Normal six-table ledger. v11: review root status added; v10 media still readable; no objectType | 成功加载并读取：domain 版本 11 在 compatibleVersions 范围内；六表均按 schema 校验通过；read/readHistory/readObject/queryHot/scanRevisions/listReview(若 v11+)/listAliases(若 v10+) 可用；v9+ evidenceSnapshot/tags 原样保留；未重写旧记录。 |
| `ledger/ledger-v12-boundary.json` | boundary | 成功 | dao-memory-store/src/contracts.ts:40-44(scope),61-137(enums/value/knower/confidence/derivation),177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-389(alias),392-401(facet); domain.ts:22-62(version v9-v12); memory-store.ts:141-221(keys) | domain v12；Boundary six-table ledger. v12: optional objectType on revisions/candidates + facet-schema visibility projection; v9-v11 readable; max tags=8/32 chars, text=4096, empty/256-char erasure reason, 8 staged candidates, 4 aliases, retired alias, superseded/retracted/deleted/expired roots, stance/episodeRef/procedureRef; alias boundaries present. | 成功加载并读取：所有边界值都满足 schema 上限；validTo=10 与 expiresAt=60 的 revision 在固定当前时间不可见（queryHot/readObject 过滤）；deleted/retracted/superseded 根不进入 active 列表；v10+ 别名按 active/candidate/retired 生命周期过滤，retired 不参与匹配。 v12 中无 objectType 的 legacy 记录保持默认可见。 |
| `ledger/ledger-v12-natural.json` | normal | 成功 | dao-memory-store/src/contracts.ts:40-44(scope),61-137(enums/value/knower/confidence/derivation),177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-389(alias),392-401(facet); domain.ts:22-62(version v9-v12); memory-store.ts:141-221(keys) | domain v12；Normal six-table ledger. v12: optional objectType on revisions/candidates + facet-schema visibility projection; v9-v11 readable | 成功加载并读取：domain 版本 12 在 compatibleVersions 范围内；六表均按 schema 校验通过；read/readHistory/readObject/queryHot/scanRevisions/listReview(若 v11+)/listAliases(若 v10+) 可用；v9+ evidenceSnapshot/tags 原样保留；未重写旧记录。 |
| `ledger/ledger-v9-boundary.json` | boundary | 成功 | dao-memory-store/src/contracts.ts:40-44(scope),61-137(enums/value/knower/confidence/derivation),177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-389(alias),392-401(facet); domain.ts:22-62(version v9-v12); memory-store.ts:141-221(keys) | domain v9；Boundary six-table ledger. v9: evidenceSnapshot + tags on revisions; no alias table; no review status; no objectType; max tags=8/32 chars, text=4096, empty/256-char erasure reason, 8 staged candidates, 4 aliases, retired alias, superseded/retracted/deleted/expired roots, stance/episodeRef/procedureRef; aliases table empty. | 成功加载并读取：所有边界值都满足 schema 上限；validTo=10 与 expiresAt=60 的 revision 在固定当前时间不可见（queryHot/readObject 过滤）；deleted/retracted/superseded 根不进入 active 列表；v9 无 aliases 记录，读取为空。 |
| `ledger/ledger-v9-natural.json` | normal | 成功 | dao-memory-store/src/contracts.ts:40-44(scope),61-137(enums/value/knower/confidence/derivation),177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-389(alias),392-401(facet); domain.ts:22-62(version v9-v12); memory-store.ts:141-221(keys) | domain v9；Normal six-table ledger. v9: evidenceSnapshot + tags on revisions; no alias table; no review status; no objectType | 成功加载并读取：domain 版本 9 在 compatibleVersions 范围内；六表均按 schema 校验通过；read/readHistory/readObject/queryHot/scanRevisions/listReview(若 v11+)/listAliases(若 v10+) 可用；v9+ evidenceSnapshot/tags 原样保留；未重写旧记录。 |

### 5.2 擦除规则（erasure）

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `erasure/erasure-boundary.json` | boundary | 成功 | dao-memory-store/src/contracts.ts:338-344(erasureRuleSchema); memory-store.ts:190-192(erasureKey),304-307(erased),325-328(checkSourceErasure),981-995(applyErasure),1193-1245(purgeCommitted) | domain v12；Empty/256-char reason, createdAt=0, scope rule keyed by scopeSegment. | 成功加载；scope 规则使该 scope 所有 read 返回 {ok:false, code:'MEMORY_NOT_FOUND'}；checkErasure/checkSourceErasure 均命中 scope 规则；purgeCommitted 仍可清除正文。 |
| `erasure/erasure-natural.json` | normal | 成功 | dao-memory-store/src/contracts.ts:338-344(erasureRuleSchema); memory-store.ts:190-192(erasureKey),304-307(erased),325-328(checkSourceErasure),981-995(applyErasure),1193-1245(purgeCommitted) | domain v12；Normal memory/sourceFingerprint erasure rules; no scope-wide erasure. | 成功加载；checkErasure(scope,'mem-hidden-synth') 返回 memory 规则；read(scope,'mem-hidden-synth') 返回 {ok:false, code:'MEMORY_NOT_FOUND'}；checkSourceErasure 命中 sourceFingerprint 规则；其他 memory 仍可读。 |

### 5.3 入站 outbox（ingest 表）

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `outbox/outbox-boundary.json` | boundary | 成功 | dao-memory-store/src/contracts.ts:283-335(ingestStatus/ingestCandidateSchema/ingestRecordSchema); memory-store.ts:764-1026(enqueue/lease/extract/stage/settle/complete/recordDedupe/fail/reconcile) | domain v12；All remaining outbox states, expired lease, max candidate/candidates/aliases/error bounds, dedupe trace, source-only record. | 成功加载；listDedupe 命中带 dedupe 的记录；lease(0,..) 回收过期 leased 记录；fail 依据 attempt/maxAttempts 决定 retry_wait 或 dead_lettered。 |
| `outbox/outbox-natural.json` | normal | 成功 | dao-memory-store/src/contracts.ts:283-335(ingestStatus/ingestCandidateSchema/ingestRecordSchema); memory-store.ts:764-1026(enqueue/lease/extract/stage/settle/complete/recordDedupe/fail/reconcile) | domain v12；Normal pending/leased/extracted/committed outbox rows. | 成功加载；listIngest 按 tenantId+sourceRef 前缀返回；lease 命中 pending 且 attempt+1；extracted/committed 记录按契约被 reconcile/complete 识别。 |

### 5.4 冷索引三表（documents/reviews/state）

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `cold/cold-boundary.sqlite` | boundary | 成功 | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | 3 tables (no format version field)；Boundary cold SQLite: minimal memory doc (required fields only), empty text, generation/recordedAt=0, 512-char text, rootStatus=review, state without lastRevisionId, failed review with 512-char error, score=0/-1. | 成功打开：3 条文档全部通过契约（空 text、generation=0、recordedAt=0 合法）；state 无 lastRevisionId 时按旧版整毫秒游标读取（lastRecordedAt=0）；reviews 返回 done/failed 边界记录，error 512 符合上限；rootStatus=review 文档在默认 statuses 过滤下不返回。 |
| `cold/cold-natural.sqlite` | normal | 成功 | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | 3 tables (no format version field)；Normal cold SQLite: 1 memory doc + 1 session doc; pending/claimed review rows; singleton watermark with composite cursor. | 成功打开：documents 加载并进入 BM25 索引（docCount=2），state.generation=3，watermark=(BASE-400, rev-desk-color-1)；reviews.get/entries 分别返回 pending/claimed 记录且校验通过；search 仅返回同 scope 文档；Session 文档 contentHash 为合成摘要，无 sessionQuery 时命中 evidence=unavailable，宿主提供对应事件并按 canonical JSON 重算一致时才是 verified。 |

### 5.5 工作记忆与 summaries

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `working-memory/boundary/documents/0afeb0ff1a0503fa28d003c4fdfdf3ae8a292734dd8619076df02756501a4e93.json` | boundary | 成功 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | WM document v1；Boundary suspended document: truncated entry, source kind tool/authority observed, empty focus, timeline without activeTreeId, evictedEntries=3. | 成功读取：timeline 无 activeTreeId 且空树合法；focus=[] 合法；sweep 只清 expires 超期的 suspended/consolidated 文档，不删 unreadable。 |
| `working-memory/boundary/documents/681f5938324d9df7b37c37b25a34a7d972486469a15664dffad21fd0a9ebb1eb.json` | boundary | 成功 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | WM document v1；Boundary consolidated document: empty entries, lastProcessedSeq=-1, revision=0, minimal budget=1, no timeline/focus. | 成功读取：最小合法文档；observe 会把 consolidated 文档重新激活为 active 并 revision+1；sweep 在 retentionMs>0 且超期时可删除该 consolidated 文档及其 Summary。 |
| `working-memory/boundary/summaries/681f5938324d9df7b37c37b25a34a7d972486469a15664dffad21fd0a9ebb1eb.json` | boundary | 成功 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | Summary v1；Boundary Summary without optional timeline; all arrays empty; sourceRevision=0; createdAt=BASE. | 成功读取：Summary 元数据满足 sessionId 字符串与 createdAt 非负整数；sweep 在超期且对应文档不存在时将其作为 orphan Summary 删除；否则保留。 |
| `working-memory/natural/documents/25f6a20c8e218f29760e2b398e350334e7765bcaeb7dedd85d43f973596754ac.json` | normal | 成功 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | WM document v1；Active Session document with user/assistant entries, Timeline tree/report, 2C focus slices, evictedEntries=1. | 成功读取：parseWorkingMemoryDocument 通过；wmId=wm-<sha256(session)>；renderWorkingMemory 渲染 Timeline/结论/Focus 且受字节预算限制；文件路径与 workingMemoryFilePath 一致。 |
| `working-memory/natural/summaries/25f6a20c8e218f29760e2b398e350334e7765bcaeb7dedd85d43f973596754ac.json` | normal | 成功 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | Summary v1；Consolidated Session Summary for session-synth-alpha with Timeline, bounded arrays and focus subjects. | 成功读取：summaryId=summary-<sha256(session)>，路径位于 summaries/；readSummaryMetadata 读取 sessionId/createdAt 成功，清理时能匹配所属 Session；重复 consolidate 按 alreadyConsolidated 幂等语义处理。 |

### 5.6 向量索引

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `vector-index/vector-index-boundary.json` | boundary | 成功 | dao-memory/src/vector-index.ts:18-38(file v2),93-200(load/search),61-73(cosine); vector-index-file.ts:17-23(read),30-33(record),49-96(VectorFileIndex),106-115(matchesVectorSpace) | file v2；dimensions=null (no declared length); vectors of different non-empty lengths accepted. | 成功加载：使用未声明维度的 VectorIndex(path, model) 时 size=2，两条均保留；若实例声明了维度（如 4），header declared(null)!=4 则整份文件被忽略、size=0；search 仍只匹配与 query 等长的向量。 |
| `vector-index/vector-index-legacy-v1.json` | boundary | 成功 | dao-memory/src/vector-index.ts:18-38(file v2),93-200(load/search),61-73(cosine); vector-index-file.ts:17-23(read),30-33(record),49-96(VectorFileIndex),106-115(matchesVectorSpace) | file v1 (legacy)；Pre-header v1 entries with per-entry model/dimensions; only same space kept. | 成功加载（兼容读取）：匹配实例 model+dimensions 的条目保留（本文件 1 条），其他模型或维度条目丢弃；下次写入时升级保存为 version 2 格式。 |
| `vector-index/vector-index-natural.json` | normal | 成功 | dao-memory/src/vector-index.ts:18-38(file v2),93-200(load/search),61-73(cosine); vector-index-file.ts:17-23(read),30-33(record),49-96(VectorFileIndex),106-115(matchesVectorSpace) | file v2；Current v2 vector file in matching model+dimensions space. | 成功加载：size=3；get(scope,'rev-desk-color-1') 返回对应 4 维向量；search(scope, query, limit) 按余弦相似度降序返回同 scope 命中。 |

### 5.7 别名向量索引

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `alias-vector/alias-vector-boundary.json` | boundary | 成功 | dao-memory/src/alias-vector-index.ts:22-40(file v1),66-154(load/get/put/remove); vector-index-file.ts:106-115(matchesVectorSpace) | file v1；dimensions=null; mixed non-empty vector lengths; empty aliasText string is accepted by loader string check. | 成功加载：使用未声明维度的实例时 size=3，向量长度可为 1/3/2；若实例声明维度，header null 不匹配则整份忽略、size=0；空 aliasText 条目按 loader 规则仅要求 string，保留但不参与正常别名匹配。 |
| `alias-vector/alias-vector-natural.json` | normal | 成功 | dao-memory/src/alias-vector-index.ts:22-40(file v1),66-154(load/get/put/remove); vector-index-file.ts:106-115(matchesVectorSpace) | file v1；Current v1 alias vector cache in one scope partition. | 成功加载：size=3；get(scope,'颜色')/get(scope,'colour') 返回 4 维向量；remove 后 size 减少并重写文件；put 超过 capacity 时先淘汰最旧条目。 |

### 5.8 使用计数（usage-counter）

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `usage-counter/usage-counter-boundary.json` | boundary | 成功 | dao-memory/src/usage-counter.ts:23-27(UsageFile),44-148(load/save/get/bump; 107-129 tolerant load) | file v1；Two scope partitions with same subject/facet and minimum positive count 1. | 成功加载：size=2；两个 scope 各自读取独立计数，互不串扰。 |
| `usage-counter/usage-counter-natural.json` | normal | 成功 | dao-memory/src/usage-counter.ts:23-27(UsageFile),44-148(load/save/get/bump; 107-129 tolerant load) | file v1；Per-scope facet expansion counts used only as wake tie-break. | 成功加载：size=2；get(scope,'desk','color')=4，get(scope,'desk','weight')=2；其他 facet 返回 0。 |

### 5.9 P2 快照

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `p2/p2-boundary-empty.json` | boundary | 成功 | dao-memory/src/p2-runtime.ts:35-62(P2StateSnapshot/P2CognitionState),102-142(file store/empty),786-910(record readers),918-949(readSnapshot); p2-terminal.ts:16-34(context node),161-174(semantic node),477-568(2C tables),695-796(cognition/dream) | snapshot v1；Empty snapshot exactly matching createEmptyP2State(). | 成功读取：与 createEmptyP2State 等价的空状态；所有 status 计数为 0；空状态可安全持久化往返。 |
| `p2/p2-boundary-minimal.json` | boundary | 成功 | dao-memory/src/p2-runtime.ts:35-62(P2StateSnapshot/P2CognitionState),102-142(file store/empty),786-910(record readers),918-949(readSnapshot); p2-terminal.ts:16-34(context node),161-174(semantic node),477-568(2C tables),695-796(cognition/dream) | snapshot v1；Boundary minimal snapshot: optional fields omitted across measures/scoreHistory/distribution; empty arrays/strings; ungrounded node. | 成功读取：所有可选字段缺省均可归一化；未 grounded 节点保留但不可用于召回/展开；空 triggerTerms/evidence/children 合法；零值与 0 时间戳合法。 |
| `p2/p2-natural.json` | normal | 成功 | dao-memory/src/p2-runtime.ts:35-62(P2StateSnapshot/P2CognitionState),102-142(file store/empty),786-910(record readers),918-949(readSnapshot); p2-terminal.ts:16-34(context node),161-174(semantic node),477-568(2C tables),695-796(cognition/dream) | snapshot v1；Full P2 snapshot: grounded/unexpandable context tree nodes, preload+jit semantic tree, 2C measures/scoreHistory/distributions, cognition profiles/decisions/feedback/rate gates, dream proposals in pending_approval/approved/rejected. | 成功读取：readSnapshot 通过并归一化；status 计数与各数组长度一致；approved dream 可进入语义树/上下文，pending/rejected 不参与召回；scoreHistory 的 changeReason 仅四个治理枚举；2C key 使用 \u0000 复合键。 |

### 5.10 agent-state

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `agent-state/agent-state-boundary.json` | boundary | 成功 | dao-substrate/src/types.ts:251-277(AgentState); dao-substrate/src/state.ts:13-27(version/empty),128-170(parseOpenLoops/parseAgentState),178-205(readAgentState/writeAgentState) | dao-agent-state-v1；Empty AgentState exactly matching createEmptyAgentState(). | 成功读取：与 createEmptyAgentState() 等价；所有数组/对象为空仍合法；可原子写回。 |
| `agent-state/agent-state-natural.json` | normal | 成功 | dao-substrate/src/types.ts:251-277(AgentState); dao-substrate/src/state.ts:13-27(version/empty),128-170(parseOpenLoops/parseAgentState),178-205(readAgentState/writeAgentState) | dao-agent-state-v1；Full AgentState: identity facets, weighted values, uncertainty reasons, conflict/missing/manual open loops all nextActions, personality. | 成功读取：readAgentState 通过 parseAgentState/parseOpenLoops；openLoops id 符合 conflict:/missing: JSON 编码格式；updateAgentState 可折叠 Frame 并按 maxOpenLoops 保留最新条目。 |

### 5.11 遗忘提议（forgetting proposals）

| 夹具文件 | 类型 | 结果分类 | 来源 schema（文件:行号） | 覆盖版本与场景 | 预期读取结果 |
|---|---|---|---|---|---|
| `forgetting-proposals/forgetting-proposals-boundary.json` | boundary | 成功 | dao-memory/src/forgetting-proposals.ts:15-20(PersistedForgettingProposal),38-66(load/save); dao-memory/src/admin.ts:628-649(ForgettingProposal),662-683(parsePersistedForgettingProposal),1209-1244(load integration),1215-1229(MAX_FORGETTING_PROPOSALS=200) | file v1；Empty proposal queue (valid boundary). | 成功加载：load 返回空数组；listForgettingProposals 返回空；无同意闸门待处理项。 |
| `forgetting-proposals/forgetting-proposals-natural.json` | normal | 成功 | dao-memory/src/forgetting-proposals.ts:15-20(PersistedForgettingProposal),38-66(load/save); dao-memory/src/admin.ts:628-649(ForgettingProposal),662-683(parsePersistedForgettingProposal),1209-1244(load integration),1215-1229(MAX_FORGETTING_PROPOSALS=200) | file v1；Normal proposal queue covering observation/identity/relationship/preference and compress/ask-consent; requiresConsent matches ask-consent. | 成功加载：load 返回 4 条；parsePersistedForgettingProposal 全部接受；identity/relationship 的 ask-consent 提案 requiresConsent=true，确认时必须显式 consent；文件只存元数据，不含正文。 |

## 6. 损坏样例清单（逐项错误码/拒绝行为与预期读取结果）

分类口径：
- **成功（容忍为空/部分接受）**：读取不抛错，损坏部分按契约忽略或降级为空；
- **可重建**：读取拒绝或隔离后，可按契约从权威账本/Session 日志重建；
- **拒绝**：读取/打开硬失败并给出结构化错误码或明确异常消息；
- **不可读**：该媒体整体无法按当前契约打开/读取。

### 6.1 账本（v9–v12，六表） 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/ledger/dangling-head.json` | domain v12；Schema-valid root whose headRevisionId (rev-missing) does not exist in revisions table. | 拒绝（单条读取）；其余可读 | dao-memory-store/src/contracts.ts:177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-401(alias/facet); domain.ts:22-62(version/compatibleVersions); memory-store.ts:340-347(readNow),681-731(commit),981-995(erasure),1193-1245(purge) | MEMORY_STORE_QUARANTINED（memory-store.ts readNow 检测 head revision 缺失） | 打开成功（schema 合法）；read(scope,'mem-dangling') 返回 {ok:false, code:'MEMORY_STORE_QUARANTINED'}；listActive 跳过该 root；其余正常记录仍可读（隔离而非清空全库）。 |
| `corrupted/ledger/invalid-json.json` | domain v12；Syntactically invalid JSON token (missing value) in ledger media. | 不可读 | dao-memory-store/src/contracts.ts:177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-401(alias/facet); domain.ts:22-62(version/compatibleVersions); memory-store.ts:340-347(readNow),681-731(commit),981-995(erasure),1193-1245(purge) | JSON 语法错误（storage-domain 打开拒绝；非 MemoryErrorCode） | 拒绝：JSON 解析失败，domain 打开硬失败，六表不可读。 |
| `corrupted/ledger/out-of-range-erasure-alias-facet.json` | domain v12；Schema out-of-range values in erasure_rules/aliases/facet_schemas: targetType session, reason 257, createdAt -1; alias empty text/invalid lang/unknown kind+status/empty sourceRef+reason/negative time/normalized mismatch; facet sensitivity secret, visibilityLayer public, defaultVisible string, version 0, unit 65. | 不可读 | dao-memory-store/src/contracts.ts:177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-401(alias/facet); domain.ts:22-62(version/compatibleVersions); memory-store.ts:340-347(readNow),681-731(commit),981-995(erasure),1193-1245(purge) | zod/schema 校验失败（storage-domain 打开拒绝；非 MemoryErrorCode） | 拒绝：任一条记录违反 schema 即 domain 打开硬失败；不得部分修复或忽略。 |
| `corrupted/ledger/out-of-range-records.json` | domain v12；Schema out-of-range values in roots/revisions/ingest: generation 0, schemaVersion 0, status archived, observedAt -1, confidence 1.5, value.text 4097, tags 9, ingest status bogus, attempt -1, candidate.body 4097, aliases 5, lang 36, candidates 9, error 513, dedupe.at -1. | 不可读 | dao-memory-store/src/contracts.ts:177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-401(alias/facet); domain.ts:22-62(version/compatibleVersions); memory-store.ts:340-347(readNow),681-731(commit),981-995(erasure),1193-1245(purge) | zod/schema 校验失败（storage-domain 打开拒绝；非 MemoryErrorCode）；不得部分加载 | 拒绝：任一条记录不满足 zod 契约即导致 domain 打开硬失败（no backup-and-skip）；六表均不可读，不得跳过坏行。 |
| `corrupted/ledger/truncated.json` | domain v12；Truncated JSON media of a valid v12 ledger dump. | 不可读 | dao-memory-store/src/contracts.ts:177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-401(alias/facet); domain.ts:22-62(version/compatibleVersions); memory-store.ts:340-347(readNow),681-731(commit),981-995(erasure),1193-1245(purge) | JSON 语法错误（storage-domain 打开拒绝；非 MemoryErrorCode，且不得以备份跳过） | 拒绝：JSON 解析失败，domain 打开硬失败，六表均不可读；不返回空账本。 |
| `corrupted/ledger/version-13.json` | domain v13 (future, unsupported)；Media declares future domain version 13 not in current/compatible list. | 不可读 | dao-memory-store/src/contracts.ts:177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-401(alias/facet); domain.ts:22-62(version/compatibleVersions); memory-store.ts:340-347(readNow),681-731(commit),981-995(erasure),1193-1245(purge) | version-incompatible（storage-domain open 拒绝；非 MemoryErrorCode） | 拒绝：domain 打开因版本不兼容硬失败，不得降级按 v12 猜测读取。 |
| `corrupted/ledger/version-8.json` | domain v8 (unsupported)；Media declares domain version 8, outside current version 12 and compatibleVersions [11,10,9]. | 不可读 | dao-memory-store/src/contracts.ts:177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-401(alias/facet); domain.ts:22-62(version/compatibleVersions); memory-store.ts:340-347(readNow),681-731(commit),981-995(erasure),1193-1245(purge) | version-incompatible（storage-domain open 拒绝；MemoryErrorCode 枚举中无对应码，历史非官方 TS 包快照未含 storage-domain 源码，故按硬拒绝验收） | 拒绝：domain 打开因版本不兼容硬失败；不读取/不重写记录。 |

### 6.2 擦除规则（erasure） 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/erasure/invalid-json.json` | domain v12；Syntactically invalid JSON token. | 拒绝 | dao-memory-store/src/contracts.ts:338-344(erasureRuleSchema); memory-store.ts:190-192(erasureKey),304-307(erased),325-328(checkSourceErasure),981-995(applyErasure),1193-1245(purgeCommitted) | JSON 语法错误（storage-domain 打开时拒绝；非 MemoryErrorCode） | 拒绝：JSON 解析失败，domain 打开硬失败。 |
| `corrupted/erasure/out-of-range.json` | domain v12；Out-of-range fields: targetType 'session' outside enum, reason 257 > 256, createdAt -1 < 0. | 拒绝 | dao-memory-store/src/contracts.ts:338-344(erasureRuleSchema); memory-store.ts:190-192(erasureKey),304-307(erased),325-328(checkSourceErasure),981-995(applyErasure),1193-1245(purgeCommitted) | zod/schema 校验失败（storage-domain 打开拒绝；非 MemoryErrorCode）；不得静默跳过该规则 | 拒绝：记录不满足 erasureRuleSchema（枚举/长度/非负整数边界），domain 打开硬失败，整份介质不可用。 |
| `corrupted/erasure/truncated.json` | domain v12；Truncated JSON media of a valid erasure table dump. | 拒绝 | dao-memory-store/src/contracts.ts:338-344(erasureRuleSchema); memory-store.ts:190-192(erasureKey),304-307(erased),325-328(checkSourceErasure),981-995(applyErasure),1193-1245(purgeCommitted) | JSON 语法错误（whitespace/EOF；storage-domain 打开时拒绝，非 MemoryErrorCode，历史非官方 TS 包快照未含 storage-domain 错误码定义） | 拒绝：JSON 解析失败，domain 打开硬失败，不返回空表。 |

### 6.3 入站 outbox（ingest 表） 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/outbox/invalid-json.json` | domain v12；Syntactically invalid JSON token. | 拒绝 | dao-memory-store/src/contracts.ts:283-335(ingestStatus/ingestCandidateSchema/ingestRecordSchema); memory-store.ts:764-1026(enqueue/lease/extract/stage/settle/complete/recordDedupe/fail/reconcile) | JSON 语法错误（storage-domain 打开拒绝；非 MemoryErrorCode） | 拒绝：JSON 解析失败，domain 打开硬失败。 |
| `corrupted/outbox/out-of-range.json` | domain v12；Out-of-range fields: status 'bogus', attempt -1, candidate.body 4097, aliases 5, lang 36, candidates 9, error 513, dedupe.canonicalMemoryId '', dedupe.at -1. | 拒绝 | dao-memory-store/src/contracts.ts:283-335(ingestStatus/ingestCandidateSchema/ingestRecordSchema); memory-store.ts:764-1026(enqueue/lease/extract/stage/settle/complete/recordDedupe/fail/reconcile) | zod/schema 校验失败（storage-domain 打开拒绝；非 MemoryErrorCode）；不得部分读取或丢弃非法行 | 拒绝：记录不满足 ingestRecordSchema/ingestCandidateSchema，domain 打开硬失败，整份 outbox 不可读。 |
| `corrupted/outbox/truncated.json` | domain v12；Truncated JSON media of a valid outbox dump. | 拒绝 | dao-memory-store/src/contracts.ts:283-335(ingestStatus/ingestCandidateSchema/ingestRecordSchema); memory-store.ts:764-1026(enqueue/lease/extract/stage/settle/complete/recordDedupe/fail/reconcile) | JSON 语法错误（storage-domain 打开拒绝；非 MemoryErrorCode） | 拒绝：JSON 解析失败，domain 打开硬失败，不返回空 outbox。 |

### 6.4 冷索引三表（documents/reviews/state） 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/cold/invalid-json-documents.sqlite` | 3 tables (no format version field)；documents row holds unparsable JSON text. | 拒绝（可重建） | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | MEMORY_COLD_INDEX_CORRUPT：cold documents record 'mem:rev-bad-json' holds unparsable JSON（service indexFailure 原样透传） | 拒绝：decoded at open → MEMORY_COLD_INDEX_CORRUPT（打开/搜索硬失败，不返回空索引）；文档行按其逻辑键诊断；可由账本重建。 |
| `corrupted/cold/invalid-json-reviews.sqlite` | 3 tables (no format version field)；reviews row holds unparsable JSON text; documents/state valid. | 拒绝（仅队列读取；可重建） | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | MEMORY_COLD_INDEX_CORRUPT：cold reviews record 'review-bad-json' holds unparsable JSON（get/entries 及队列操作抛出） | 打开成功（open 不读 reviews）；读取该行 reviews.get/entries 抛 MEMORY_COLD_INDEX_CORRUPT；队列操作 completeReview/failReview 对损坏队列报同一错误码，不静默丢队列。 |
| `corrupted/cold/invalid-json-state.sqlite` | 3 tables (no format version field)；state singleton value holds unparsable JSON text. | 拒绝（可重建） | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | MEMORY_COLD_INDEX_CORRUPT：cold state record 'singleton' holds unparsable JSON | 拒绝：open 读取 state（loadColdIndex）时抛 MEMORY_COLD_INDEX_CORRUPT；服务搜索硬失败，不返回空结果。 |
| `corrupted/cold/out-of-range-documents.sqlite` | 3 tables (no format version field)；documents row violates field types/bounds: text number, termsVersion 0, generation -1, recordedAt 1.5, rootStatus archived, seq -1. | 拒绝（可重建） | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | MEMORY_COLD_INDEX_CORRUPT：cold documents record 'mem:rev-bad-range' violates its contract（TypeError: text must be a string / termsVersion positive integer / …） | 拒绝：parseColdDocument 抛 TypeError → 包装为 MEMORY_COLD_INDEX_CORRUPT；open/搜索硬失败，不静默跳过。 |
| `corrupted/cold/out-of-range-reviews.sqlite` | 3 tables (no format version field)；reviews row violates coldReviewSchema: score string, state 'paused', createdAt -1, attempt -2, error 513. | 拒绝（仅队列读取；可重建） | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | MEMORY_COLD_INDEX_CORRUPT：cold reviews record 'review-bad-range' violates its contract | 打开成功；reviews.get/entries 该行抛 MEMORY_COLD_INDEX_CORRUPT（zod 校验失败），不静默跳过该评审。 |
| `corrupted/cold/out-of-range-state.sqlite` | 3 tables (no format version field)；state row violates coldStateSchema: id != 'singleton', lastRecordedAt -1, generation string, builtAt 1.5, docCount -1. | 拒绝（可重建） | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | MEMORY_COLD_INDEX_CORRUPT：cold state record 'singleton' violates its contract | 拒绝：open 读取 state 时解码失败 → MEMORY_COLD_INDEX_CORRUPT；服务不返回空结果/不静默重置水位。 |
| `corrupted/cold/truncated-file.sqlite` | SQLite file；SQLite file truncated to 50% (header retained, pages incomplete). | 拒绝（可重建） | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | service: MEMORY_COLD_INDEX_STALE（indexFailure 映射驱动错误）；直接 store 打开/查询抛 SQLite malformed 错误（ERR_SQLITE_ERROR） | 拒绝：SQLite 驱动报 malformed database；service 打开/搜索返回 MEMORY_COLD_INDEX_STALE（非空结果）。 |
| `corrupted/cold/truncated-json-document-row.sqlite` | 3 tables (no format version field)；documents row value is JSON text truncated mid-object. | 拒绝（可重建） | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | MEMORY_COLD_INDEX_CORRUPT：cold documents record 'mem:rev-truncated-json' holds unparsable JSON | 拒绝：decodeDocument 在 open 整表加载时抛 MEMORY_COLD_INDEX_CORRUPT；不返回部分索引，不静默缩水。 |
| `corrupted/cold/version-error.sqlite` | PRAGMA user_version=99 (not checked by cold store)；Cold SQLite with PRAGMA user_version=99 and otherwise valid rows. | 成功（版本标记未强制执行） | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | 无错误；user_version 未被代码检查 | 成功：冷索引契约没有版本字段，sqlite-store 不读取 user_version；三表仍按记录契约校验并通过，读取成功。（冷索引格式无兼容承诺：真实字段变化需删除文件由账本重建，而非依赖版本号。） |
| `corrupted/cold/zero-bytes.sqlite` | SQLite file；Zero-byte cold database file. | 可重建 | dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open) | 无抛出错误；空库被当作新库创建 schema，搜索触发账本对账重建 | 成功（空库重建）：SQLite 把 0 字节视为新库；open 创建三表，索引为空、generation=0；冷索引是账本投影，服务下次 search 触发 reconcile 从账本分页重建（可重建，不静默丢权威数据）。 |

### 6.5 工作记忆与 summaries 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/working-memory/invalid-json.json` | WM document v1；Syntactically invalid JSON token. | 可重建 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | JSON.parse SyntaxError（read() 抛出；observe() 隔离重建） | 与截断相同：read 拒绝（SyntaxError）；observe 隔离后重建；sweep 保留并计数 unreadable。 |
| `corrupted/working-memory/out-of-range-entry.json` | WM document v1；Out-of-range entry fields: kind 'system-note', truncated string, observedAt -1, authority 'secret'. | 可重建 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | TypeError: working memory entry 0 has unsupported kind: system-note（read() 抛出；observe() 隔离重建） | 读取拒绝，观察可重建：entry 解析抛 TypeError；observe 隔离重建。 |
| `corrupted/working-memory/out-of-range.json` | WM document v1；Out-of-range numeric fields: revision -1 (<0), lastProcessedSeq -2 (<-1), evictedEntries -1 (<0). | 可重建 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | TypeError: working memory field revision must be a safe integer >= 0（首个越界字段；read() 抛出） | 读取拒绝，观察可重建：parseWorkingMemoryDocument 抛 TypeError('working memory field revision must be a safe integer >= 0')；observe 隔离重建。 |
| `corrupted/working-memory/truncated.json` | WM document v1；Truncated JSON document. | 可重建 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | JSON.parse SyntaxError（read() 抛出；observe() 捕获并隔离重建；无 MemoryErrorCode） | 读取拒绝，观察可重建：readWorkingMemory 抛 SyntaxError；observe() 捕获后隔离为 <file>.corrupt-<now>-<uuid> 并置 recovered='corrupt'，从 Session 日志重建 active 文档；sweep 计入 unreadable 且保留文件。 |
| `corrupted/working-memory/version-2.json` | WM document v2 (unsupported)；Unsupported document version 2 with otherwise valid shape. | 可重建 | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | TypeError: unsupported working memory document version: 2（read() 抛出；observe() 视为 corrupt 隔离重建） | 读取拒绝，观察可重建：parseWorkingMemoryDocument 抛 TypeError('unsupported working memory document version: 2')；observe 隔离重建。 |

### 6.6 工作记忆 summaries 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/working-memory/summaries/invalid-json.json` | Summary v1；Syntactically invalid JSON token. | 拒绝（文件保留） | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | JSON.parse SyntaxError（sweep 计入 summariesUnreadable，不删除） | 与截断相同：readSummaryMetadata 抛 SyntaxError；sweep 保留并计入 summariesUnreadable。 |
| `corrupted/working-memory/summaries/out-of-range.json` | Summary v1；Out-of-range metadata: sessionId non-string, createdAt negative. | 拒绝（文件保留） | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | TypeError: working memory field sessionId must be a string（sweep 计入 summariesUnreadable，不删除） | 拒绝读取元数据：readSummaryMetadata 抛 TypeError('working memory field sessionId must be a string')；sweep 保留并计数。 |
| `corrupted/working-memory/summaries/truncated.json` | Summary v1；Truncated JSON Summary file. | 拒绝（文件保留） | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | JSON.parse SyntaxError（sweep 计入 summariesUnreadable，不删除） | 拒绝读取元数据但不删除：readSummaryMetadata 抛 SyntaxError；sweep 捕获并 summariesUnreadable+1，保留文件；不影响其他文档清理。 |
| `corrupted/working-memory/summaries/version-2-tolerated.json` | Summary v2 (version not checked by metadata reader)；Summary file with version 2 but valid sessionId/createdAt metadata. | 成功（版本未强制校验） | dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary) | 无错误；readSummaryMetadata 忽略 version 字段 | 成功读取元数据：历史非官方 TS 包快照内 Summary 清理路径 readSummaryMetadata 只校验 sessionId 字符串与 createdAt 非负整数，不校验 version；因此该文件被接受（可被清理流程识别为 orphan 并在超期后删除）。 |

### 6.7 向量索引 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/vector-index/header-mismatch.json` | file v2；Valid v2 file whose header names another model (foreign vector space). | 成功（容忍为空） | dao-memory/src/vector-index.ts:18-38(file v2),93-200(load/search),61-73(cosine); vector-index-file.ts:17-23(read),30-33(record),49-96(VectorFileIndex),106-115(matchesVectorSpace) | 无抛出错误；vector space 不匹配按空索引处理 | 成功（降级为空索引）：matchesVectorSpace 为 false，整份不读，size=0；文件保留直到下次写入。 |
| `corrupted/vector-index/invalid-json.json` | file v2；Syntactically invalid JSON token. | 成功（容忍为空） | dao-memory/src/vector-index.ts:18-38(file v2),93-200(load/search),61-73(cosine); vector-index-file.ts:17-23(read),30-33(record),49-96(VectorFileIndex),106-115(matchesVectorSpace) | 无抛出错误；JSON.parse 失败被吞掉，按空索引处理 | 成功（降级为空索引）：size=0，不抛错，不重写文件。 |
| `corrupted/vector-index/out-of-range-entries.json` | file v2；Out-of-range entry fields: null entry, non-string revisionId, non-array vector, wrong vector length. | 成功（部分接受） | dao-memory/src/vector-index.ts:18-38(file v2),93-200(load/search),61-73(cosine); vector-index-file.ts:17-23(read),30-33(record),49-96(VectorFileIndex),106-115(matchesVectorSpace) | 无抛出错误；非法条目逐条跳过，合法条目保留 | 成功（部分加载）：跳过非法条目，仅加载 2 条合法向量，size=2；不抛错、不重写文件。 |
| `corrupted/vector-index/truncated.json` | file v2；Truncated JSON text of a valid v2 vector file. | 成功（容忍为空） | dao-memory/src/vector-index.ts:18-38(file v2),93-200(load/search),61-73(cosine); vector-index-file.ts:17-23(read),30-33(record),49-96(VectorFileIndex),106-115(matchesVectorSpace) | 无抛出错误；JSON.parse 失败被 readVectorJsonFile 吞掉，按空索引处理（不重写原文件） | 成功（降级为空索引）：readVectorJsonFile 捕获 JSON 错误返回 undefined；size=0 且不抛错；文件保留，下次写入替换。 |
| `corrupted/vector-index/version-error.json` | file v3 (unsupported)；Unsupported file version 3. | 成功（容忍为空） | dao-memory/src/vector-index.ts:18-38(file v2),93-200(load/search),61-73(cosine); vector-index-file.ts:17-23(read),30-33(record),49-96(VectorFileIndex),106-115(matchesVectorSpace) | 无抛出错误；未知版本被忽略（下次写入覆盖为 v2） | 成功（降级为空索引）：loadRecord 只处理 version 1/2，version 3 被忽略，size=0，不抛错。 |

### 6.8 别名向量索引 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/alias-vector/header-mismatch.json` | file v1；Valid file whose header dimensions (6) does not match the configured space (4). | 成功（容忍为空） | dao-memory/src/alias-vector-index.ts:22-40(file v1),66-154(load/get/put/remove); vector-index-file.ts:106-115(matchesVectorSpace) | 无抛出错误；vector space 不匹配按空缓存处理 | 成功（降级为空缓存）：matchesVectorSpace 失败，size=0；文件保留至下次写入。 |
| `corrupted/alias-vector/invalid-json.json` | file v1；Syntactically invalid JSON token. | 成功（容忍为空） | dao-memory/src/alias-vector-index.ts:22-40(file v1),66-154(load/get/put/remove); vector-index-file.ts:106-115(matchesVectorSpace) | 无抛出错误；JSON.parse 失败被吞掉，按空缓存处理 | 成功（降级为空缓存）：size=0，不抛错。 |
| `corrupted/alias-vector/out-of-range-entries.json` | file v1；Malformed entries skipped: string entry, non-array vector, wrong vector length. | 成功（部分接受） | dao-memory/src/alias-vector-index.ts:22-40(file v1),66-154(load/get/put/remove); vector-index-file.ts:106-115(matchesVectorSpace) | 无抛出错误；非法条目逐条跳过，合法条目保留 | 成功（部分加载）：仅合法条目进入缓存，size=2；不抛错、不重写文件。 |
| `corrupted/alias-vector/truncated.json` | file v1；Truncated JSON text of a valid alias-vector file. | 成功（容忍为空） | dao-memory/src/alias-vector-index.ts:22-40(file v1),66-154(load/get/put/remove); vector-index-file.ts:106-115(matchesVectorSpace) | 无抛出错误；JSON.parse 失败被吞掉，按空缓存处理 | 成功（降级为空缓存）：size=0，不抛错，文件保留至下次写入。 |
| `corrupted/alias-vector/version-error.json` | file v9 (unsupported)；Unsupported alias-vector file version 9. | 成功（容忍为空） | dao-memory/src/alias-vector-index.ts:22-40(file v1),66-154(load/get/put/remove); vector-index-file.ts:106-115(matchesVectorSpace) | 无抛出错误；未知版本被忽略（下次写入覆盖为 v1） | 成功（降级为空缓存）：loadRecord 要求 version==1，size=0，不抛错。 |

### 6.9 使用计数（usage-counter） 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/usage-counter/invalid-json.json` | file v1；Syntactically invalid JSON token. | 成功（容忍为空） | dao-memory/src/usage-counter.ts:23-27(UsageFile),44-148(load/save/get/bump; 107-129 tolerant load) | 无抛出错误；损坏文件读取为空计数 | 成功（降级为空计数）：size=0，不抛错。 |
| `corrupted/usage-counter/out-of-range-counts.json` | file v1；Out-of-range counts: string, zero, negative values and non-object partition. | 成功（部分接受） | dao-memory/src/usage-counter.ts:23-27(UsageFile),44-148(load/save/get/bump; 107-129 tolerant load) | 无抛出错误；非法计数与分区被逐项跳过 | 成功（部分加载）：仅保留正整数计数，size=1；get('desk','color')=3，其余返回 0；不抛错。 |
| `corrupted/usage-counter/truncated.json` | file v1；Truncated JSON text of a valid usage-counter file. | 成功（容忍为空） | dao-memory/src/usage-counter.ts:23-27(UsageFile),44-148(load/save/get/bump; 107-129 tolerant load) | 无抛出错误；损坏文件读取为空计数（可观测 size=0） | 成功（降级为空计数）：构造函数捕获解析错误，size=0，不抛错；下次 bump 重写文件。 |
| `corrupted/usage-counter/version-error.json` | file v2 (foreign)；Unsupported version 2 file with otherwise valid counts. | 成功（容忍为空） | dao-memory/src/usage-counter.ts:23-27(UsageFile),44-148(load/save/get/bump; 107-129 tolerant load) | 无抛出错误；未知版本读取为空计数 | 成功（降级为空计数）：load 只接受 version==1，size=0，不抛错；旧文件保留至下次写入。 |

### 6.10 P2 快照 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/p2/invalid-json.json` | snapshot v1；Syntactically invalid JSON token. | 拒绝 | dao-memory/src/p2-runtime.ts:35-62(P2StateSnapshot/P2CognitionState),102-142(file store/empty),786-910(record readers),918-949(readSnapshot); p2-terminal.ts:16-34(context node),161-174(semantic node),477-568(2C tables),695-796(cognition/dream) | SyntaxError（JSON.parse 由 load 直接抛出） | 拒绝：load 中 JSON.parse 抛 SyntaxError；不静默重建为空快照。 |
| `corrupted/p2/out-of-range-enum.json` | snapshot v1；Out-of-range enum: context node kind 'unknown-kind'. | 拒绝 | dao-memory/src/p2-runtime.ts:35-62(P2StateSnapshot/P2CognitionState),102-142(file store/empty),786-910(record readers),918-949(readSnapshot); p2-terminal.ts:16-34(context node),161-174(semantic node),477-568(2C tables),695-796(cognition/dream) | Error: dao-memory: P2 snapshot context kind is invalid | 拒绝：readSnapshot 抛 Error('dao-memory: P2 snapshot context kind is invalid')；启动失败。 |
| `corrupted/p2/out-of-range.json` | snapshot v1；Out-of-range type: contextTree is a string instead of array. | 拒绝 | dao-memory/src/p2-runtime.ts:35-62(P2StateSnapshot/P2CognitionState),102-142(file store/empty),786-910(record readers),918-949(readSnapshot); p2-terminal.ts:16-34(context node),161-174(semantic node),477-568(2C tables),695-796(cognition/dream) | Error: dao-memory: P2 snapshot contextTree is not an array | 拒绝：readSnapshot 抛 Error('dao-memory: P2 snapshot contextTree is not an array')；启动失败。 |
| `corrupted/p2/truncated.json` | snapshot v1；Truncated JSON snapshot. | 拒绝 | dao-memory/src/p2-runtime.ts:35-62(P2StateSnapshot/P2CognitionState),102-142(file store/empty),786-910(record readers),918-949(readSnapshot); p2-terminal.ts:16-34(context node),161-174(semantic node),477-568(2C tables),695-796(cognition/dream) | SyntaxError（JSON.parse 由 load 直接抛出；无 MemoryErrorCode） | 拒绝：createFileP2StateStore.load 中 JSON.parse 抛 SyntaxError（未捕获）；createP2Runtime 启动失败并硬报错，不回退为空快照。 |
| `corrupted/p2/version-2.json` | snapshot v2 (unsupported)；Unsupported snapshot version 2 with otherwise valid shape. | 拒绝 | dao-memory/src/p2-runtime.ts:35-62(P2StateSnapshot/P2CognitionState),102-142(file store/empty),786-910(record readers),918-949(readSnapshot); p2-terminal.ts:16-34(context node),161-174(semantic node),477-568(2C tables),695-796(cognition/dream) | Error: dao-memory: P2 snapshot must be version 1 | 拒绝：readSnapshot 抛 Error('dao-memory: P2 snapshot must be version 1')；启动失败。 |

### 6.11 agent-state 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/agent-state/invalid-json.json` | dao-agent-state-v1；Syntactically invalid JSON token. | 拒绝（运行时可降级停用持久化） | dao-substrate/src/types.ts:251-277(AgentState); dao-substrate/src/state.ts:13-27(version/empty),128-170(parseOpenLoops/parseAgentState),178-205(readAgentState/writeAgentState) | Error: dao-substrate: invalid agent state at <path>: SyntaxError...（readAgentState 抛出） | 同截断：readAgentState 抛 invalid agent state Error；agent.ts 捕获并停用持久化，不静默重建覆盖原文件。 |
| `corrupted/agent-state/out-of-range.json` | dao-agent-state-v1；Out-of-range open loop: nextAction 'think' outside enum, createdAt -1. | 拒绝（运行时可降级停用持久化） | dao-substrate/src/types.ts:251-277(AgentState); dao-substrate/src/state.ts:13-27(version/empty),128-170(parseOpenLoops/parseAgentState),178-205(readAgentState/writeAgentState) | Error: dao-substrate: invalid agent state at <path>: Error: open loop entry is malformed | 拒绝：parseOpenLoops 抛 Error('open loop entry is malformed')，readAgentState 包装为 invalid agent state；运行时降级停用持久化。 |
| `corrupted/agent-state/truncated.json` | dao-agent-state-v1；Truncated JSON state file. | 拒绝（运行时可降级停用持久化） | dao-substrate/src/types.ts:251-277(AgentState); dao-substrate/src/state.ts:13-27(version/empty),128-170(parseOpenLoops/parseAgentState),178-205(readAgentState/writeAgentState) | Error: dao-substrate: invalid agent state at <path>: SyntaxError...（readAgentState 抛出） | 拒绝读取并降级：readAgentState 抛 Error('dao-substrate: invalid agent state at <path>: SyntaxError...')；agent.ts 捕获后仅记 warn、不崩溃启动，但停用状态持久化（statePersistent=false）。 |
| `corrupted/agent-state/version-error.json` | dao-agent-state-v2 (unsupported)；Unsupported version string with otherwise valid shape. | 拒绝（运行时可降级停用持久化） | dao-substrate/src/types.ts:251-277(AgentState); dao-substrate/src/state.ts:13-27(version/empty),128-170(parseOpenLoops/parseAgentState),178-205(readAgentState/writeAgentState) | Error: dao-substrate: invalid agent state at <path>: Error: agent state file is malformed | 拒绝：parseAgentState 校验 version==='dao-agent-state-v1' 失败，readAgentState 抛 invalid agent state Error；运行时降级停用持久化。 |

### 6.12 遗忘提议（forgetting proposals） 损坏样例

| 夹具文件 | 损坏类型与场景 | 结果分类 | 来源 schema（文件:行号） | 预期错误码 / 拒绝行为 | 预期读取结果 |
|---|---|---|---|---|---|
| `corrupted/forgetting-proposals/invalid-json.json` | file v1；Syntactically invalid JSON token. | 拒绝 | dao-memory/src/forgetting-proposals.ts:15-20(PersistedForgettingProposal),38-66(load/save); dao-memory/src/admin.ts:628-649(ForgettingProposal),662-683(parsePersistedForgettingProposal),1209-1244(load integration),1215-1229(MAX_FORGETTING_PROPOSALS=200) | SyntaxError（JSON.parse 由 load 直接抛出） | 拒绝：load 中 JSON.parse 抛 SyntaxError；不静默返回空队列。 |
| `corrupted/forgetting-proposals/out-of-range-entries.json` | file v1；Out-of-range entries inside valid proposals array: empty proposalId, missing fields, non-string scopeKey, invalid kind/action/reason/types, string item. | 成功（部分接受） | dao-memory/src/forgetting-proposals.ts:15-20(PersistedForgettingProposal),38-66(load/save); dao-memory/src/admin.ts:628-649(ForgettingProposal),662-683(parsePersistedForgettingProposal),1209-1244(load integration),1215-1229(MAX_FORGETTING_PROPOSALS=200) | 无抛出错误；load 层不校验条目，admin 消费层跳过非法条目（返回 undefined） | 成功加载（部分接受）：load 返回原始 5 条数组；admin 的 parsePersistedForgettingProposal 逐条返回 undefined 并跳过，仅保留 1 条合法 proposal（forget-synth-obs-1）；不抛错、不伪造同意。 |
| `corrupted/forgetting-proposals/out-of-range-envelope.json` | file v1；Out-of-range envelope: proposals is an object instead of array. | 拒绝 | dao-memory/src/forgetting-proposals.ts:15-20(PersistedForgettingProposal),38-66(load/save); dao-memory/src/admin.ts:628-649(ForgettingProposal),662-683(parsePersistedForgettingProposal),1209-1244(load integration),1215-1229(MAX_FORGETTING_PROPOSALS=200) | Error: dao-memory: forgetting proposal file <path> has no proposals array | 拒绝：load 抛 Error('dao-memory: forgetting proposal file <path> has no proposals array')；不返回空队列。 |
| `corrupted/forgetting-proposals/truncated.json` | file v1；Truncated JSON proposal file. | 拒绝 | dao-memory/src/forgetting-proposals.ts:15-20(PersistedForgettingProposal),38-66(load/save); dao-memory/src/admin.ts:628-649(ForgettingProposal),662-683(parsePersistedForgettingProposal),1209-1244(load integration),1215-1229(MAX_FORGETTING_PROPOSALS=200) | SyntaxError（JSON.parse 由 load 直接抛出；无 MemoryErrorCode） | 拒绝：createFileForgettingProposalStore.load 中 JSON.parse 抛 SyntaxError 且未捕获；管理面初始化曾静默丢弃同意闸门为更不安全行为，因此显式失败，不返回空队列。 |
| `corrupted/forgetting-proposals/version-2-tolerated.json` | file v2 (version not checked by loader)；File with version 2 but valid proposals array and one valid entry. | 成功（版本未强制校验） | dao-memory/src/forgetting-proposals.ts:15-20(PersistedForgettingProposal),38-66(load/save); dao-memory/src/admin.ts:628-649(ForgettingProposal),662-683(parsePersistedForgettingProposal),1209-1244(load integration),1215-1229(MAX_FORGETTING_PROPOSALS=200) | 无错误；load 忽略 version 字段 | 成功加载：load 只校验顶层为对象且 proposals 为数组，不校验 version；返回 1 条条目，admin 侧 parsePersistedForgettingProposal 接受该有效条目。 |

### 6.13 损坏样例汇总核对

| 序号 | 损坏样例 | 类别 | 预期读取结果分类 | 关键错误码/拒绝要点 |
|---|---|---|---|---|
| 1 | `corrupted/agent-state/invalid-json.json` | agent-state | 拒绝（运行时可降级停用持久化） | Error: dao-substrate: invalid agent state at <path>: SyntaxError... |
| 2 | `corrupted/agent-state/out-of-range.json` | agent-state | 拒绝（运行时可降级停用持久化） | Error: dao-substrate: invalid agent state at <path>: Error: open loop entry is malformed |
| 3 | `corrupted/agent-state/truncated.json` | agent-state | 拒绝（运行时可降级停用持久化） | Error: dao-substrate: invalid agent state at <path>: SyntaxError... |
| 4 | `corrupted/agent-state/version-error.json` | agent-state | 拒绝（运行时可降级停用持久化） | Error: dao-substrate: invalid agent state at <path>: Error: agent state file is malformed |
| 5 | `corrupted/alias-vector/header-mismatch.json` | alias-vector | 成功（容忍为空） | 无抛出错误；vector space 不匹配按空缓存处理 |
| 6 | `corrupted/alias-vector/invalid-json.json` | alias-vector | 成功（容忍为空） | 无抛出错误；JSON.parse 失败被吞掉，按空缓存处理 |
| 7 | `corrupted/alias-vector/out-of-range-entries.json` | alias-vector | 成功（部分接受） | 无抛出错误；非法条目逐条跳过，合法条目保留 |
| 8 | `corrupted/alias-vector/truncated.json` | alias-vector | 成功（容忍为空） | 无抛出错误；JSON.parse 失败被吞掉，按空缓存处理 |
| 9 | `corrupted/alias-vector/version-error.json` | alias-vector | 成功（容忍为空） | 无抛出错误；未知版本被忽略 |
| 10 | `corrupted/cold/invalid-json-documents.sqlite` | cold | 拒绝（可重建） | MEMORY_COLD_INDEX_CORRUPT：cold documents record 'mem:rev-bad-json' holds unparsable JSON |
| 11 | `corrupted/cold/invalid-json-reviews.sqlite` | cold | 拒绝（仅队列读取；可重建） | MEMORY_COLD_INDEX_CORRUPT：cold reviews record 'review-bad-json' holds unparsable JSON |
| 12 | `corrupted/cold/invalid-json-state.sqlite` | cold | 拒绝（可重建） | MEMORY_COLD_INDEX_CORRUPT：cold state record 'singleton' holds unparsable JSON |
| 13 | `corrupted/cold/out-of-range-documents.sqlite` | cold | 拒绝（可重建） | MEMORY_COLD_INDEX_CORRUPT：cold documents record 'mem:rev-bad-range' violates its contract |
| 14 | `corrupted/cold/out-of-range-reviews.sqlite` | cold | 拒绝（仅队列读取；可重建） | MEMORY_COLD_INDEX_CORRUPT：cold reviews record 'review-bad-range' violates its contract |
| 15 | `corrupted/cold/out-of-range-state.sqlite` | cold | 拒绝（可重建） | MEMORY_COLD_INDEX_CORRUPT：cold state record 'singleton' violates its contract |
| 16 | `corrupted/cold/truncated-file.sqlite` | cold | 拒绝（可重建） | service: MEMORY_COLD_INDEX_STALE |
| 17 | `corrupted/cold/truncated-json-document-row.sqlite` | cold | 拒绝（可重建） | MEMORY_COLD_INDEX_CORRUPT：cold documents record 'mem:rev-truncated-json' holds unparsable JSON |
| 18 | `corrupted/cold/version-error.sqlite` | cold | 成功（版本标记未强制执行） | 无错误；user_version 未被代码检查 |
| 19 | `corrupted/cold/zero-bytes.sqlite` | cold | 可重建 | 无抛出错误；空库被当作新库创建 schema，搜索触发账本对账重建 |
| 20 | `corrupted/erasure/invalid-json.json` | erasure | 拒绝 | JSON 语法错误 |
| 21 | `corrupted/erasure/out-of-range.json` | erasure | 拒绝 | zod/schema 校验失败 |
| 22 | `corrupted/erasure/truncated.json` | erasure | 拒绝 | JSON 语法错误 |
| 23 | `corrupted/forgetting-proposals/invalid-json.json` | forgetting-proposals | 拒绝 | SyntaxError |
| 24 | `corrupted/forgetting-proposals/out-of-range-entries.json` | forgetting-proposals | 成功（部分接受） | 无抛出错误；load 层不校验条目，admin 消费层跳过非法条目 |
| 25 | `corrupted/forgetting-proposals/out-of-range-envelope.json` | forgetting-proposals | 拒绝 | Error: dao-memory: forgetting proposal file <path> has no proposals array |
| 26 | `corrupted/forgetting-proposals/truncated.json` | forgetting-proposals | 拒绝 | SyntaxError |
| 27 | `corrupted/forgetting-proposals/version-2-tolerated.json` | forgetting-proposals | 成功（版本未强制校验） | 无错误；load 忽略 version 字段 |
| 28 | `corrupted/ledger/dangling-head.json` | ledger | 拒绝（单条读取）；其余可读 | MEMORY_STORE_QUARANTINED |
| 29 | `corrupted/ledger/invalid-json.json` | ledger | 不可读 | JSON 语法错误 |
| 30 | `corrupted/ledger/out-of-range-erasure-alias-facet.json` | ledger | 不可读 | zod/schema 校验失败 |
| 31 | `corrupted/ledger/out-of-range-records.json` | ledger | 不可读 | zod/schema 校验失败 |
| 32 | `corrupted/ledger/truncated.json` | ledger | 不可读 | JSON 语法错误 |
| 33 | `corrupted/ledger/version-13.json` | ledger | 不可读 | version-incompatible |
| 34 | `corrupted/ledger/version-8.json` | ledger | 不可读 | version-incompatible |
| 35 | `corrupted/outbox/invalid-json.json` | outbox | 拒绝 | JSON 语法错误 |
| 36 | `corrupted/outbox/out-of-range.json` | outbox | 拒绝 | zod/schema 校验失败 |
| 37 | `corrupted/outbox/truncated.json` | outbox | 拒绝 | JSON 语法错误 |
| 38 | `corrupted/p2/invalid-json.json` | p2 | 拒绝 | SyntaxError |
| 39 | `corrupted/p2/out-of-range-enum.json` | p2 | 拒绝 | Error: dao-memory: P2 snapshot context kind is invalid |
| 40 | `corrupted/p2/out-of-range.json` | p2 | 拒绝 | Error: dao-memory: P2 snapshot contextTree is not an array |
| 41 | `corrupted/p2/truncated.json` | p2 | 拒绝 | SyntaxError |
| 42 | `corrupted/p2/version-2.json` | p2 | 拒绝 | Error: dao-memory: P2 snapshot must be version 1 |
| 43 | `corrupted/usage-counter/invalid-json.json` | usage-counter | 成功（容忍为空） | 无抛出错误；损坏文件读取为空计数 |
| 44 | `corrupted/usage-counter/out-of-range-counts.json` | usage-counter | 成功（部分接受） | 无抛出错误；非法计数与分区被逐项跳过 |
| 45 | `corrupted/usage-counter/truncated.json` | usage-counter | 成功（容忍为空） | 无抛出错误；损坏文件读取为空计数 |
| 46 | `corrupted/usage-counter/version-error.json` | usage-counter | 成功（容忍为空） | 无抛出错误；未知版本读取为空计数 |
| 47 | `corrupted/vector-index/header-mismatch.json` | vector-index | 成功（容忍为空） | 无抛出错误；vector space 不匹配按空索引处理 |
| 48 | `corrupted/vector-index/invalid-json.json` | vector-index | 成功（容忍为空） | 无抛出错误；JSON.parse 失败被吞掉，按空索引处理 |
| 49 | `corrupted/vector-index/out-of-range-entries.json` | vector-index | 成功（部分接受） | 无抛出错误；非法条目逐条跳过，合法条目保留 |
| 50 | `corrupted/vector-index/truncated.json` | vector-index | 成功（容忍为空） | 无抛出错误；JSON.parse 失败被 readVectorJsonFile 吞掉，按空索引处理 |
| 51 | `corrupted/vector-index/version-error.json` | vector-index | 成功（容忍为空） | 无抛出错误；未知版本被忽略 |
| 52 | `corrupted/working-memory/invalid-json.json` | working-memory | 可重建 | JSON.parse SyntaxError |
| 53 | `corrupted/working-memory/out-of-range-entry.json` | working-memory | 可重建 | TypeError: working memory entry 0 has unsupported kind: system-note |
| 54 | `corrupted/working-memory/out-of-range.json` | working-memory | 可重建 | TypeError: working memory field revision must be a safe integer >= 0 |
| 55 | `corrupted/working-memory/summaries/invalid-json.json` | working-memory-summary | 拒绝（文件保留） | JSON.parse SyntaxError |
| 56 | `corrupted/working-memory/summaries/out-of-range.json` | working-memory-summary | 拒绝（文件保留） | TypeError: working memory field sessionId must be a string |
| 57 | `corrupted/working-memory/summaries/truncated.json` | working-memory-summary | 拒绝（文件保留） | JSON.parse SyntaxError |
| 58 | `corrupted/working-memory/summaries/version-2-tolerated.json` | working-memory-summary | 成功（版本未强制校验） | 无错误；readSummaryMetadata 忽略 version 字段 |
| 59 | `corrupted/working-memory/truncated.json` | working-memory | 可重建 | JSON.parse SyntaxError |
| 60 | `corrupted/working-memory/version-2.json` | working-memory | 可重建 | TypeError: unsupported working memory document version: 2 |

## 7. 真实夹具到位后的增量替换步骤（合成与真实分离、不覆盖）

### 7.1 分离原则

1. 合成夹具只存在于 `fixtures/rust-rewrite-synthetic/synthetic/`，其清单只对应合成内容；真实夹具只放入预留目录 `fixtures/rust-rewrite-real/`，使用自己的 `manifest.sha256` 与 `index.json`，**不得复制覆盖合成目录，也不得把真实数据混入合成目录**。 【外部历史】
2. 生成脚本对输出目录有防误覆盖保护：拒绝路径包含 `rust-rewrite-real`；拒绝替换没有 `.synthetic-fixtures.json` 标记的非空目录；仅在带标记的合成目录内做原子重建。
3. 两份清单始终并行保留：任何测试报告必须注明使用了 `real` 还是 `synthetic`；缺失真实夹具时回退合成夹具，相关迁移/验收结论按任务图要求标为 **L2-受限**（完成门保持关闭）。

### 7.2 替换步骤（按类别增量）

1. 创建预留真实目录并保持与合成相同的类别布局，例如 `fixtures/rust-rewrite-real/ledger/`、`cold/`、`working-memory/` 等；每批只放一个类别，先不改动其他类别。 【外部历史】
2. 将用户提供的真实旧数据放入对应类别路径；如需脱敏，只在真实目录内脱敏，并在真实 `index.json` 记录 `source=real`、来源提交/日期、脱敏说明；不得伪造真实来源。
3. 为真实目录生成独立清单：
   > 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
   ```bash
   cd fixtures/rust-rewrite-real
   find . -type f ! -name manifest.sha256 -print0 | sort -z | xargs -0 sha256sum > manifest.sha256
   ```
4. 在真实目录写入 `index.json`（字段可沿用合成 `index.json` 结构：`path`/`category`/`kind`/`sourceSchema`/`version`/`scenario`/`expectedReadResult`/`outcome`/`sha256`/`bytes`），用于与合成夹具做逻辑对照；真实夹具的预期结果以真实采集事实为准，不得直接抄合成断言。
5. 测试/迁移工具按以下优先级解析：**真实目录优先，合成目录回退**；同一逻辑夹具同时存在时，以真实文件为被测对象、合成文件仅作对照，并在输出中打印两者的 `sha256` 与选择结果。建议以环境变量显式指定（如 `DAO_FIXTURE_ROOT` 与 `DAO_FIXTURE_SOURCE=real|synthetic`），禁止静默混用。
6. 每批增量替换后重跑独立验证与治理复核；合成清单 `manifests/sha256-run1.txt` / `sha256-run2.txt` 不变，真实清单单独更新；若需重新生成合成夹具，只运行本脚本，不影响真实目录。
7. 回滚：删除真实目录中新增的该批文件并重算真实 `manifest.sha256`，测试自动回退合成夹具；不修改合成夹具及其清单。

## 8. Windows 未实测说明（显式标注，不阻塞）

- 本次在 Linux x86_64（Python 3.13.5，`sqlite3` 3.46.1）完成两次生成与 SHA-256 校验。
- **Windows 环境未实测**：未在 Windows 上执行 `generate.py`、冷索引 SQLite 打开/损坏校验与路径大小写/文件锁行为。按任务要求此项不阻塞本任务；Windows 侧复跑与 Rust 迁移验收由后续任务（T-V30/用户本地实测）承接。
- 可移植性说明：脚本只用 Python 标准库，路径统一用 `pathlib` 与 `/` 相对路径写入清单；SQLite 文件由标准库生成；预期 Windows 可直接复跑，但字节一致性需在 Windows 上重跑 `diff` 验证（尤其 SQLite 文件字节），未验证前不得声称 Windows 通过。

## 9. 限制、风险与未决

1. **无真实旧数据**：本交付全为合成夹具；真实迁移/回滚验收与真实存储布局验证仍等待用户提供真实旧数据与旧存储布局说明（任务图外部硬依赖）。使用合成夹具的迁移结论只能标 L2-受限。
2. **storage-domain 物理布局缺失**：历史非官方 TS 包快照不含 `@deepseek-ai/dsh-storage-domain` / `dsh-storage-json` 源码，ledger/erasure/outbox 以逻辑表转储 + 契约键提供；若真实物理 `per-record` 文件布局到位，应由迁移工具按真实布局补充真实夹具，不修改本合成目录。
3. **未执行 TS 基线差分**：本任务未依赖 DSH 基线（按任务约束排除）；上述预期错误码/读取结果依据历史非官方 TS 包快照源码（含 `dao-memory-store`/`dao-memory-cold`/`dao-memory`/`dao-substrate` 实现与同包 spec）静态核对，未在 TS 运行时实跑逐条断言；独立验证任务如具备基线，应据本文档逐条复核。
4. **未纳入裁定的边界**：按任务要求，不依赖分页缺陷裁定与 `reject`/`rebuildVectorIndex` 补测裁定；相关夹具不固化这两项争议结论。
5. **版本容忍差异已如实记录**：`vector-index`/`alias-vector`/`usage-counter` 对损坏/未知版本按源码降级为空；`summaries` 元数据读取与 `forgetting-proposals` 加载不校验 `version`（标记为“成功（版本未强制校验）”）；`cold` 的 `PRAGMA user_version` 不被检查（标记为成功）；`agent-state` 损坏时运行时捕获并停用持久化（标记为拒绝+降级）；均未写成“报错”一笔带过。

## 10. 交付与校验入口

- 交付目录：`fixtures/rust-rewrite-synthetic/`（含 `generate.py`、`synthetic/` 95 个文件、`manifests/` 3 个文件）。
- 清单文档：`docs/deliveries/T-B02/fixtures-manifest.md`。
- 同步副本：`<历史工作区>/rust-rewrite/deliveries/T-B02/`（含 `rust-rewrite-synthetic/` 与 `fixtures-manifest.md`）。
