# T-V03 合成夹具独立验证报告（复验版）

- 任务：T-V03（合成夹具独立验证，责任角色：测试，独立于实现者）
- 被验证交付：T-B02 修订版（`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02/`）
- 唯一主交付物：`verification/T-V03-fixtures-verify.md`
- 验证日期：2026-12-20（第二轮全量复验，覆盖上一轮 7 项条款）
- 验证环境：Linux x86_64，Python 3.13.5，SQLite 3.46.1，Node v22.23.4
- schema 事实源：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/dao-rust-handoff-2026-12-19.zip`（只读核对，未修改）
- 说明：`/workspace/fixtures/rust-rewrite-synthetic/` 与 `/workspace/docs/rust-rewrite/fixtures-manifest.md` 在本次环境中不存在，验证对象为共享交付目录中的修订版副本；未修改任何被验证交付文件。

## 1. 结论

**判定：通过。未闭合项：无（上一轮 U1 已闭合，未发现新缺陷 U2）。**

- 上一轮阻断项 **U1 已修复并验证闭合**：5 个边界夹具的 `candidate.aliases` 现均为 4 条、每条恰好 **64 字符**，处于 `contracts.ts:301` `z.array(z.string().min(1).max(64)).max(4).optional()` 的合法上限之内；语义是“64 字符合法”而非“65 越界标成功”。`generate.py` 已从 `("a" * 64) + str(index)` 改为 `("a" * 63) + str(index)`（两处：`:648`、`:1001`）。
- 修订版取件一致、两次独立重生成确定性一致、覆盖完整性、schema 事实核对、防误覆盖与真实目录分离、安全检查全部通过。
- 与上一版逐文件比对：95 个合成文件中仅 **6 个**发生预期变化（5 个边界夹具 + `index.json`），其余 **89 个**字节完全一致；非载荷文件中仅 `generate.py`（仅 2 行）、`manifests/sha256-run1.txt`、`sha256-run2.txt`、`verification-log.txt`、`fixtures-manifest.md` 变化；`.synthetic-fixtures.json` 未变。
- 限制项（无真实旧数据与 DSH 基线、物理 per-record 布局不可验证、TS 运行时基线未执行、Windows 未实测、§7 步骤 5 无消费方代码）继续如实记录，未据此放宽断言；均不构成本次交付缺陷。

## 2. 取件一致性（通过）

### 2.1 文件数与字节数

| 对象 | 修订版申报值 | 独立实测 | 结论 |
|---|---|---|---|
| `T-B02/rust-rewrite-synthetic/synthetic/`（夹具目录） | 95 文件 / 723,787 字节 | 95 文件 / 723,787 字节 | 一致 |
| `T-B02/rust-rewrite-synthetic/`（整体夹具包） | 99 文件 / 884,691 字节 | 99 文件 / 884,691 字节 | 一致 |
| `T-B02/`（共享交付目录） | 100 文件 / 976,161 字节 | 100 文件 / 976,161 字节 | 一致 |

构成核对：`synthetic/` 95 = 93 个载荷夹具 + `index.json` + `.synthetic-fixtures.json`；整体 99 = 95 + `generate.py` + `manifests/` 3 个文件；共享 100 = 99 + `fixtures-manifest.md`。

### 2.2 关键文件 SHA-256

| 文件 | 申报值/前缀 | 实测 SHA-256 | 结论 |
|---|---|---|---|
| `generate.py` | `355942e035759d51cb3d340f9ad5462871d6af39d488fcb85f984769359d9031` | `355942e035759d51cb3d340f9ad5462871d6af39d488fcb85f984769359d9031` | 一致 |
| `synthetic/index.json` | `3d704eb8eda551b74e70a6c1692d10e8c861c2945cc0c402ba0177e7f9e32c81` | `3d704eb8eda551b74e70a6c1692d10e8c861c2945cc0c402ba0177e7f9e32c81` | 一致 |
| `manifests/sha256-run1.txt` | `007b3d2f0195a5450ed77d69c8186d8aa7659c17a7eb344292bb279e836b9b14` | `007b3d2f0195a5450ed77d69c8186d8aa7659c17a7eb344292bb279e836b9b14` | 一致 |
| `manifests/sha256-run2.txt` | `007b3d2f0195a5450ed77d69c8186d8aa7659c17a7eb344292bb279e836b9b14` | `007b3d2f0195a5450ed77d69c8186d8aa7659c17a7eb344292bb279e836b9b14` | 一致 |
| `manifests/verification-log.txt` | `f2f147f9780fac504d31abc00f71b4ed34db78cc8c85118639652c54db0b1b35` | `f2f147f9780fac504d31abc00f71b4ed34db78cc8c85118639652c54db0b1b35` | 一致 |
| `T-B02/fixtures-manifest.md` | `f32a79619ed1f959b0f823d216605bbb2723f032701f8b9defc01ae9d7ebe52b` | `f32a79619ed1f959b0f823d216605bbb2723f032701f8b9defc01ae9d7ebe52b` | 一致 |
| `synthetic/ledger/ledger-v12-boundary.json` | `906a0bbc7fbbdd46224a0078102ba28086aa7735834bf1e2c5881582e82abda2` | `906a0bbc7fbbdd46224a0078102ba28086aa7735834bf1e2c5881582e82abda2` | 一致 |
| `synthetic/outbox/outbox-boundary.json` | `9291c7ddff89394fc1c63030ca70da357e7dd93c11023888d58328463754624f` | `9291c7ddff89394fc1c63030ca70da357e7dd93c11023888d58328463754624f` | 一致 |
| `synthetic/.synthetic-fixtures.json` | 未申报 | `5327cdde580832e9e944f09454a852220c47e76205b93aefd32d4145f63402a9`（与上一版相同） | 记录 |

`fixtures-manifest.md` §2.1 内列出的关键文件 SHA-256 已同步更新为上述修订值（含 `generate.py`、`index.json`、两份清单、`verification-log.txt`），核对一致；`verification-log.txt` 明确记录了 U1 修复说明与 5 份边界夹具 `[64, 64, 64, 64]` 的检查输出。

复现命令：

```bash
D=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02
S="$D/rust-rewrite-synthetic"
find "$S/synthetic" -type f | wc -l
find "$S/synthetic" -type f -printf '%s\n' | awk '{s+=$1} END{print s}'
find "$S" -type f | wc -l; find "$S" -type f -printf '%s\n' | awk '{s+=$1} END{print s}'
find "$D" -type f | wc -l; find "$D" -type f -printf '%s\n' | awk '{s+=$1} END{print s}'
cd "$S" && sha256sum generate.py synthetic/index.json manifests/sha256-run1.txt \
  manifests/sha256-run2.txt manifests/verification-log.txt "$D/fixtures-manifest.md" \
  synthetic/ledger/ledger-v12-boundary.json synthetic/outbox/outbox-boundary.json
