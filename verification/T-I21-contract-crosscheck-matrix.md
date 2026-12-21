# DSH-DAO T-I19 / T-I20 / T-I21 共享契约交叉核对矩阵

- 任务：对 T-I19（插件适配薄层）、T-I20（UI 宿主契约）、T-I21（合线）做共享契约交叉核对，只做事实比对与冲突清单。
- 基线：`main = cc336336d8bcb0636edce60260898868243b2b6e`（`cc33633`）；T-I19 = PR #2 head `dae36495872af0a29d85dd466d0cde3da6068c54`（`dae3649`）；T-I20 = PR #3 head `883ec023a122525181259c78688fcd80d6ee1caf`（`883ec02`）；T-I21 = `1f9fbcdbea8f838625d570dde1d74971497be60c`（`1f9fbcd`）。
- 方法：只读 git 对象/文件；以 PR #2/#3 tip 为两侧、T-I21 为合线，逐项比对；不修改仓库源码、不提交、不推送、不建 PR。
- 声明：本矩阵只记录事实与风险，**不构成「通过」或「可用」结论**；未独立复跑测试，未验证真实 DSH 宿主/TS/React/Windows。
- 证据路径均为仓库相对路径；`文件:行` 指对应提交树中的行号。缩写约定：`.../adapter/` = `crates/adapters/dao-plugin-sidecar/src/adapter/`；`.../src/` = `crates/adapters/dao-ui-host/src/`；`.../tests/` = `crates/adapters/dao-ui-host/tests/`。T-I21 的文件内容与来源分支一致时，三处证据以「同 #2/#3」标注，并给出 T-I21 同一路径或文件树一致性证明。

---

## 1. 基线与合线事实（先核实 T-I21 是否携带两侧最终契约）

| 事实项 | 命令输出/结果 | 证据 |
|---|---|---|
| 提交父子关系 | `121cd4c` 父节点 = `cc33633`、`dae3649`；`2f2919a` 父节点 = `121cd4c`、`883ec02` | `git show -s --format='%H%n%P%n%s' 121cd4c 2f2919a` |
| 祖先关系 | `git merge-base --is-ancestor dae3649 1f9fbcd` = 0；`git merge-base --is-ancestor 883ec02 1f9fbcd` = 0 | 同上提交图 |
| merge-base | `git merge-base 1f9fbcd dae3649` = `dae3649`；`git merge-base 1f9fbcd 883ec02` = `883ec02` | `git merge-base` |
| 分支改动文件数 | `main..dae3649` = 14；`main..883ec02` = 21；`main..1f9fbcd` = 36（14 + 21 + 1 份 T-I21 报告） | `git diff --name-only ... | wc -l` |
| T-I19 文件树进入 T-I21 | `git diff --stat dae3649 1f9fbcd -- crates/adapters/dao-plugin-sidecar docs/deliveries/T-I19` = 空、exit 0 | `git diff` 空输出 |
| T-I20 文件树进入 T-I21 | `git diff --stat 883ec02 1f9fbcd -- crates/adapters/dao-ui-host Cargo.toml Cargo.lock README.md SECURITY.md docs/rust-rewrite/workspace-skeleton.md docs/deliveries/T-I20` = 空、exit 0 | `git diff` 空输出 |
| T-I21 合并后新增 | `git diff --stat 2f2919a 1f9fbcd` 仅 `docs/deliveries/T-I21/T-I21-integration-report.md`（295 行） | `git diff 2f2919a..1f9fbcd` |
| T-I21 相对两侧的差异边界 | `dae3649..1f9fbcd` 只出现 T-I20 文件 + T-I21 报告；`883ec02..1f9fbcd` 只出现 T-I19 文件 + T-I21 报告 | `git diff --name-status dae3649 1f9fbcd`、`git diff --name-status 883ec02 1f9fbcd` |
| 分支文件重叠 | `main..dae3649` 与 `main..883ec02` 文件名交集为空（T-I21 报告亦记录） | `docs/deliveries/T-I21/T-I21-integration-report.md:53-56` |
| 空白检查 | `git diff --check main...1f9fbcd` exit 0、无输出 | `git diff --check` |
| 跨 crate 接线 | 全仓库 `crates/` 中除 `dao-ui-host` 自身及测试外，无 `dao_ui_host`/`dao-ui-host` 引用；`dao-ui-host/Cargo.toml` 依赖仅 `dao-config`/`dao-core`/`dao-memory`/`serde_json`，不依赖 `dao-plugin-sidecar`/`dao-ipc-protocol` | `grep -RIn "dao_ui_host\|dao-ui-host" crates --include='*.rs' --include='Cargo.toml'`；`crates/adapters/dao-ui-host/Cargo.toml:11-15` |
| 插件清单/TS 入口 | `1f9fbcd` 树中 `manifest/plugin/package.json` 文件名无命中；`.ts/.tsx/.js/.jsx` 无命中 | `git ls-tree -r --name-only 1f9fbcd | grep -Ei ...` |

**合线文件级结论（事实）**：T-I21 是两条分支最终 tip 的**文件级并集**，未发现旧版本覆盖、文件级合并遗漏或两侧同名文件冲突；但 T-I21 **没有新增任何跨线接线源码**，两侧契约独立存在。契约层冲突见 §7，已对齐事实见 §8。

---

## 2. 契约对照矩阵：traits / 接口签名

### 2.1 T-I19 插件适配面（`#2 = dae3649`；`#3` 无对应接口；`I21` 同 `#2`）

> `#3` 列统一事实：T-I20 `dao-ui-host` 未定义这些插件适配接口/未依赖 `dao-plugin-sidecar`；`I21` 列同 `#2` 文件逐字节一致。

