# T-V10 独立验证报告：T-I10 工作区骨架与依赖预算

| 项 | 值 |
|---|---|
| 任务卡 | T-V10 — T-I10 工作区骨架与依赖预算的独立验证 |
| 责任角色 | 测试（独立于实现者） |
| 被验证交付物 | `/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-I10/`（37 文件 / 172243 字节） |
| 唯一主交付物 | `verification/T-V10-workspace-skeleton-verify.md`（本文件） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 执行环境 | 新任务沙箱，Linux 6.18.5 x86_64，Debian GNU/Linux 13 (trixie)；开工时默认 Node v22.23.4、无 gcc/make、无 PATH 中的 rustc/cargo；按 T-B01 `env-baseline.md` §8 复现后：rustc/cargo 1.100.1、gcc 14.2.0、make 4.4.1、Node v24.24.0、cargo-deny 0.22.3、cargo-audit 0.23.0 |
| 结论 | **通过**（9 项验证全部通过，0 个验收失败项；4 项已如实记录的非阻塞未闭合项，另附 1 项沙箱范围说明） |

---

## 1. 结论

**通过。** 本次全部结论来自验证方在本沙箱独立执行的命令与退出码，未引用实现方自述。

- 取件：37 文件 / 172243 字节与申报一致；`SHA256SUMS.txt` 35/35 OK；`FILES.tsv` 35 行逐项字节数与 SHA-256 一致，无缺失/多余。
- 结构：核心 `crates/core/dao-core`、适配 `crates/adapters/{dao-ipc-protocol,dao-plugin-sidecar}`、可执行 `crates/bins/dao-standalone` 三层分目录；`rust-toolchain.toml` 为 `channel = "1.100.1"`；4 个成员 `Cargo.toml` 均为 `edition = "2024"`、`rust-version = "1.100.1"`、`license = "MIT"`，`cargo metadata --locked` 生效值与之一致。
- 构建与测试：补丁在空 git 仓库 `git apply --check` / `git apply` 均退出 0；`cargo check --workspace --all-targets --locked` 退出 0；`cargo test --workspace --locked` 退出 0，**4 个 crate 各 1 passed（共 4 passed，0 failed）**，doc-tests 0 failed。
- 依赖预算：独立统计第三方直接运行时依赖 **0**（上限 10）、唯一外部传递依赖 **0**（上限 60）；`deny.toml` 明确禁止 `tokio`/`sqlx`/`napi`/`napi-derive`，清单与 lock 中无这些名字；补丁无 `package.json`/TS 文件，UI 新增运行时 npm 依赖 **0**。
- unsafe 门禁：4 个 crate 根部均有 `#![forbid(unsafe_code)]`；独立 `grep -RInw 'unsafe' crates --include='*.rs'` 命中 **0**（退出 1）；`unsafe` 字样仅出现在 4 条 `forbid(unsafe_code)` 属性中；无任何 `unsafe` 代码块，不存在绕借用检查。
- 审计：`cargo-deny 0.22.3` 退出 0（advisories/bans/licenses/sources 全部 ok；licenses 4 notes 对应 4 个工作区 MIT 包）；`cargo-audit 0.23.0` 退出 0（扫描 4 个 lockfile 包，0 漏洞）；文档多处明确标注「许可证清单待用户确认」，未将临时 MIT 白名单说成已确认。
- CI 与许可证：`.github/workflows/ci.yml` 仅 `linux-x64` 一个 job（`runs-on: ubuntu-latest`），无 Windows runner/matrix；`LICENSE` 为 MIT，版权行 `Copyright (c) 2026 DSH-DAO`，联系方式行 `Contact: aixue.me/583208922@qq.com`。
- 边界与安全：骨架 Rust 源码共 81 行，仅常量、空 `main` 与占位自检，无错误码/配置/存储/协议实现等业务逻辑；无密钥、`.env`、个人数据（`LICENSE`/`README` 中的邮箱为用户指定联系方式）；补丁 20 个文件全部为 `new file`，0 删除/0 修改，无路径穿越。
- 限制如实记录：Windows 未实测、许可证清单待用户确认、环境不跨沙箱、pnpm 10.12.4 不满足公开 DSH `pnpm@11.28.5` 均在文档中有明确记录。

