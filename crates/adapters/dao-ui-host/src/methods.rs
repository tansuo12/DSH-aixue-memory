// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `UiHost` 的 30 个 Remote 方法实现（顺序与 T-C02 §4 一致）。
//!
//! 4 个方法免 scope：`runtime_info`、`rebuild_vector_index`、`test_embedding`、
//! `wake_telemetry`；其余 26 个方法先检查 scope，未绑定一律 `MEMORY_SCOPE_UNBOUND`。

use dao_core::cold::{utf16_len, utf16_prefix};
use dao_core::ledger::{
    AliasRecord, AliasStatus, AuthorityTier, MemoryStatus, RecordKind, RelationType,
    RevisionRecord, Scope, normalize_alias_text,
};
use dao_memory::alias::{
    AliasBackfillInput, AliasBackfillOutcome, backfill_facet_aliases, valid_backfill_langs,
};
use dao_memory::embedding::{
    EmbeddingClient, EmbeddingClientOptions, EmbeddingErrorCode, resolve_embedding_config,
};
use dao_memory::error::MemoryError;
use dao_memory::p2_terminal::{
    DreamDecision, DreamProposal, ExperienceFeedback, ExperienceFeedbackKind,
};
use dao_memory::source::preview_of_value;
use dao_memory::tool_handlers::format_value;

use crate::constants::{
    BATCH_LIMIT, CHANGE_REASON_DELETE, CHANGE_REASON_DELETE_MANY, CHANGE_REASON_REJECT,
    CHANGE_REASON_REJECT_MANY, QUERY_MAX_CHARS, TAG_MAX_CHARS, tag_management_reason,
};
use crate::error::{UiError, UiErrorCode, UiLocalErrorCode, UiResult};
use crate::host::{BackfillLedger, UiHost};
use crate::wire::{
    AliasView, BatchItemResult, CandidateView, DreamProposalView, EmbeddingTestDraft,
    EmbeddingTestResult, ExperienceFeedbackKindView, ExperienceFeedbackView,
    ForgettingConfirmationValue, ForgettingProposalView, MemoryDraft, MemoryMutation, MemoryPage,
    MemoryValue, MemoryView, P2DreamDraft, P2FeedbackDraft, P2MaintenanceOutcomeView,
    P2StatusView, ReviewAlert, RuntimeEmbedding, TagCount, TagMutationOutcome, WakeTelemetryView,
};

fn validate_tag_input(value: &str) -> UiResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || utf16_len(trimmed) > TAG_MAX_CHARS {
        return Err(UiError::input_invalid(
            "tag must be non-empty and at most 32 characters",
        ));
    }
    Ok(trimmed.to_owned())
}

impl UiHost {
    // ------------------------------------------------------------------
    // 1. list
    // ------------------------------------------------------------------

    /// `list()`：候选项 + 评审根，各限 `maxCandidates`，先候选后评审。
    pub fn list(&self) -> UiResult<Vec<CandidateView>> {
        let scope = self.require_scope()?;
        let limit = self.config.max_candidates() as usize;
        let mut out = Vec::new();
        for status in [MemoryStatus::Candidate, MemoryStatus::Review] {
            let entries = self.roots_with_status(&scope, status, limit)?;
            for (root, revision) in entries {
                let preview = preview_of_value(&revision.value).unwrap_or_default();
                out.push(CandidateView {
                    status: root.status.as_str().to_owned(),
                    memory_id: root.memory_id.clone(),
                    revision_id: revision.revision_id.clone(),
                    generation: root.generation,
                    subject_id: revision.subject_id.clone(),
                    facet_id: revision.facet_id.clone(),
                    kind: revision.kind.as_str().to_owned(),
                    authority: revision.authority.as_str().to_owned(),
                    preview,
                    change_reason: revision.change_reason.clone(),
                    source_refs: revision.source_refs.clone(),
                    observed_at: revision.observed_at,
                    recorded_at: revision.recorded_at,
                    tags: revision.tags.clone().unwrap_or_default(),
                });
            }
        }
        Ok(out)
    }

    // ------------------------------------------------------------------
    // 2. memories
    // ------------------------------------------------------------------

