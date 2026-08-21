//! Cerebrum durable-control applet for the Apta mortgage demonstration.
//!
//! The applet intentionally receives opaque references and SHA-256 commitments, not raw
//! applicant or property data. Mortgage calculations and policy controls remain in Apta's
//! deterministic Rust service; this state machine proves the control sequence and pause/resume.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use weil_macros::{WeilType, constructor, mutate, query, smart_contract};
use weil_rs::{
    ai::agents::{flow_registry::FlowRegistry, models::Model},
    runtime::Runtime,
};

const FLOW_REGISTRY_NAME: &str = "apta_mortgage_flow_registry_v2";
const MAX_CONTEXT_SIZE: usize = 64;

#[derive(Debug, Clone, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize, Hash, WeilType)]
pub enum MortgageStep {
    ApplicationSnapshot,
    SpecialistControlExecution,
    HumanUnderwritingAuthority,
    DecisionFinalization,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum RunStatus {
    Continue,
    Failed,
    Pending,
    Done,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct PromptPlan {
    pub prompts: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionContext {
    pub step: Option<MortgageStep>,
    pub answers: Vec<String>,
    pub prompt_plan: PromptPlan,
    pub model: Model,
    pub model_key: Option<String>,
    pub context: BTreeMap<String, String>,
}

trait AptaMortgageStepAgent {
    fn new() -> Result<Self, String>
    where
        Self: Sized;
    async fn run(
        &self,
        namespace: String,
        flow_id: String,
        execution_context: ExecutionContext,
    ) -> (RunStatus, ExecutionContext);
    async fn resume(&self, namespace: String, flow_id: String) -> (RunStatus, ExecutionContext);
    async fn get_context(&self, namespace: String, flow_id: String) -> ExecutionContext;
    async fn attach_context(
        &mut self,
        namespace: String,
        flow_id: String,
        key: String,
        value: String,
    ) -> Result<(), String>;
}

#[derive(Default, Serialize, Deserialize)]
pub struct AptaMortgageStepAgentState;

impl weil_rs::traits::WeilType for AptaMortgageStepAgentState {}

#[smart_contract]
impl AptaMortgageStepAgent for AptaMortgageStepAgentState {
    #[constructor]
    fn new() -> Result<Self, String> {
        Ok(Self)
    }

    #[query]
    async fn run(
        &self,
        namespace: String,
        flow_id: String,
        execution_context: ExecutionContext,
    ) -> (RunStatus, ExecutionContext) {
        let _ = (namespace, flow_id);
        run_control_flow(execution_context)
    }

    #[query]
    async fn resume(&self, namespace: String, flow_id: String) -> (RunStatus, ExecutionContext) {
        let context = load_context(&namespace, &flow_id);
        self.run(namespace, flow_id, context).await
    }

    #[query]
    async fn get_context(&self, namespace: String, flow_id: String) -> ExecutionContext {
        load_context(&namespace, &flow_id)
    }

    #[mutate]
    async fn attach_context(
        &mut self,
        namespace: String,
        flow_id: String,
        key: String,
        value: String,
    ) -> Result<(), String> {
        let mut execution_context = load_optional_context(&namespace, &flow_id)?
            .ok_or_else(|| "No execution context found".to_string())?;
        if execution_context.context.len() >= MAX_CONTEXT_SIZE
            && !execution_context.context.contains_key(&key)
        {
            return Err("Context size limit reached".into());
        }
        execution_context.context.insert(key, value);
        persist_context(&namespace, &flow_id, &execution_context)
    }
}

fn run_control_flow(mut context: ExecutionContext) -> (RunStatus, ExecutionContext) {
    loop {
        let Some(step) = context.step.clone() else {
            return (RunStatus::Done, context);
        };
        match step {
            MortgageStep::ApplicationSnapshot => {
                if !required_snapshot_references_present(&context.context) {
                    context
                        .context
                        .insert("control_error".into(), "missing_required_reference".into());
                    return (RunStatus::Failed, context);
                }
                context
                    .context
                    .insert("application_snapshot_control".into(), "complete".into());
                context.step = Some(MortgageStep::SpecialistControlExecution);
            }
            MortgageStep::SpecialistControlExecution => {
                context
                    .context
                    .insert("specialist_control_execution".into(), "complete".into());
                context.step = Some(MortgageStep::HumanUnderwritingAuthority);
                return (RunStatus::Pending, context);
            }
            MortgageStep::HumanUnderwritingAuthority => {
                let Some(raw_decision) = context.context.get("human_underwriting_decision") else {
                    return (RunStatus::Pending, context);
                };
                if !valid_human_decision(raw_decision) {
                    context
                        .context
                        .insert("control_error".into(), "invalid_human_decision".into());
                    return (RunStatus::Failed, context);
                }
                context
                    .context
                    .insert("human_underwriting_authority".into(), "recorded".into());
                context.step = Some(MortgageStep::DecisionFinalization);
            }
            MortgageStep::DecisionFinalization => {
                context
                    .context
                    .insert("decision_finalization_control".into(), "complete".into());
                context.step = None;
                return (RunStatus::Done, context);
            }
        }
    }
}

fn required_snapshot_references_present(context: &BTreeMap<String, String>) -> bool {
    [
        "application_ref",
        "decision_version",
        "workflow_version",
        "policy_version",
        "evidence_manifest_sha256",
        "approval_request_ref",
    ]
    .iter()
    .all(|key| context.get(*key).is_some_and(|value| !value.is_empty()))
}

fn valid_human_decision(raw: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
        return false;
    };
    let present = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .is_some_and(|item| !item.is_empty())
    };
    let action_allowed = value
        .get("decision")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|action| matches!(action, "approve" | "return" | "escalate"));
    action_allowed
        && [
            "approval_request_ref",
            "reviewer_ref",
            "reviewer_role",
            "rationale_sha256",
            "decided_at",
        ]
        .iter()
        .all(|key| present(key))
}

