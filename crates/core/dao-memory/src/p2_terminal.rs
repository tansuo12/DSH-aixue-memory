// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! P2 终端能力纯函数：上下文/语义树与 5 个展开工具契约、usage 加权 PPR 注意力、
//! 五因子重力、背景任务调度、2C measure/score/distribution 表、认知画像与
//! 待批准梦沙盒。全部函数纯且确定性；对照 `dao-memory/src/p2-terminal.ts`。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use dao_core::cold::{js_trim, utf16_prefix};

/// 展开节点类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ContextNodeKind {
    Summary,
    Evidence,
    EvidenceSegment,
    Trajectory,
    Related,
}

impl ContextNodeKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Evidence => "evidence",
            Self::EvidenceSegment => "evidence_segment",
            Self::Trajectory => "trajectory",
            Self::Related => "related",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "summary" => Some(Self::Summary),
            "evidence" => Some(Self::Evidence),
            "evidence_segment" => Some(Self::EvidenceSegment),
            "trajectory" => Some(Self::Trajectory),
            "related" => Some(Self::Related),
            _ => None,
        }
    }
}

/// 一个展开工具契约；注册仍保持可选（T-I24）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpansionToolSpec {
    pub name: &'static str,
    pub node_kind: ContextNodeKind,
    pub description: &'static str,
    pub argument: &'static str,
}

/// 五个 P2 展开工具契约。
pub const P2_EXPANSION_TOOLS: [ExpansionToolSpec; 5] = [
    ExpansionToolSpec {
        name: "expand_summary",
        node_kind: ContextNodeKind::Summary,
        argument: "nodeId",
        description: "Expand one summary node into its bounded child summaries.",
    },
    ExpansionToolSpec {
        name: "expand_evidence",
        node_kind: ContextNodeKind::Evidence,
        argument: "nodeId",
        description: "Expand one evidence node into its source references.",
    },
    ExpansionToolSpec {
        name: "expand_evidence_segment",
        node_kind: ContextNodeKind::EvidenceSegment,
        argument: "nodeId",
        description: "Expand one evidence segment into its bounded source excerpt.",
    },
    ExpansionToolSpec {
        name: "expand_trajectory",
        node_kind: ContextNodeKind::Trajectory,
        argument: "nodeId",
        description: "Expand one trajectory node into ordered revision history entries.",
    },
    ExpansionToolSpec {
        name: "expand_related",
        node_kind: ContextNodeKind::Related,
        argument: "nodeId",
        description: "Expand one related node into linked memory summaries.",
    },
];

/// 一棵已 grounded 的上下文树节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextTreeNode {
    pub id: String,
    pub kind: ContextNodeKind,
    pub parent_id: Option<String>,
    pub summary: String,
    pub pointer: String,
    pub depth: i64,
    pub expandable: bool,
    pub ungrounded: bool,
}

/// 上下文树构建输入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextTreeRecord {
    pub id: String,
    pub kind: ContextNodeKind,
    pub parent_id: Option<String>,
    pub summary: String,
    pub pointer: String,
}

fn depth_of_context(
    id: &str,
    by_id: &HashMap<String, ContextTreeRecord>,
    depths: &mut HashMap<String, i64>,
    trail: &mut HashSet<String>,
) -> Result<i64, String> {
    if let Some(depth) = depths.get(id) {
        return Ok(*depth);
    }
    if !trail.insert(id.to_owned()) {
        return Err(format!("context tree: cyclic parent chain at {id}"));
    }
    let record = by_id
        .get(id)
        .ok_or_else(|| format!("context tree: missing node {id}"))?;
    let depth = match &record.parent_id {
        None => 0,
        Some(parent_id) => {
            if !by_id.contains_key(parent_id) {
                return Err(format!("context tree: missing parent {parent_id}"));
            }
            depth_of_context(parent_id, by_id, depths, trail)? + 1
        }
    };
    trail.remove(id);
    depths.insert(id.to_owned(), depth);
    Ok(depth)
}

