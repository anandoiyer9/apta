use std::collections::{BTreeMap, BTreeSet};

use apta_domain::{
    DisclosedEvidenceNode, EvidenceChallengeCommand, EvidenceChallengeMode, EvidenceGraph,
    EvidenceGraphEdge, EvidenceGraphError, EvidenceGraphNode, EvidenceGraphStatus,
    EvidenceNodeKind, EvidenceNodeStatus, EvidenceVerificationRun, ReceiptRecord,
    SelectiveDisclosureCommand, SelectiveDisclosurePackage, Sha256Commitment,
    UnderwritingWorkspaceView, canonical_commitment,
};
use chrono::Utc;
use serde_json::json;

use super::{LoanEngine, OrchestratorError};

impl LoanEngine {
    pub async fn evidence_graph(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<EvidenceGraph, OrchestratorError> {
        let workspace = self
            .repository
            .underwriting_workspace(application_id, principal_id)
            .await?;
        authorize_graph(&workspace)?;
        build_graph(&workspace, principal_id, Utc::now())
    }

    pub async fn verify_evidence_graph(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<EvidenceGraph, OrchestratorError> {
        let graph = self.evidence_graph(application_id, principal_id).await?;
        let decision_id = graph
            .decision_id
            .as_deref()
            .ok_or(EvidenceGraphError::DecisionIncomplete)?;
        let run = verification_run(&graph, principal_id, "live", Utc::now());
        self.repository
            .record_graph_verification(decision_id, &run)
            .await?;
        Ok(graph)
    }

    pub async fn challenge_evidence_graph(
        &self,
        command: EvidenceChallengeCommand,
    ) -> Result<EvidenceGraph, OrchestratorError> {
        let mut graph = self
            .evidence_graph(&command.application_id, &command.principal_id)
            .await?;
        let decision_id = graph
            .decision_id
            .clone()
            .ok_or(EvidenceGraphError::DecisionIncomplete)?;
        graph.simulation = true;
        let mode = match command.mode {
            EvidenceChallengeMode::TamperedCopy => {
                if let Some(node) = graph
                    .nodes
                    .iter_mut()
                    .find(|node| node.kind == EvidenceNodeKind::VerifiedFact)
                {
                    node.safe_summary = "Modified copied value · not the committed fact".into();
                    node.status = EvidenceNodeStatus::TamperDetected;
                }
                graph.status = EvidenceGraphStatus::TamperDetected;
                graph.failures = vec![
                    "Copied verified fact no longer matches the stored graph commitment".into(),
                    "Receipt-bound evidence commitment rejects the modified copy".into(),
                ];
                "tampered_copy"
            }
            EvidenceChallengeMode::MissingReceiptCopy => {
                if let Some(index) = graph
                    .nodes
                    .iter()
                    .rposition(|node| node.kind == EvidenceNodeKind::Receipt)
                {
                    let removed = graph.nodes.remove(index).node_id;
                    graph
                        .edges
                        .retain(|edge| edge.from_node_id != removed && edge.to_node_id != removed);
                }
                graph.status = EvidenceGraphStatus::MissingReceipt;
                graph.failures =
                    vec!["Final domain event has no receipt node in the challenged copy".into()];
                "missing_receipt_copy"
            }
            EvidenceChallengeMode::BrokenLinkCopy => {
                if let Some(edge) = graph.edges.iter_mut().find(|edge| edge.intact) {
                    edge.intact = false;
                }
                graph.status = EvidenceGraphStatus::BrokenLink;
                graph.failures = vec![
                    "At least one stored derivation edge is absent or no longer intact".into(),
                ];
                "broken_link_copy"
            }
        };
        graph.graph_commitment = graph.calculate_commitment()?;
        let run = verification_run(&graph, &command.principal_id, mode, command.challenged_at);
        self.repository
            .record_graph_verification(&decision_id, &run)
            .await?;
        Ok(graph)
    }

    pub async fn create_selective_disclosure(
        &self,
        command: SelectiveDisclosureCommand,
    ) -> Result<SelectiveDisclosurePackage, OrchestratorError> {
        if command.purpose.trim().len() < 8 {
            return Err(EvidenceGraphError::PurposeRequired.into());
        }
        if command.recipient.trim().len() < 3 {
            return Err(EvidenceGraphError::RecipientRequired.into());
        }
        if command.requested_node_ids.is_empty() {
            return Err(EvidenceGraphError::EmptyDisclosure.into());
        }
        let graph = self
            .evidence_graph(&command.application_id, &command.principal_id)
            .await?;
        let decision_id = graph
            .decision_id
            .clone()
            .ok_or(EvidenceGraphError::DecisionIncomplete)?;
        let requested = command
            .requested_node_ids
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>();
        for id in &requested {
            if !graph.nodes.iter().any(|node| &node.node_id == id) {
                return Err(EvidenceGraphError::UnknownNode(id.clone()).into());
            }
        }
        let nodes = graph
            .nodes
            .iter()
            .filter(|node| requested.contains(&node.node_id))
            .map(|node| DisclosedEvidenceNode {
                node_id: node.node_id.clone(),
                kind: node.kind.clone(),
                label: node.label.clone(),
                safe_summary: node.safe_summary.clone(),
                version: node.version.clone(),
                commitment: node.commitment.clone(),
                restricted_value_withheld: true,
            })
            .collect::<Vec<_>>();
        let disclosure_id = format!(
            "disclosure:{}:{}",
            command.application_id,
            command.created_at.format("%Y%m%dT%H%M%S%.6fZ")
        );
        let omitted_node_count = graph.nodes.len().saturating_sub(nodes.len()) as u32;
        let material = json!({
            "disclosure_id": disclosure_id,
            "application_id": command.application_id,
            "decision_id": decision_id,
            "purpose": command.purpose,
            "recipient": command.recipient,
            "created_by_principal": command.principal_id,
            "nodes": nodes,
            "omitted_node_count": omitted_node_count,
            "created_at": command.created_at,
        });
        let package = SelectiveDisclosurePackage {
            disclosure_id,
            application_id: command.application_id,
            decision_id,
            purpose: command.purpose,
            recipient: command.recipient,
            created_by_principal: command.principal_id,
            nodes,
            omitted_node_count,
            package_commitment: canonical_commitment(&material)?,
            created_at: command.created_at,
        };
        self.repository
            .record_selective_disclosure(&package)
            .await?;
        Ok(package)
    }
}

fn authorize_graph(workspace: &UnderwritingWorkspaceView) -> Result<(), EvidenceGraphError> {
    if workspace.actor.principal.principal_type != apta_domain::PrincipalType::Human
        || !workspace.actor.roles.iter().any(|role| {
            matches!(
                role.as_str(),
                "underwriter" | "senior_underwriter" | "compliance_officer" | "qc_analyst"
            )
        })
    {
        return Err(EvidenceGraphError::Unauthorized);
    }
    Ok(())
}

fn build_graph(
    workspace: &UnderwritingWorkspaceView,
    principal_id: &str,
    generated_at: chrono::DateTime<Utc>,
) -> Result<EvidenceGraph, OrchestratorError> {
    let analysis = workspace
        .latest_analysis
        .as_ref()
        .ok_or(EvidenceGraphError::DecisionIncomplete)?;
    let determination = workspace
        .latest_determination
        .as_ref()
        .ok_or(EvidenceGraphError::DecisionIncomplete)?;
    analysis.validate_integrity()?;

    let mut nodes = BTreeMap::<String, EvidenceGraphNode>::new();
    let mut edges = Vec::<EvidenceGraphEdge>::new();
    let source_time = analysis.agent_recommendation.created_at;
    let mut all_source_refs = analysis
        .receipt
        .request
        .evidence_refs
        .iter()
        .filter(|evidence| {
            matches!(
                evidence.source_kind.as_str(),
                "submitted_document" | "application_snapshot"
            )
        })
        .cloned()
        .collect::<Vec<_>>();
    for fact in &analysis.facts {
        all_source_refs.extend(fact.source_evidence_refs.clone());
    }
    all_source_refs.sort_by(|left, right| left.id.cmp(&right.id));
    all_source_refs.dedup_by(|left, right| left.id == right.id);
    for evidence in all_source_refs {
        nodes.insert(
            evidence.id.clone(),
            EvidenceGraphNode {
                node_id: evidence.id,
                kind: EvidenceNodeKind::SourceArtifact,
                label: safe_source_label(&evidence.source_kind),
                safe_summary: "Restricted source artifact · content and applicant value withheld"
                    .into(),
                version: format!("v{}", evidence.version),
                occurred_at: source_time,
                principal_id: "source_system".into(),
                authority_version: None,
                derivation_type: "source_commitment".into(),
                status: EvidenceNodeStatus::Committed,
                commitment: Sha256Commitment::parse(format!("sha256:{}", evidence.sha256))?,
                receipt_id: None,
                signature_verified: None,
                restricted_value_withheld: true,
            },
        );
    }

    for fact in &analysis.facts {
        nodes.insert(
            fact.verified_fact_id.clone(),
            EvidenceGraphNode {
                node_id: fact.verified_fact_id.clone(),
                kind: EvidenceNodeKind::VerifiedFact,
                label: title(&fact.fact_code),
                safe_summary: format!("{} verified · applicant value withheld", fact.category),
                version: "v1".into(),
                occurred_at: fact.verified_at,
                principal_id: fact.verified_by.clone(),
                authority_version: Some("apta-agent-workload-identity".into()),
                derivation_type: "verified_claim".into(),
                status: match fact.status {
                    apta_domain::FactStatus::Verified => EvidenceNodeStatus::Verified,
                    apta_domain::FactStatus::Conflicting => EvidenceNodeStatus::Conflicting,
                    apta_domain::FactStatus::Missing => EvidenceNodeStatus::Pending,
                    apta_domain::FactStatus::Stale => EvidenceNodeStatus::Stale,
                },
                commitment: fact.commitment.clone(),
                receipt_id: None,
                signature_verified: None,
                restricted_value_withheld: true,
            },
        );
        for source in &fact.source_evidence_refs {
            push_edge(
                &mut edges,
                &source.id,
                &fact.verified_fact_id,
                "supports",
                "source_to_verified_fact",
            );
        }
    }

    for calculation in &analysis.calculations {
        nodes.insert(
            calculation.calculation_id.clone(),
            EvidenceGraphNode {
                node_id: calculation.calculation_id.clone(),
                kind: EvidenceNodeKind::Calculation,
                label: title(&calculation.calculation_code),
                safe_summary: format!(
                    "Deterministic {} result · {}",
                    calculation.calculation_code, calculation.result_unit
                ),
                version: calculation.calculation_version.clone(),
                occurred_at: calculation.calculated_at,
                principal_id: "apta_calculation_engine".into(),
                authority_version: Some("deterministic-tools-2026.3".into()),
                derivation_type: "deterministic_calculation".into(),
                status: EvidenceNodeStatus::Verified,
                commitment: calculation.commitment.clone(),
                receipt_id: None,
                signature_verified: None,
                restricted_value_withheld: true,
            },
        );
        for fact_id in &calculation.input_fact_ids {
            push_edge(
                &mut edges,
                fact_id,
                &calculation.calculation_id,
                "derived_from",
                "fact_to_calculation",
            );
        }
    }

    for finding in &analysis.policy_findings {
        nodes.insert(
            finding.policy_evaluation_id.clone(),
            EvidenceGraphNode {
                node_id: finding.policy_evaluation_id.clone(),
                kind: EvidenceNodeKind::PolicyFinding,
                label: finding.finding_code.clone(),
                safe_summary: finding.explanation.clone(),
                version: analysis.agent_recommendation.policy_bundle_version.clone(),
                occurred_at: finding.evaluated_at,
                principal_id: "policy_engine".into(),
                authority_version: Some(
                    analysis.agent_recommendation.policy_bundle_version.clone(),
                ),
                derivation_type: "policy_rule_evaluation".into(),
                status: if finding.result == apta_domain::PolicyFindingResult::Fail {
                    EvidenceNodeStatus::Pending
                } else {
                    EvidenceNodeStatus::Verified
                },
                commitment: finding.commitment.clone(),
                receipt_id: None,
                signature_verified: None,
                restricted_value_withheld: true,
            },
        );
        if let Some(input_id) = policy_input_id(&finding.finding_code, analysis) {
            push_edge(
                &mut edges,
                input_id,
                &finding.policy_evaluation_id,
                "evaluated_by",
                "input_to_policy_rule",
            );
        }
    }

    let model = &analysis.model_evaluation;
    nodes.insert(
        model.model_evaluation_id.clone(),
        EvidenceGraphNode {
            node_id: model.model_evaluation_id.clone(),
            kind: EvidenceNodeKind::ModelOutput,
            label: "AUS-style simulation".into(),
            safe_summary: format!(
                "{} · final authority explicitly excluded",
                title(&format!("{:?}", model.recommendation))
            ),
            version: model.model_manifest_version.clone(),
            occurred_at: model.evaluated_at,
            principal_id: "aus_agent".into(),
            authority_version: Some("aus-adapter-2026.3".into()),
            derivation_type: "model_simulation".into(),
            status: if model.stale {
                EvidenceNodeStatus::Stale
            } else {
                EvidenceNodeStatus::Verified
            },
            commitment: model.commitment.clone(),
            receipt_id: None,
            signature_verified: None,
            restricted_value_withheld: true,
        },
    );
    for finding in &analysis.policy_findings {
        push_edge(
            &mut edges,
            &finding.policy_evaluation_id,
            &model.model_evaluation_id,
            "contributes_to",
            "policy_to_model_output",
        );
    }

    let recommendation = &analysis.agent_recommendation;
    nodes.insert(
        recommendation.recommendation_id.clone(),
        EvidenceGraphNode {
            node_id: recommendation.recommendation_id.clone(),
            kind: EvidenceNodeKind::AgentRecommendation,
            label: "Agent recommendation".into(),
            safe_summary: format!(
                "{} · human authority required",
                title(&format!("{:?}", recommendation.recommended_outcome))
            ),
            version: recommendation.agent_definition_version.clone(),
            occurred_at: recommendation.created_at,
            principal_id: recommendation.agent_code.clone(),
            authority_version: Some(recommendation.tool_manifest_version.clone()),
            derivation_type: "grounded_recommendation".into(),
            status: EvidenceNodeStatus::Committed,
            commitment: recommendation.commitment.clone(),
            receipt_id: analysis
                .receipt
                .receipt
                .as_ref()
                .map(|receipt| receipt.receipt_id.clone()),
            signature_verified: analysis
                .receipt
                .verification
                .as_ref()
                .map(|value| value.verified),
            restricted_value_withheld: true,
        },
    );
    push_edge(
        &mut edges,
        &model.model_evaluation_id,
        &recommendation.recommendation_id,
        "supports",
        "model_to_recommendation",
    );
    for finding in &analysis.policy_findings {
        push_edge(
            &mut edges,
            &finding.policy_evaluation_id,
            &recommendation.recommendation_id,
            "supports",
            "policy_to_recommendation",
        );
    }

    nodes.insert(
        determination.determination_id.clone(),
        EvidenceGraphNode {
            node_id: determination.determination_id.clone(),
            kind: EvidenceNodeKind::HumanDetermination,
            label: "Human underwriting determination".into(),
            safe_summary: format!(
                "{} · {} condition(s)",
                title(&format!("{:?}", determination.outcome)),
                determination.conditions.len()
            ),
            version: format!("decision-v{}", determination.decision_version),
            occurred_at: determination.determined_at,
            principal_id: determination.authority.principal.id.clone(),
            authority_version: Some(determination.authority.authority_version.clone()),
            derivation_type: if determination.override_applied {
                "human_override"
            } else {
                "human_determination"
            }
            .into(),
            status: EvidenceNodeStatus::Committed,
            commitment: determination.determination_commitment.clone(),
            receipt_id: determination
                .receipt
                .receipt
                .as_ref()
                .map(|receipt| receipt.receipt_id.clone()),
            signature_verified: determination
                .receipt
                .verification
                .as_ref()
                .map(|value| value.verified),
            restricted_value_withheld: true,
        },
    );
    push_edge(
        &mut edges,
        &recommendation.recommendation_id,
        &determination.determination_id,
        "reviewed_by",
        "recommendation_to_human_authority",
    );

    add_event_and_receipt_nodes(
        &mut nodes,
        &mut edges,
        &analysis.event_id,
        recommendation.created_at,
        &recommendation.recommendation_id,
        &analysis.receipt,
        "recommendation_event",
    )?;
    add_event_and_receipt_nodes(
        &mut nodes,
        &mut edges,
        &determination.event_id,
        determination.determined_at,
        &determination.determination_id,
        &determination.receipt,
        "human_determination_event",
    )?;

    let mut failures = Vec::new();
    for edge in &edges {
        if !nodes.contains_key(&edge.from_node_id) || !nodes.contains_key(&edge.to_node_id) {
            failures.push(format!("broken lineage edge {}", edge.edge_id));
        }
    }
    for receipt in [&analysis.receipt, &determination.receipt] {
        if !receipt
            .verification
            .as_ref()
            .is_some_and(|value| value.verified)
        {
            failures.push(format!(
                "missing or unverified receipt {}",
                receipt.request.request_id
            ));
        }
    }
    let status = if failures.iter().any(|failure| failure.contains("receipt")) {
        EvidenceGraphStatus::MissingReceipt
    } else if !failures.is_empty() {
        EvidenceGraphStatus::BrokenLink
    } else {
        EvidenceGraphStatus::Verified
    };
    let mut graph = EvidenceGraph {
        application_id: workspace.application_id.clone(),
        loan_number: workspace.loan_number.clone(),
        decision_id: Some(determination.decision_id.clone()),
        generated_at,
        generated_for_principal: principal_id.into(),
        status,
        nodes: nodes.into_values().collect(),
        edges,
        failures,
        graph_commitment: Sha256Commitment::from_bytes(b"pending graph commitment"),
        simulation: false,
    };
    graph.graph_commitment = graph.calculate_commitment()?;
    Ok(graph)
}

fn add_event_and_receipt_nodes(
    nodes: &mut BTreeMap<String, EvidenceGraphNode>,
    edges: &mut Vec<EvidenceGraphEdge>,
    event_id: &str,
    occurred_at: chrono::DateTime<Utc>,
    parent_id: &str,
    receipt: &ReceiptRecord,
    event_label: &str,
) -> Result<(), OrchestratorError> {
    let event_commitment = receipt
        .request
        .output_commitments
        .iter()
        .find(|commitment| commitment.commitment_type.contains("event"))
        .map(|commitment| commitment.digest.clone())
        .ok_or_else(|| {
            EvidenceGraphError::Integrity(format!("event commitment absent for {event_id}"))
        })?;
    nodes.insert(
        event_id.into(),
        EvidenceGraphNode {
            node_id: event_id.into(),
            kind: EvidenceNodeKind::DomainEvent,
            label: title(event_label),
            safe_summary: "Immutable domain event envelope · restricted payload withheld".into(),
            version: "v1".into(),
            occurred_at,
            principal_id: receipt.request.principal.id.clone(),
            authority_version: Some(receipt.request.authority.authority_version.clone()),
            derivation_type: "domain_event".into(),
            status: EvidenceNodeStatus::Committed,
            commitment: event_commitment,
            receipt_id: receipt
                .receipt
                .as_ref()
                .map(|value| value.receipt_id.clone()),
            signature_verified: receipt.verification.as_ref().map(|value| value.verified),
            restricted_value_withheld: true,
        },
    );
    push_edge(
        edges,
        parent_id,
        event_id,
        "emitted",
        "decision_to_domain_event",
    );
    let receipt_node_id = format!("receipt-node:{}", receipt.request.request_id);
    nodes.insert(
        receipt_node_id.clone(),
        EvidenceGraphNode {
            node_id: receipt_node_id.clone(),
            kind: EvidenceNodeKind::Receipt,
            label: "Execution receipt".into(),
            safe_summary: format!("{} · {}", receipt.provider, receipt.failure_policy_label()),
            version: receipt.request.receipt_version.clone(),
            occurred_at: receipt.updated_at,
            principal_id: receipt.request.principal.id.clone(),
            authority_version: Some(receipt.request.authority.authority_version.clone()),
            derivation_type: "receipt_signature_verification".into(),
            status: if receipt
                .verification
                .as_ref()
                .is_some_and(|value| value.verified)
            {
                EvidenceNodeStatus::Verified
            } else {
                EvidenceNodeStatus::MissingReceipt
            },
            commitment: receipt.request_commitment.clone(),
            receipt_id: receipt
                .receipt
                .as_ref()
                .map(|value| value.receipt_id.clone()),
            signature_verified: receipt.verification.as_ref().map(|value| value.verified),
            restricted_value_withheld: true,
        },
    );
    push_edge(
        edges,
        event_id,
        &receipt_node_id,
        "attested_by",
        "event_to_receipt",
    );
    Ok(())
}

trait ReceiptLabel {
    fn failure_policy_label(&self) -> &'static str;
}

impl ReceiptLabel for ReceiptRecord {
    fn failure_policy_label(&self) -> &'static str {
        match self.failure_policy {
            apta_domain::ReceiptFailurePolicy::FailClosed => "fail closed",
            apta_domain::ReceiptFailurePolicy::CommitThenReconcile => "commit then reconcile",
            apta_domain::ReceiptFailurePolicy::NotRequired => "not required",
        }
    }
}

fn policy_input_id<'a>(
    code: &str,
    analysis: &'a apta_domain::UnderwritingAnalysisPackage,
) -> Option<&'a str> {
    let desired = if code.contains("LTV") {
        "ltv"
    } else if code.contains("DTI") {
        "dti"
    } else if code.contains("CREDIT") {
        "representative_credit_score"
    } else if code.contains("LOAN_AMOUNT") {
        "loan_amount"
    } else if code.contains("INSURANCE") {
        "insurance_binder"
    } else {
        return None;
    };
    analysis
        .calculations
        .iter()
        .find(|item| item.calculation_code == desired)
        .map(|item| item.calculation_id.as_str())
        .or_else(|| {
            analysis
                .facts
                .iter()
                .find(|item| item.fact_code == desired)
                .map(|item| item.verified_fact_id.as_str())
        })
}

