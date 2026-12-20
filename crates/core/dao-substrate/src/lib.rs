// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-substrate` — DSH-DAO 基底纯函数与 agent 模式驱动（T-I15）。
//!
//! 对照交接包 `dao-substrate` 6 个 spec 实现：
//! - `buildFrame` 纯函数：不读取 session/store/prompt，只消费调用方给出的候选与句柄；
//! - 四维深度（confidence/accessibility/coverage/resolution）独立派生、不合并成标量；
//! - 动作提议：冲突 → `ask`、未覆盖词项 → `search`、其余 → `recall`；
//! - `decideWrite` 四类结果、`assessClosure` 闭合判定、`planForgetting` 遗忘规划；
//! - `AgentState` open loops 折叠、上限、原子持久化、损坏显式错误并停用持久化；
//! - agent 模式宿主无关驱动：Frame 注入、闭合 `stop` 同轮锁存、插件记录与能力授予。

#![forbid(unsafe_code)]

pub mod agent;
pub mod closure;
pub mod forgetting;
pub mod frame;
pub mod state;
pub mod types;
pub mod write_gate;

pub use agent::{
    AgentModeOptions, AgentMessage, AgentMemorySource, AgentStep, AgentSubstrate,
    AgentSubstrateHost, CLOSURE_RECORD, CapabilityAdmin, CapabilityGrantResult, ClosureRecord,
    FrameRecord, PreStepDecision, PreStepOutcome, SUBSTRATE_FRAME_RECORD, SessionCapabilityAction,
    mount_agent_substrate, render_frame_base, terms_of,
};
pub use closure::assess_closure;
pub use forgetting::plan_forgetting;
pub use frame::{build_frame, coverage, four_depth_of, frame_to_json};
pub use state::{
    AgentStateError, conflict_loop_id, create_empty_agent_state, loop_id_is_resolved,
    missing_loop_id, parse_agent_state_json, read_agent_state, update_agent_state,
    write_agent_state,
};
pub use types::{
    AgentState, Authority, ClosureAction, ClosureAssessment, ClosureCapability, ClosureInput,
    ClosureSignal, DepthLevel, ForgettingAction, ForgettingDecision, ForgettingInput,
    ForgettingReason, FourDepth, FourDepthSource, Frame, FrameAction, FrameActionKind,
    FrameActionReason, FrameActivated, FrameBudget, FrameCandidate, FrameCapabilities,
    FrameCoverage, FrameForm, FrameInput, FrameLimits, FrameMissingness, FrameOmitted,
    FrameOpenLoop, FrameOpenLoopReason, FrameScope, FrameSituation, FrameSignals, MemoryKind,
    MissingnessReason, NextAction, OmittedReason, OpenLoop, PersonalityShape, WriteGateAction,
    WriteGateCapability, WriteGateDecision, WriteGateInput, WriteGateReason, WriteTrigger,
};
pub use write_gate::decide_write;

/// 当前 crate 名称（骨架/治理自检用）。
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");