    /// `memories(query?, tag?, limit?, offset?)`：过滤前分页、宿主侧过滤、冻结 `hasMore` 口径。
    pub fn memories(
        &self,
        query: Option<&str>,
        tag: Option<&str>,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> UiResult<MemoryPage> {
        let scope = self.require_scope()?;
        let max_memories = self.config.max_memories();
        let page_size = match limit {
            Some(value) if value > 0 => value.min(max_memories) as usize,
            _ => max_memories as usize,
        };
        let start = match offset {
            Some(value) if value > 0 => value as usize,
            _ => 0,
        };
        let entries = self.active_entries(&scope, page_size, start)?;
        let has_more = entries.len() == page_size;
        let tag_filter = tag.and_then(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        });
        let query_filter = query.and_then(|raw| {
            let lower = raw.trim().to_lowercase();
            if lower.is_empty() {
                None
            } else {
                Some(utf16_prefix(&lower, QUERY_MAX_CHARS).to_owned())
            }
        });
        let mut memories = Vec::new();
        for (root, revision) in entries {
            let tags = revision.tags.clone().unwrap_or_default();
            if let Some(tag) = tag_filter.as_deref()
                && !tags.iter().any(|item| item == tag)
            {
                continue;
            }
            if let Some(query) = query_filter.as_deref() {
                let haystack = [
                    revision.subject_id.as_str(),
                    revision.facet_id.as_str(),
                    format_value(&revision.value).as_str(),
                    revision.change_reason.as_str(),
                    tags.join(" ").as_str(),
                ]
                .join(" ")
                .to_lowercase();
                if !haystack.contains(query) {
                    continue;
                }
            }
            let value = MemoryValue::from_facet_value(&revision.value);
            let preview = preview_of_value(&revision.value).unwrap_or_default();
            memories.push(MemoryView {
                memory_id: root.memory_id.clone(),
                revision_id: revision.revision_id.clone(),
                generation: root.generation,
                status: root.status.as_str().to_owned(),
                subject_id: revision.subject_id.clone(),
                facet_id: revision.facet_id.clone(),
                kind: revision.kind.as_str().to_owned(),
                authority: revision.authority.as_str().to_owned(),
                value,
                preview,
                change_reason: revision.change_reason.clone(),
                observed_at: revision.observed_at,
                recorded_at: revision.recorded_at,
                tags,
            });
        }
        let total = memories.len();
        Ok(MemoryPage {
            memories,
            total,
            has_more: Some(has_more),
        })
    }

    // ------------------------------------------------------------------
    // 3. tags
    // ------------------------------------------------------------------

    /// `tags()`：活动第一页 + 候选第一页标签聚合；count 降序、同数标签升序。
    pub fn tags(&self) -> UiResult<Vec<TagCount>> {
        let scope = self.require_scope()?;
        let active = self.active_entries(&scope, self.config.max_memories() as usize, 0)?;
        let candidates =
            self.roots_with_status(&scope, MemoryStatus::Candidate, self.config.max_candidates() as usize)?;
        let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for (_, revision) in active.into_iter().chain(candidates.into_iter()) {
            for tag in revision.tags.unwrap_or_default() {
                *counts.entry(tag).or_insert(0) += 1;
            }
        }
        let mut out: Vec<TagCount> = counts
            .into_iter()
            .map(|(tag, count)| TagCount { tag, count })
            .collect();
        out.sort_by(|left, right| right.count.cmp(&left.count).then(left.tag.cmp(&right.tag)));
        Ok(out)
    }

    // ------------------------------------------------------------------
    // 4. runtimeInfo（免 scope）
    // ------------------------------------------------------------------

    /// `runtimeInfo()`：已生效实例身份与 embedding 路由。
    pub fn runtime_info(&self) -> UiResult<(i64, RuntimeEmbedding)> {
        let embedding = match &self.embedding {
            Some(config) => RuntimeEmbedding {
                enabled: config.enabled,
                provider: config.provider.as_str().to_owned(),
                model: config.model.clone(),
                dimensions: config.dimensions,
                base_url: config.safe_base_url(),
            },
            None => RuntimeEmbedding::disabled(),
        };
        Ok((self.started_at, embedding))
    }

    // ------------------------------------------------------------------
    // 5. rebuildVectorIndex（免 scope）
    // ------------------------------------------------------------------

    /// `rebuildVectorIndex()`：清空部署向量索引（不动记忆），返回清除计数。
    pub fn rebuild_vector_index(&mut self) -> UiResult<(usize, usize)> {
        let Some(index) = &self.vector_index else {
            return Err(UiError::local(
                UiLocalErrorCode::VectorIndexUnavailable,
                "deployment vector index is unavailable",
            ));
        };
        let cleared = {
            let mut borrow = index.borrow_mut();
            let size = borrow.size();
            borrow.clear();
            size
        };
        let cleared_alias = match &self.alias_vector_index {
            Some(alias_index) => {
                let mut borrow = alias_index.borrow_mut();
                let size = borrow.size();
                borrow.clear();
                size
            }
            None => 0,
        };
        Ok((cleared, cleared_alias))
    }

