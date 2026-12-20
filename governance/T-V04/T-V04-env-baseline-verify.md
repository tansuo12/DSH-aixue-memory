# T-V04 T-B01 环境与 DSH 基线准备 独立验证报告

- 任务：T-V04（T-B01 环境与 DSH 基线准备 的独立验证；责任角色：测试，独立于实现者）
- 被验证交付：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B01/`
- 唯一主交付物：`verification/T-V04-env-baseline-verify.md`
- 验证日期：2026-12-20（Asia/Shanghai）
- 验证环境：独立任务沙箱，Linux 6.18.5 x86_64，Debian GNU/Linux 13 (trixie)，glibc 2.41；外网经 `http://127.0.0.1:18080` 代理
- 验证方式：全部结论基于本次独立执行的命令输出，不引用实现方自述；未修改任何被验证交付文件（验证结束时 `sha256sum -c SHA256SUMS.txt` 仍 13/13 OK）

## 1. 结论

**判定：有条件通过。**

- 任务要求的 7 项复核全部通过；交付物内容与独立实测事实一致，未发现阻断缺陷。
- 未闭合项共 4 项，均如实列于 §9：
  - **U1** 许可证清单待用户确认（文档已显式标注，MIT 仅临时策略）；
  - **U2** 无真实 DSH 包基线：目标 commit `f0218723…` 不可达，公开最新 `9e7a095…` 不含 9 个 TS 参照包，原 TS spec/宿主基线仍阻塞；
  - **U3** Windows x64 未实测；
  - **U4** 环境系统级安装未跨任务沙箱持久化（独立沙箱初始无 Node 24、gcc/make 及 `/usr/local/bin` 链接；按交付文档 §8 重装后可完全复现）。
- 条件：U1 由用户确认许可证清单；U2 由用户/上游提供目标 commit 或内部仓库访问；U4 在后续 Rust 任务启动前使用统一镜像或先执行 §8；U3 由用户本地实测。
- 限制如实保留：**Windows 未实测**；**无真实 DSH 包基线**（9 个 TS 参照包仅存在于参照本体）。

### 验收条件独立复核对照

| # | 复核项 | 结果 | 独立证据位置 |
|---|---|---|---|
| 1 | 取件一致性 | 通过 | §2，`sha256sum -c` 13/13 OK |
| 2 | 版本事实（Rust/Node/pnpm/C 链） | 通过 | §3，独立运行命令复现 |
| 3 | edition 2024 smoke | 通过（check/test 均退出 0） | §4，独立重建 crate 实跑 |
| 4 | 审计工具与许可证口径标注 | 通过 | §5，cargo-deny/cargo-audit 实跑 + 文档标注核对 |
| 5 | DSH 基线论断 | 通过（事实一致；无真实 DAO 基线属 U2） | §6，独立 fetch/内容检查 |
| 6 | 失败项记录质量 | 通过（F-03 第 2 条缺原始退出码已披露，见 O1） | §7 |
| 7 | 安全与边界 | 通过 | §8，密钥/.env 扫描 + 只读核对 |

## 2. 取件一致性（通过）

### 2.1 清单、数量、字节数、SHA-256

| 对象 | 实现方申报 | 独立实测 | 结论 |
|---|---|---|---|
| 交付目录文件总数 | 15（13 个内容文件 + `FILES.tsv` + `SHA256SUMS.txt`） | 15 | 一致 |
| `env-baseline.md` 字节数 | 36967 | 36967 | 一致 |
| `env-baseline.md` SHA-256 | `9968290ce4a97a853ab7733b151b39b92ae280f92dbe71f0e92590c74cd1a3d2` | `9968290ce4a97a853ab7733b151b39b92ae280f92dbe71f0e92590c74cd1a3d2` | 一致 |
| `SHA256SUMS.txt` 条目 | 13 条 | 13 条，`sha256sum -c` 全部 `OK`，exit 0 | 一致 |
| `FILES.tsv` 条目 | 13 条（bytes/sha256/path） | 13 条逐项核对，字节数与 SHA-256 全部一致，`bad=0` | 一致 |