```

### 2.3 `index.json` 自证完整性

独立脚本核对 93 条 `fixtures[]` 的 `path`、`bytes`、`sha256`：**0 条不一致**；实际载荷文件与索引条目集合完全一致（无缺失、无未索引载荷）。5 个修订边界夹具的 `bytes`/`sha256` 均已更新，`outcome` 与 `expectedReadResult` 仍为“成功加载”，与修复后的合法边界值一致。

## 3. 确定性（通过）

在修订版 `generate.py` 的两个干净临时目录中各执行一次（固定种子 `20261219`，脚本默认且强制）：

| 检查项 | 实测结果 |
|---|---|
| run1 / run2 生成文件数 | 95 / 95 |
| run1 / run2 总字节 | 723,787 / 723,787 |
| `diff -u regen1/manifests/sha256-run1.txt regen2/manifests/sha256-run2.txt` | 无输出，exit 0 |
| `diff -u 交付sha256-run1.txt regen1/manifests/sha256-run1.txt` | 无输出，exit 0 |
| `cd regen1/synthetic && sha256sum -c ../manifests/sha256-run1.txt` | 95 行全部 `OK`，exit 0 |
| 独立清单 sha256 | 两次均为 `007b3d2f0195a5450ed77d69c8186d8aa7659c17a7eb344292bb279e836b9b14` |

结论：修订版确定性可独立复现，且与交付清单字节一致。

复现命令：

```bash
SRC=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02/rust-rewrite-synthetic
for i in 1 2; do
  W=/tmp/tv03b-regen$i; mkdir -p "$W/manifests"
  cp "$SRC/generate.py" "$W/generate.py"
  (cd "$W" && python3 generate.py --out synthetic --manifest manifests/sha256-run$i.txt)