---

## 2. 环境准备与版本记录（按 T-B01 §8 独立执行）

新沙箱初始状态：`node v22.23.4`；`rustc`/`cargo`/`gcc`/`make` 不在 PATH。已按基线复现：

1. **C 编译链**：备份并切换 `/etc/apt/sources.list.d/debian.sources` 至 `http://deb.debian.org/debian*`，用 `sudo -E apt-get -o Acquire::http::Proxy=http://127.0.0.1:18080 -o Acquire::https::Proxy=http://127.0.0.1:18080 update` 与 `install -y build-essential`，退出码 0；得到 `gcc (Debian 14.2.0-19) 14.2.0`、`GNU Make 4.4.1`。
2. **Rust 1.100.1**：沙箱 `/home/trae/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu` 已存在，`/home/trae/.cargo/bin` 下含 `rustc`/`cargo`/`rustup`/`cargo-deny`/`cargo-audit`；按 §8 链接至 `/usr/local/bin` 后实测 `rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`，`rustup toolchain list` 仅 `1.100.1-x86_64-unknown-linux-gnu (active, default)`。未更换其他 Rust 版本。
3. **Node ≥ 24.9**：下载 `node-v24.24.0-linux-x64.tar.xz`，核对 `sha256sum` 与官方 `SHASUMS256.txt` 一致（`e18f625c59096773a08eabc889e41a9b44a265478ca3ad36441b66f8216dde17`，`sha256sum -c` OK），解压 `/opt/nodejs` 并链接 `/usr/local/bin`；实测 `node v24.24.0`、`npm 11.21.3`、`pnpm 10.12.4`。
4. **工具版本**（实测）：

```text
rustc 1.100.1 (20ddd0171 2026-11-25)
cargo 1.100.1 (3acc79c0c 2026-11-05)
rustup toolchain list -> 1.100.1-x86_64-unknown-linux-gnu (active, default)
gcc (Debian 14.2.0-19) 14.2.0
GNU Make 4.4.1
node v24.24.0
npm 11.21.3
pnpm 10.12.4
python3 3.13.5
cargo-deny 0.22.3
cargo-audit-audit 0.23.0
```

> 环境说明：`LC_ALL=zh_CN.UTF-8` 无 locale 会打印 `setlocale` 告警，不影响命令退出码与结果。外部网络经 `http://127.0.0.1:18080` 代理可达。

---

## 3. 逐项验证结果

### 3.1 取件（文件数 / 字节 / SHA-256 / FILES.tsv）

独立命令与结果：

```bash
cd /trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-I10
find . -type f | wc -l                      # 37
find . -type f -printf '%s\n' | awk '{s+=$1} END{print s}'   # 172243
sha256sum -c SHA256SUMS.txt                 # 35 OK, exit=0
sha256sum workspace-skeleton.md T-I10-workspace-skeleton.patch
# 4a1aef82fa88fe5103460536274c03aa386953b2c3acb0ab0582f4dac79d8098  workspace-skeleton.md
# 09e56adfcbf27040ad088d187760783946920fb1d05b3ab37f7a572a8a1fd5e1  T-I10-workspace-skeleton.patch
```

- 文件数 37、总字节 172243，与任务申报一致。
- `workspace-skeleton.md` SHA-256 `4a1aef82…`、补丁 SHA-256 `09e56adf…` 与申报一致。
- `FILES.tsv`（35 条数据行，另加 `FILES.tsv` 与 `SHA256SUMS.txt` 共 37 文件）逐项复算：字节数/哈希 **mismatch=0**，TSV 与磁盘文件集合差集均为空。
- 交付根目录 `workspace-skeleton.md` 与 `skeleton/docs/rust-rewrite/workspace-skeleton.md` 哈希一致。