/// 构建上下文树并逐指针 grounding；id 重复、父缺失或成环时报错。
pub fn build_context_tree(
    records: &[ContextTreeRecord],
    pointer_exists: &dyn Fn(&str) -> bool,
) -> Result<Vec<ContextTreeNode>, String> {
    let mut by_id: HashMap<String, ContextTreeRecord> = HashMap::new();
    for record in records {
        if by_id.contains_key(&record.id) {
            return Err(format!("context tree: duplicate node id {}", record.id));
        }
        by_id.insert(record.id.clone(), record.clone());
    }
    let mut depths = HashMap::new();
    let mut nodes = Vec::with_capacity(records.len());
    for record in records {
        let depth = depth_of_context(&record.id, &by_id, &mut depths, &mut HashSet::new())?;
        let expandable = !record.pointer.is_empty() && pointer_exists(&record.pointer);
        nodes.push(ContextTreeNode {
            id: record.id.clone(),
            kind: record.kind,
            parent_id: record.parent_id.clone(),
            summary: record.summary.clone(),
            pointer: record.pointer.clone(),
            depth,
            expandable,
            ungrounded: !expandable,
        });
    }
    nodes.sort_by_key(|node| node.depth);
    Ok(nodes)
}

/// 展开结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextExpansion {
    pub node: ContextTreeNode,
    pub children: Vec<ContextTreeNode>,
}

/// 展开一个上下文节点；red 节点不 fan-out，未知节点返回 `None`。
pub fn expand_context_node(
    tree: &[ContextTreeNode],
    node_id: &str,
) -> Option<ContextExpansion> {
    let node = tree.iter().find(|item| item.id == node_id)?.clone();
    if !node.expandable {
        return Some(ContextExpansion {
            node,
            children: Vec::new(),
        });
    }
    let children = tree
        .iter()
        .filter(|item| item.parent_id.as_deref() == Some(node_id))
        .cloned()
        .collect();
    Some(ContextExpansion { node, children })
}

/// 语义树节点输入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticTreeInput {
    pub id: String,
    pub summary: String,
    pub trigger_terms: Vec<String>,
    pub pointer: String,
    pub recall_mode: RecallMode,
    pub authority_tier: String,
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecallMode {
    Preload,
    Jit,
}

impl RecallMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Preload => "preload",
            Self::Jit => "jit",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "preload" => Some(Self::Preload),
            "jit" => Some(Self::Jit),
            _ => None,
        }
    }
}

/// 一棵已 grounded 的语义树节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticTreeNode {
    pub id: String,
    pub summary: String,
    pub trigger_terms: Vec<String>,
    pub pointer: String,
    pub recall_mode: RecallMode,
    pub authority_tier: String,
    pub parent_id: Option<String>,
    pub depth: i64,
    pub grounded: bool,
    pub children: Vec<String>,
}

fn depth_of_semantic(
    id: &str,
    by_id: &HashMap<String, SemanticTreeInput>,
    trail: &mut HashSet<String>,
) -> Result<i64, String> {
    if !trail.insert(id.to_owned()) {
        return Err(format!("semantic tree: cyclic parent chain at {id}"));
    }
    let input = by_id
        .get(id)
        .ok_or_else(|| format!("semantic tree: missing node {id}"))?;
    let depth = match &input.parent_id {
        None => 0,
        Some(parent_id) => depth_of_semantic(parent_id, by_id, trail)? + 1,
    };
    trail.remove(id);
    Ok(depth)
}

/// 构建语义树；未 grounding 节点仍可见但 `grounded=false`。
pub fn build_semantic_tree(
    inputs: &[SemanticTreeInput],
    pointer_exists: &dyn Fn(&str) -> bool,
) -> Result<Vec<SemanticTreeNode>, String> {
    let mut by_id = HashMap::new();
    for input in inputs {
        if by_id.contains_key(&input.id) {
            return Err("semantic tree: duplicate node id".to_owned());
        }
        by_id.insert(input.id.clone(), input.clone());
    }
    let mut children: HashMap<String, Vec<String>> = HashMap::new();
    for input in inputs {
        if let Some(parent_id) = &input.parent_id
            && !by_id.contains_key(parent_id)
        {
            return Err(format!("semantic tree: missing parent {parent_id}"));
        }
        if let Some(parent_id) = &input.parent_id {
            children
                .entry(parent_id.clone())
                .or_default()
                .push(input.id.clone());
        }
    }
    let mut nodes = Vec::with_capacity(inputs.len());
    for input in inputs {
        let depth = depth_of_semantic(&input.id, &by_id, &mut HashSet::new())?;
        nodes.push(SemanticTreeNode {
            id: input.id.clone(),
            summary: input.summary.clone(),
            trigger_terms: input.trigger_terms.clone(),
            pointer: input.pointer.clone(),
            recall_mode: input.recall_mode,
            authority_tier: input.authority_tier.clone(),
            parent_id: input.parent_id.clone(),
            depth,
            grounded: !input.pointer.is_empty() && pointer_exists(&input.pointer),
            children: children.get(&input.id).cloned().unwrap_or_default(),
        });
    }
    Ok(nodes)
}