done
diff -u /tmp/tv03b-regen1/manifests/sha256-run1.txt /tmp/tv03b-regen2/manifests/sha256-run2.txt
diff -u "$SRC/manifests/sha256-run1.txt" /tmp/tv03b-regen1/manifests/sha256-run1.txt
(cd /tmp/tv03b-regen1/synthetic && sha256sum -c ../manifests/sha256-run1.txt)
```

## 4. U1 修复核验（闭合）

| 边界夹具 | `candidate.aliases` 数量 | 每条长度 | 契约上限 | 结论 |
|---|---|---|---|---|
| `ledger/ledger-v9-boundary.json` | 4（上限 4） | 64 / 64 / 64 / 64 | `max(64)` | 合法边界 |
| `ledger/ledger-v10-boundary.json` | 4 | 64 / 64 / 64 / 64 | `max(64)` | 合法边界 |
| `ledger/ledger-v11-boundary.json` | 4 | 64 / 64 / 64 / 64 | `max(64)` | 合法边界 |
| `ledger/ledger-v12-boundary.json` | 4 | 64 / 64 / 64 / 64 | `max(64)` | 合法边界 |
| `outbox/outbox-boundary.json` | 4 | 64 / 64 / 64 / 64 | `max(64)` | 合法边界 |

- 条目内容为 `"a"*63 + "0".."3"`，4 条互异；同时满足 `min(1)`、`max(64)`、数组 `max(4)`，属于“64 字符合法上限”语义，不是越界标成功。
- 其余边界极值仍保持合法上限：tags 8×32、text 4096、错误 512、erasure reason 256、facet unit 64、auth alias text/normalized 256、candidates 8 等（由全量 schema 校验脚本核对，0 错误）。
- `fixtures-manifest.md` §5.1/§5.3 仍标“成功 / 所有边界值都满足 schema 上限”，与修复后实际一致；`index.json` 5 条 `outcome=成功` 与实际一致；`verification-log.txt` 记录了修复原因与长度检查输出。
- 上一轮阻断项 **U1 关闭**。

复现命令：

```bash
SRC=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02/rust-rewrite-synthetic
grep -n 'a" \* 63' "$SRC/generate.py"
python3 - <<'PY'
import json, os
root='/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02/rust-rewrite-synthetic/synthetic'
for p in ['ledger/ledger-v9-boundary.json','ledger/ledger-v10-boundary.json',
          'ledger/ledger-v11-boundary.json','ledger/ledger-v12-boundary.json',
          'outbox/outbox-boundary.json']:
    d=json.load(open(os.path.join(root,p)))
    recs=d['tables']['ingest'] if 'tables' in d else d['records']
    bad=[(r.get('operationId','')[:12], [len(a) for a in r['candidate']['aliases']])
         for r in recs.values() if 'aliases' in r.get('candidate',{})]
    print(p, bad)