| 契约项（Rust 符号/签名） | #2 T-I19 | #3 T-I20 | I21 | 判定 | 证据（文件:行） |
|---|---|---|---|---|---|
| 模块入口 `dao_plugin_sidecar::adapter` | `pub mod adapter;`，`adapter` 导出 config_bridge/lifecycle/remote_bridge/supervisor/tools | 无 | 同 #2 | 仅一侧 | `crates/adapters/dao-plugin-sidecar/src/lib.rs:15`；`.../adapter/mod.rs:13-47` |
| trait `HostToolRegistrar::register_tool` | `fn register_tool(&mut self, tool: &RegisteredTool, schema: Value) -> bool`（同步） | 未定义 | 同 #2 | 仅一侧 | `crates/adapters/dao-plugin-sidecar/src/adapter/tools.rs:59-62` |
| `PluginAdapter::new` | `pub fn new(options: AdapterOptions) -> Result<Self, AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:230` |
| `PluginAdapter::state` | `pub fn state(&self) -> LifecycleState` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:259` |
| `PluginAdapter::lifecycle` | `pub fn lifecycle(&self) -> &CordisLifecycle` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:263` |
| `PluginAdapter::panel_limits` | `pub fn panel_limits(&self) -> PanelLimits` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:267` |
| `PluginAdapter::recall_owner` | `pub fn recall_owner(&self) -> RecallOwner` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:271` |
| `PluginAdapter::p2_timer` | `pub fn p2_timer(&self) -> &P2BackgroundTimer` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:275` |
| `PluginAdapter::restarts` | `pub fn restarts(&self) -> u32` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:279` |
| `PluginAdapter::degrade_reason` | `pub fn degrade_reason(&self) -> Option<DegradeReason>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:283` |
| `PluginAdapter::sidecar_pid` | `pub fn sidecar_pid(&self) -> Option<u32>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:287` |
| `PluginAdapter::apply` | `pub fn apply(&mut self) -> Result<(), AdapterError>`（同步、非阻塞） | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:292` |
| `PluginAdapter::start` | `pub fn start(&mut self) -> Result<(), AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:298` |
| `PluginAdapter::yield_recall` | `pub fn yield_recall(&mut self) -> Result<bool, AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:326` |
| `PluginAdapter::resume_recall` | `pub fn resume_recall(&mut self) -> Result<bool, AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:331` |
| `PluginAdapter::set_recall_owner` | `pub fn set_recall_owner(&mut self, owner: RecallOwner) -> Result<bool, AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:335` |
| `PluginAdapter::should_inject_pre_step_recall` | `pub fn should_inject_pre_step_recall(&self) -> bool` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:339` |
| `PluginAdapter::tools_available` | `pub fn tools_available(&self) -> bool` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:344` |
| `PluginAdapter::pointer_enabled` | `pub fn pointer_enabled(&self) -> bool` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:348` |
| `PluginAdapter::force_kill_sidecar` | `pub fn force_kill_sidecar(&mut self) -> bool` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:353` |
| `PluginAdapter::degrade` | `pub fn degrade(&mut self, reason: DegradeReason) -> Result<(), AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:358` |
| `PluginAdapter::recover` | `pub fn recover(&mut self) -> Result<(), AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:365` |
| `PluginAdapter::fail` | `pub fn fail(&mut self, category: &'static str) -> Result<(), AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:375` |
| `PluginAdapter::poll` | `pub fn poll(&mut self, now_ms: u64) -> AdapterTick`（同步、非 `Result`） | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:385` |
| `PluginAdapter::remote_call` | `pub fn remote_call(&mut self, method: &str, params: Option<Value>) -> RemoteResponse`（同步、非 `Result`） | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:454` |
| `PluginAdapter::stop` | `pub fn stop(&mut self) -> Result<(), AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:494` |
| `PluginAdapter::status` | `pub fn status(&self) -> Value`（安全摘要） | 未定义 | 同 #2 | 仅一侧 | `.../adapter/mod.rs:515` |
| `CordisLifecycle::new` | `pub fn new() -> Self` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:141` |
| `CordisLifecycle::state` | `pub fn state(&self) -> LifecycleState` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:149` |
| `CordisLifecycle::recall_owner` | `pub fn recall_owner(&self) -> RecallOwner` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:153` |
| `CordisLifecycle::history` | `pub fn history(&self) -> &[LifecycleEvent]` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:157` |
| `CordisLifecycle::apply` | `pub fn apply(&mut self) -> Result<(), LifecycleError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:169` |
| `CordisLifecycle::mark_running` | `pub fn mark_running(&mut self) -> Result<(), LifecycleError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:181` |
| `CordisLifecycle::set_recall_owner` | `pub fn set_recall_owner(&mut self, owner: RecallOwner) -> Result<bool, LifecycleError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:198` |
| `CordisLifecycle::degrade` | `pub fn degrade(&mut self, reason: DegradeReason) -> Result<(), LifecycleError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:230` |
| `CordisLifecycle::recover` | `pub fn recover(&mut self) -> Result<(), LifecycleError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:245` |
| `CordisLifecycle::request_stop` | `pub fn request_stop(&mut self) -> Result<(), LifecycleError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:259` |
| `CordisLifecycle::mark_stopped` | `pub fn mark_stopped(&mut self) -> Result<(), LifecycleError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:276` |
| `CordisLifecycle::fail` | `pub fn fail(&mut self, category: &'static str) -> Result<(), LifecycleError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:286` |
| `CordisLifecycle::injects_pre_step_recall` | `pub fn injects_pre_step_recall(&self, memory_enabled: bool, auto_recall: bool) -> bool` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:302` |
| `CordisLifecycle::tools_available` | `pub fn tools_available(&self) -> bool` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/lifecycle.rs:310` |
| `HostToolSeams::into_dependencies` | `pub fn into_dependencies(self) -> ToolDependencies` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:34` |
| `ToolHost::from_config` | `pub fn from_config(config: &MemoryCoreConfig, store: Box<dyn ToolStore>, seams: HostToolSeams) -> MemoryResult<Self>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:132-136` |
| `ToolHost::exposed` | `pub fn exposed(&self) -> Vec<RegisteredTool>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:142` |
| `ToolHost::exposed_names` | `pub fn exposed_names(&self) -> Vec<String>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:146` |
| `ToolHost::register_into` | `pub fn register_into<R: HostToolRegistrar>(&self, registrar: &mut R) -> usize` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:155` |
| `ToolHost::invoke` | `pub fn invoke(&mut self, tool_name: &str, args: &Value, session: &ToolSession) -> MemoryResult<ToolResult>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:169-174` |
| `ToolHost::invoke_rendered` | `pub fn invoke_rendered(&mut self, tool_name: &str, args: &Value, session: &ToolSession) -> MemoryResult<Value>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:178-183` |
| `ToolHost::registry` / `registry_mut` | `&self -> &MemoryToolRegistry` / `&mut self -> &mut MemoryToolRegistry` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:187-193` |
| `ToolHost::p2_timer` | `pub fn p2_timer(&self) -> &P2BackgroundTimer` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:195` |
| `ToolHost::poll_p2_maintenance` | `pub fn poll_p2_maintenance(&mut self, now_ms: u64, runner: &mut dyn FnMut() -> bool) -> bool` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:200` |
| `P2BackgroundTimer::new` | `pub fn new(p2_enabled: bool, interval_ms: i64) -> Self` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:74` |
| `P2BackgroundTimer::{enabled,interval_ms,next_due_ms,poll,disable}` | `enabled(&self)->bool`；`interval_ms(&self)->Option<u64>`；`next_due_ms(&self)->Option<u64>`；`poll(&mut self,u64)->bool`；`disable(&mut self)` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/tools.rs:83-121` |

### 2.2 T-I19 RPC / 监督器接口（`#2`；`#3` 无；`I21` 同 `#2`）

| 契约项（Rust 符号/签名） | #2 T-I19 | #3 T-I20 | I21 | 判定 | 证据（文件:行） |
|---|---|---|---|---|---|
| `RemoteBridge::from_client` | `pub fn from_client(client: SidecarClient) -> Self` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/remote_bridge.rs:108` |
| `RemoteBridge::connect_unix` | `pub fn connect_unix(path: &Path) -> Result<Self, AdapterError>`（`#[cfg(unix)]`） | 未定义 | 同 #2 | 仅一侧 | `.../adapter/remote_bridge.rs:118` |
| `RemoteBridge::connect_tcp_with_token_file` | `pub fn connect_tcp_with_token_file(token_file: &Path) -> Result<Self, AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/remote_bridge.rs:125` |
| `RemoteBridge::is_initialized` | `pub fn is_initialized(&self) -> bool` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/remote_bridge.rs:134` |
| `RemoteBridge::initialize_info` | `pub fn initialize_info(&self) -> Option<&InitializeInfo>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/remote_bridge.rs:138` |
| `RemoteBridge::initialize` | `pub fn initialize(&mut self) -> Result<InitializeInfo, AdapterError>`（同步；严格校验 `PROTOCOL_NAME`/`PROTOCOL_VERSION`） | 未定义（T-I20 另有 `initialize_ui_rpc`，见 2.3） | 同 #2 | 仅一侧；与 T-I20 握手不同 | `.../adapter/remote_bridge.rs:143-209` |
| `RemoteBridge::is_bridge_method` | `pub fn is_bridge_method(method: &str) -> bool`（`SIDECAR_METHODS` 22 项排除 4 项生命周期/通知，实际 18 项） | 未定义 | 同 #2 | 仅一侧；显式不含 UI 方法 | `.../adapter/remote_bridge.rs:212-218` |
| `RemoteBridge::call` | `pub fn call(&mut self, method: &str, params: Option<Value>) -> RemoteResponse`（同步、非 `Result`） | 未定义 | 同 #2 | 仅一侧 | `.../adapter/remote_bridge.rs:221-273` |
| `RemoteBridge::shutdown` | `pub fn shutdown(&mut self) -> Result<(), AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/remote_bridge.rs:276` |
| `RemoteResponse::{is_ok,value,code}` | `-> bool` / `-> Option<&Value>` / `-> Option<&str>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/remote_bridge.rs:54-70` |
| `RemoteResponse::to_remote_result_json` | `pub fn to_remote_result_json(&self) -> Value`（外层 `{ok,value}`/`{ok,error:{code}}`） | 无同名方法；T-I20 对应 `RemoteResult::to_json` | 同 #2 | 形状可比，类型独立 | `.../adapter/remote_bridge.rs:73-81` |
| `RemoteResponse::to_panel_json` | `pub fn to_panel_json(&self) -> Value`（负载层 `{ok,value}`/`{ok,code}`） | 无同名方法；T-I20 对应 `PanelRefusal::to_json`/`value_result!` | 同 #2 | 形状可比，类型独立 | `.../adapter/remote_bridge.rs:84-89` |
| `SidecarSupervisor::new` | `pub fn new(binary: PathBuf, config: SidecarConfig, policy: SupervisorPolicy) -> Result<Self, AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/supervisor.rs:205-209` |
| `SidecarSupervisor::{policy,pid,spawn_count}` | `policy(&self)->SupervisorPolicy`；`pid(&self)->Option<u32>`；`spawn_count(&self)->u32` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/supervisor.rs:224-232` |
| `SidecarSupervisor::start` | `pub fn start(&mut self) -> Result<RemoteBridge, AdapterError>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/supervisor.rs:237` |
| `SidecarSupervisor::{poll_exit,stop_child,kill_child_process,kill_child_now}` | `poll_exit(&mut self)->Option<ChildExit>`；`stop_child(&mut self,u64)->Option<ChildExit>`；`kill_child_process(&mut self)->bool`；`kill_child_now(&mut self)->Option<ChildExit>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/supervisor.rs:343-384` |
| `SidecarClient` 现有 RPC 接口（T-I19 复用） | `connect_unix(&Path)->io::Result<Self>`；`connect_tcp(&str,&str)->io::Result<Self>`；`connect_tcp_with_token_file(&Path)->Result<Self,SidecarError>`；`request(&mut self,&str,Option<Value>)->io::Result<Value>`；`initialize(&mut self)->io::Result<Value>`；`shutdown(&mut self)->io::Result<Value>` | 未定义/不依赖 | 同 #2（main 既有） | 仅一侧 | `crates/adapters/dao-plugin-sidecar/src/client.rs:124,131,148,202,228,239` |
| `PanelLimits` 接口 | `schema_defaults()->Result<Self,ConfigError>`；`from_document(&ResolvedConfigDocument)->Result<Self,ConfigError>`；`validate(&self)->Result<(),ConfigError>`；`to_json(&self)->Value` | 无对应（`UiPanelConfig`） | 同 #2 | 两侧各有配置类型，无共享 | `.../adapter/config_bridge.rs:111,121,132,144` |
| `BridgedConfig` 接口 | `from_file(&Path)`/`from_str(&str)`/`from_value(Value)->Result<Self,ConfigError>`；`document()->&ResolvedConfigDocument`；`migration()->&MigrationReport`；`strict_json()->&Value`；`strict_json_string()->Result<String,ConfigError>`；`write_strict_json(&Path)->Result<(),io::Error>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/config_bridge.rs:189,195,201,250,254,259,264,275` |
| `sidecar_args` | `pub fn sidecar_args(config: &SidecarConfig) -> Vec<OsString>` | 未定义 | 同 #2 | 仅一侧 | `.../adapter/config_bridge.rs:301` |

### 2.3 T-I20 UI 宿主接口（`#3 = 883ec02`；`#2` 无；`I21` 同 `#3`）

| 契约项（Remote 名 / Rust 符号签名） | #2 T-I19 | #3 T-I20 | I21 | 判定 | 证据（文件:行） |
|---|---|---|---|---|---|
| `UiHost::from_parts` | 未定义 | `pub fn from_parts(parts: UiHostParts) -> MemoryResult<Self>` | 同 #3 | 仅一侧 | `crates/adapters/dao-ui-host/src/host.rs:225` |
| `UiHost::invoke` | 未定义 | `pub fn invoke(&mut self, method: &str, params: &[Value]) -> Value`（负载层） | 同 #3 | 仅一侧 | `.../src/dispatch.rs:70` |
| `UiHost::invoke_params` | 未定义 | `pub fn invoke_params(&mut self, method: &str, params: &Value) -> Value` | 同 #3 | 仅一侧 | `.../src/dispatch.rs:88` |
| `UiHost::invoke_remote` | 未定义 | `pub fn invoke_remote(&mut self, method: &str, params: &[Value]) -> Value`（外层信封） | 同 #3 | 仅一侧 | `.../src/dispatch.rs:101` |
| `UiHost::invoke_rpc` | 未定义 | `pub fn invoke_rpc(&mut self, request: &UiRpcRequest) -> Value` | 同 #3 | 仅一侧 | `.../src/dispatch.rs:114` |
| `UiHost::invoke_rpc_json` | 未定义 | `pub fn invoke_rpc_json(&mut self, value: &Value) -> Value` | 同 #3 | 仅一侧 | `.../src/dispatch.rs:122` |
| `list()` | 未实现/被桥拒绝 | `pub fn list(&self) -> UiResult<Vec<CandidateView>>` | 同 #3 | 仅一侧 | `.../src/methods.rs:57`；`.../src/constants.rs:78` |
| `memories(query?, tag?, limit?, offset?)` | 未实现/被桥拒绝 | `pub fn memories(&self, query: Option<&str>, tag: Option<&str>, limit: Option<i64>, offset: Option<i64>) -> UiResult<MemoryPage>` | 同 #3 | 仅一侧 | `.../src/methods.rs:91-97`；`.../src/constants.rs:79` |
| `tags()` | 未实现/被桥拒绝 | `pub fn tags(&self) -> UiResult<Vec<TagCount>>` | 同 #3 | 仅一侧 | `.../src/methods.rs:180`；`.../src/constants.rs:80` |
| `runtimeInfo()`（免 scope） | 未实现/被桥拒绝 | `pub fn runtime_info(&self) -> UiResult<(i64, RuntimeEmbedding)>` | 同 #3 | 仅一侧 | `.../src/methods.rs:204`；`.../src/constants.rs:81` |
| `rebuildVectorIndex()`（免 scope） | 未实现/被桥拒绝 | `pub fn rebuild_vector_index(&mut self) -> UiResult<(usize, usize)>` | 同 #3 | 仅一侧 | `.../src/methods.rs:223`；`.../src/constants.rs:82` |
| `testEmbedding(draft?)`（免 scope） | 未实现/被桥拒绝 | `pub fn test_embedding(&self, draft: Option<&serde_json::Value>) -> EmbeddingTestResult` | 同 #3 | 仅一侧 | `.../src/methods.rs:253`；`.../src/constants.rs:83` |
| `confirm(memoryId)` | 未实现/被桥拒绝 | `pub fn confirm(&self, memory_id: &str) -> UiResult<()>` | 同 #3 | 仅一侧 | `.../src/methods.rs:319`；`.../src/constants.rs:84` |
| `reject(memoryId)` | 未实现/被桥拒绝 | `pub fn reject(&self, memory_id: &str) -> UiResult<()>` | 同 #3 | 仅一侧 | `.../src/methods.rs:325`；`.../src/constants.rs:85` |
| `confirmMany(ids)` | 未实现/被桥拒绝 | `pub fn confirm_many(&self, ids: &[String]) -> UiResult<Vec<BatchItemResult>>` | 同 #3 | 仅一侧 | `.../src/methods.rs:333`；`.../src/constants.rs:86` |
| `rejectMany(ids)` | 未实现/被桥拒绝 | `pub fn reject_many(&self, ids: &[String]) -> UiResult<Vec<BatchItemResult>>` | 同 #3 | 仅一侧 | `.../src/methods.rs:362`；`.../src/constants.rs:87` |
| `aliases(subjectId, facetId)` | 未实现/被桥拒绝 | `pub fn aliases(&self, subject_id: &str, facet_id: &str) -> UiResult<Vec<AliasView>>` | 同 #3 | 仅一侧 | `.../src/methods.rs:394`；`.../src/constants.rs:88` |
| `retireAlias(subjectId, facetId, text)` | 未实现/被桥拒绝 | `pub fn retire_alias(&self, subject_id: &str, facet_id: &str, text: &str) -> UiResult<usize>` | 同 #3 | 仅一侧 | `.../src/methods.rs:418`；`.../src/constants.rs:89` |
| `backfillAliases(langs, limit?)` | 未实现/被桥拒绝 | `pub fn backfill_aliases(&self, langs: &[String], limit: Option<i64>) -> UiResult<AliasBackfillOutcome>` | 同 #3 | 仅一侧 | `.../src/methods.rs:455-459`；`.../src/constants.rs:90` |
| `wakeTelemetry()`（免 scope） | 未实现/被桥拒绝 | `pub fn wake_telemetry(&self) -> UiResult<WakeTelemetryView>` | 同 #3 | 仅一侧 | `.../src/methods.rs:499`；`.../src/constants.rs:91` |
| `reviewAlert()` | 未实现/被桥拒绝 | `pub fn review_alert(&self) -> UiResult<ReviewAlert>` | 同 #3 | 仅一侧 | `.../src/methods.rs:519`；`.../src/constants.rs:92` |
| `forgettingProposals()` | 未实现/被桥拒绝 | `pub fn forgetting_proposals(&self) -> UiResult<Vec<ForgettingProposalView>>` | 同 #3 | 仅一侧 | `.../src/methods.rs:537`；`.../src/constants.rs:93` |
| `confirmForgetting(proposalId, consent?)` | 未实现/被桥拒绝 | `pub fn confirm_forgetting(&mut self, proposal_id: &str, consent: bool) -> UiResult<ForgettingConfirmationValue>` | 同 #3 | 仅一侧 | `.../src/methods.rs:559-563`；`.../src/constants.rs:94` |
| `dismissForgetting(proposalId)` | 未实现/被桥拒绝 | `pub fn dismiss_forgetting(&mut self, proposal_id: &str) -> UiResult<()>` | 同 #3 | 仅一侧 | `.../src/methods.rs:580`；`.../src/constants.rs:95` |
| `p2Status()` | 未实现/被桥拒绝 | `pub fn p2_status(&self) -> UiResult<P2StatusView>` | 同 #3 | 仅一侧 | `.../src/methods.rs:598`；`.../src/constants.rs:96` |
| `p2DreamProposals()` | 未实现/被桥拒绝 | `pub fn p2_dream_proposals(&self) -> UiResult<Vec<DreamProposalView>>` | 同 #3 | 仅一侧 | `.../src/methods.rs:616`；`.../src/constants.rs:97` |
| `proposeP2Dream(input)` | 未实现/被桥拒绝 | `pub fn propose_p2_dream(&mut self, input: &P2DreamDraft) -> UiResult<DreamProposalView>` | 同 #3 | 仅一侧 | `.../src/methods.rs:623`；`.../src/constants.rs:98` |
| `decideP2Dream(proposalId, decision)` | 未实现/被桥拒绝 | `pub fn decide_p2_dream(&mut self, proposal_id: &str, decision: &str) -> UiResult<DreamProposalView>` | 同 #3 | 仅一侧 | `.../src/methods.rs:633-637`；`.../src/constants.rs:99` |
| `recordP2Feedback(input)` | 未实现/被桥拒绝 | `pub fn record_p2_feedback(&mut self, input: &P2FeedbackDraft) -> UiResult<ExperienceFeedbackView>` | 同 #3 | 仅一侧 | `.../src/methods.rs:653`；`.../src/constants.rs:100` |
| `runP2Maintenance()` | 未实现/被桥拒绝 | `pub fn run_p2_maintenance(&mut self) -> UiResult<P2MaintenanceOutcomeView>` | 同 #3 | 仅一侧 | `.../src/methods.rs:664`；`.../src/constants.rs:101` |
| `create(draft)` | 未实现/被桥拒绝 | `pub fn create(&mut self, draft: &MemoryDraft) -> UiResult<MemoryMutation>` | 同 #3 | 仅一侧 | `.../src/methods.rs:691`；`.../src/constants.rs:102` |
| `update(memoryId, draft)` | 未实现/被桥拒绝 | `pub fn update(&mut self, memory_id: &str, draft: &MemoryDraft) -> UiResult<MemoryMutation>` | 同 #3 | 仅一侧 | `.../src/methods.rs:755`；`.../src/constants.rs:103` |
| `deleteMemory(memoryId)` | 未实现/被桥拒绝 | `pub fn delete_memory(&self, memory_id: &str) -> UiResult<()>` | 同 #3 | 仅一侧 | `.../src/methods.rs:803`；`.../src/constants.rs:104` |
| `deleteMany(ids)` | 未实现/被桥拒绝 | `pub fn delete_many(&self, ids: &[String]) -> UiResult<Vec<BatchItemResult>>` | 同 #3 | 仅一侧 | `.../src/methods.rs:811`；`.../src/constants.rs:105` |
| `renameTag(from, to)` | 未实现/被桥拒绝 | `pub fn rename_tag(&self, from: &str, to: &str) -> UiResult<TagMutationOutcome>` | 同 #3 | 仅一侧 | `.../src/methods.rs:836`；`.../src/constants.rs:106` |
| `deleteTag(tag)` | 未实现/被桥拒绝 | `pub fn delete_tag(&self, tag: &str) -> UiResult<TagMutationOutcome>` | 同 #3 | 仅一侧 | `.../src/methods.rs:850`；`.../src/constants.rs:107` |
| UI 宿主 trait | 无 | 无公共 trait；全部为 `impl UiHost` 固有方法 | 同 #3 | 两侧均无对应 trait | `.../src/lib.rs:21-26`；`.../src/dispatch.rs:66` |
| `UiHostParts::new` | 未定义 | `pub fn new(ledger: Rc<RefCell<Ledger>>, scope: Option<Scope>, panel: UiPanelConfig) -> Self` | 同 #3 | 仅一侧 | `.../src/host.rs:186` |
| `UiHost::collect_forgetting_proposals` | 未定义 | `pub fn collect_forgetting_proposals(&mut self, request: &ForgettingProposalRequest) -> UiResult<Vec<dao_memory::forgetting_proposals::ForgettingProposal>>` | 同 #3 | 仅一侧（第 31 个公开方法，非 30 Remote 方法） | `.../src/host.rs:413-416` |
| `UiPanelConfig` 接口 | 未定义（`PanelLimits`） | `Default`；`new(i64,i64,i64,i64)->Result<Self,String>`；`from_json(&Value)->Result<Self,String>`；`max_candidates/max_memories/max_backfill_facets/review_alert_threshold(&self)->i64`；`to_json(&self)->Value` | 同 #3 | 两侧各有配置类型，无共享 | `.../src/config.rs:30,38,53,94-118` |
| 版本协商函数 | 无 | `negotiate_protocol_version(Option<&str>) -> UiResult<&'static str>`；`negotiate_api_version(Option<&str>) -> UiResult<&'static str>`；`initialize_ui_rpc(Option<&str>) -> UiResult<UiInitializeResult>` | 同 #3 | 仅一侧 | `.../src/version.rs:31,47,190` |
| `UiRpcRequest` 接口 | 无 | `from_json(&Value) -> UiResult<Self>`；`negotiate(&self) -> UiResult<&'static str>`；`to_json(&self) -> Value` | 同 #3 | 仅一侧 | `.../src/version.rs:68,124,131` |
| 错误/信封出口 | `RemoteResponse::{to_remote_result_json,to_panel_json}` | `RemoteResult::{ok,failure,to_json}`；`UiError::{code_str,detail}`；`refusal_json/local_refusal_json` | 同 #3 | 两侧各自定义，见 §5 | `.../src/envelope.rs:45-68`；`.../src/error.rs:120-126`；`.../src/wire.rs:1533-1540` |
| 异步/Result 约定 | 全部同步；无 `async`/tokio；适配层返回 `Result<T, AdapterError/ConfigError/LifecycleError/MemoryResult>` 或 `RemoteResponse`/`AdapterTick`/`Value` | 全部同步；无 `async`/tokio；30 方法返回 `UiResult<T>`（`Result<T, UiError>`），分发入口返回 `Value`（不抛 Result） | 同两侧并集 | 同步约定一致；边界返回风格不同 | `grep -RInE '\basync\b|tokio|futures|\.await'` 两侧源码无命中；`.../adapter/mod.rs:230-515`；`.../src/methods.rs:57-850`；`.../src/dispatch.rs:70-127` |

---

## 3. 契约对照矩阵：数据结构与序列化

### 3.1 跨线关键结构体/枚举

| 结构/枚举 | #2 T-I19 | #3 T-I20 | I21 | 序列化/必填可选/版本 | 证据（文件:行） |
|---|---|---|---|---|---|
| `PanelLimits` | 4 个 `pub` 字段：`max_candidates/max_memories/max_backfill_facets/review_alert_threshold: u32` | 未定义（对应 `UiPanelConfig`，字段为私有 `i64`） | 同 #2 | `to_json()` 输出 4 个 camelCase 整数 | `.../adapter/config_bridge.rs:96-101,144-151`；`.../src/config.rs:23-28,111-118` |
| `UiPanelConfig` | 未定义（对应 `PanelLimits`） | 4 个私有 `i64` 字段 + getter；`Default`/`from_json`/`new` | 同 #3 | `to_json()` 输出 4 键；无版本字段 | `.../src/config.rs:23-28,30-118` |
| `BridgedConfig` | `pub loaded: LoadedConfig`、`pub panel_limits: PanelLimits`、私有 `normalized: Value` | 未定义 | 同 #2 | 规范化严格 JSON，含完整 `plugins` 节点 | `.../adapter/config_bridge.rs:181-185,258-272` |
| `UiHostParts` | 未定义 | 公开字段：`ledger, scope, panel, memory_config, started_at, telemetry, vector_index, alias_vector_index, embedding, embedding_transport, embedding_env, now, backfill_completion` | 同 #3 | 结构体无 serde 派生；`new` 给默认值 | `.../src/host.rs:161-201` |
| `UiRpcRequest` | 未定义 | `method: String`、`params: Vec<Value>`、`protocol_version: Option<String>`、`api_version: Option<String>` | 同 #3 | camelCase `protocolVersion`/`apiVersion`；`params` 必须数组；未知字段拒绝 | `.../src/version.rs:59-121,131-143` |
| `UiInitializeResult` | 未定义 | `protocol`、`protocol_version`、`api_version`、`supported_protocol_versions`、`methods`（30） | 同 #3 | JSON: `protocol/protocolVersion/apiVersion/supportedProtocolVersions/methods` | `.../src/version.rs:147-187,190-203` |
| `InitializeInfo` | `protocol, protocol_version, server_version, methods, adr_entries, raw` | 未定义 | 同 #2 | 解析 sidecar `initialize.result`（含 `serverVersion`、`adrEntries`、`limits` 原始） | `.../adapter/remote_bridge.rs:29-36,175-205` |
| `RemoteFailure` | `code: String, rpc_code: Option<i64>, message: String` | 未定义（`RemoteError { code }`、`PanelRefusal { code }`） | 同 #2 | 序列化仅输出 `code`（外层/负载层） | `.../adapter/remote_bridge.rs:40-44,72-89` |
| `RemoteResponse` | `Ok(Value)` / `Err(RemoteFailure)` | 未定义（`RemoteResult::Ok/Failure`） | 同 #2 | 枚举，非 serde 派生；手工 JSON | `.../adapter/remote_bridge.rs:48-51`；`.../src/envelope.rs:34-69` |
| `RemoteResult` / `RemoteError` | 未定义（对应 `RemoteResponse`） | `Ok(Value)` / `Failure(RemoteError)`；`RemoteError { code: String }` | 同 #3 | 外层 `{ok:true,value}` / `{ok:false,error:{code}}` | `.../src/envelope.rs:18-69` |
| `PanelRefusal` | 未定义具名类型（`to_panel_json` 手工构造） | `pub code: String`；`from_error`、`to_json`、`from_json` | 同 #3 | 负载层 `{ok:false,code}`；无 `message/violations` | `.../src/wire.rs:170-203` |
| `AdapterOptions` | 13 个公开字段（sidecar、policy、panel_limits、memory/auto_recall/pointer/telemetry/p2、substrate_present/scope） | 未定义 | 同 #2 | 无 serde；`new`/`from_bridged` | `.../adapter/mod.rs:156-205` |
| `AdapterTick` | `state, restarted, degraded, p2_maintenance_due` | 未定义 | 同 #2 | 非 serde | `.../adapter/mod.rs:210-215` |
| `LifecycleState` | 8 变体：Created/Starting/Running/Yielding/Degraded/Stopping/Stopped/Failed | 未定义 | 同 #2 | `as_str()` 输出小写 kebab | `.../adapter/lifecycle.rs:13-38` |
| `RecallOwner` / `DegradeReason` | `HostMemory`/`SubstrateAgent`；4 种降级原因 | 未定义 | 同 #2 | `as_str`/`code` 字符串 | `.../adapter/lifecycle.rs:45-95` |
| `UiError` / `UiErrorCode` / `UiLocalErrorCode` | 未定义（`AdapterError`/`RemoteFailure`） | `UiError { code: UiErrorCode, detail: String }`；`UiErrorCode::{Local,Memory,Embedding,Raw}`；4 个本地码 | 同 #3 | `UiError::detail` 仅内部；wire 仅输出 `code` | `.../src/error.rs:13-127` |
| `UiRpcRequest` 传输信封 | JSON-RPC 2.0 帧：`{jsonrpc:"2.0",id,method,params}`；响应 `{jsonrpc,id,result/error}` | 无 JSON-RPC 信封：`{method,params:[...],protocolVersion?,apiVersion?}` | 同 #3 | `SidecarClient::request` 发送/接收对象；`UiRpcRequest` 拒绝 `jsonrpc/id` 键 | `crates/adapters/dao-plugin-sidecar/src/client.rs:202-225`；`.../src/version.rs:68-121` |
| 47 个 UI wire 类型 | 均未定义；`RemoteBridge` 以 `serde_json::Value` 透传 | 47 个具名类型，camelCase JSON 投影 | 同 #3 | 见 §3.2；无独立版本字段 | `.../src/wire.rs:16-64` |

### 3.2 T-I20 47 个 wire 类型（逐项，不抽样）

> 全部位于 `crates/adapters/dao-ui-host/src/wire.rs`；`#2 T-I19` 均无对应类型（仅 `Value` 透传），`I21` 同 `#3`。定义行号：`struct/enum` 定义行或宏生成行；类型名顺序与 `WIRE_TYPE_NAMES`（`crates/adapters/dao-ui-host/src/wire.rs:16-64`）一致。

| # | 类型 | #3 定义（wire.rs:行） | #2 | I21 |
|---:|---|---|---|---|
| 1 | `WakeTelemetryView` | 360 | 未定义 | 同 #3 |
| 2 | `MemoryValue` | 207 | 未定义 | 同 #3 |
| 3 | `CandidateView` | 378 | 未定义 | 同 #3 |
| 4 | `MemoryView` | 418 | 未定义 | 同 #3 |
| 5 | `MemoryDraft` | 458 | 未定义 | 同 #3 |
| 6 | `PanelRefusal` | 170 | 未定义 | 同 #3 |
| 7 | `CandidateList` | 1300 | 未定义 | 同 #3 |
| 8 | `ConfirmResult` | 1369 | 未定义 | 同 #3 |
| 9 | `VectorIndexRebuildResult` | 1401 | 未定义 | 同 #3 |
| 10 | `RuntimeEmbedding` | 544 | 未定义 | 同 #3 |
| 11 | `RuntimeInfoResult` | 1432 | 未定义 | 同 #3 |
| 12 | `MemoryPage` | 576 | 未定义 | 同 #3 |
| 13 | `MemoryList` | 1304 | 未定义 | 同 #3 |
| 14 | `MemoryMutation` | 599 | 未定义 | 同 #3 |
| 15 | `MemoryMutationResult` | 1308 | 未定义 | 同 #3 |
| 16 | `EmbeddingTestResult` | 1460 | 未定义 | 同 #3 |
| 17 | `EmbeddingTestDraft` | 949 | 未定义 | 同 #3 |
| 18 | `BatchItemResult` | 617 | 未定义 | 同 #3 |
| 19 | `BatchResult` | 1312 | 未定义 | 同 #3 |
| 20 | `TagCount` | 651 | 未定义 | 同 #3 |
| 21 | `TagList` | 1316 | 未定义 | 同 #3 |
| 22 | `TagMutationOutcome` | 667 | 未定义 | 同 #3 |
| 23 | `AliasView` | 686 | 未定义 | 同 #3 |
| 24 | `AliasList` | 1320 | 未定义 | 同 #3 |
| 25 | `AliasRetireResult` | 1324 | 未定义 | 同 #3 |
| 26 | `AliasBackfillResult` | 1500 | 未定义 | 同 #3 |
| 27 | `ReviewAlert` | 723 | 未定义 | 同 #3 |
| 28 | `ReviewAlertResult` | 1328 | 未定义 | 同 #3 |
| 29 | `WakeTelemetryResult` | 1332 | 未定义 | 同 #3 |
| 30 | `ForgettingProposalView` | 741 | 未定义 | 同 #3 |
| 31 | `ForgettingProposalList` | 1336 | 未定义 | 同 #3 |
| 32 | `ForgettingConfirmationValue` | 773 | 未定义 | 同 #3 |
| 33 | `ForgettingConfirmResult` | 1340 | 未定义 | 同 #3 |
| 34 | `ForgettingDismissResult` | 1385 | 未定义 | 同 #3 |
| 35 | `P2StatusView` | 797 | 未定义 | 同 #3 |
| 36 | `P2StatusResult` | 1344 | 未定义 | 同 #3 |
| 37 | `DreamProposalView` | 835 | 未定义 | 同 #3 |
| 38 | `P2DreamList` | 1348 | 未定义 | 同 #3 |
| 39 | `P2DreamResult` | 1352 | 未定义 | 同 #3 |
| 40 | `P2DreamDraft` | 1099 | 未定义 | 同 #3 |
| 41 | `ExperienceFeedbackKindView` | 860 | 未定义 | 同 #3 |
| 42 | `P2FeedbackDraft` | 1131 | 未定义 | 同 #3 |
| 43 | `ExperienceFeedbackView` | 897 | 未定义 | 同 #3 |
| 44 | `P2FeedbackResult` | 1356 | 未定义 | 同 #3 |
| 45 | `P2MaintenanceOutcomeView` | 917 | 未定义 | 同 #3 |
| 46 | `P2MaintenanceResult` | 1360 | 未定义 | 同 #3 |
| 47 | `TagMutationResult` | 1364 | 未定义 | 同 #3 |

---

## 4. 契约对照矩阵：配置格式、键名、默认值、版本与迁移

| 契约项 | #2 T-I19 | #3 T-I20 | I21 | 判定 | 证据（文件:行） |
|---|---|---|---|---|---|
| 配置输入形态 | 完整严格 JSON 配置文档（`load_config_file/load_config_str/load_config_value`），经 `dao-config` 加载；写出完整规范化文档 | 仅接受 4 键扁平 JSON 对象（`from_json(&Value)`），不接受完整文档；无文件加载器 | 两侧并存；无转换函数 | 输入形态不同、无跨线适配 | `.../adapter/config_bridge.rs:189-247`；`.../src/config.rs:53-92` |
| 配置路径/插件名 | `plugins.client-ui-dao-memory.<key>`；规范化时在 `plugins` 下写入/补齐 `client-ui-dao-memory`；别名 `dao-memory-ui` 由 `dao-config` 归一 | `CONFIG_BASE_PATH = "client-ui-dao-memory"`（校验错误路径以此为基）；直接消费 4 键对象 | 两侧并存 | 基名一致、层级不同 | `.../adapter/config_bridge.rs:24,35-37,206-242`；`.../src/config.rs:19,53-61` |
| 4 个键名 | `maxCandidates`、`maxMemories`、`maxBackfillFacets`、`reviewAlertThreshold` | 同名 4 键 | 一致 | 键名一致 | `.../adapter/config_bridge.rs:27-30`；`.../src/constants.rs:9-15` |
| 默认值 | 20/500/20/5，取自 `CLIENT_UI_DAO_MEMORY_FIELDS` | 20/500/20/5，取自同一 schema | 一致 | 默认值一致 | `.../adapter/config_bridge.rs:52-71,111-118`；`.../src/config.rs:30-33,80-90`；`crates/core/dao-config/src/plugins.rs:287-292` |
| 数值类型/范围 | `u32`；`u32::try_from` 失败（>4,294,967,295）即 `ConfigFieldRange`；schema min=1、无 max | `i64`；schema 校验接受至 JS 安全整数上界 9,007,199,254,740,991；`<=0`/非整数拒绝 | 两侧并存 | 接受域不一致 | `.../adapter/config_bridge.rs:154-176`；`.../src/config.rs:38-61,80-91`；`crates/core/dao-config/src/schema.rs:297-336` |
| 错误类型/消息 | `ConfigError` + issue path（如 `plugins.client-ui-dao-memory.maxCandidates`）、`ConfigErrorCode` | `Result<_, String>`，逐字 `dao-memory-panel: <key> must be a positive integer`；未知键 `dao-memory-panel: <key> is not a supported configuration key` | 两侧并存 | 错误类型/消息不一致 | `.../adapter/config_bridge.rs:39-90,154-176`；`.../src/config.rs:62-79`；`.../tests/constants_and_envelopes.rs:115-148` |
| 未知键 | 由 `dao-config` 严格加载器拒绝；`from_document` 仅读 4 键 | `validate_object` 拒绝未知键 | 两侧并存 | 行为方向一致、错误表达不同 | `crates/core/dao-config/src/schema.rs:220-230`；`.../src/config.rs:55-72` |
| 版本/迁移 | `BridgedConfig::migration() -> &MigrationReport`；测试覆盖 v0 扁平配置迁移 | 无配置版本字段、无迁移 API | 仅 #2 | 仅一侧 | `.../adapter/config_bridge.rs:254-256`；`crates/adapters/dao-plugin-sidecar/tests/adapter_config_bridge.rs:180` |
| 输出/落盘 | `strict_json`/`strict_json_string` 输出完整文档；`write_strict_json` 写入并收紧为 `0600` | 仅有 `UiPanelConfig::to_json()`（4 键对象），无落盘/权限逻辑 | 两侧并存 | 仅 #2 有落盘 | `.../adapter/config_bridge.rs:259-296`；`.../src/config.rs:111-118` |
| 配置版本号 | 无独立 schema 版本字段；由 `dao-config` 既有加载/迁移逻辑处理 | 无 | 无 | 未找到/未验证（未见显式 schema 版本） | `.../adapter/config_bridge.rs:189-207`；`.../src/config.rs:53-92` |

---

## 5. 契约对照矩阵：错误态、错误码与 UI 状态映射

| 契约项 | #2 T-I19 | #3 T-I20 | I21 | 判定 | 证据（文件:行） |
|---|---|---|---|---|---|
| `AdapterError` 变体/映射 | `Config/Sidecar/Memory/Lifecycle/Io/AlreadyStarted/Startup/ProtocolRejected/ProtocolMismatch/NotRunning`；`code()` 映射到 `CONFIG_*`/`MEMORY_*`/`MEMORY_PANEL_UNAVAILABLE`/`MEMORY_CONFLICT`/`MEMORY_INPUT_INVALID` | 未定义（使用 `UiError`） | 同 #2 | 仅一侧 | `.../adapter/mod.rs:51-98` |
| 降级原因码 | `SidecarUnavailable`/`SidecarRestartExhausted` → `MEMORY_PANEL_UNAVAILABLE`；`TelemetryDisabled` → `MEMORY_TELEMETRY_DISABLED`；`P2Disabled` → `MEMORY_DISABLED` | 未定义对应类型；P2 关闭等经 `MemoryError`/`UiError` 透传 | 同 #2 | 仅一侧；码词汇重叠 | `.../adapter/lifecycle.rs:70-94` |
| JSON-RPC 错误映射 | 领域码优先 `error.data.code`；`rpc_code=-32602` → `MEMORY_INPUT_INVALID`；其余 → `MEMORY_PANEL_UNAVAILABLE`；传输失败 → `MEMORY_PANEL_UNAVAILABLE`；`message` 截断 256 | 无 JSON-RPC 映射（自定义 RPC 直接返回 `PanelRefusal`/`Value`） | 同 #2 | 仅一侧；无跨线转换 | `.../adapter/remote_bridge.rs:245-273` |
| 协议错误 | `ProtocolRejected { rpc_code, supported }`、`ProtocolMismatch { expected, actual }` → `MEMORY_PANEL_UNAVAILABLE`；`initialize` 严格比较 `PROTOCOL_NAME`/`PROTOCOL_VERSION` | 版本不匹配 → `MEMORY_INPUT_INVALID`（`negotiate_*`）；握手缺版本 → `MEMORY_INPUT_INVALID` | 两侧并存 | 映射语义不同、无转换 | `.../adapter/mod.rs:85-87,114-122`；`.../adapter/remote_bridge.rs:143-190`；`.../src/version.rs:27-55,189-203` |
| 4 个 UI 本地错误码 | 未定义完整集合；`CODE_PANEL_UNAVAILABLE`/`CODE_INPUT_INVALID` 仅两个常量；无 `MEMORY_SCOPE_UNBOUND`、`MEMORY_VECTOR_INDEX_UNAVAILABLE` 映射 | `UiLocalErrorCode::{ScopeUnbound,PanelUnavailable,TelemetryDisabled,VectorIndexUnavailable}`，字符串 `MEMORY_SCOPE_UNBOUND`/`MEMORY_PANEL_UNAVAILABLE`/`MEMORY_TELEMETRY_DISABLED`/`MEMORY_VECTOR_INDEX_UNAVAILABLE` | 同 #3 | 仅 #3 有完整本地码集合 | `.../adapter/remote_bridge.rs:23-25`；`.../src/error.rs:11-42` |
| 其他错误码 | 复用 `MemoryError` 的 `MEMORY_*`；配置用 `ConfigError` `CONFIG_*`；无 `EMBEDDING_*` 专门映射 | `UiErrorCode::{Local,Memory,Embedding,Raw}`；透传 `EMBEDDING_*` 与既有 `MEMORY_*`/`Raw("MEMORY_RUNTIME_UNAVAILABLE")` | 同 #3 | 错误域不同、无共同类型 | `.../adapter/mod.rs:77-98`；`.../src/error.rs:51-73,137-153`；`.../src/methods.rs:468-474` |
| 负载层拒绝结构 | `to_panel_json`：`{ok:false,code}`（无 `message`/`violations`） | `PanelRefusal`：`{ok:false,code}`；`from_error` 仅取 `code`；`violations` 不进入 wire | 两侧形状一致 | JSON 形状已对齐；类型独立 | `.../adapter/remote_bridge.rs:84-89`；`.../src/wire.rs:170-203` |
| 外层失败结构 | `to_remote_result_json`：`{ok:false,error:{code}}` | `RemoteResult::to_json`：`{ok:false,error:{code}}` | 两侧形状一致 | JSON 形状已对齐；类型独立 | `.../adapter/remote_bridge.rs:73-81`；`.../src/envelope.rs:55-68` |
| UI 状态映射 | 生命周期 `LifecycleState` 8 态；`status()` 输出 `state`/`degraded`/`preStepRecallInjected` 等安全摘要 | 无生命周期状态机；`RemoteResult`/`PanelRefusal` 及 `EmbeddingTestResult::Failure { code, message? }` 供 UI 状态翻译 | 两侧并存 | 无共同 UI 状态模型；`EmbeddingTestResult` 是唯一带可选 `message` 的失败分支 | `.../adapter/lifecycle.rs:13-38`；`.../adapter/mod.rs:515-545`；`.../src/envelope.rs:34-69`；`.../src/wire.rs:1460-1497` |
| 错误处理入口的 Result 约定 | 适配门面 `Result<T, AdapterError>`；`remote_call` 返回 `RemoteResponse`（错误在枚举内） | 30 个强类型方法 `UiResult<T>`；`invoke*` 返回 `Value`（拒绝在 JSON 内），不返回 `Result` | 两侧并存 | 边界约定不同、无统一适配 | `.../adapter/mod.rs:292-515`；`.../src/methods.rs:57-850`；`.../src/dispatch.rs:70-127` |

---

## 6. 契约对照矩阵：插件清单（manifest、名称、入口、能力声明）

| 契约项 | #2 T-I19 | #3 T-I20 | I21 | 判定 | 证据（文件:行） |
|---|---|---|---|---|---|
| 插件 manifest 文件/类型 | 未找到/未验证：无 `plugin.json`/`manifest.json`/`PluginManifest` 类型；仓库无 `.ts/.tsx/.js/.jsx`/`package.json` | 未找到/未验证 | 未找到/未验证（并集亦无） | 未找到/未验证 | `git ls-tree -r --name-only 1f9fbcd | grep -Ei '(^|/)(plugin|manifest|package)(\.|-|/)'` 无命中；`git grep -n "PluginManifest\|pluginManifest" 1f9fbcd` 仅见迁移 manifest，无插件 manifest |
| 插件名称 | 配置常量 `UI_PLUGIN_NAME = "client-ui-dao-memory"`（`dao-memory-ui` 为 `dao-config` 归一别名） | 配置基名 `CONFIG_BASE_PATH = "client-ui-dao-memory"`；错误前缀 `dao-memory-panel`；UI 协议名 `UI_PROTOCOL_NAME = "dsh-dao-ui"` | 两侧并存 | 配置基名一致；错误前缀/协议名不同 | `.../adapter/config_bridge.rs:23-24`；`.../src/config.rs:19,68-78`；`.../src/version.rs:18-21` |
| 插件入口 | 未找到/未验证：只有 Rust 库门面 `PluginAdapter`；报告明确 Cordis/TS 壳未交付 | 未找到/未验证：只有 Rust 库 `UiHost`；报告明确 TS Host Remote/本地 RPC 未交付 | 未找到/未验证 | 未找到/未验证 | `.../adapter/mod.rs:217-229`；`docs/deliveries/T-I19/T-I19-impl-report.md:46,233`；`.../src/host.rs:206-225`；`docs/deliveries/T-I20/T-I20-impl-report.md:13,183,226-232` |
| 能力声明 | 未找到/未验证：无 manifest 能力字段；仅有运行期工具门控 `ToolHost`/`MemoryToolRegistry` | 未找到/未验证：无 manifest 能力字段；仅有 30 方法元数据/`UiLocalErrorCode` | 未找到/未验证 | 未找到/未验证 | `.../adapter/tools.rs:124-207`；`.../src/constants.rs:63-112`；`git grep -n "capabilities" 1f9fbcd` 未见插件能力声明 |
| 方法与协议清单 | `SIDECAR_METHODS` 22 项；`RemoteBridge` 转发 18 项；`initialize` 报告 22 项 + `adrEntries` 4 项 | `UI_METHODS` 30 项；`initialize_ui_rpc` 报告 30 项 | 两侧并存，互不引用 | 仅运行期清单，非插件 manifest | `crates/adapters/dao-ipc-protocol/src/lib.rs:72-96`；`.../adapter/remote_bridge.rs:211-218`；`.../src/constants.rs:75-108`；`.../src/version.rs:189-203` |

---

## 7. 冲突点清单（C-xx）

> 严重度：高 = 跨形态/跨线核心契约不闭合；中 = 接线前必须裁定的语义/结构差异；低 = 双份定义/漂移风险。所有条目只陈述事实与风险，不下「通过」结论。

| 编号 | 严重度 | 冲突描述 | 三线取值 | 证据（文件:行） | 落码前建议解决方向 | 影响角色 |
|---|---|---|---|---|---|---|
| C-01 | 高 | T-I21 未把 T-I20 的 30 个 UI 方法接入 T-I19 插件适配/sidecar 路由；插件形态 `PluginAdapter::remote_call` 只允许 18 个 sidecar 方法，UI 方法被显式拒绝 | #2：`RemoteBridge::is_bridge_method` 基于 `SIDECAR_METHODS` 22 项排除 4 项 = 18 项，`daoMemoryPanel.list` 测试为 `false`，`call` 返回 `MEMORY_INPUT_INVALID`；#3：`UiHost` 提供 30 个 UI 方法（裸方法名），无 sidecar 依赖/无被调用点；I21：仅文件并集，无跨 crate 引用/路由代码 | `crates/adapters/dao-plugin-sidecar/src/adapter/remote_bridge.rs:212-231,329-334`；`.../adapter/mod.rs:454-490`；`crates/adapters/dao-ui-host/src/constants.rs:77-108`；`.../src/dispatch.rs:70-127`；`crates/adapters/dao-ui-host/Cargo.toml:11-15`；`docs/deliveries/T-I21/T-I21-integration-report.md:22,228` | 由接口契约所有者先裁定 UI 方法落点（sidecar 扩展 vs 独立本地 RPC），再新增明确的跨层路由/适配层；不要在未决前静默扩充 `SIDECAR_METHODS` 或绕过 `RemoteBridge` 白名单 | dsh-backend、dsh-frontend、dsh-fullstack、dsh-eng-manager |
| C-02 | 高 | T-I19/sidecar 与 T-I20 UI RPC 的线格式与参数形状不兼容：前者是 JSON-RPC 2.0 对象帧且多数 sidecar 方法要求 `params` 为对象；后者是无 `jsonrpc/id` 的自定义请求 DTO，`params` 强制位置数组并拒绝未知字段，返回负载层 JSON 而非 JSON-RPC 信封 | #2：`SidecarClient::request` 发送 `{jsonrpc:"2.0",id,method,params}`，等待同 `id` 响应；sidecar `params_object` 拒绝非对象 `params`；#3：`UiRpcRequest` 仅允许 `method/params/protocolVersion/apiVersion`，`params` 必须数组；`invoke_rpc` 直接返回负载 JSON；I21：两者并存，无翻译层 | `crates/adapters/dao-plugin-sidecar/src/client.rs:202-225`；`crates/adapters/dao-plugin-sidecar/src/service.rs:122-132`；`crates/adapters/dao-ui-host/src/version.rs:59-121`；`.../src/dispatch.rs:112-127` | 在接线任务中定义单一传输契约或明确的双向翻译层（JSON-RPC 信封 ↔ `UiRpcRequest`、对象参数 ↔ 位置参数、错误信封 ↔ `RemoteResult`），并补齐协议契约测试；避免两套 RPC 解析器各自猜格式 | dsh-backend、dsh-fullstack、dsh-frontend |
| C-03 | 高 | 4 键配置存在两套独立实现且无转换/单一入口：T-I19 消费完整严格 JSON 文档并在 `plugins.client-ui-dao-memory` 下补齐，`PanelLimits` 用 `u32`、错误为 `ConfigError` 路径；T-I20 直接消费 4 键扁平对象，`UiPanelConfig` 用 `i64`、错误为 `dao-memory-panel: ...` 字符串，接受域至 JS 安全整数上界，且无文件/迁移能力 | #2：`PanelLimits` 字段 `u32`；`read_limit` 拒 >`u32::MAX`；`BridgedConfig::from_loaded` 写 `plugins.client-ui-dao-memory`；`from_document` 读该路径；#3：`UiPanelConfig` 私有 `i64`、`from_json` 调 `validate_object(CLIENT_UI_DAO_MEMORY_FIELDS, ..., &value, "client-ui-dao-memory", ...)`，拒绝未知键，错误字符串固定；I21：两者未互调，无 `BridgedConfig -> UiPanelConfig` 转换 | `.../adapter/config_bridge.rs:24-30,52-91,121-128,154-176,206-242`；`.../src/config.rs:19,23-28,53-91`；`crates/core/dao-config/src/schema.rs:297-336`；`crates/core/dao-config/src/plugins.rs:287-292` | 指定配置投影单一所有者；补显式转换或共享类型/校验函数；裁定 4 键有效上界（`u32` vs JS 安全整数）与错误消息/路径口径；把 `plugins` 文档到 4 键对象的提取写进跨层契约与测试 | dsh-backend、dsh-fullstack、dsh-eng-manager |
| C-04 | 中 | 两套协议握手身份/版本字段分叉：同用字面量 `"1.0"`，但协议名分别为 `dsh-dao-sidecar` 与 `dsh-dao-ui`；sidecar 握手结果含 `serverVersion/methods(22)/adrEntries/limits`，UI 握手结果含 `apiVersion/supportedProtocolVersions/methods(30)`；T-I20 删除了 `dao-ipc-protocol` 依赖并复制版本常量，未复用单一来源 | #2：`PROTOCOL_NAME="dsh-dao-sidecar"`、`PROTOCOL_VERSION="1.0"`、`SUPPORTED_PROTOCOL_VERSIONS=["1.0"]`；`remote_bridge.initialize` 严格校验 `protocol`+`protocolVersion` 并解析 `serverVersion/adrEntries`；#3：`UI_PROTOCOL_NAME="dsh-dao-ui"`、`UI_PROTOCOL_VERSION="1.0"`、`UI_RPC_API_VERSION="1.0"`、`initialize_ui_rpc` 仅接收版本并返回 5 字段；I21：两套常量/握手并存，无映射 | `crates/adapters/dao-ipc-protocol/src/lib.rs:47-51`；`crates/adapters/dao-plugin-sidecar/src/service.rs:597-611`；`.../adapter/remote_bridge.rs:175-205`；`.../src/version.rs:18-25,145-203`；`crates/adapters/dao-ui-host/Cargo.toml:11-15` | 明确 UI 协议是独立协议还是 sidecar 子 API；若是共享版本，改为引用 `dao-ipc-protocol` 单一常量；定义协议名/字段映射（`apiVersion`、`serverVersion`、`adrEntries`、`limits`）及双方可接受的握手测试 | dsh-backend、dsh-fullstack、dsh-frontend |
| C-05 | 中 | 错误态/错误码跨线映射缺失：T-I19 仅映射少量既有码，未知 JSON-RPC 错误统一折叠 `MEMORY_PANEL_UNAVAILABLE`，`RemoteFailure` 只保留 `code/rpc_code/message`；T-I20 有 4 个 UI 本地码（含 `MEMORY_SCOPE_UNBOUND`、`MEMORY_VECTOR_INDEX_UNAVAILABLE`）、`EMBEDDING_*` 透传和 `Raw` 透传码；两侧无 `UiError ↔ RemoteFailure/AdapterError` 转换；`RemoteFailure.message` 不进入 JSON，T-I20 `PanelRefusal` 亦无 `message/violations` | #2：`AdapterError::code` 白名单映射；`RemoteBridge::call` 对 `-32602`→`MEMORY_INPUT_INVALID`，其余→`MEMORY_PANEL_UNAVAILABLE`；`to_panel_json` 仅 `{ok,code}`；#3：`UiLocalErrorCode` 4 项、`UiErrorCode::{Local,Memory,Embedding,Raw}`、`PanelRefusal::from_error` 仅取 `code`；I21：无错误转换代码 | `.../adapter/mod.rs:77-98`；`.../adapter/remote_bridge.rs:23-25,245-267`；`.../adapter/lifecycle.rs:79-84`；`.../src/error.rs:13-42,51-73,120-127`；`.../src/wire.rs:170-203`；`.../src/dispatch.rs:81-84,101-109` | 在跨层契约中列出完整错误映射表（含 UI 本地码、`EMBEDDING_*`、`MEMORY_SCOPE_UNBOUND`、治理 violations 丢弃策略、传输错误兜底），实现单一转换并补跨层用例；不得新增稳定码 | dsh-backend、dsh-fullstack、dsh-frontend |
| C-06 | 中 | `UiHost` 装配契约未被 T-I19/T-I21 接线：T-I20 `UiHostParts` 需要外部注入 `ledger/scope/panel/memory_config/embedding/向量/别名索引/telemetry/backfill_completion/clock`；T-I19 `PluginAdapter` 只启动并监督 sidecar，不构造账本或 `UiHost`；T-I21 无装配代码，T-I21 报告承认以联调夹具在进程内驱动 `UiHost` | #2：`PluginAdapter` 仅持有 `AdapterOptions`/`SidecarSupervisor`/`RemoteBridge`/生命周期/P2 定时器，无 `UiHost`；#3：`UiHost::from_parts(UiHostParts)` 及 13 个公开字段，缺省 `from_parts` 要求完整注入；I21：`dao-ui-host` 无外部引用，仍只有夹具调用 | `.../adapter/mod.rs:218-229,230-257`；`.../adapter/tools.rs:132-140`；`.../src/host.rs:161-178,225-259`；`docs/deliveries/T-I21/T-I21-integration-report.md:133-135,207-217` | 定义宿主装配层（谁拥有 ledger/scope/embedding 等、如何由 `BridgedConfig` 生成 `MemoryCoreConfig`/`UiPanelConfig`、单写者锁顺序）；把装配与依赖注入纳入跨层任务和测试，不以夹具替代生产接线 | dsh-backend、dsh-fullstack、dsh-eng-manager |
| C-07 | 中 | 方法命名/参数约定双轨：T-I19 允许的 sidecar 方法为带斜杠命名空间（`status/get`、`tools/list`、`recall/assemble_context` 等 18 项）且 `call` 接受任意 `Option<Value>`；T-I20 为 30 个裸 camelCase 方法名（`list`、`memories`、`runtimeInfo`…），要求位置参数数量严格等于 `arity`（可选尾参也必须显式占位）；`daoMemoryPanel` Remote 命名空间未在 T-I20 代码中形成前缀/映射 | #2：`SIDECAR_METHODS` 为 22 个斜杠/词法名；`is_bridge_method("daoMemoryPanel.list") == false`；`remote_call(method, params)` 无 arity 校验；#3：`UI_METHODS` 30 项裸名 + `arity/optional_tail`；`dispatch::invoke` 对 `params.len() != arity` 返回 `MEMORY_INPUT_INVALID`；I21：两套清单无映射表 | `crates/adapters/dao-ipc-protocol/src/lib.rs:72-96`；`.../adapter/remote_bridge.rs:212-231,329-334`；`.../src/constants.rs:63-112`；`.../src/dispatch.rs:70-80,129-275` | 增加显式方法映射表（外部 Remote 名 `daoMemoryPanel.<method>` ↔ `UiHost` 方法 ↔ 可选 sidecar 传输），统一参数校验/显式尾参语义；映射表与契约测试作为接线前置 | dsh-backend、dsh-frontend、dsh-fullstack |
| C-08 | 中 | 插件清单/入口/能力声明在三线均不存在，且名称口径不完全一致：无 manifest 文件/类型/入口/能力字段；配置基名均为 `client-ui-dao-memory`，但 T-I20 错误前缀为 `dao-memory-panel`、UI 协议名为 `dsh-dao-ui`；T-I19 报告明确 TS/Cordis 壳未交付，T-I20 报告明确 TS Host Remote/本地 RPC 未交付 | #2：未找到/未验证；仅有 `UI_PLUGIN_NAME` 与 Rust 门面；#3：未找到/未验证；仅有 `CONFIG_BASE_PATH`、错误前缀、`UI_PROTOCOL_NAME` 与 Rust `UiHost`；I21：未找到/未验证（并集仍无 `.ts/.tsx/package.json` 或插件清单） | `.../adapter/config_bridge.rs:23-24`；`.../src/config.rs:19,68-78`；`.../src/version.rs:18-21`；`docs/deliveries/T-I19/T-I19-impl-report.md:46,233`；`docs/deliveries/T-I20/T-I20-impl-report.md:13,183,226-232`；`docs/deliveries/T-I21/T-I21-integration-report.md:207-217`；`git ls-tree` 无命中 | 先补插件清单契约（名称、入口、能力、协议/方法声明）并确定唯一命名口径；在清单落地前不得对外宣称插件形态可安装或 UI 形态可发现；本项标记未找到/未验证 | dsh-eng-manager、dsh-backend、dsh-frontend、dsh-fullstack |
| C-09 | 低 | 双层信封与错误承载类型双份实现、无共同类型/转换：JSON 形状已对齐，但 T-I19 使用 `RemoteResponse`/`RemoteFailure`，T-I20 使用 `RemoteResult`/`RemoteError`/`PanelRefusal`；两侧各自手工序列化，未来任一侧改字段/错误码可能静默漂移 | #2：`RemoteResponse::{Ok,Err}` + `to_remote_result_json`/`to_panel_json`；#3：`RemoteResult::{Ok,Failure}` + `RemoteError`/`PanelRefusal`；I21：两套类型均在各自 crate，无共享类型或转换 impl | `.../adapter/remote_bridge.rs:40-98`；`.../src/envelope.rs:18-69`；`.../src/wire.rs:170-203` | 若后续接线，优先抽共享信封类型或写最小转换层并加形状 golden 测试；当前保持现状但登记为漂移风险 | dsh-backend、dsh-fullstack |

---

## 8. 已对齐点清单（A-xx）

> 以下均为事实对齐或文件级一致，**不构成「通过」结论**；每项附证据。未列出的契约项见 §2–§6 的「未定义/未找到/未验证」标注。

| 编号 | 已对齐事实 | 证据（文件:行/命令） |
|---|---|---|
| A-01 | T-I21 携带 T-I19 最终树：`dae3649` 到 `1f9fbcd` 的 T-I19 路径（adapter 源码/测试与 T-I19 报告）diff 为空 | `git diff --stat dae3649 1f9fbcd -- crates/adapters/dao-plugin-sidecar docs/deliveries/T-I19` 空、exit 0 |
| A-02 | T-I21 携带 T-I20 最终树：`883ec02` 到 `1f9fbcd` 的 T-I20 路径（`dao-ui-host`、根清单/锁/文档、T-I20 报告）diff 为空 | `git diff --stat 883ec02 1f9fbcd -- crates/adapters/dao-ui-host Cargo.toml Cargo.lock README.md SECURITY.md docs/rust-rewrite/workspace-skeleton.md docs/deliveries/T-I20` 空、exit 0 |
| A-03 | 合并谱系完整：`121cd4c` 合入 `dae3649`，`2f2919a` 合入 `883ec02`；两 tip 均为 `1f9fbcd` 祖先 | `git show -s --format='%H%n%P' 121cd4c 2f2919a`；`git merge-base --is-ancestor` 均 exit 0 |
| A-04 | T-I21 合并后仅增加 T-I21 报告，代码零改动（`2f2919a..1f9fbcd` 仅 1 文件） | `git diff --stat 2f2919a 1f9fbcd` |
| A-05 | 4 个配置键名完全一致：`maxCandidates`、`maxMemories`、`maxBackfillFacets`、`reviewAlertThreshold` | `.../adapter/config_bridge.rs:27-30`；`.../src/constants.rs:9-15` |
| A-06 | 4 个配置键默认值一致：20/500/20/5，且两侧均声明派生自 `dao-config` `CLIENT_UI_DAO_MEMORY_FIELDS` | `.../adapter/config_bridge.rs:52-71,111-118`；`.../src/config.rs:30-33,80-90`；`crates/core/dao-config/src/plugins.rs:287-292` |
| A-07 | 4 键 camelCase JSON 视图一致（`to_json` 输出同键名、同默认值） | `.../adapter/config_bridge.rs:144-151`；`.../src/config.rs:111-118`；`crates/adapters/dao-ui-host/tests/constants_and_envelopes.rs:90-96` |
| A-08 | 双层失败信封 JSON 形状一致：外层 `{ok:false,error:{code}}`，负载层 `{ok:false,code}`；成功均为 `{ok:true,value}` / 负载层 `{ok:true,...}` | `.../adapter/remote_bridge.rs:72-89,305-317`；`.../src/envelope.rs:55-68`；`.../src/wire.rs:170-203` |
| A-09 | 两侧均复用既有稳定错误码、不新增稳定码；UI 本地码集合归 T-I20，sidecar/适配层归 T-I19；两侧 wire 均不输出 `violations` | `.../adapter/mod.rs:75-98`；`.../adapter/remote_bridge.rs:23-25,245-273`；`.../src/error.rs:13-42`；`.../src/wire.rs:170-203`；`docs/deliveries/T-I20/T-I20-impl-report.md:13,154-156` |
| A-10 | 两侧均为同步实现，无 `async`/tokio/futures；T-I19 门面用 `Result`/枚举返回，T-I20 30 方法用 `UiResult<T>`、分发入口用 `Value` | 两侧源码 `grep -RInE '\basync\b|tokio|futures|\.await'` 无命中；`.../adapter/mod.rs:230-515`；`.../src/methods.rs:57-850` |
| A-11 | 两侧协议版本字面量均为 `"1.0"`，且握手均要求显式版本并拒绝不匹配（协议名与返回字段不同见 C-04） | `crates/adapters/dao-ipc-protocol/src/lib.rs:49-51`；`crates/adapters/dao-plugin-sidecar/src/server.rs:109-136`；`.../src/version.rs:18-25,189-203` |
| A-12 | 配置插件基名一致：T-I19 `UI_PLUGIN_NAME="client-ui-dao-memory"`，T-I20 `CONFIG_BASE_PATH="client-ui-dao-memory"` | `.../adapter/config_bridge.rs:24`；`.../src/config.rs:19` |
| A-13 | 两分支文件集合零重叠（`main..dae3649` 与 `main..883ec02` 无同名文件），因此 T-I21 合并无文件级覆盖/冲突 | `git diff --name-only cc33633 dae3649` / `git diff --name-only cc33633 883ec02` 交集为空；`docs/deliveries/T-I21/T-I21-integration-report.md:53-56` |
| A-14 | T-I20 47 个 wire 类型与 30 个 UI 方法元数据在 T-I21 原样保留，行数/定义未变（`dae3649..1f9fbcd` 仅新增 T-I20 文件，`883ec02..1f9fbcd` 不触碰 `dao-ui-host`） | `git diff --stat 883ec02 1f9fbcd -- crates/adapters/dao-ui-host` 空；`.../src/wire.rs:16-64`；`.../src/constants.rs:77-108` |

---

## 9. 未找到 / 未验证项

| 项 | 状态 | 说明/证据 |
|---|---|---|
| 插件 manifest 文件/字段/入口/能力声明 | 未找到/未验证 | 三线均无插件 manifest 文件/类型；仓库无 `.ts/.tsx/.js/.jsx`/`package.json`；`git ls-tree` 与 `git grep` 无命中 |
| 真实 DSH 宿主/Cordis TS 壳 | 未找到/未验证 | T-I19 报告 §6.1 明确未交付/未实测；T-I21 报告 §5.1 明确未挂载宿主 |
| TS Host Remote、React UI、locale、6 spec、本地 RPC 最小客户端 | 未找到/未验证 | T-I20 报告 §8、T-I21 报告 §5.2–5.3 明确不在仓库/未运行 |
| 配置 schema 显式版本号/迁移版本字段 | 未找到/未验证 | T-I19 使用 `dao-config` 既有迁移报告（v0 迁移测试），T-I20 无版本字段；未见独立 schema 版本号定义 |
| T-I21 实际测试复跑 | 未验证（本次未执行） | 本次仅做只读 git/文件契约比对，未运行 `cargo test`；基线测试数仅作定位，未用本报告认证 |

---

## 10. 验证命令与结果摘要（本次只读核对）

```text
# 在临时只读克隆中执行（未改动工作区仓库源码）
git clone --no-checkout https://github.com/tansuo12/DSH-aixue-memory.git /tmp/dsh-contract-audit
git fetch origin refs/pull/2/head:refs/remotes/origin/pr-2 \
  refs/pull/3/head:refs/remotes/origin/pr-3 \
  refs/heads/trae/agent-i21-dual-form:refs/remotes/origin/i21

git show -s --format='%H%n%P%n%s' 121cd4c 2f2919a
git merge-base --is-ancestor dae3649 1f9fbcd     # exit 0
git merge-base --is-ancestor 883ec02 1f9fbcd     # exit 0
git diff --stat dae3649 1f9fbcd -- crates/adapters/dao-plugin-sidecar docs/deliveries/T-I19   # 空
git diff --stat 883ec02 1f9fbcd -- crates/adapters/dao-ui-host Cargo.toml Cargo.lock README.md SECURITY.md docs/rust-rewrite/workspace-skeleton.md docs/deliveries/T-I20  # 空
git diff --stat 2f2919a 1f9fbcd                  # 仅 T-I21-integration-report.md
git diff --check main...1f9fbcd                  # exit 0
grep -RIn "dao_ui_host\|dao-ui-host" crates --include='*.rs' --include='Cargo.toml'  # 无 crate 外引用
git ls-tree -r --name-only 1f9fbcd | grep -Ei '(^|/)(plugin|manifest|package)(\.|-|/)'  # 无命中
```

- 结果：文件树并集关系、合并谱系、无插件清单/TS 入口、无跨 crate 引用均已用上述命令取证；**未**执行构建/测试/真实宿主联调，因此不给出可用性或测试通过结论。

---

## 11. 建议处理顺序（仅建议，不代为决策）

1. 先由 `dsh-eng-manager`/契约所有者裁定 C-01、C-02、C-03、C-06 的跨层边界：UI 30 方法走 sidecar 还是独立本地 RPC；JSON-RPC 与 `UiRpcRequest` 的翻译责任；4 键配置单一投影；`UiHostParts` 的生产装配归属。
2. 契约裁定后新增跨层接线任务（独立角色），实现方法映射/参数转换/错误映射/配置转换，并以契约测试覆盖 C-01～C-07；不得在本核对分支直接改实现。
3. 补齐插件 manifest/入口/能力声明（C-08）并统一命名口径；补齐真实 TS/React/宿主联调后再由独立验证与用户实测。
4. C-09 作为低优先漂移项登记，接线时一并收敛共享信封类型。