/// 导航语义树：preload 摘要常驻，JIT 节点按触发词（忽略大小写）进入。
pub fn navigate_semantic_tree(
    nodes: &[SemanticTreeNode],
    terms: &[String],
    max_nodes: usize,
) -> Vec<SemanticTreeNode> {
    let normalized: Vec<String> = terms
        .iter()
        .map(|term| js_trim(term).to_lowercase())
        .filter(|term| !term.is_empty())
        .collect();
    let mut selected = Vec::new();
    for node in nodes {
        if !node.grounded {
            continue;
        }
        let triggered = node.recall_mode == RecallMode::Preload
            || node
                .trigger_terms
                .iter()
                .any(|term| normalized.contains(&term.to_lowercase()));
        if triggered {
            selected.push(node.clone());
            if selected.len() >= max_nodes {
                break;
            }
        }
    }
    selected
}

/// PPR 有向边。
#[derive(Debug, Clone, PartialEq)]
pub struct PprEdge {
    pub from: String,
    pub to: String,
    pub weight: Option<f64>,
}

/// usage 加权 PPR 图。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PprGraph {
    pub edges: Vec<PprEdge>,
    pub usage: BTreeMap<String, f64>,
}

/// PPR 调参。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PprOptions {
    pub damping: f64,
    pub tolerance: f64,
    pub max_iterations: i64,
    pub reverse_weight: f64,
    pub uniform_teleport: f64,
}

impl Default for PprOptions {
    fn default() -> Self {
        Self {
            damping: 0.85,
            tolerance: 1e-6,
            max_iterations: 50,
            reverse_weight: 0.5,
            uniform_teleport: 0.05,
        }
    }
}

/// 计算 usage 加权 personalized PageRank（反向边降权；usage 只偏置 teleport）。
pub fn compute_usage_ppr(
    graph: &PprGraph,
    options: &PprOptions,
) -> Result<BTreeMap<String, f64>, String> {
    let damping = options.damping;
    if !damping.is_finite() || !(0.0..=1.0).contains(&damping) {
        return Err("ppr: damping must be between 0 and 1".to_owned());
    }
    let tolerance = options.tolerance;
    let max_iterations = options.max_iterations.max(1);
    let reverse_weight = options.reverse_weight;
    let uniform_teleport = options.uniform_teleport;
    let mut nodes: BTreeSet<String> = graph.usage.keys().cloned().collect();
    let mut outgoing: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    let mut add_edge = |from: &str, to: &str, weight: f64| -> Result<(), String> {
        if !weight.is_finite() || weight <= 0.0 {
            return Err("ppr: edge weight must be positive".to_owned());
        }
        nodes.insert(from.to_owned());
        nodes.insert(to.to_owned());
        let row = outgoing.entry(from.to_owned()).or_default();
        *row.entry(to.to_owned()).or_insert(0.0) += weight;
        Ok(())
    };
    for edge in &graph.edges {
        let weight = edge.weight.unwrap_or(1.0);
        add_edge(&edge.from, &edge.to, weight)?;
        if reverse_weight > 0.0 {
            add_edge(&edge.to, &edge.from, weight * reverse_weight)?;
        }
    }
    let ordered: Vec<String> = nodes.into_iter().collect();
    if ordered.is_empty() {
        return Ok(BTreeMap::new());
    }
    let usage_total: f64 = ordered
        .iter()
        .map(|node| graph.usage.get(node).copied().unwrap_or(0.0).max(0.0))
        .sum();
    let count = ordered.len() as f64;
    let mut teleport = BTreeMap::new();
    for node in &ordered {
        let usage = graph.usage.get(node).copied().unwrap_or(0.0).max(0.0);
        let share = if usage_total > 0.0 {
            usage / usage_total
        } else {
            1.0 / count
        };
        teleport.insert(
            node.clone(),
            (1.0 - uniform_teleport) * share + uniform_teleport / count,
        );
    }
    let mut ranks: BTreeMap<String, f64> = ordered
        .iter()
        .map(|node| (node.clone(), 1.0 / count))
        .collect();
    for _ in 0..max_iterations {
        let mut next: BTreeMap<String, f64> =
            ordered.iter().map(|node| (node.clone(), 0.0)).collect();
        let mut dangling = 0.0;
        for node in &ordered {
            let rank = ranks.get(node).copied().unwrap_or(0.0);
            let Some(row) = outgoing.get(node) else {
                dangling += rank;
                continue;
            };
            if row.is_empty() {
                dangling += rank;
                continue;
            }
            let total: f64 = row.values().sum();
            for (target, weight) in row {
                let bucket = next.entry(target.clone()).or_insert(0.0);
                *bucket += damping * rank * (weight / total);
            }
        }
        let mut delta = 0.0;
        for node in &ordered {
            let injected =
                (1.0 - damping) * teleport.get(node).copied().unwrap_or(0.0) + damping * dangling / count;
            let value = next.get(node).copied().unwrap_or(0.0) + injected;
            next.insert(node.clone(), value);
            delta += (value - ranks.get(node).copied().unwrap_or(0.0)).abs();
        }
        ranks = next;
        if delta < tolerance {
            break;
        }
    }
    let total: f64 = ranks.values().sum();
    Ok(ordered
        .into_iter()
        .map(|node| {
            let value = ranks.get(&node).copied().unwrap_or(0.0);
            (node, value / total)
        })
        .collect())
}