- `SHA256SUMS.txt` 与 `FILES.tsv` 列出的 13 个内容文件集合完全一致：`env-baseline.md`、8 个 `evidence/` 顶层文件、4 个 `evidence/smoke-2024/` 源文件；未列出的 2 个文件为清单自身 `FILES.tsv` 与 `SHA256SUMS.txt`（观察项 O2）。
- 文档 §9.2 表列 7 个原始证据文件的字节数与 SHA-256，与实测及 `SHA256SUMS.txt` 一致；`cargo-install.log`（37451 B，`0c0b0e98…`）按文档说明仅列于清单文件，一致。

### 2.2 复现命令

```bash
D=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B01
cd "$D"
find . -type f | sort
find . -type f | wc -l
wc -c env-baseline.md
sha256sum env-baseline.md
sha256sum -c SHA256SUMS.txt; echo "sha_exit=$?"
python3 - <<'PY'
import hashlib, pathlib
bad=0; n=0
for line in open('FILES.tsv', encoding='utf-8').read().splitlines()[1:]:
    b, h, p = line.split('\t'); n += 1
    data = pathlib.Path(p).read_bytes()
    if len(data) != int(b) or hashlib.sha256(data).hexdigest() != h:
        print('MISMATCH', p); bad += 1
print(f'FILES.tsv entries={n} bad={bad}')
PY
```

实测结果：`sha_exit=0`；`FILES.tsv entries=13 bad=0`。

## 3. 版本事实（通过）

### 3.1 独立实测对照

| 组件 | 文档申报 | 独立实测 | 结论 |
|---|---|---|---|
| `rustc --version` | `rustc 1.100.1 (20ddd0171 2026-11-25)` | `rustc 1.100.1 (20ddd0171 2026-11-25)` | 一致 |
| `rustc -vV` | commit `20ddd01716a87c0fcf06ae4752d85a4abc15bcdf`、LLVM 23.1.5 | 同左 | 一致 |
| `cargo --version` | `cargo 1.100.1 (3acc79c0c 2026-11-05)` | `cargo 1.100.1 (3acc79c0c 2026-11-05)` | 一致 |
| `rustup --version` | `rustup 1.29.4 (373310ae7 2026-12-15)` | 同左 | 一致 |
| `rustup toolchain list` | 仅 `1.100.1-x86_64-unknown-linux-gnu (active, default)` | 同左 | 一致 |
| `rustup component list --installed` | `cargo`/`rust-std`/`rustc` | 同左 | 一致 |
| `node --version` | `v24.24.0` | 独立沙箱初始 `v22.23.4`；下载官方 v24.24.0 tarball（SHA-256 `e18f625c…dde17` 与 `SHASUMS256.txt` 一致）解压后 `v24.24.0` | 版本事实可复现；持久化见 U4 |
| `npm --version` | `11.21.3` | 在 Node v24.24.0 下 `11.21.3` | 一致 |
| `pnpm --version` | `10.12.4` | `10.12.4`（默认 Node v22.23.4 与 Node v24.24.0 下均可用，exit 0） | 一致 |
| `gcc --version` | `gcc (Debian 14.2.0-19) 14.2.0` | 独立沙箱初始缺失；按 §8 方式安装 `build-essential` 后同左 | 安装步骤可复现；持久化见 U4 |
| `make --version` | `GNU Make 4.4.1` | 安装后 `GNU Make 4.4.1` | 一致 |
| dpkg 版本 | `build-essential 12.12`、`gcc 4:14.2.0-1`、`libc6-dev 2.41-12+deb13u6`、`make 4.4.1-2` | 同左 | 一致 |
| OS / glibc / git | Debian 13 trixie / glibc 2.41 / git 2.47.3 | 同左 | 一致 |

结论：Rust 1.100.1、Node 24.24.0（≥24.9）、pnpm 10.12.4、C 编译链 14.2.0 / Make 4.4.1 的事实与文档一致。

### 3.2 沙箱持久化说明