    // ------------------------------------------------------------------
    // 6. testEmbedding（免 scope）
    // ------------------------------------------------------------------

    /// `testEmbedding(draft?)`：可用未保存草稿探针；失败返回 `{ok:false,code,message?}`。
    pub fn test_embedding(&self, draft: Option<&serde_json::Value>) -> EmbeddingTestResult {
        let resolved = match draft {
            None | Some(serde_json::Value::Null) => match &self.embedding {
                Some(config) => config.clone(),
                None => {
                    return EmbeddingTestResult::Failure {
                        code: "EMBEDDING_DISABLED".to_owned(),
                        message: None,
                    };
                }
            },
            Some(value) => {
                let parsed = match EmbeddingTestDraft::from_json(value) {
                    Ok(parsed) => parsed,
                    Err(error) => {
                        return EmbeddingTestResult::Failure {
                            code: "EMBEDDING_CONFIG_INVALID".to_owned(),
                            message: Some(error.detail().to_owned()),
                        };
                    }
                };
                let raw = parsed.to_embedding_raw();
                match resolve_embedding_config(&raw, &self.embedding_env, None, "embedding") {
                    Ok(config) => config,
                    Err(error) => {
                        return EmbeddingTestResult::Failure {
                            code: "EMBEDDING_CONFIG_INVALID".to_owned(),
                            message: Some(error.to_string()),
                        };
                    }
                }
            }
        };
        let options = EmbeddingClientOptions {
            transport: self.embedding_transport.clone(),
            ..EmbeddingClientOptions::default()
        };
        let client = EmbeddingClient::with_options(resolved, options);
        match client.probe(None) {
            Ok(probe) => {
                let models = client.list_models(None).unwrap_or_default();
                EmbeddingTestResult::Ok {
                    dimensions: probe.dimensions,
                    model: probe.model,
                    models,
                }
            }
            Err(error) => {
                let code = if error.code() == EmbeddingErrorCode::Disabled {
                    "EMBEDDING_DISABLED".to_owned()
                } else {
                    error.code_str().to_owned()
                };
                let message = if code == "EMBEDDING_DISABLED" {
                    None
                } else {
                    Some(error.message().to_owned())
                };
                EmbeddingTestResult::Failure { code, message }
            }
        }
    }

    // ------------------------------------------------------------------
    // 7-10. confirm / reject / confirmMany / rejectMany
    // ------------------------------------------------------------------

    /// `confirm(memoryId)`：确认候选/评审根为活动记忆。
    pub fn confirm(&self, memory_id: &str) -> UiResult<()> {
        let scope = self.require_scope()?;
        let memory_id = Self::validate_id(memory_id)?;
        let (root, _revision) = self.read_memory(&scope, &memory_id)?;
        if !matches!(root.status, MemoryStatus::Candidate | MemoryStatus::Review) {
            return Err(UiError::conflict("memory is not a candidate"));
        }
        let mut borrow = self.ledger.borrow_mut();
        borrow
            .compare_and_set_root(&scope, &memory_id, root.generation, MemoryStatus::Active)
            .map_err(|error| UiError::from(MemoryError::from(error)))?;
        Ok(())
    }

    /// `reject(memoryId)`：驳回候选（erase 根，固定中文 reason）。
    pub fn reject(&self, memory_id: &str) -> UiResult<()> {
        let scope = self.require_scope()?;
        let memory_id = Self::validate_id(memory_id)?;
        self.erase(&scope, &memory_id, CHANGE_REASON_REJECT)?;
        Ok(())
    }