/// 五因子重力输入（每因子由调用方归一化到 `[0,1]`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FiveFactorInput {
    pub semantic: f64,
    pub cooccurrence: f64,
    pub recency: f64,
    pub source_trust: f64,
    pub task_relevance: f64,
}

/// 五因子权重；默认和为 1。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FiveFactorWeights {
    pub semantic: f64,
    pub cooccurrence: f64,
    pub recency: f64,
    pub source_trust: f64,
    pub task_relevance: f64,
}

/// 默认五因子权重。
pub const DEFAULT_FIVE_FACTOR_WEIGHTS: FiveFactorWeights = FiveFactorWeights {
    semantic: 0.35,
    cooccurrence: 0.15,
    recency: 0.2,
    source_trust: 0.15,
    task_relevance: 0.15,
};

/// 指数时效衰减。
pub fn recency_factor(observed_at: i64, now: i64, half_life_ms: f64) -> Result<f64, String> {
    if !half_life_ms.is_finite() || half_life_ms <= 0.0 {
        return Err("gravity: halfLifeMs must be positive".to_owned());
    }
    let age = (now - observed_at).max(0) as f64;
    Ok(0.5f64.powf(age / half_life_ms))
}

/// 重力结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GravityResult {
    pub factors: FiveFactorInput,
    pub total: f64,
}

/// 合并五个重力因子为一个有界分数。
pub fn compute_five_factor_gravity(
    factors: FiveFactorInput,
    weights: FiveFactorWeights,
) -> Result<GravityResult, String> {
    let clamp = |value: f64| -> f64 {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let normalized = FiveFactorInput {
        semantic: clamp(factors.semantic),
        cooccurrence: clamp(factors.cooccurrence),
        recency: clamp(factors.recency),
        source_trust: clamp(factors.source_trust),
        task_relevance: clamp(factors.task_relevance),
    };
    let weight_sum = weights.semantic.max(0.0)
        + weights.cooccurrence.max(0.0)
        + weights.recency.max(0.0)
        + weights.source_trust.max(0.0)
        + weights.task_relevance.max(0.0);
    if !weight_sum.is_finite() || weight_sum <= 0.0 {
        return Err("gravity: weights must have a positive sum".to_owned());
    }
    let total = (normalized.semantic * weights.semantic.max(0.0)
        + normalized.cooccurrence * weights.cooccurrence.max(0.0)
        + normalized.recency * weights.recency.max(0.0)
        + normalized.source_trust * weights.source_trust.max(0.0)
        + normalized.task_relevance * weights.task_relevance.max(0.0))
        / weight_sum;
    Ok(GravityResult {
        factors: normalized,
        total: total.clamp(0.0, 1.0),
    })
}

/// 背景 P2 计算类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum P2TaskKind {
    DistributionRecalc,
    CalibrationUpdate,
    FeedbackApply,
    TreeRebuild,
    HotColdMigration,
}