**结果：通过。**

### 3.2 结构与清单元数据

```text
crates/core/dao-core/                  # 核心
crates/adapters/dao-ipc-protocol/      # 适配
crates/adapters/dao-plugin-sidecar/    # 适配
crates/bins/dao-standalone/            # 可执行
```

- `rust-toolchain.toml`：`channel = "1.100.1"`、`profile = "minimal"`（`tomllib` 解析确认）。
- 在干净目录内 `rustup show active-toolchain` 输出：`1.100.1-x86_64-unknown-linux-gnu (overridden by '/workspace/t-v10-clean/rust-toolchain.toml')`。
- 4 个成员 `Cargo.toml` 均有 `edition = "2024"`、`rust-version = "1.100.1"`、`license = "MIT"`、`publish = false`。
- `cargo metadata --format-version 1 --locked` 生效值（共 4 packages / 4 workspace_members / external 0）：

```text
dao-core 0.1.0 edition=2024 rust_version=1.100.1 license=MIT deps=[]
dao-ipc-protocol 0.1.0 edition=2024 rust_version=1.100.1 license=MIT deps=['dao-core']
dao-plugin-sidecar 0.1.0 edition=2024 rust_version=1.100.1 license=MIT deps=['dao-core','dao-ipc-protocol']
dao-standalone 0.1.0 edition=2024 rust_version=1.100.1 license=MIT deps=['dao-core','dao-ipc-protocol']
```

**结果：通过。**

### 3.3 补丁应用、构建与测试

独立命令与结果：

```bash
rm -rf /workspace/t-v10-clean && mkdir -p /workspace/t-v10-clean && cd /workspace/t-v10-clean
git init -q
git apply --check "$DELIVERY/T-I10-workspace-skeleton.patch"   # check_exit=0
git apply "$DELIVERY/T-I10-workspace-skeleton.patch"           # apply_exit=0
diff -rq --exclude=.git /workspace/t-v10-clean "$DELIVERY/skeleton"   # diff_exit=0（无差异）
cargo clean
cargo check --workspace --all-targets --locked                 # check_exit=0
cargo test --workspace --locked                                # test_exit=0
```

构建/测试关键输出：

```text
cargo check: Checking dao-core/dao-ipc-protocol/dao-standalone/dao-plugin-sidecar
             Finished `dev` profile ... exit=0

cargo test:
running 1 test / test tests::manifest_pins_toolchain_and_edition_2024 ... ok    (dao-core)
running 1 test / test tests::manifest_pins_toolchain_and_links_core ... ok      (dao-ipc-protocol)
running 1 test / test tests::manifest_pins_toolchain_and_links_layers ... ok    (dao-plugin-sidecar)
running 1 test / test tests::manifest_pins_toolchain_and_links_layers ... ok    (dao-standalone)
Doc-tests dao_core / dao_ipc_protocol: 0 passed; 0 failed
test_exit=0；独立 grep '^test .* ok$' 计数 = 4
```

与实现方申报一致：4 个 crate 各 1 passed；补丁应用后目录与 `skeleton/` 逐字节一致。

**结果：通过。**

### 3.4 依赖预算与禁用依赖

独立统计（`cargo metadata --locked` + `cargo tree` + 直接解析）：

```text
$ cargo tree --workspace --edges normal --locked     # exit=0
dao-core
dao-ipc-protocol -> dao-core
dao-plugin-sidecar -> dao-core, dao-ipc-protocol
dao-standalone -> dao-core, dao-ipc-protocol
# 仅 4 个工作区成员，无任何第三方 crate

$ cargo tree --workspace --locked                    # 含全部边，仍仅 4 个工作区成员
```

独立 Python 统计 `cargo metadata --locked`：