fn flow_registry() -> FlowRegistry {
    let address = Runtime::contract_id_for_name(FLOW_REGISTRY_NAME)
        .expect("Cerebrum FlowRegistry must be installed");
    FlowRegistry::new(address)
}

fn load_optional_context(
    namespace: &str,
    flow_id: &str,
) -> Result<Option<ExecutionContext>, String> {
    let serialized = flow_registry()
        .get_execution_context(namespace.into(), flow_id.into())
        .map_err(|error| error.to_string())?;
    serialized
        .map(|context| serde_json::from_str(&context).map_err(|error| error.to_string()))
        .transpose()
}

fn load_context(namespace: &str, flow_id: &str) -> ExecutionContext {
    load_optional_context(namespace, flow_id)
        .expect("FlowRegistry lookup failed")
        .expect("No execution context found")
}

fn persist_context(
    namespace: &str,
    flow_id: &str,
    context: &ExecutionContext,
) -> Result<(), String> {
    let serialized = serde_json::to_string(context).map_err(|error| error.to_string())?;
    flow_registry()
        .persist_execution_context(namespace.into(), flow_id.into(), serialized)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> ExecutionContext {
        ExecutionContext {
            step: Some(MortgageStep::ApplicationSnapshot),
            answers: Vec::new(),
            prompt_plan: PromptPlan {
                prompts: BTreeMap::new(),
            },
            model: Model::GPT_5POINT1,
            model_key: None,
            context: [
                ("application_ref", "app-1"),
                ("decision_version", "8"),
                ("workflow_version", "workflow@1"),
                ("policy_version", "policy@1"),
                ("evidence_manifest_sha256", "evidence-sha"),
                ("approval_request_ref", "approval-1"),
            ]
            .into_iter()
            .map(|(key, value)| (key.into(), value.into()))
            .collect(),
        }
    }

    #[test]
    fn pauses_at_human_underwriting_authority() {
        let (status, context) = run_control_flow(context());
        assert_eq!(status, RunStatus::Pending);
        assert_eq!(context.step, Some(MortgageStep::HumanUnderwritingAuthority));
    }

    #[test]
    fn valid_human_decision_completes_the_flow() {
        let (_, mut context) = run_control_flow(context());
        context.context.insert(
            "human_underwriting_decision".into(),
            serde_json::json!({
                "approval_request_ref": "approval-1",
                "decision": "approve",
                "reviewer_ref": "reviewer-7",
                "reviewer_role": "underwriter",
                "rationale_sha256": "sha256-value",
                "decided_at": "2026-07-31T00:00:00Z"
            })
            .to_string(),
        );
        let (status, context) = run_control_flow(context);
        assert_eq!(status, RunStatus::Done);
        assert_eq!(context.step, None);
    }
}