impl P2TaskKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DistributionRecalc => "distribution-recalc",
            Self::CalibrationUpdate => "calibration-update",
            Self::FeedbackApply => "feedback-apply",
            Self::TreeRebuild => "tree-rebuild",
            Self::HotColdMigration => "hot-cold-migration",
        }
    }
}

/// 一个背景 P2 任务描述。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct P2Task {
    pub kind: P2TaskKind,
    pub priority: i64,
    pub budget_ms: i64,
}

/// 默认五个背景任务（按优先级）。
pub const P2_BACKGROUND_TASKS: [P2Task; 5] = [
    P2Task {
        kind: P2TaskKind::TreeRebuild,
        priority: 50,
        budget_ms: 30_000,
    },
    P2Task {
        kind: P2TaskKind::DistributionRecalc,
        priority: 40,
        budget_ms: 20_000,
    },
    P2Task {
        kind: P2TaskKind::CalibrationUpdate,
        priority: 30,
        budget_ms: 10_000,
    },
    P2Task {
        kind: P2TaskKind::FeedbackApply,
        priority: 20,
        budget_ms: 10_000,
    },
    P2Task {
        kind: P2TaskKind::HotColdMigration,
        priority: 10,
        budget_ms: 30_000,
    },
];

/// 一次背景运行的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct P2RunOutcome {
    pub ran: Vec<P2TaskKind>,
    pub skipped: Vec<P2TaskKind>,
    pub failed: Vec<P2TaskFailure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct P2TaskFailure {
    pub kind: P2TaskKind,
    pub error: String,
}

/// 按优先级在预算内执行有 handler 的背景任务。
pub fn run_p2_tasks<A, R>(
    tasks: &[P2Task],
    max_budget_ms: Option<i64>,
    mut available: A,
    mut run: R,
) -> P2RunOutcome
where
    A: FnMut(P2TaskKind) -> bool,
    R: FnMut(P2TaskKind) -> Result<(), String>,
{
    let mut order: Vec<P2Task> = tasks.to_vec();
    order.sort_by_key(|task| -task.priority);
    let mut ran = Vec::new();
    let mut skipped = Vec::new();
    let mut failed = Vec::new();
    let mut remaining = max_budget_ms.unwrap_or(i64::MAX);
    for task in order {
        if !available(task.kind) || task.budget_ms > remaining {
            skipped.push(task.kind);
            continue;
        }
        remaining -= task.budget_ms;
        match run(task.kind) {
            Ok(()) => ran.push(task.kind),
            Err(error) => failed.push(P2TaskFailure {
                kind: task.kind,
                error: utf16_prefix(&error, 200).to_owned(),
            }),
        }
    }
    P2RunOutcome {
        ran,
        skipped,
        failed,
    }
}

/// 一条 measure KV 行。
#[derive(Debug, Clone, PartialEq)]
pub struct MeasureKvRow {
    pub key: String,
    pub subject_id: String,
    pub facet_id: String,
    pub value: f64,
    pub unit: String,
    pub observed_at: i64,
    pub authority: String,
    pub source_refs: Vec<String>,
    pub memory_id: Option<String>,
    pub revision_id: Option<String>,
}

/// score 变更原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreChangeReason {
    NewObservation,
    Calibration,
    AttitudeShift,
    Correction,
}

impl ScoreChangeReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NewObservation => "new_observation",
            Self::Calibration => "calibration",
            Self::AttitudeShift => "attitude_shift",
            Self::Correction => "correction",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "new_observation" => Some(Self::NewObservation),
            "calibration" => Some(Self::Calibration),
            "attitude_shift" => Some(Self::AttitudeShift),
            "correction" => Some(Self::Correction),
            _ => None,
        }
    }
}

/// 一条 score 历史行。
#[derive(Debug, Clone, PartialEq)]
pub struct ScoreHistoryRow {
    pub key: String,
    pub score: f64,
    pub scale_version: String,
    pub computed_at: i64,
    pub change_reason: ScoreChangeReason,
    pub knower_id: Option<String>,
    pub knower_type: Option<String>,
    pub reference_frame: Option<String>,
    pub memory_id: Option<String>,
    pub revision_id: Option<String>,
    pub authority: Option<String>,
    pub source_refs: Option<Vec<String>>,
}