fn push_edge(
    edges: &mut Vec<EvidenceGraphEdge>,
    from: &str,
    to: &str,
    relationship: &str,
    derivation: &str,
) {
    edges.push(EvidenceGraphEdge {
        edge_id: format!("edge:{}:{}:{}", edges.len() + 1, from, to),
        from_node_id: from.into(),
        to_node_id: to.into(),
        relationship: relationship.into(),
        derivation_type: derivation.into(),
        intact: true,
    });
}

fn safe_source_label(kind: &str) -> String {
    match kind {
        "submitted_document" => "Submitted document",
        "application_snapshot" => "Application snapshot",
        "tri-merge-credit" => "Three-bureau credit evidence",
        "appraisal" => "Appraisal evidence",
        _ => "Restricted source evidence",
    }
    .into()
}

fn title(value: &str) -> String {
    value
        .replace('_', " ")
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn verification_run(
    graph: &EvidenceGraph,
    principal_id: &str,
    mode: &str,
    checked_at: chrono::DateTime<Utc>,
) -> EvidenceVerificationRun {
    EvidenceVerificationRun {
        verification_run_id: format!(
            "graph-verification:{}:{}",
            graph.application_id,
            checked_at.format("%Y%m%dT%H%M%S%.6fZ")
        ),
        application_id: graph.application_id.clone(),
        principal_id: principal_id.into(),
        mode: mode.into(),
        status: graph.status.clone(),
        node_count: graph.nodes.len() as u32,
        edge_count: graph.edges.len() as u32,
        failures: graph.failures.clone(),
        graph_commitment: graph.graph_commitment.clone(),
        checked_at,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use apta_domain::{HumanDeterminationCommand, RunUnderwritingCommand, UnderwritingOutcome};
    use apta_storage::MemoryCaseRepository;
    use chrono::{TimeZone, Utc};

    use super::*;

    async fn completed_engine() -> LoanEngine {
        let engine = LoanEngine::new(Arc::new(MemoryCaseRepository::seeded()));
        engine
            .run_underwriting(RunUnderwritingCommand {
                application_id: "app_submit_001".into(),
                principal_id: "maya_chen".into(),
                expected_version: 2,
                idempotency_key: "graph-uw".into(),
                correlation_id: "graph-flow".into(),
                evaluated_at: Utc
                    .with_ymd_and_hms(2026, 8, 10, 10, 0, 0)
                    .single()
                    .unwrap(),
            })
            .await
            .unwrap();
        engine.determine_underwriting(HumanDeterminationCommand { application_id: "app_submit_001".into(), principal_id: "robert_ellis".into(), expected_version: 3,
            idempotency_key: "graph-det".into(), correlation_id: "graph-flow".into(), outcome: UnderwritingOutcome::ApproveWithConditions,
            rationale: "Reviewed all committed evidence, calculations, findings, and the recommendation.".into(), adverse_action_reason_codes: vec![], override_reason_code: None,
            override_rationale: None, determined_at: Utc.with_ymd_and_hms(2026,8,10,11,0,0).single().unwrap() }).await.unwrap();
        engine
    }

    #[tokio::test]
    async fn completed_graph_traverses_to_verified_receipts_without_raw_pii() {
        let engine = completed_engine().await;
        let graph = engine
            .verify_evidence_graph("app_submit_001", "robert_ellis")
            .await
            .unwrap();
        assert_eq!(graph.status, EvidenceGraphStatus::Verified);
        for kind in [
            EvidenceNodeKind::SourceArtifact,
            EvidenceNodeKind::VerifiedFact,
            EvidenceNodeKind::Calculation,
            EvidenceNodeKind::PolicyFinding,
            EvidenceNodeKind::ModelOutput,
            EvidenceNodeKind::AgentRecommendation,
            EvidenceNodeKind::HumanDetermination,
            EvidenceNodeKind::DomainEvent,
            EvidenceNodeKind::Receipt,
        ] {
            assert!(graph.nodes.iter().any(|node| node.kind == kind));
        }
        let encoded = serde_json::to_string(&graph).unwrap();
        assert!(!encoded.contains("Maya Thompson"));
        assert!(!encoded.contains("4107"));
        assert!(!encoded.contains("2400000"));
        assert!(
            graph
                .nodes
                .iter()
                .filter(|node| node.kind == EvidenceNodeKind::Receipt)
                .all(|node| node.signature_verified == Some(true))
        );
    }

    #[tokio::test]
    async fn graph_authorization_challenges_and_selective_disclosure_are_enforced() {
        let engine = completed_engine().await;
        assert!(matches!(
            engine.evidence_graph("app_submit_001", "maya_chen").await,
            Err(OrchestratorError::EvidenceGraph(
                EvidenceGraphError::Unauthorized
            ))
        ));
        let challenged = engine
            .challenge_evidence_graph(EvidenceChallengeCommand {
                application_id: "app_submit_001".into(),
                principal_id: "robert_ellis".into(),
                mode: EvidenceChallengeMode::TamperedCopy,
                challenged_at: Utc
                    .with_ymd_and_hms(2026, 8, 10, 12, 0, 0)
                    .single()
                    .unwrap(),
            })
            .await
            .unwrap();
        assert_eq!(challenged.status, EvidenceGraphStatus::TamperDetected);
        let live = engine
            .evidence_graph("app_submit_001", "robert_ellis")
            .await
            .unwrap();
        let selected = live
            .nodes
            .iter()
            .filter(|node| {
                matches!(
                    node.kind,
                    EvidenceNodeKind::HumanDetermination | EvidenceNodeKind::Receipt
                )
            })
            .map(|node| node.node_id.clone())
            .collect::<Vec<_>>();
        let package = engine
            .create_selective_disclosure(SelectiveDisclosureCommand {
                application_id: "app_submit_001".into(),
                principal_id: "robert_ellis".into(),
                purpose: "Regulator decision review".into(),
                recipient: "OCC review team".into(),
                requested_node_ids: selected,
                created_at: Utc
                    .with_ymd_and_hms(2026, 8, 10, 12, 5, 0)
                    .single()
                    .unwrap(),
            })
            .await
            .unwrap();
        assert!(package.omitted_node_count > 0);
        assert!(
            package
                .nodes
                .iter()
                .all(|node| node.restricted_value_withheld)
        );
    }
}