PY
```

## 5. 与上一版逐文件比对（通过）

以上一轮独立重生成保存的旧版 `manifests/sha256-run1.txt`（sha256 `57fbdaaf…c19b`）为基准，与新版交付清单逐文件比对：

| 比对项 | 结果 |
|---|---|
| 文件键集合 | 95 → 95，键集合完全相同，无新增/删除 |
| 内容变化文件数 | 6（恰为 5 个边界夹具 + `index.json`） |
| 未变化合成文件数 | 89（含 `.synthetic-fixtures.json`、其余全部 normal/boundary/corrupted 夹具） |
| 变化明细 | `index.json`；`ledger/ledger-v9/10/11/12-boundary.json`；`outbox/outbox-boundary.json` |
| `generate.py` 差异 | 仅 2 行：`:648` 与 `:1001` 由 `("a" * 64) + str(index/i)` 改为 `("a" * 63) + str(index/i)` |
| 非载荷文件 | `manifests/sha256-run1.txt`、`sha256-run2.txt`、`verification-log.txt`、`fixtures-manifest.md` 按修复流程更新；`.synthetic-fixtures.json` 未变 |

结论：修复范围最小且准确，未顺手改动其他夹具。

复现命令（`$OLD_MANIFEST` 为上一轮独立重生成保存的旧清单）：

```bash
python3 - <<'PY'
old={l.split('  ',1)[1].rstrip('\n'):l.split('  ',1)[0] for l in open('/workspace/.work/regen1/manifests/sha256-run1.txt')}
new={l.split('  ',1)[1].rstrip('\n'):l.split('  ',1)[0] for l in open('/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02/rust-rewrite-synthetic/manifests/sha256-run1.txt')}
print(len(old),len(new),set(old)==set(new))
print(sorted(k for k in new if old[k]!=new[k]))
PY
```

## 6. 覆盖完整性（通过）

### 6.1 类别覆盖矩阵

索引统计：33 个正常/边界夹具 + 60 个损坏夹具 = 93 个载荷夹具。

| 任务要求类别 | 正常样例 | 边界样例 | 损坏样例数 | 核对结果 |
|---|---|---|---|---|
| v9–v12 账本六表 | `ledger-v9/10/11/12-natural.json` | `ledger-v9/10/11/12-boundary.json` | 7 | 齐全，全部通过 schema 校验（U1 已修） |
| erasure | `erasure-natural.json` | `erasure-boundary.json` | 3 | 齐全，契约通过 |
| outbox | `outbox-natural.json` | `outbox-boundary.json` | 3 | 齐全，契约通过（U1 已修） |
| 别名向量 | `alias-vector-natural.json` | `alias-vector-boundary.json` | 5 | 齐全，契约通过 |
| 冷索引 documents/reviews/state | `cold-natural.sqlite` | `cold-boundary.sqlite` | 10 | 均为真实 SQLite 3 数据库，三表可查询、逐行 JSON 合法，契约通过 |
| 工作记忆与 summaries | 文档 1 + Summary 1 | 文档 2 + Summary 1 | 9（含 summaries 4） | 齐全，解析契约通过 |
| 向量索引 | `vector-index-natural.json` | `vector-index-boundary.json` + `legacy-v1` | 5 | 齐全，契约通过 |
| usage-counter | `usage-counter-natural.json` | `usage-counter-boundary.json` | 4 | 齐全，契约通过 |
| P2 快照 | `p2-natural.json` | `p2-boundary-empty.json`、`p2-boundary-minimal.json` | 5 | 齐全，`readSnapshot` 结构核对通过 |
| agent-state | `agent-state-natural.json` | `agent-state-boundary.json` | 4 | 齐全，schema 通过 |
| forgetting proposals | `forgetting-proposals-natural.json` | `forgetting-proposals-boundary.json` | 5 | 齐全，条目校验通过 |

### 6.2 损坏样例四类覆盖

逐项核对 60 个损坏条目（`fixtures-manifest.md` §6.13 编号 1–60），四类损坏均覆盖且每项均写明预期错误码或拒绝行为与预期读取结果：

- **截断**：文件级截断（ledger/erasure/outbox/p2/working-memory/summaries/agent-state/forgetting-proposals 的 `truncated.json`）、文件截半（`cold/truncated-file.sqlite`）、行值截断（`cold/truncated-json-document-row.sqlite`）。
- **版本错误**：domain v8/v13、working-memory v2、summaries v2（源码不校验，标“成功（版本未强制校验）”）、p2 v2、agent-state v2、vector/alias-vector v9/v3（源码容忍为空）、usage-counter v2、forgetting-proposals v2（源码不校验）、cold `PRAGMA user_version=99`（源码不检查，标成功）。
- **非法 JSON**：ledger/erasure/outbox/working-memory/summaries/p2/agent-state/forgetting-proposals、cold 三表 JSON 损坏、vector/alias-vector/usage-counter 非法 JSON（源码容忍为空）。
- **越界字段**：ledger 记录/擦除/别名/facet、outbox、erasure、working-memory 条目与数值、summaries 元数据、p2 枚举/类型、agent-state openLoop、vector/alias-vector 条目、usage-counter 计数、cold 三表、forgetting-proposals 条目/信封。

### 6.3 U1 闭环

上一轮唯一未满足项 U1 已在修订版中修复，且覆盖完整性矩阵中对应 5 个边界夹具已重新通过 schema 校验；本轮无未满足项。

## 7. 事实抽查（通过）

### 7.1 抽查方法与范围

解压参照本体到临时目录只读核对，并用独立 Python 校验脚本按 `contracts.ts` 逐字段重跑核对（静态源码核对，未在 TS 运行时执行）：

- 账本/erasure/outbox：对全部 14 个正常/边界文件逐记录核对必填字段、枚举、长度上下限、非负整数、`keySegment/rootKey/revisionKey/erasureKey/facetSchemaKey/aliasKey` 键算法、`operationIdFor` SHA-256、别名 `NFKC + casefold + 空白折叠` 归一化、版本差异字段（v9–v11 无 objectType，v9 无 aliases）。**0 错误**。
- 工作记忆 5 个正常/边界文档、2 个 Summary：字段、必填性、枚举、`wmId`/`summaryId` 与 `sessionId` 的 SHA-256 路径命名核对通过。
- P2 3 个快照：`readSnapshot` 要求的全部顶层与节点/表/认知/梦字段及枚举核对通过；空快照与 `createEmptyP2State()` 完全一致。
- 冷索引 2 个正常/边界 SQLite：真实 `documents/reviews/state(key,value)` 三表，逐行 JSON 按 `coldDocumentSchema`/`parseColdDocument`、`coldReviewSchema`、`coldStateSchema` 核对通过；边界文档空 text、512 字符 text、`generation/recordedAt=0`、`rootStatus=review`、无 `lastRevisionId`、512 字符 error 均符合契约。
- 向量/别名向量/usage-counter/agent-state/forgetting-proposals：字段、版本、header、枚举与边界上限核对通过；自然 proposals 4 条均被 `parsePersistedForgettingProposal` 接受，损坏条目样例 5 条中仅 1 条合法。

抽查覆盖 ≥10 个夹具（实际覆盖全部 33 个正常/边界夹具 + 损坏重点项）。除已闭合的 U1 外无字段/必填性/枚举偏差。

### 7.2 损坏样例预期错误码核对（抽查 5 项 + 扩展）

| 损坏夹具 | 预期错误码/拒绝行为 | 参照本体源码证据 | 结论 |
|---|---|---|---|
| `corrupted/ledger/dangling-head.json` | `MEMORY_STORE_QUARANTINED` | `contracts.ts:406-424` 枚举含该码；`memory-store.ts:340-347` `readNow` 在 head revision 缺失时返回该码 | 存在且一致 |
| `corrupted/p2/out-of-range-enum.json` | `Error: dao-memory: P2 snapshot context kind is invalid` | `p2-runtime.ts:791` 调用 `assertOneOf(...,'context kind')`；`:781-784` 抛出 ``dao-memory: P2 snapshot ${label} is invalid`` | 存在且一致 |
| `corrupted/working-memory/out-of-range-entry.json` | `TypeError: working memory entry 0 has unsupported kind: system-note` | `working-memory.ts:1135-1140` | 存在且一致 |
| `corrupted/forgetting-proposals/out-of-range-envelope.json` | `Error: dao-memory: forgetting proposal file <path> has no proposals array` | `forgetting-proposals.ts:48-55` | 存在且一致 |
| `corrupted/cold/invalid-json-documents.sqlite` | `MEMORY_COLD_INDEX_CORRUPT`（`cold documents record 'mem:rev-bad-json' holds unparsable JSON`） | `errors.ts:10-15`；`sqlite-store.ts:113-131,144-161` | 存在且一致 |

扩展核对亦一致：`corrupted/agent-state/version-error.json` 对应 `state.ts:150-160,188-193`；`corrupted/p2/version-2.json` 对应 `p2-runtime.ts:919`；`corrupted/cold/truncated-file.sqlite` 实际打开报 `database disk image is malformed`，service 映射 `MEMORY_COLD_INDEX_STALE` 见 `service.ts:230-241`；`corrupted/cold/version-error.sqlite` 实测 `user_version=99`，源码确实不检查 `user_version`。

## 8. 防误覆盖与真实数据分离（通过，附一项过程性说明）

实际执行验证（临时目录 `/workspace/.work/recheck-safety-*`）：

| 测试 | 命令要点 | 实测结果 |
|---|---|---|
| 拒绝绝对路径含 `rust-rewrite-real` | `python3 generate.py --out <tmp>/fixtures/rust-rewrite-real --manifest m1.txt` | 打印 `error: refusing to write into rust-rewrite-real ...`，exit 2，未创建目录 |
| 拒绝非固定种子 | `--out synthetic --seed 1` | `error: --seed must be 20261219...`，exit 2 |
| 拒绝替换无标记非空目录 | `--out occ`（含 `orig.txt`，无 `.synthetic-fixtures.json`） | exit 2，`orig.txt` 保留未改 |
| 标记目录内重建 | `--out synthetic` 连续两次 | exit 0，95 文件，两份清单 `diff` 为空 |
| 合成与真实目录/清单分离 | 交付中无 `rust-rewrite-real`；`.synthetic-fixtures.json` 标记存在；manifest §7.1 明确分离原则 | 合成目录与预留真实目录路径/清单互不覆盖 |
| manifest §7.2 步骤 3 可执行 | 在临时 fake-real 目录执行 `find . -type f ! -name manifest.sha256 -print0 \| sort -z \| xargs -0 sha256sum > manifest.sha256` | exit 0，`sha256sum -c` 全 OK，清单行数为该目录文件数 |
| manifest §7.2 步骤 7 回滚可执行 | 删除 fake-real 中该批 `ledger/` 后重算 `manifest.sha256` | exit 0，清单更新，合成 `index.json` sha256 仍为 `3d704eb8…2c81` 不变 |

**过程性说明（非阻塞）**：§7.2 步骤 5 提出的 `DAO_FIXTURE_ROOT` / `DAO_FIXTURE_SOURCE=real|synthetic` 解析优先级属于后续测试/迁移工具的约定，当前交接物中尚无消费该环境变量的代码，本次无法做运行时验证；后续实现该工具时应单独验收“真实优先、合成回退、打印两者 sha256”。

## 9. 安全（通过）

对共享交付目录（含 `generate.py`、`synthetic/` 全部 JSON/SQLite、`manifests/`、`fixtures-manifest.md`）重新扫描：

- 未发现私钥块（`BEGIN ... PRIVATE KEY`）、常见云/平台令牌（`sk-…`、`AKIA…`、`ghp_…`、`xox?-…`）、赋值型 `password/api_key/secret/token` 字面量。
- 未发现 `.env*`、`.pem`、`.key`、`.pfx` 文件。
- 未发现邮箱地址、真实手机号、身份证号或 `/home/`、`/Users/`、`C:\Users` 等宿主个人路径；长数字命中均为固定合成时间戳。
- 内容统一使用合成标识（`tenant-synth-001`、`session-synth-alpha`、`mem-desk-*`、`synthetic-*` 等），SQLite 内文本亦为合成内容。

复现命令：

```bash
D=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02
grep -rInE 'BEGIN (RSA|OPENSSH|EC|PGP) PRIVATE KEY|sk-[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{20,}|xox[baprs]-|password\s*[:=]|api[_-]?key|secret\s*[:=]' "$D"
find "$D" -iname '.env*' -o -iname '*.pem' -o -iname '*.key' -o -iname '*.pfx'
grep -rInE '/home/|/Users/|C:\\Users' "$D"
```

## 10. 限制与未验证项（如实记录，未放宽断言）

1. **无真实旧数据与 DSH 基线**：无法验证真实旧数据迁移、回滚与真实物理 `per-record` 布局。参照本体未包含外部 `@deepseek-ai/dsh-storage-domain` / `dsh-storage-json` 源码，ledger/erasure/outbox 仅为 `logical-tables-v1` 逻辑表转储，物理分片布局无法伪造或验证；使用合成夹具的迁移结论仍为 L2-受限。**该限制不作为任何缺陷的豁免理由。**
2. **未执行 TS 运行时基线**：本次 schema/错误码核对基于参照本体源码静态核对与独立 Python 校验，未运行 TS 断言或 DSH 基线。
3. **Windows 未实测**：生成、SQLite 字节一致性、路径与文件锁行为仅在 Linux x86_64 实测；Windows 侧未验证，不声称通过。
4. **工作区原路径缺失**：本次环境中 `/workspace/fixtures/rust-rewrite-synthetic/` 与 `/workspace/docs/rust-rewrite/fixtures-manifest.md` 不存在，验证以共享交付目录为准。
5. **§7.2 步骤 5 优先级尚无消费方代码**：见 §8 过程性说明。

## 11. 未闭合项与结论汇总

| 编号 | 状态 | 说明 |
|---|---|---|
| U1（上一轮） | **已闭合** | 5 个边界夹具 `candidate.aliases` 已改为 64 字符；全量 schema 校验 0 错误；manifest §5 / `index.json` 预期与实际一致 |
| 新缺陷 U2 | 无 | 本轮未发现新的未满足项 |

| 任务条款 | 验证结果 |
|---|---|
| 1 取件一致性 | 通过 |
| 2 确定性 | 通过 |
| 3 覆盖完整性 | 通过（U1 已闭合） |
| 4 事实抽查 | 通过（U1 已闭合） |
| 5 防误覆盖与真实数据分离 | 通过（§7 步骤 5 为过程性约定，无消费方代码） |
| 6 安全 | 通过 |
| 7 限制记录 | 已如实记录，未放宽断言 |

**最终判定：通过；未闭合项：无。**