/// 一条 score 分布摘要。
#[derive(Debug, Clone, PartialEq)]
pub struct ScoreDistributionRow {
    pub key: String,
    pub count: i64,
    pub mean: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
    pub updated_at: i64,
    pub knower_id: Option<String>,
    pub knower_type: Option<String>,
    pub scale_version: Option<String>,
    pub reference_frame: Option<String>,
    pub p25: Option<f64>,
    pub median: Option<f64>,
    pub p75: Option<f64>,
}

/// 2C 三表状态。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TwoCTables {
    pub measures: Vec<MeasureKvRow>,
    pub score_history: Vec<ScoreHistoryRow>,
    pub score_distributions: Vec<ScoreDistributionRow>,
}

/// 一条 subject/facet measure 的复合键。
pub fn two_c_measure_key(
    subject_id: &str,
    facet_id: &str,
    measure: &str,
    revision_id: Option<&str>,
) -> String {
    match revision_id {
        None => format!("{subject_id}\u{0000}{facet_id}\u{0000}{measure}"),
        Some(revision_id) => {
            format!("{subject_id}\u{0000}{facet_id}\u{0000}{measure}\u{0000}{revision_id}")
        }
    }
}

/// 一条 score 轨道的复合键（knower/scale/referenceFrame 永不混合）。
pub fn two_c_score_key(
    subject_id: &str,
    facet_id: &str,
    knower_id: &str,
    scale_version: &str,
    reference_frame: &str,
) -> String {
    format!(
        "{subject_id}\u{0000}{facet_id}\u{0000}score\u{0000}{knower_id}\u{0000}{scale_version}\u{0000}{reference_frame}"
    )
}

/// 插入/更新一条 measure 行；只替换同键更旧的观察。
pub fn upsert_measure_kv(tables: &TwoCTables, row: MeasureKvRow) -> TwoCTables {
    if let Some(existing) = tables.measures.iter().find(|item| item.key == row.key)
        && existing.observed_at > row.observed_at
    {
        return tables.clone();
    }
    let mut next = tables.clone();
    next.measures.retain(|item| item.key != row.key);
    next.measures.push(row);
    next
}

/// 追加一条 score 历史；与最新同键同 scale 且同分则无操作。
pub fn append_score_history(tables: &TwoCTables, row: ScoreHistoryRow) -> TwoCTables {
    if let Some(latest) = tables
        .score_history
        .iter()
        .rev()
        .find(|item| item.key == row.key)
        && latest.score == row.score
        && latest.scale_version == row.scale_version
    {
        return tables.clone();
    }
    let mut next = tables.clone();
    next.score_history.push(row);
    next
}

fn first_defined(
    rows: &[ScoreHistoryRow],
    field: fn(&ScoreHistoryRow) -> Option<&String>,
) -> Option<String> {
    rows.iter().find_map(|row| field(row).cloned())
}

fn quantile_of(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let position = (sorted.len() - 1) as f64 * q;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    let lower_value = sorted[lower];
    let upper_value = sorted.get(upper).copied().unwrap_or(lower_value);
    lower_value + (upper_value - lower_value) * (position - lower as f64)
}

/// 从 score 历史重算某键分布；无历史时移除该键分布。
pub fn recompute_score_distribution(
    tables: &TwoCTables,
    key: &str,
    now: i64,
) -> TwoCTables {
    let history: Vec<&ScoreHistoryRow> = tables
        .score_history
        .iter()
        .filter(|item| item.key == key)
        .collect();
    if history.is_empty() {
        let mut next = tables.clone();
        next.score_distributions.retain(|item| item.key != key);
        return next;
    }
    let scores: Vec<f64> = history.iter().map(|item| item.score).collect();
    let mut sorted = scores.clone();
    sorted.sort_by(|left, right| left.total_cmp(right));
    let count = scores.len() as f64;
    let mean = scores.iter().sum::<f64>() / count;
    let variance = scores.iter().map(|value| (value - mean).powi(2)).sum::<f64>() / count;
    let owned: Vec<ScoreHistoryRow> = history.iter().map(|row| (*row).clone()).collect();
    let row = ScoreDistributionRow {
        key: key.to_owned(),
        count: scores.len() as i64,
        mean,
        std_dev: variance.sqrt(),
        min: sorted[0],
        max: sorted[sorted.len() - 1],
        updated_at: now,
        knower_id: first_defined(&owned, |item| item.knower_id.as_ref()),
        knower_type: first_defined(&owned, |item| item.knower_type.as_ref()),
        scale_version: owned
            .first()
            .map(|item| item.scale_version.clone()),
        reference_frame: first_defined(&owned, |item| item.reference_frame.as_ref()),
        p25: Some(quantile_of(&sorted, 0.25)),
        median: Some(quantile_of(&sorted, 0.5)),
        p75: Some(quantile_of(&sorted, 0.75)),
    };
    let mut next = tables.clone();
    next.score_distributions.retain(|item| item.key != key);
    next.score_distributions.push(row);
    next
}