```text
total_packages 4 / workspace_members 4 / external 0
normal_edges 5（全部为工作区内部路径依赖）
declared_dependencies_total 5，全部 kind=None 且目标为工作区成员
```

- `python3 scripts/check-deps.py`：退出 0；`direct_runtime_dependencies=0 (limit=10)`、`transitive_dependencies_unique_external=0 (limit=60)`、`forbidden_dependencies=none`、`RESULT=PASS`。
- `deny.toml` 经 `tomllib` 独立解析：`licenses.allow = ["MIT"]`；`bans.deny = ["tokio", "sqlx", "napi", "napi-derive"]`；`bans.wildcards = "deny"`；`sources` 仅允许 crates.io、`unknown-registry = "deny"`、`unknown-git = "deny"`。
- 禁用依赖扫描：`grep -RInE '\b(tokio|sqlx|napi|napi-derive)\b' Cargo.toml Cargo.lock crates --include='*.toml' --include='Cargo.lock'` 无命中（仅 `deny.toml` 与文档中的禁用声明文字，不属于依赖引入）。
- UI 侧：补丁 20 个文件均无 `package.json`、无 TS/JS 文件；在干净目录 `find . -name package.json -not -path './target/*'` 无输出；无 npm 运行时依赖新增。

**结果：通过（直接 0/10，传递 0/60，禁用项 0，UI 新增 npm 依赖 0）。**

### 3.5 unsafe 门禁

```bash
grep -RIn 'forbid(unsafe_code)' crates
# crates/core/dao-core/src/lib.rs:5
# crates/adapters/dao-ipc-protocol/src/lib.rs:5
# crates/adapters/dao-plugin-sidecar/src/main.rs:4
# crates/bins/dao-standalone/src/main.rs:4

grep -RInw 'unsafe' crates --include='*.rs'   # 无命中，exit=1（0 处 unsafe 记号）
bash scripts/check-unsafe.sh                  # RESULT=PASS, exit=0
```

- 独立 `grep -RIn 'unsafe' crates --include='*.rs' | wc -l` 为 4，全部位于上述 4 条 `#![forbid(unsafe_code)]` 属性的 `unsafe_code` 子串中，非 `unsafe` 代码块或关键字；按记号 `-w` 统计为 0。
- 骨架中不存在任何 `unsafe {}` 块或 `unsafe fn/impl/trait`，不存在用 `unsafe` 绕借用检查的情形。

**结果：通过。**

### 3.6 审计（cargo-deny / cargo-audit）与许可证标注

```text
$ cargo deny --version     -> cargo-deny 0.22.3
$ cargo deny --log-level info check   # exit=0
 advisories ok: 0 errors, 0 warnings, 0 notes
       bans ok: 0 errors, 0 warnings, 0 notes
   licenses ok: 0 errors, 0 warnings, 4 notes
    sources ok: 0 errors, 0 warnings, 0 notes

$ cargo audit --version    -> cargo-audit-audit 0.23.0
$ cargo audit              # exit=0
 Loaded 1663 security advisories
 Scanning Cargo.lock for vulnerabilities (4 crate dependencies)

$ cargo audit --json       # json_exit=0
 lockfile {'dependency-count': 4}
 vulnerabilities {'found': False, 'count': 0, 'list': []}
```

文档标注核对：`workspace-skeleton.md` 在 §1、§5.2、§5.3 输出、§6 开头与结论、§11 第 1 条均明确写有「许可证清单待用户确认」；`deny.toml` 与 `README.md` 也注明当前仅为 MIT 白名单临时口径；`scripts/check-deps.py` 输出 `external_license_inventory=... (license list pending user confirmation)`。未发现将临时 MIT 白名单表述为「已确认」的语句。

**结果：通过。**

### 3.7 CI 与许可证文件