- 独立验证沙箱的共享挂载为 `/home/trae` 与 `/trae/shared`；`/home/trae/.cargo/bin/{rustc,cargo,rustup,cargo-deny,cargo-audit}` 与 `/home/trae/.rustup` 可见且可用。
- 系统级路径（`/usr`、`/opt`、`/usr/local/bin`）为各任务沙箱独立：初始状态默认 `node` 为 `v22.23.4`、`gcc`/`cc`/`make` 不存在、`/usr/local/bin/{rustc,cargo}` 链接不存在、无 `/opt/nodejs`。
- 本次为完成独立复核，在验证沙箱内按交付文档 §8 重装 `build-essential` 并下载官方 Node v24.24.0 到 `/workspace/t-v04-node`；安装后版本全部与文档一致。此现象归为 U4（部署条件），不视为文档事实错误。

### 3.3 复现命令

```bash
export PATH=/home/trae/.cargo/bin:$PATH
rustc --version; rustc -vV
cargo --version
rustup --version
rustup toolchain list
rustup component list --installed

# C 编译链（若沙箱初始缺失；与文档 §8.1 一致）
sudo cp /etc/apt/sources.list.d/debian.sources /tmp/debian.sources.bak
sudo sed -i 's|http://mirrors.volces.com/debian|http://deb.debian.org/debian|g' /etc/apt/sources.list.d/debian.sources
PROXY=http://127.0.0.1:18080
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY -o Acquire::ForceIPv4=true update
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY -o Acquire::ForceIPv4=true install -y build-essential
gcc --version | head -1; make --version | head -1

# Node v24.24.0 事实复核（独立于实现方安装）
mkdir -p /workspace/t-v04-node && cd /workspace/t-v04-node
curl -sS -O https://nodejs.org/dist/v24.24.0/node-v24.24.0-linux-x64.tar.xz
curl -sS https://nodejs.org/dist/v24.24.0/SHASUMS256.txt | grep 'node-v24.24.0-linux-x64.tar.xz'
sha256sum node-v24.24.0-linux-x64.tar.xz
tar -xJf node-v24.24.0-linux-x64.tar.xz
export PATH=/workspace/t-v04-node/node-v24.24.0-linux-x64/bin:$PATH
node --version; npm --version; pnpm --version
```

## 4. edition 2024 smoke（通过）

- 在干净目录 `/workspace/t-v04-smoke` 原样复制 `evidence/smoke-2024/{Cargo.toml,rust-toolchain.toml,deny.toml,src/main.rs}` 重建临时 crate（`channel = "1.100.1"`、`edition = "2024"`、`rust-version = "1.100.1"`）。
- `cargo metadata --no-deps --format-version 1`（exit 0）确认字段：`"edition":"2024"`、`"rust_version":"1.100.1"`、`"license":"MIT"`、`"manifest_path":"/workspace/t-v04-smoke/Cargo.toml"`。
- 验证沙箱初始无 C 链接器时，`cargo test` 失败：exit 101，`error: linker 'cc' not found`（环境缺失，已按 §8 安装 `build-essential` 解决；对应 U4）。
- 安装 C 编译链后执行 `cargo clean`、`cargo check`、`cargo test`：

```text
$ cargo check
    Checking edition2024-smoke v0.1.0 (/workspace/t-v04-smoke)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.56s
check_exit=0

$ cargo test
   Compiling edition2024-smoke v0.1.0 (/workspace/t-v04-smoke)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.80s
     Running unittests src/main.rs (target/debug/build/edition2024-smoke/aaad2b13b2a2c8f4/out/edition2024_smoke-aaad2b13b2a2c8f4)

running 1 test
test tests::edition_2024_let_chains_compile_and_pass ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test_exit=0
```

- 额外阴性对照：将同一 crate 的 `edition` 改为 `"2021"` 后 `cargo test` 退出 101，报错 `error: let chains are only allowed in Rust 2024 or later`，证明该测试确实依赖 edition 2024 而非仅编译开关。测试二进制路径哈希 `aaad2b13b2a2c8f4` 与实现方证据日志一致。
- 文档 §3.2 的退出码、输出与 `evidence/smoke-check-test.log` 一致（去除 ANSI 色彩后无实质差异）。

### 复现命令