/// 认知画像行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CognitionProfile {
    pub subject_id: String,
    pub facet_count: i64,
    pub facets: Vec<String>,
    pub updated_at: i64,
}

/// 认知大脑的一条决策链步骤。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CognitionDecisionStep {
    pub decision_id: String,
    pub subject_id: String,
    pub action: String,
    pub evidence: Vec<String>,
    pub at: i64,
}

/// 经验反馈类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ExperienceFeedbackKind {
    Correction,
    Reinforcement,
    Preference,
    Warning,
    Procedure,
}

impl ExperienceFeedbackKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Correction => "correction",
            Self::Reinforcement => "reinforcement",
            Self::Preference => "preference",
            Self::Warning => "warning",
            Self::Procedure => "procedure",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "correction" => Some(Self::Correction),
            "reinforcement" => Some(Self::Reinforcement),
            "preference" => Some(Self::Preference),
            "warning" => Some(Self::Warning),
            "procedure" => Some(Self::Procedure),
            _ => None,
        }
    }

    pub const fn rate_gate_ms(self) -> i64 {
        match self {
            Self::Correction => 0,
            Self::Reinforcement => 60_000,
            Self::Preference => 300_000,
            Self::Warning => 600_000,
            Self::Procedure => 3_600_000,
        }
    }
}

/// 一条经验反馈行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExperienceFeedback {
    pub kind: ExperienceFeedbackKind,
    pub subject_id: String,
    pub body: String,
    pub created_at: i64,
}

/// 从活跃 facet 投影认知画像（facet 去重排序）。
pub fn project_cognition_profile(
    subject_id: &str,
    facets: &[String],
    now: i64,
) -> CognitionProfile {
    let unique: BTreeSet<String> = facets.iter().cloned().collect();
    let facets: Vec<String> = unique.into_iter().collect();
    CognitionProfile {
        subject_id: subject_id.to_owned(),
        facet_count: facets.len() as i64,
        facets,
        updated_at: now,
    }
}

/// 多速率反馈门控：非零间隔的类别在每个间隔内最多应用一次。
pub fn should_apply_feedback(
    kind: ExperienceFeedbackKind,
    last_applied_at: Option<i64>,
    now: i64,
) -> bool {
    match last_applied_at {
        None => true,
        Some(last) => now - last >= kind.rate_gate_ms(),
    }
}

/// 梦沙盒候选状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DreamStatus {
    PendingApproval,
    Approved,
    Rejected,
}

impl DreamStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PendingApproval => "pending_approval",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending_approval" => Some(Self::PendingApproval),
            "approved" => Some(Self::Approved),
            "rejected" => Some(Self::Rejected),
            _ => None,
        }
    }
}

/// 梦决策。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DreamDecision {
    Approved,
    Rejected,
}

impl DreamDecision {
    pub const fn status(self) -> DreamStatus {
        match self {
            Self::Approved => DreamStatus::Approved,
            Self::Rejected => DreamStatus::Rejected,
        }
    }
}

/// 一条梦候选；待批准候选永不进入召回。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DreamProposal {
    pub proposal_id: String,
    pub summary: String,
    pub source_revisions: Vec<String>,
    pub status: DreamStatus,
    pub created_at: i64,
}

/// 梦沙盒状态。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DreamSandbox {
    pub proposals: Vec<DreamProposal>,
}

/// 创建空梦沙盒。
pub fn create_dream_sandbox() -> DreamSandbox {
    DreamSandbox::default()
}