- `.github/workflows/ci.yml`：`jobs` 下仅 `linux-x64` 一个 job，`runs-on: ubuntu-latest`；无 `windows` runner、无 `matrix`；`on: push, pull_request`；`permissions: contents: read`；步骤覆盖 check/test、check-deps、check-unsafe、cargo-deny、cargo-audit。`grep -ni windows` 仅命中一条说明「Windows x64 不纳入 CI，待用户本地实测」的注释。
- `LICENSE`：
  - 第 1 行 `MIT License`；
  - 第 3 行 `Copyright (c) 2026 DSH-DAO`；
  - 第 4 行 `Contact: aixue.me/583208922@qq.com`（含用户指定联系方式）。

**结果：通过。**

### 3.8 边界与安全

- **无业务逻辑**：4 个 Rust 源文件共 81 行，内容仅为模块文档注释、`#![forbid(unsafe_code)]`、`CRATE_NAME`/`CORE_CRATE_NAME` 常量、空 `fn main() {}` 与清单/分层占位测试；`grep -RInE '(struct|enum|trait|impl|fn [a-z_]+\([^)]*\) ->|Error|Config|Store|Protocol|sqlite)' crates` 仅命中两处文档注释/描述中的 `JSON-RPC 协议` 字样，无错误码、配置、存储、协议实现。
- **无敏感信息**：`grep -RInE '(API_KEY|SECRET|PASSWORD|BEGIN .*PRIVATE KEY|sk-[A-Za-z0-9]|ghp_|AKIA|\.env)' skeleton` 无命中；无 `.env*`、`*.key`、`*.pem`；邮箱仅出现在 `LICENSE` 与 `README.md` 的用户指定联系方式行，属要求内容。
- **补丁范围**：`grep -E '^(diff --git|new file mode|deleted file mode|rename )' T-I10-workspace-skeleton.patch` 显示 20 个 `diff --git`、20 个 `new file mode 100644/100755`、0 个删除/修改/重命名；无非 `a/`、`b/` 路径、无 `../`、无 `/workspace`、`/etc` 等外部绝对路径；20 个新文件均在自包含骨架路径内。
- **主仓库根**：当前沙箱未接入主仓库，无法对照主仓库工作树；但补丁只新增文件、不修改/删除任何已有文件，且已按任务要求验证其可干净应用到空 git 仓库（见 3.3）。补丁仅供空仓库或主仓库功能分支/工作树使用，未修改主仓库根（沙箱范围说明见 U-05）。

**结果：通过。**

### 3.9 限制如实记录

| 限制项 | 文档记录位置（独立 grep 核对） | 核对结果 |
|---|---|---|
| Windows x64 未实测、未纳入 CI | `workspace-skeleton.md` §1 第 5 条、§7、§11 第 2 条；`README.md` 约束说明；`ci.yml` 注释 | 已如实标注，无「Windows 已通过」表述 |
| 许可证清单待用户确认（当前仅临时 MIT 白名单） | `workspace-skeleton.md` §1、§5.2、§6、§11 第 1 条；`deny.toml` 注释；`README.md`；`check-deps.py` 输出 | 已如实标注 |
| 系统级安装不跨任务沙箱保留 | `workspace-skeleton.md` §2 末条、§9.1、§11 第 5 条 | 已如实标注，并给出重装步骤 |
| pnpm 10.12.4 不满足公开 DSH 的 `pnpm@11.28.5` | `workspace-skeleton.md` §2、§9.1 末段、§11 第 4 条；`README.md` 未声称满足 | 已如实标注，未声称满足 |

**结果：通过。**

---

## 4. 未闭合项（均非 T-I10 阻塞项，已如实记录）