```bash
mkdir -p /workspace/t-v04-smoke/src && cd /workspace/t-v04-smoke
cp "$D/evidence/smoke-2024/"{Cargo.toml,rust-toolchain.toml,deny.toml} .
cp "$D/evidence/smoke-2024/src/main.rs" src/
export PATH=/home/trae/.cargo/bin:$PATH
rustc --version; cargo --version; rustup toolchain list
cargo metadata --no-deps --format-version 1
cargo clean
cargo check; echo "check_exit=$?"
cargo test;  echo "test_exit=$?"

# 阴性对照
cp -r /workspace/t-v04-smoke /workspace/t-v04-ed2021
cd /workspace/t-v04-ed2021 && rm -rf target
sed -i 's/edition = "2024"/edition = "2021"/' Cargo.toml
cargo test; echo "ed2021_test_exit=$?"
```

## 5. cargo-deny 与 cargo-audit（通过）

### 5.1 工具可运行性与真实输出

| 检查 | 独立实测 | 结论 |
|---|---|---|
| `cargo deny --version` | `cargo-deny 0.22.3`，exit 0 | 与文档一致 |
| `cargo deny --log-level info check`（带 `deny.toml`） | 使用 `/workspace/t-v04-smoke/deny.toml`；`advisories ok`、`bans ok`、`licenses ok (0 errors, 0 warnings, 1 notes)`、`sources ok`；exit 0 | 与文档一致 |
| `cargo audit --version` | `cargo-audit-audit 0.23.0`，exit 0 | 与文档一致 |
| `cargo audit` | 加载 1663 条 advisory，扫描 1 crate 依赖，exit 0 | 与文档一致 |
| `cargo audit --json` | exit 0；`"advisory-count":1663`、`"last-commit":"c5d0516f42507460e57f18636b3dccc07e4344cb"`、`"vulnerabilities":{"found":false,"count":0,"list":[]}`；与 `evidence/cargo-audit.json` 内容一致 | 与文档一致 |
| F-04 复现（无 `deny.toml`） | exit 4；`WARN unable to find a config path, falling back to default config`；`error[rejected]: failed to satisfy license requirements`、`rejected: license is not explicitly allowed`、`licenses FAILED` | 与文档 F-04 一致 |

### 5.2 许可证口径标注核对

- `env-baseline.md` 在 §1（第 20、31 行）、§3.1 注释（第 227 行）、§4.2（第 308 行）、§4.3 结论（第 364 行）、§6 F-04 下一步（第 484 行）、§7.2（第 491 行）、§8.4 注释（第 612 行）、§8.8 表（第 711 行）、§10.2（第 756 行）均显式写明「许可证清单待用户确认」，并说明当前 `deny.toml` 的 `allow = ["MIT"]` 仅为临时策略。
- `evidence/smoke-2024/deny.toml` 首行注释同样标注「临时策略：许可证口径暂按 MIT（待用户确认）」。
- 未发现把 MIT 当作已确认许可证清单的表述；`cargo-audit` 使用默认策略亦已写明。**通过。**

### 复现命令

```bash
cd /workspace/t-v04-smoke
export PATH=/home/trae/.cargo/bin:$PATH
cargo deny --version
cargo deny --log-level info check; echo "deny_exit=$?"
cargo audit --version
cargo audit; echo "audit_exit=$?"
cargo audit --json

# F-04：无 deny.toml 的干净 crate
mkdir -p /workspace/t-v04-noconfig/src && cd /workspace/t-v04-noconfig
cp /workspace/t-v04-smoke/Cargo.toml /workspace/t-v04-smoke/rust-toolchain.toml .
cp /workspace/t-v04-smoke/src/main.rs src/
cargo deny check; echo "deny_noconfig_exit=$?"

grep -n '待用户确认\|临时策略\|许可证清单' "$D/env-baseline.md"
```

## 6. DSH 基线（通过；无真实参照本体基线属 U2）

### 6.1 目标 commit 不可达（独立复现）