/// 创建一个 `pending_approval` 候选；同 proposalId 重复时忽略。
pub fn propose_dream(
    sandbox: &DreamSandbox,
    input: DreamProposalInput,
) -> (DreamSandbox, DreamProposal) {
    if let Some(existing) = sandbox
        .proposals
        .iter()
        .find(|item| item.proposal_id == input.proposal_id)
    {
        return (sandbox.clone(), existing.clone());
    }
    let proposal = DreamProposal {
        proposal_id: input.proposal_id,
        summary: input.summary,
        source_revisions: input.source_revisions,
        status: DreamStatus::PendingApproval,
        created_at: input.created_at,
    };
    let mut next = sandbox.clone();
    next.proposals.push(proposal.clone());
    (next, proposal)
}

/// 梦提案输入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DreamProposalInput {
    pub proposal_id: String,
    pub summary: String,
    pub source_revisions: Vec<String>,
    pub created_at: i64,
}

/// 只列出可进入召回的已批准候选。
pub fn recallable_dreams(sandbox: &DreamSandbox) -> Vec<DreamProposal> {
    sandbox
        .proposals
        .iter()
        .filter(|item| item.status == DreamStatus::Approved)
        .cloned()
        .collect()
}

/// 决策一条待批准梦候选；id 未知或非 pending 时返回原沙盒。
pub fn decide_dream(
    sandbox: &DreamSandbox,
    proposal_id: &str,
    decision: DreamDecision,
) -> DreamSandbox {
    if !sandbox
        .proposals
        .iter()
        .any(|item| item.proposal_id == proposal_id && item.status == DreamStatus::PendingApproval)
    {
        return sandbox.clone();
    }
    let mut next = sandbox.clone();
    for item in &mut next.proposals {
        if item.proposal_id == proposal_id {
            item.status = decision.status();
        }
    }
    next
}

/// 选择可被梦运行抢占的最低优先级背景任务。
pub fn preemptable_task(running: &[P2Task]) -> Option<P2Task> {
    let mut selected: Option<P2Task> = None;
    for task in running {
        match selected {
            None => selected = Some(*task),
            Some(current) if task.priority < current.priority => selected = Some(*task),
            _ => {}
        }
    }
    selected
}

/// 上下文树节点输出为 camelCase JSON。
pub fn context_node_to_json(node: &ContextTreeNode) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    map.insert("id".to_owned(), serde_json::Value::String(node.id.clone()));
    map.insert(
        "kind".to_owned(),
        serde_json::Value::String(node.kind.as_str().to_owned()),
    );
    if let Some(parent_id) = &node.parent_id {
        map.insert(
            "parentId".to_owned(),
            serde_json::Value::String(parent_id.clone()),
        );
    }
    map.insert(
        "summary".to_owned(),
        serde_json::Value::String(node.summary.clone()),
    );
    map.insert(
        "pointer".to_owned(),
        serde_json::Value::String(node.pointer.clone()),
    );
    map.insert("depth".to_owned(), serde_json::Value::from(node.depth));
    map.insert("expandable".to_owned(), serde_json::Value::Bool(node.expandable));
    map.insert("ungrounded".to_owned(), serde_json::Value::Bool(node.ungrounded));
    serde_json::Value::Object(map)
}

/// 语义树节点输出为 camelCase JSON。
pub fn semantic_node_to_json(node: &SemanticTreeNode) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    map.insert("id".to_owned(), serde_json::Value::String(node.id.clone()));
    map.insert(
        "summary".to_owned(),
        serde_json::Value::String(node.summary.clone()),
    );
    map.insert(
        "triggerTerms".to_owned(),
        serde_json::Value::Array(
            node.trigger_terms
                .iter()
                .cloned()
                .map(serde_json::Value::String)
                .collect(),
        ),
    );
    map.insert(
        "pointer".to_owned(),
        serde_json::Value::String(node.pointer.clone()),
    );
    map.insert(
        "recallMode".to_owned(),
        serde_json::Value::String(node.recall_mode.as_str().to_owned()),
    );
    map.insert(
        "authorityTier".to_owned(),
        serde_json::Value::String(node.authority_tier.clone()),
    );
    if let Some(parent_id) = &node.parent_id {
        map.insert(
            "parentId".to_owned(),
            serde_json::Value::String(parent_id.clone()),
        );
    }
    map.insert("depth".to_owned(), serde_json::Value::from(node.depth));
    map.insert("grounded".to_owned(), serde_json::Value::Bool(node.grounded));
    map.insert(
        "children".to_owned(),
        serde_json::Value::Array(
            node.children
                .iter()
                .cloned()
                .map(serde_json::Value::String)
                .collect(),
        ),
    );
    serde_json::Value::Object(map)
}