| 编号 | 未闭合项 | 状态/影响 | 复核命令 |
|---|---|---|---|
| U-01 | Windows x64 未实测，且不纳入 CI | 仅 Linux x64 验证；Windows 需用户本地实测（本沙箱为 Linux） | `grep -ni windows .github/workflows/ci.yml`；`grep -n 'Windows' docs/rust-rewrite/workspace-skeleton.md` |
| U-02 | 许可证清单待用户确认 | 当前 `deny.toml` 仅临时 `allow = ["MIT"]`；引入第三方依赖前须用户确认 | `grep -n '许可证清单待用户确认' deny.toml README.md docs/rust-rewrite/workspace-skeleton.md` |
| U-03 | 系统级安装不跨任务沙箱保留 | 每个新沙箱需按 T-B01 §8 / T-I10 §9.1 重装 gcc/make、Rust、Node | 新沙箱直接执行 `rustc --version`、`gcc --version`（预期 command not found，安装后恢复） |
| U-04 | pnpm 10.12.4 不满足公开 DSH `pnpm@11.28.5` | 本骨架不使用 pnpm；后续 UI/DSH 集成任务需另行评估升级 | `pnpm --version`（输出 `10.12.4`）；对照 `workspace-skeleton.md` §11 第 4 条 |
| U-05 | 主仓库尚未接入，本次仅空仓库验证补丁应用 | 无法对照主仓库工作树；补丁本身只新增 20 文件、0 删除/修改，无越界路径 | 在干净空仓库执行 `git init -q && git apply --check "$PATCH"`（退出 0） |

---

## 5. 复现命令汇总（验证方实际执行）

```bash
# 0) 环境（T-B01 §8）
export PATH=/usr/local/bin:$PATH
rustc --version && cargo --version && node --version && gcc --version | head -1
cargo deny --version && cargo audit --version

# 1) 取件
cd "$DELIVERY"   # /trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-I10
find . -type f | wc -l
find . -type f -printf '%s\n' | awk '{s+=$1} END{print s}'
sha256sum -c SHA256SUMS.txt
sha256sum workspace-skeleton.md T-I10-workspace-skeleton.patch

# 2) 干净应用与构建测试
rm -rf /workspace/t-v10-clean && mkdir -p /workspace/t-v10-clean && cd /workspace/t-v10-clean
git init -q
git apply --check "$DELIVERY/T-I10-workspace-skeleton.patch"; echo "check_exit=$?"
git apply "$DELIVERY/T-I10-workspace-skeleton.patch"; echo "apply_exit=$?"
diff -rq --exclude=.git /workspace/t-v10-clean "$DELIVERY/skeleton"; echo "diff_exit=$?"
rustup show active-toolchain
cargo check --workspace --all-targets --locked; echo "check_exit=$?"
cargo test --workspace --locked; echo "test_exit=$?"

# 3) 元数据、依赖预算、unsafe
cargo metadata --format-version 1 --locked
cargo tree --workspace --edges normal --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
grep -RInw 'unsafe' crates --include='*.rs'
grep -RIn 'forbid(unsafe_code)' crates

# 4) 审计
cargo deny --log-level info check; echo "deny_exit=$?"
cargo audit; echo "audit_exit=$?"
cargo audit --json

# 5) CI / LICENSE / 边界
grep -nE '^(jobs:|  [a-zA-Z0-9_-]+:|    runs-on:)' .github/workflows/ci.yml
head -5 LICENSE
grep -RInE '(API_KEY|SECRET|PASSWORD|BEGIN .*PRIVATE KEY|sk-[A-Za-z0-9]|ghp_|AKIA|\.env)' skeleton
grep -E '^(diff --git|new file mode|deleted file mode)' T-I10-workspace-skeleton.patch
find . -name package.json -not -path './target/*'
```

---

## 6. 验证证据位置

验证方原始输出保存在本沙箱（非交付物，供复核）：

- `/workspace/t-v10-check.log`（cargo check 输出）
- `/workspace/t-v10-test.log`（cargo test 输出，4 tests 各 1 passed）
- `/workspace/t-v10-deny.log`（cargo deny check 输出）
- `/workspace/t-v10-audit.log`、`/workspace/t-v10-audit.json`（cargo audit 输出）
- `/workspace/t-v10-clean/`（补丁应用后的干净工作区）

验证副本路径：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/governance/T-V10/T-V10-workspace-skeleton-verify.md`。