    /// `confirmMany(ids)`：上限 100，逐项执行、单项失败不中止。
    pub fn confirm_many(&self, ids: &[String]) -> UiResult<Vec<BatchItemResult>> {
        let scope = self.require_scope()?;
        if ids.len() > BATCH_LIMIT {
            return Err(UiError::input_invalid("confirmMany accepts at most 100 ids"));
        }
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            match self.confirm_in_scope(&scope, id) {
                Ok(()) => out.push(BatchItemResult::success(id.clone())),
                Err(error) => out.push(BatchItemResult::failure(id.clone(), error.code_str())),
            }
        }
        Ok(out)
    }

    fn confirm_in_scope(&self, scope: &Scope, memory_id: &str) -> UiResult<()> {
        let memory_id = Self::validate_id(memory_id)?;
        let (root, _revision) = self.read_memory(scope, &memory_id)?;
        if !matches!(root.status, MemoryStatus::Candidate | MemoryStatus::Review) {
            return Err(UiError::conflict("memory is not a candidate"));
        }
        let mut borrow = self.ledger.borrow_mut();
        borrow
            .compare_and_set_root(scope, &memory_id, root.generation, MemoryStatus::Active)
            .map_err(|error| UiError::from(MemoryError::from(error)))?;
        Ok(())
    }

    /// `rejectMany(ids)`：上限 100，固定中文 reason，逐项结果。
    pub fn reject_many(&self, ids: &[String]) -> UiResult<Vec<BatchItemResult>> {
        let scope = self.require_scope()?;
        if ids.len() > BATCH_LIMIT {
            return Err(UiError::input_invalid("rejectMany accepts at most 100 ids"));
        }
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            match Self::validate_id(id)
                .and_then(|id| self.erase(&scope, &id, CHANGE_REASON_REJECT_MANY))
            {
                Ok(_) => out.push(BatchItemResult::success(id.clone())),
                Err(error) => out.push(BatchItemResult::failure(id.clone(), error.code_str())),
            }
        }
        Ok(out)
    }

    // ------------------------------------------------------------------
    // 11-13. aliases / retireAlias / backfillAliases
    // ------------------------------------------------------------------

    fn validate_handle(value: &str, name: &str) -> UiResult<String> {
        let trimmed = value.trim();
        if trimmed.is_empty() || utf16_len(trimmed) > 128 {
            return Err(UiError::input_invalid(format!(
                "{name} must be non-empty and at most 128 characters"
            )));
        }
        Ok(trimmed.to_owned())
    }

    /// `aliases(subjectId, facetId)`：一个 facet 的唤醒名。
    pub fn aliases(&self, subject_id: &str, facet_id: &str) -> UiResult<Vec<AliasView>> {
        let scope = self.require_scope()?;
        let subject_id = Self::validate_handle(subject_id, "subjectId")?;
        let facet_id = Self::validate_handle(facet_id, "facetId")?;
        let borrow = self.ledger.borrow();
        let rows = borrow
            .list_aliases(&scope, &subject_id, Some(&facet_id))
            .map_err(|error| UiError::from(MemoryError::from(error)))?;
        Ok(rows
            .into_iter()
            .map(|row| AliasView {
                subject_id: row.subject_key,
                facet_id: row.facet_key,
                text: row.text,
                lang: row.lang,
                kind: AliasView::kind_of(row.kind).to_owned(),
                status: row.status.as_str().to_owned(),
                change_reason: row.change_reason,
                created_at: row.created_at,
            })
            .collect())
    }

    /// `retireAlias(subjectId, facetId, text)`：同规范化形式整行退役，返回退役行数。
    pub fn retire_alias(&self, subject_id: &str, facet_id: &str, text: &str) -> UiResult<usize> {
        let scope = self.require_scope()?;
        let subject_id = Self::validate_handle(subject_id, "subjectId")?;
        let facet_id = Self::validate_handle(facet_id, "facetId")?;
        let trimmed_text = text.trim();
        if trimmed_text.is_empty() || utf16_len(trimmed_text) > 256 {
            return Err(UiError::input_invalid(
                "alias text must be non-empty and at most 256 characters",
            ));
        }
        let normalized = normalize_alias_text(trimmed_text);
        let now = self.now_ms();
        let mut borrow = self.ledger.borrow_mut();
        let rows = borrow
            .list_aliases(&scope, &subject_id, Some(&facet_id))
            .map_err(|error| UiError::from(MemoryError::from(error)))?;
        let mut retired = 0usize;
        for row in rows {
            if row.normalized != normalized {
                continue;
            }
            let mut next: AliasRecord = row;
            next.status = AliasStatus::Retired;
            next.retired_at = Some(now);
            borrow
                .put_alias(&next)
                .map_err(|error| UiError::from(MemoryError::from(error)))?;
            retired += 1;
        }
        if let Some(alias_index) = &self.alias_vector_index {
            let mut index = alias_index.borrow_mut();
            index.remove(&scope, &normalized);
        }
        Ok(retired)
    }

    /// `backfillAliases(langs, limit?)`：上限 `maxBackfillFacets`；需要宿主 completion 接缝。
    pub fn backfill_aliases(
        &self,
        langs: &[String],
        limit: Option<i64>,
    ) -> UiResult<AliasBackfillOutcome> {
        let scope = self.require_scope()?;
        if !valid_backfill_langs(langs) {
            return Err(UiError::input_invalid(
                "langs must be a non-empty list of BCP-47 language tags",
            ));
        }
        let max_facets = self.config.max_backfill_facets();
        let limit = match limit {
            Some(value) if value > 0 => value.min(max_facets) as usize,
            _ => max_facets as usize,
        };
        let Some(completion) = &self.backfill_completion else {
            return Err(UiError::new(
                UiErrorCode::Raw("MEMORY_RUNTIME_UNAVAILABLE"),
                "host completion route is not wired for alias backfill",
            ));
        };
        let model = self
            .embedding
            .as_ref()
            .map(|config| config.model.clone())
            .unwrap_or_else(|| "host".to_owned());
        let input = AliasBackfillInput {
            scope: scope.clone(),
            langs: langs.to_vec(),
            limit,
            model,
            completion: completion.as_ref(),
            now: self.now_ms(),
        };
        let mut store = BackfillLedger(self.ledger.clone());
        backfill_facet_aliases(&mut store, &input).map_err(UiError::from)
    }

    // ------------------------------------------------------------------
    // 14. wakeTelemetry（免 scope）
    // ------------------------------------------------------------------

    /// `wakeTelemetry()`：未接线返回 `MEMORY_TELEMETRY_DISABLED`。
    pub fn wake_telemetry(&self) -> UiResult<WakeTelemetryView> {
        let Some(telemetry) = &self.telemetry else {
            return Err(UiError::local(
                UiLocalErrorCode::TelemetryDisabled,
                "wake telemetry is not wired in this deployment",
            ));
        };
        let snapshot = telemetry.snapshot();
        Ok(WakeTelemetryView {
            wakes: snapshot.wakes,
            fallback_rate: snapshot.fallback_rate,
            embedding_calls: snapshot.embedding_calls,
        })
    }

    // ------------------------------------------------------------------
    // 15. reviewAlert
    // ------------------------------------------------------------------

    /// `reviewAlert()`：`count` 截断到 `maxCandidates`，`count >= threshold` 告警。
    pub fn review_alert(&self) -> UiResult<ReviewAlert> {
        let scope = self.require_scope()?;
        let max_candidates = self.config.max_candidates();
        let reviews = self.roots_with_status(&scope, MemoryStatus::Review, max_candidates as usize)?;
        let count = reviews.len().min(max_candidates as usize);
        let threshold = self.config.review_alert_threshold();
        Ok(ReviewAlert {
            count,
            threshold,
            alert: count as i64 >= threshold,
        })
    }

    // ------------------------------------------------------------------
    // 16-18. forgetting
    // ------------------------------------------------------------------

    /// `forgettingProposals()`：绑定 scope 的待执行遗忘提议。
    pub fn forgetting_proposals(&self) -> UiResult<Vec<ForgettingProposalView>> {
        let scope = self.require_scope()?;
        Ok(self
            .forgetting
            .list_forgetting_proposals(Some(&scope))
            .into_iter()
            .map(|proposal| ForgettingProposalView {
                proposal_id: proposal.proposal_id,
                memory_id: proposal.memory_id,
                revision_id: proposal.revision_id,
                subject_id: proposal.subject_id,
                facet_id: proposal.facet_id,
                kind: proposal.kind.as_str().to_owned(),
                action: proposal.action.as_str().to_owned(),
                reason: proposal.reason.as_str().to_owned(),
                requires_consent: proposal.requires_consent,
                created_at: proposal.created_at,
            })
            .collect())
    }

    /// `confirmForgetting(proposalId, consent?)`：`consent` 仅 `=== true` 时透传。
    pub fn confirm_forgetting(
        &mut self,
        proposal_id: &str,
        consent: bool,
    ) -> UiResult<ForgettingConfirmationValue> {
        let scope = self.require_scope()?;
        let proposal_id = Self::validate_id(proposal_id)?;
        let outcome = self
            .forgetting
            .confirm_forgetting_proposal(&scope, &proposal_id, consent)
            .map_err(UiError::from)?;
        Ok(ForgettingConfirmationValue {
            proposal_id: outcome.proposal_id,
            action: outcome.action.as_str().to_owned(),
            memory_id: outcome.memory_id,
            revision_id: outcome.revision_id,
            purged: outcome.purged,
        })
    }

    /// `dismissForgetting(proposalId)`：丢弃提议不动记忆；未知项 `MEMORY_NOT_FOUND`。
    pub fn dismiss_forgetting(&mut self, proposal_id: &str) -> UiResult<()> {
        let scope = self.require_scope()?;
        let proposal_id = Self::validate_id(proposal_id)?;
        if self
            .forgetting
            .dismiss_forgetting_proposal(&proposal_id, Some(&scope))
        {
            Ok(())
        } else {
            Err(UiError::not_found("forgetting proposal not found"))
        }
    }

    // ------------------------------------------------------------------
    // 19-24. P2
    // ------------------------------------------------------------------

    /// `p2Status()`：P2 可计数状态（10 项）。
    pub fn p2_status(&self) -> UiResult<P2StatusView> {
        let _scope = self.require_scope()?;
        let status = self.p2.read_p2_status().map_err(UiError::from)?;
        Ok(P2StatusView {
            context_nodes: status.context_nodes,
            semantic_nodes: status.semantic_nodes,
            measures: status.measures,
            score_history: status.score_history,
            score_distributions: status.score_distributions,
            cognition_profiles: status.cognition_profiles,
            decision_steps: status.decision_steps,
            feedback: status.feedback,
            pending_dreams: status.pending_dreams,
            approved_dreams: status.approved_dreams,
        })
    }

    /// `p2DreamProposals()`：梦提议列表。
    pub fn p2_dream_proposals(&self) -> UiResult<Vec<DreamProposalView>> {
        let _scope = self.require_scope()?;
        let proposals = self.p2.list_dream_proposals().map_err(UiError::from)?;
        Ok(proposals.into_iter().map(dream_view).collect())
    }

    /// `proposeP2Dream(input)`：提交梦提议（边界校验由 P2Gate 执行）。
    pub fn propose_p2_dream(&mut self, input: &P2DreamDraft) -> UiResult<DreamProposalView> {
        let _scope = self.require_scope()?;
        let proposal = self
            .p2
            .propose_dream(&input.summary, &input.source_revisions)
            .map_err(UiError::from)?;
        Ok(dream_view(proposal))
    }

    /// `decideP2Dream(proposalId, decision)`：批准/驳回梦提议。
    pub fn decide_p2_dream(
        &mut self,
        proposal_id: &str,
        decision: &str,
    ) -> UiResult<DreamProposalView> {
        let _scope = self.require_scope()?;
        let proposal_id = Self::validate_id(proposal_id)?;
        let decision = match decision {
            "approve" | "approved" => DreamDecision::Approved,
            "reject" | "rejected" => DreamDecision::Rejected,
            _ => return Err(UiError::input_invalid("decision must be approve or reject")),
        };
        let proposal = self
            .p2
            .decide_dream_proposal(&proposal_id, decision)
            .map_err(UiError::from)?;
        Ok(dream_view(proposal))
    }

    /// `recordP2Feedback(input)`：记录一条经验反馈。
    pub fn record_p2_feedback(&mut self, input: &P2FeedbackDraft) -> UiResult<ExperienceFeedbackView> {
        let _scope = self.require_scope()?;
        let kind = feedback_kind(input.kind);
        let feedback = self
            .p2
            .record_experience_feedback(kind, &input.subject_id, &input.body)
            .map_err(UiError::from)?;
        Ok(feedback_view(feedback))
    }

    /// `runP2Maintenance()`：立即跑 P2 维护。
    pub fn run_p2_maintenance(&mut self) -> UiResult<P2MaintenanceOutcomeView> {
        let _scope = self.require_scope()?;
        let outcome = self.p2.run_p2_maintenance(None).map_err(UiError::from)?;
        Ok(P2MaintenanceOutcomeView {
            ran: outcome
                .ran
                .iter()
                .map(|kind| kind.as_str().to_owned())
                .collect(),
            skipped: outcome
                .skipped
                .iter()
                .map(|kind| kind.as_str().to_owned())
                .collect(),
            failed: outcome
                .failed
                .iter()
                .map(|failure| (failure.kind.as_str().to_owned(), failure.error.clone()))
                .collect(),
        })
    }

    // ------------------------------------------------------------------
    // 25-28. create / update / deleteMemory / deleteMany
    // ------------------------------------------------------------------

    /// `create(draft)`：新建活动记忆，固定写入语义。
    pub fn create(&mut self, draft: &MemoryDraft) -> UiResult<MemoryMutation> {
        let scope = self.require_scope()?;
        let now = self.now_ms();
        let memory_id = dao_memory::idgen::random_uuid();
        let revision_id = dao_memory::idgen::random_uuid();
        let content_hash = draft.value.content_hash();
        let revision = RevisionRecord {
            revision_id: revision_id.clone(),
            memory_id: memory_id.clone(),
            generation: 1,
            schema_version: 1,
            kind: RecordKind::parse(&draft.kind)
                .ok_or_else(|| UiError::input_invalid("draft.kind is unsupported"))?,
            authority: AuthorityTier::Authoritative,
            value: draft.value.to_facet_value(),
            subject_id: draft.subject_id.clone(),
            facet_id: draft.facet_id.clone(),
            object_type: None,
            space: None,
            knower: None,
            observer: None,
            source_refs: vec!["ui:dao-memory-manager".to_owned()],
            producer: Some("dao-memory-ui".to_owned()),
            producer_version: Some("1".to_owned()),
            derivation: None,
            comparability_key: None,
            fusion_policy_version: None,
            scale_version: None,
            computed_at: None,
            observed_at: now,
            valid_from: None,
            valid_to: None,
            recorded_at: now,
            relation_type: None,
            relation_refs: None,
            supersedes_revision_id: None,
            confidence: None,
            allowed_uses: None,
            forbidden_uses: None,
            retention_class: None,
            expires_at: None,
            erasure_rule_id: None,
            change_reason: draft.change_reason.clone(),
            tags: Some(draft.tags.clone()),
            content_hash,
            evidence_snapshot: None,
            sources: None,
            disagreement: None,
            minority_views: None,
        };
        let generation = {
            let mut borrow = self.ledger.borrow_mut();
            borrow
                .commit_revision(&scope, &revision, 1, None)
                .map_err(|error| UiError::from(MemoryError::from(error)))?
        };
        Ok(MemoryMutation {
            memory_id,
            revision_id,
            generation,
        })
    }

    /// `update(memoryId, draft)`：编辑活动记忆；非 active 返回 `MEMORY_CONFLICT`。
    pub fn update(&mut self, memory_id: &str, draft: &MemoryDraft) -> UiResult<MemoryMutation> {
        let scope = self.require_scope()?;
        let memory_id = Self::validate_id(memory_id)?;
        let (root, current) = self.read_memory(&scope, &memory_id)?;
        if root.status != MemoryStatus::Active {
            return Err(UiError::conflict("only active memories can be edited"));
        }
        let now = self.now_ms();
        let revision_id = dao_memory::idgen::random_uuid();
        let new_value = draft.value.to_facet_value();
        let content_hash = if new_value == current.value {
            current.content_hash.clone()
        } else {
            draft.value.content_hash()
        };
        let mut revision = current.clone();
        revision.revision_id = revision_id.clone();
        revision.memory_id = root.memory_id.clone();
        revision.generation = root.generation + 1;
        revision.kind = RecordKind::parse(&draft.kind)
            .ok_or_else(|| UiError::input_invalid("draft.kind is unsupported"))?;
        revision.authority = AuthorityTier::Authoritative;
        revision.value = new_value;
        revision.subject_id = draft.subject_id.clone();
        revision.facet_id = draft.facet_id.clone();
        revision.source_refs = vec!["ui:dao-memory-manager".to_owned()];
        revision.observed_at = current.observed_at;
        revision.recorded_at = now;
        revision.supersedes_revision_id = Some(root.head_revision_id.clone());
        revision.relation_type = Some(RelationType::Supersede);
        revision.relation_refs = Some(vec![root.head_revision_id.clone()]);
        revision.change_reason = draft.change_reason.clone();
        revision.tags = Some(draft.tags.clone());
        revision.content_hash = content_hash;
        let generation = {
            let mut borrow = self.ledger.borrow_mut();
            borrow
                .commit_revision(&scope, &revision, root.generation + 1, None)
                .map_err(|error| UiError::from(MemoryError::from(error)))?
        };
        Ok(MemoryMutation {
            memory_id: root.memory_id,
            revision_id,
            generation,
        })
    }

    /// `deleteMemory(memoryId)`：删除单条（活动或候选），固定中文 reason。
    pub fn delete_memory(&self, memory_id: &str) -> UiResult<()> {
        let scope = self.require_scope()?;
        let memory_id = Self::validate_id(memory_id)?;
        self.erase(&scope, &memory_id, CHANGE_REASON_DELETE)?;
        Ok(())
    }

    /// `deleteMany(ids)`：上限 `maxMemories`，固定中文 reason，逐项结果。
    pub fn delete_many(&self, ids: &[String]) -> UiResult<Vec<BatchItemResult>> {
        let scope = self.require_scope()?;
        let max_memories = self.config.max_memories() as usize;
        if ids.len() > max_memories {
            return Err(UiError::input_invalid(
                "deleteMany exceeds maxMemories batch limit",
            ));
        }
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            match Self::validate_id(id)
                .and_then(|id| self.erase(&scope, &id, CHANGE_REASON_DELETE_MANY))
            {
                Ok(_) => out.push(BatchItemResult::success(id.clone())),
                Err(error) => out.push(BatchItemResult::failure(id.clone(), error.code_str())),
            }
        }
        Ok(out)
    }

    // ------------------------------------------------------------------
    // 29-30. renameTag / deleteTag
    // ------------------------------------------------------------------

    /// `renameTag(from, to)`：跨记忆（含候选）重命名标签，绝不确认候选。
    pub fn rename_tag(&self, from: &str, to: &str) -> UiResult<TagMutationOutcome> {
        let _scope = self.require_scope()?;
        let from = validate_tag_input(from)?;
        let to = validate_tag_input(to)?;
        if from == to {
            return Ok(TagMutationOutcome {
                updated: 0,
                failed: Vec::new(),
            });
        }
        let scope = self.require_scope()?;
        self.rewrite_tags(&scope, Some((&from, &to)), &from)
    }

    /// `deleteTag(tag)`：跨记忆（含候选）删除标签。
    pub fn delete_tag(&self, tag: &str) -> UiResult<TagMutationOutcome> {
        let scope = self.require_scope()?;
        let tag = validate_tag_input(tag)?;
        self.rewrite_tags(&scope, None, &tag)
    }

    fn rewrite_tags(
        &self,
        scope: &Scope,
        rename: Option<(&str, &str)>,
        source: &str,
    ) -> UiResult<TagMutationOutcome> {
        let roots = self.active_and_candidate_roots(scope)?;
        let reason = tag_management_reason(source);
        let now = self.now_ms();
        let mut updated = 0usize;
        let mut failed = Vec::new();
        for (root, current) in roots {
            let tags = current.tags.clone().unwrap_or_default();
            let next_tags: Vec<String> = match rename {
                Some((from, to)) => {
                    if !tags.iter().any(|tag| tag == from) {
                        continue;
                    }
                    let mut replaced = Vec::new();
                    for tag in tags {
                        let value = if tag == from { to.to_owned() } else { tag };
                        if !replaced.iter().any(|existing| existing == &value) {
                            replaced.push(value);
                        }
                    }
                    replaced
                }
                None => {
                    if !tags.iter().any(|tag| tag == source) {
                        continue;
                    }
                    tags.into_iter()
                        .filter(|tag| tag != source)
                        .collect()
                }
            };
            let revision_id = dao_memory::idgen::random_uuid();
            let mut revision = current.clone();
            revision.revision_id = revision_id;
            revision.generation = root.generation + 1;
            revision.recorded_at = now;
            revision.supersedes_revision_id = Some(root.head_revision_id.clone());
            revision.relation_type = Some(RelationType::Supersede);
            revision.relation_refs = Some(vec![root.head_revision_id.clone()]);
            revision.change_reason = reason.clone();
            revision.tags = Some(next_tags);
            let root_status = if root.status == MemoryStatus::Candidate {
                Some(MemoryStatus::Candidate)
            } else {
                None
            };
            let mut borrow = self.ledger.borrow_mut();
            match borrow.commit_revision(scope, &revision, root.generation + 1, root_status) {
                Ok(_) => updated += 1,
                Err(error) => {
                    let mapped = UiError::from(MemoryError::from(error));
                    failed.push(BatchItemResult::failure(root.memory_id, mapped.code_str()));
                }
            }
        }
        Ok(TagMutationOutcome { updated, failed })
    }
}