| 命令 | 退出码 | 实测输出/错误全文 |
|---|---|---|
| `git fetch --depth 1 origin f021872327827989da576a8d7e58def98444ec55` | 128 | `致命错误：远程错误：upload-pack: not our ref f021872327827989da576a8d7e58def98444ec55`（本机 `LC_ALL=zh_CN.UTF-8` 本地化输出；等价英文为 `fatal: remote error: upload-pack: not our ref f021872327827989da576a8d7e58def98444ec55`） |
| `curl -sS -o /dev/null -w '%{http_code}' https://github.com/deepseek-ai/deepseek-harness` | 0 | `200` |
| `curl -sS -o /dev/null -w '%{http_code}' https://github.com/deepseek-ai/deepseek-harness/commit/f021872327827989da576a8d7e58def98444ec55` | 0 | `404` |
| `git ls-remote --heads origin` | 0 | `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b\trefs/heads/master` |
| `git ls-remote --tags origin \| wc -l` | 0 | `52` |
| `git cat-file -t f021872327827989da576a8d7e58def98444ec55` | 128 | `致命错误：git cat-file: could not get object info` |

结论：目标 commit `f021872327827989da576a8d7e58def98444ec55` 确实不可达，与文档 §5.2、F-01 一致。

### 6.2 替代 commit 真实存在且不含 9 个 TS 参照包

- 独立浅克隆官方仓库到 `/workspace/t-v04-dsh`，`git fetch --depth 1 origin master` exit 0，`git checkout FETCH_HEAD` 后：
  - `git rev-parse HEAD` → `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`
  - `git log -1 --format='%H%n%ci%n%s'` → commit 时间 `2026-12-17 19:31:37 +0800`，主题 `Merge pull request #10732 from deepseek-harness/worktree-sync-release-dsh-0.3.0-0.3.0-rc.4-to-master`
  - `git status --short` 为空（未修改源码）
- 内容检查：
  - `git ls-tree --name-only HEAD packages/experimental/ | wc -l` → `83`
  - `git ls-tree --name-only HEAD packages/experimental/ | grep -i dao | wc -l` → `0`
  - `git ls-tree -r --name-only HEAD | grep -E 'packages/experimental/(dao|client-ui-dao)|docs/plans/.*dao' | wc -l` → `0`
  - `git ls-tree --name-only HEAD docs/ | grep -c '^docs/plans'` → `0`
  - 根 `package.json`：`version` `0.3.0-rc.4`、`packageManager` `pnpm@11.28.5`、`engines.node` `^24.22.3 || >=26.13.1`
- 参照本体独立核对：解压共享目录中的 `dao-rust-handoff-2026-12-19.zip` 至 `/workspace/t-v04-handoff`，按 `MANIFEST.json` 逐文件校验：`manifest_count=282 ok=282 missing=0 mismatch=0`；`source.commit = f021872327827989da576a8d7e58def98444ec55`；`find . -path '*/package.json' -not -path '*/node_modules/*' | wc -l` → `9`（9 个 TS 参照包）。

### 6.3 文档是否把替代版本当等价基线

- 文档 §5.4 明确指出：替代 commit 与目标 commit 不是同一提交；公开最新 `0` 个 `dao-*` 包、无 `docs/plans`、版本线不同；**DAO 重写的行为基线仍为参照本体（源 commit `f0218723…`）**，官方最新仅作公开参考快照，不得替代，也无法在其上运行原 TS 80 个 spec 或搭建 Q5 要求的可运行宿主基线。
- 未发现静默替换或把 `9e7a095…` 表述为等价基线的文字。**通过。**

### 6.4 复现命令

