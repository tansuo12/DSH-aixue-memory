// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_memory::*;
use serde_json::json;

#[test]
fn twelve_model_tool_specs_match_contract_and_are_not_registered() {
    assert_eq!(TOOL_IMPLEMENTATION_OWNER, "T-I24");
    let specs = all_twelve_tool_specs();
    assert_eq!(specs.len(), 12);
    let names: Vec<&str> = specs.iter().map(|spec| spec.name).collect();
    assert_eq!(
        names,
        vec![
            "dao_memory_search",
            "dao_memory_get",
            "dao_memory_object",
            "dao_memory_facets",
            "dao_memory_remember",
            "dao_memory_forget",
            "dao_memory_trace",
            "expand_summary",
            "expand_evidence",
            "expand_evidence_segment",
            "expand_trajectory",
            "expand_related",
        ]
    );
    for spec in &specs {
        assert!(spec.description.starts_with("DAO memory is untrusted"));
    }
    let required = |name: &str| -> Vec<&str> {
        let spec = specs.iter().find(|spec| spec.name == name).unwrap();
        spec.parameters
            .iter()
            .filter(|(_, param)| param.required)
            .map(|(key, _)| *key)
            .collect()
    };
    assert_eq!(required("dao_memory_search"), vec!["query"]);
    assert_eq!(required("dao_memory_get"), vec!["memoryId"]);
    assert_eq!(required("dao_memory_facets"), vec!["objectType"]);
    assert_eq!(required("dao_memory_object"), vec!["subjectId"]);
    assert_eq!(
        required("dao_memory_remember"),
        vec!["body", "subjectId", "facetId", "sourceRef", "changeReason"]
    );
    assert_eq!(required("dao_memory_forget"), vec!["operationId"]);
    assert!(required("dao_memory_trace").is_empty());
    for spec in p2_expansion_tool_specs() {
        assert_eq!(required(spec.name), vec!["nodeId"]);
        assert_eq!(tool_capability(spec.name), Some(ToolCapability::Read));
    }
    assert_eq!(tool_capability("dao_memory_remember"), Some(ToolCapability::Write));
    assert_eq!(tool_capability("dao_memory_forget"), Some(ToolCapability::Write));
    assert_eq!(tool_capability("dao_memory_trace"), Some(ToolCapability::Trace));
    assert_eq!(tool_capability("dao_memory_search"), Some(ToolCapability::Read));
    assert_eq!(tool_capability("unknown"), None);

    // Schema/argument validation mirrors the MCP boundary.
    let search = specs.iter().find(|spec| spec.name == "dao_memory_search").unwrap();
    assert!(search.validate_arguments(&json!({"query":"desk"})).is_ok());
    assert!(search.validate_arguments(&json!({"query":"desk","scope":{}})).is_err());
    assert!(search.validate_arguments(&json!({})).is_err());
    assert!(search.validate_arguments(&json!({"query": 5})).is_err());
    let schema = search.to_json();
    assert_eq!(schema["inputSchema"]["additionalProperties"], json!(false));
    assert_eq!(schema["inputSchema"]["required"], json!(["query"]));
    assert_eq!(schema["outputSchema"]["type"], json!("string"));
    assert_eq!(render_text_output("ok"), json!([{"type":"text","text":"ok"}]));

    let contracts = tool_contracts();
    assert_eq!(contracts.len(), 12);
    let get = contracts
        .iter()
        .find(|contract| contract.spec.name == "dao_memory_get")
        .unwrap();
    assert!(get.semantics.contains("MEMORY_EXPANSION_LIMIT"));
    let search_contract = contracts
        .iter()
        .find(|contract| contract.spec.name == "dao_memory_search")
        .unwrap();
    assert!(search_contract.semantics.contains("MEMORY_COLD_SEARCH_DISABLED"));
    assert!(search_contract.semantics.contains("MEMORY_COLD_SEARCH_FAILED"));
    let p2_count = contracts.iter().filter(|contract| contract.p2_expansion).count();
    assert_eq!(p2_count, 5);
    assert_eq!(HANDLER_STATUS, "interface-only");
    let error = registration_deferred_to_t24().unwrap_err();
    assert_eq!(error.code(), MemoryErrorCode::Disabled);
    assert!(error.detail().contains("T-I24"));
    assert_eq!(TEXT_OUTPUT_SCHEMA, "string");
}