fn dream_view(proposal: DreamProposal) -> DreamProposalView {
    DreamProposalView {
        proposal_id: proposal.proposal_id,
        summary: proposal.summary,
        source_revisions: proposal.source_revisions,
        status: proposal.status.as_str().to_owned(),
        created_at: proposal.created_at,
    }
}

fn feedback_kind(kind: ExperienceFeedbackKindView) -> ExperienceFeedbackKind {
    match kind {
        ExperienceFeedbackKindView::Correction => ExperienceFeedbackKind::Correction,
        ExperienceFeedbackKindView::Reinforcement => ExperienceFeedbackKind::Reinforcement,
        ExperienceFeedbackKindView::Preference => ExperienceFeedbackKind::Preference,
        ExperienceFeedbackKindView::Warning => ExperienceFeedbackKind::Warning,
        ExperienceFeedbackKindView::Procedure => ExperienceFeedbackKind::Procedure,
    }
}

fn feedback_view(feedback: ExperienceFeedback) -> ExperienceFeedbackView {
    let kind = ExperienceFeedbackKindView::parse(feedback.kind.as_str())
        .unwrap_or(ExperienceFeedbackKindView::Correction);
    ExperienceFeedbackView {
        kind,
        subject_id: feedback.subject_id,
        body: feedback.body,
        created_at: feedback.created_at,
    }
}