```bash
rm -rf /workspace/t-v04-dsh && mkdir /workspace/t-v04-dsh && cd /workspace/t-v04-dsh
git init -q
git remote add origin https://github.com/deepseek-ai/deepseek-harness.git
git fetch --depth 1 origin f021872327827989da576a8d7e58def98444ec55; echo "fetch_target_exit=$?"
curl -sS -o /dev/null -w 'repo=%{http_code}\n' https://github.com/deepseek-ai/deepseek-harness
curl -sS -o /dev/null -w 'commit=%{http_code}\n' https://github.com/deepseek-ai/deepseek-harness/commit/f021872327827989da576a8d7e58def98444ec55
git ls-remote --heads origin
git ls-remote --tags origin | wc -l
git fetch --depth 1 origin master
git checkout -q FETCH_HEAD
git rev-parse HEAD
git log -1 --format='%H%n%ci%n%s'
git cat-file -t f021872327827989da576a8d7e58def98444ec55; echo "cat_file_exit=$?"
git ls-tree --name-only HEAD packages/experimental/ | wc -l
git ls-tree --name-only HEAD packages/experimental/ | grep -i dao | wc -l
git ls-tree -r --name-only HEAD | grep -E 'packages/experimental/(dao|client-ui-dao)|docs/plans/.*dao' | wc -l
git show HEAD:package.json | grep -E '"version"|"node"|"packageManager"'
git status --short

# 参照本体
rm -rf /workspace/t-v04-handoff && mkdir /workspace/t-v04-handoff && cd /workspace/t-v04-handoff
unzip -q /trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/dao-rust-handoff-2026-12-19.zip
python3 - <<'PY'
import json, hashlib, pathlib
m = json.load(open('MANIFEST.json'))
ok = miss = bad = 0
for f in m['files']:
    p = pathlib.Path(f['path'])
    if not p.exists(): miss += 1
    elif hashlib.sha256(p.read_bytes()).hexdigest() != f['sha256']: bad += 1
    else: ok += 1
print(f'manifest_count={len(m["files"])} ok={ok} missing={miss} mismatch={bad}')
print('source_commit=', m['source']['commit'])
PY
find . -path '*/package.json' -not -path '*/node_modules/*' | wc -l
```

## 7. 失败项记录质量（通过，附 1 条轻微观察）

| 项 | 命令 | 退出码 | stderr 摘录 | 环境信息 | 已尝试修复 | 独立核验结论 |
|---|---|---|---|---|---|---|
| F-01 DSH 目标 commit 不可达 | 有 | 128 | 有（`upload-pack: not our ref ...`） | 有（主机/OS/git/远程/代理/页面 200） | 有（commit 页面 404、cat-file、ls-remote、浅克隆检查） | 独立复现完全一致（§6.1） |
| F-02 rustup 阿里云镜像缺 1.100.1 | 有 | 1 | 有（404 URL 与错误） | 有（预置镜像环境变量、代理、官方源 200） | 有（覆盖为 static.rust-lang.org 后安装成功） | 独立复核镜像 URL 返回 404、官方 channel 返回 200；修复方向合理 |
| F-03 apt 源不可达与 sudo 丢代理 | 有（3 条子命令） | 子项 1 为 0；子项 2 **原始退出码缺失但已如实披露**；子项 3 为失败记录 | 有（volces 不可达/超时、无候选包、deb.debian.org 连接失败） | 有（Debian 13、代理仅对普通用户生效、sudo env_reset、IPv6 不可达） | 有（备份源、改 deb.debian.org、sudo -E 显式代理，安装成功） | 复现路径有效：按同法在验证沙箱 apt 安装成功；缺码问题属观察项 O1，未伪造 |
| F-04 cargo-deny 默认配置拒绝 MIT | 有 | 4 | 有（无配置告警、`license is not explicitly allowed`、`licenses FAILED`） | 有（OS、版本、crate 路径） | 有（写临时 deny.toml，allow MIT，重跑 exit 0） | 独立复现 exit 4 与错误文本完全一致（§5.1） |

- 未发现含糊其辞、隐瞒失败或伪造退出码的表述；F-03 子项 2 明确写明"经 `| tail` 管道未保留原始退出码；按失败处理并记录，未伪造码值"，属于如实披露。

## 8. 安全与边界（通过）

- **密钥/敏感信息**：对交付目录全文检索 `api key|secret|password|token|BEGIN (RSA|OPENSSH|PRIVATE)|sk-...`、`AKIA...|ghp_...|authorization:|bearer|-----BEGIN`，零命中；无 `.env*` 文件。
- **个人数据**：仅出现通用服务路径（`/home/trae`、`/workspace`）与参照本体 MANIFEST 记录的源路径元数据 `D:\deepseek`；未发现个人信息或未脱敏日志。
- **DSH 源码与主仓库根**：交付内容仅包含环境报告与证据，无 DSH 源码修改；独立验证中浅克隆的 `/workspace/t-v04-dsh` 保持 `git status --short` 为空；共享 `rust-rewrite` 树内无 `.git` 目录；交付目录在验证前后 `sha256sum -c SHA256SUMS.txt` 均为 13/13 OK，未被修改。
- 说明：实现方私有工作区不在本沙箱可见范围，以上基于共享交付目录、共享 `rust-rewrite` 树及独立复核结果核对。

## 9. 未闭合项、限制与复现命令

### 9.1 未闭合项

| 编号 | 未闭合项 | 性质 | 复现/核对命令 |
|---|---|---|---|
| U1 | 许可证清单待用户确认；当前 `allow = ["MIT"]` 仅为临时策略 | 外部决策闸门（文档已显式标注） | `grep -n '待用户确认' "$D/env-baseline.md"`；`cat "$D/evidence/smoke-2024/deny.toml"` |
| U2 | 无真实 DSH 包基线：目标 commit `f0218723…` 不可达，公开最新 `9e7a095…` 无 9 个 TS 参照包；原 TS spec/Q5 宿主基线仍阻塞 | 外部依赖（需用户/上游提供目标 commit 或内部仓库） | 见 §6.4 全套命令（目标 fetch exit 128、`dao` 匹配 0、参照本体 9 个 `package.json`） |
| U3 | Windows x64 未实测 | 已知限制（文档 §7.1 已标注） | 在 Windows 本地按文档 §8 复测后反馈 |
| U4 | 环境系统级安装未跨任务沙箱持久化：新沙箱初始默认 Node `v22.23.4`、无 `gcc`/`cc`/`make`、无 `/usr/local/bin/{rustc,cargo,rustup}` 链接与 `/opt/nodejs` | 部署/平台条件（文档 §8 已给重装步骤） | 新沙箱执行 `node --version`（`v22.23.4`）、`gcc --version`（`command not found`）、`ls /usr/local/bin/rustc`（不存在）；按 §8 安装后全部一致 |

### 9.2 轻微观察项（不构成未闭合阻断）

- **O1**：F-03 子项 2（`sudo apt-get install -y build-essential`）缺少原始退出码，原因是经 `| tail` 管道丢失；实现方已如实披露未伪造，后续取证建议避免用管道吞掉退出码（可用 `set -o pipefail` 或 `PIPESTATUS[0]`）。
- **O2**：`FILES.tsv` 与 `SHA256SUMS.txt` 均列出 13 个内容文件，不含自身；`FILES.tsv` 也未列 `SHA256SUMS.txt`（目录实际 15 文件）。文档 §9.1 已完整列出 15 个对象，`sha256sum -c` 13/13 OK，属口径说明而非缺陷。
- **O3**：文档 §2.2 的"干净环境复核"（`env -i HOME=/home/trae PATH=/usr/local/bin:/usr/bin:/bin`）未存入 `evidence/env-versions.txt`，仅出现在报告正文；不影响版本事实结论，但证据可追溯性可再加强。
- **O4**：当前 `pnpm 10.12.4` 与公开 DSH 根清单声明的 `pnpm@11.28.5` 不一致；文档 §7.4 已标注，仅在后续运行公开仓工具链时可能需要升级。

### 9.3 限制声明

- **Windows 未实测**：本次及 T-B01 均仅在 Linux x64 执行；Windows 安装/构建由用户本地实测。
- **无真实 DSH 包基线**：公开官方仓库最新不含参照本体；行为基线只能依赖参照本体（源 commit `f0218723…`），无法在真实 DSH 宿主上运行原 TS spec。
- 验证在独立任务沙箱执行（网络经代理；`LC_ALL=zh_CN.UTF-8` 无对应 locale，会打印 setlocale 警告，不影响命令结果）；被验证文件为共享交付目录副本；实现方私有工作区不可直接观察。

## 10. 独立验证声明

本报告全部结论基于测试角色在独立沙箱中亲自执行的命令输出，未引用实现方自述作为证据；未修改被验证交付物、DSH 源码或主仓库根。
