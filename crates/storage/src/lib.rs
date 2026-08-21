use std::{collections::BTreeMap, sync::Arc};

use apta_domain::{
    AgentKind, AgentRun, ApplicationDetail, ApplicationId, ApplicationSummary, ApprovalRequest,
    ApprovalRequirement, ApprovalStatus, AusFinding, BorrowerProfile, CalculatedMetric,
    ConditionRecord, ConditionStatus, ConditionTiming, DeadlineRecord, DeadlineStatus,
    DecisionFactor, DecisionPackage, Disposition, DocumentRecord, EvidenceItem, EvidenceRef,
    LoanRequest, PricingSnapshot, PropertyProfile, QualityControlSummary, ReceiptFailurePolicy,
    ReceiptHandling, ReceiptRecord, ReceiptStatus, RiskLevel, TimelineEvent, VersionManifest,
    WorkStatus, WorkflowStage,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use thiserror::Error;
use tokio::sync::RwLock;

mod agent_communication;
mod evidence_graph;
mod operational;
mod submission;
mod underwriting;

pub use agent_communication::AgentCommunicationRepository;
pub use evidence_graph::EvidenceGraphRepository;
pub use operational::OperationalRepository;
pub use submission::{SubmissionRepository, synthetic_submission_draft};
pub use underwriting::{UnderwritingRepository, synthetic_underwriting_source};

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("case {0} was not found")]
    NotFound(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("database migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("snapshot serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("receipt request {0} conflicts with an existing canonical request")]
    ReceiptConflict(String),
    #[error("receipt record contains unknown {field} value {value}")]
    InvalidReceiptRecord { field: &'static str, value: String },
    #[error("submission application {0} was not found")]
    SubmissionNotFound(String),
    #[error("principal is not authorized for submission application {0}")]
    SubmissionUnauthorized(String),
    #[error("submission version conflict: expected {expected}, current {current}")]
    SubmissionVersionConflict { expected: u64, current: u64 },
    #[error("idempotency key conflicts with a different submission command")]
    SubmissionIdempotencyConflict,
    #[error("application cannot be submitted from state {0}")]
    SubmissionStateConflict(String),
    #[error("submission persistence integrity error: {0}")]
    SubmissionIntegrity(String),
    #[error("underwriting application or result {0} was not found")]
    UnderwritingNotFound(String),
    #[error("principal is not authorized for underwriting application {0}")]
    UnderwritingUnauthorized(String),
    #[error("underwriting version conflict: expected {expected}, current {current}")]
    UnderwritingVersionConflict { expected: u64, current: u64 },
    #[error("idempotency key conflicts with a different underwriting command")]
    UnderwritingIdempotencyConflict,
    #[error("application cannot enter the requested underwriting transition from state {0}")]
    UnderwritingStateConflict(String),
    #[error("underwriting persistence integrity error: {0}")]
    UnderwritingIntegrity(String),
    #[error("evidence graph persistence integrity error: {0}")]
    EvidenceGraphIntegrity(String),
    #[error("agent communication proof persistence integrity error: {0}")]
    AgentCommunicationIntegrity(String),
    #[error("principal is not authorized for operational mortgage capability {0}")]
    OperationalUnauthorized(String),
    #[error("operational mortgage state conflict: {0}")]
    OperationalStateConflict(String),
    #[error("operational mortgage validation failed: {0}")]
    OperationalValidation(String),
}

#[async_trait]
pub trait CaseRepository: Send + Sync {
    async fn list(&self) -> Result<Vec<ApplicationDetail>, StorageError>;
    async fn get(&self, id: &str) -> Result<ApplicationDetail, StorageError>;
    async fn upsert(&self, application: ApplicationDetail) -> Result<(), StorageError>;
    async fn append_audit_event(
        &self,
        application_id: &str,
        event: &TimelineEvent,
    ) -> Result<(), StorageError>;
    async fn upsert_receipt_record(&self, record: ReceiptRecord) -> Result<(), StorageError>;
    async fn receipt_record(&self, request_id: &str)
    -> Result<Option<ReceiptRecord>, StorageError>;
}

pub type DynCaseRepository = Arc<dyn CaseRepository>;

pub trait MortgageRepository:
    CaseRepository
    + SubmissionRepository
    + UnderwritingRepository
    + EvidenceGraphRepository
    + AgentCommunicationRepository
    + OperationalRepository
{
}

impl<T> MortgageRepository for T where
    T: CaseRepository
        + SubmissionRepository
        + UnderwritingRepository
        + EvidenceGraphRepository
        + AgentCommunicationRepository
        + OperationalRepository
{
}

pub type DynMortgageRepository = Arc<dyn MortgageRepository>;

pub struct MemoryCaseRepository {
    cases: RwLock<BTreeMap<String, ApplicationDetail>>,
    receipts: RwLock<BTreeMap<String, ReceiptRecord>>,
    agent_communication_proofs: RwLock<BTreeMap<String, apta_domain::AgentCommunicationLedger>>,
    submission_state: RwLock<submission::MemorySubmissionState>,
    pub(crate) underwriting_state: RwLock<underwriting::MemoryUnderwritingState>,
    pub(crate) evidence_graph_state: RwLock<evidence_graph::MemoryEvidenceGraphState>,
}

impl MemoryCaseRepository {
    pub fn seeded() -> Self {
        let cases = synthetic_cases()
            .into_iter()
            .map(|case| (case.summary.id.0.clone(), case))
            .collect();
        Self {
            cases: RwLock::new(cases),
            receipts: RwLock::new(BTreeMap::new()),
            agent_communication_proofs: RwLock::new(BTreeMap::new()),
            submission_state: RwLock::new(submission::MemorySubmissionState::seeded()),
            underwriting_state: RwLock::new(underwriting::MemoryUnderwritingState::seeded()),
            evidence_graph_state: RwLock::new(evidence_graph::MemoryEvidenceGraphState::default()),
        }
    }

    /// Test/demo constructor for exercising validation failures without mutating a
    /// committed submission. The supplied draft remains synthetic and in-memory.
    pub fn with_submission_draft(draft: apta_domain::SubmissionDraft) -> Self {
        let mut repository = Self::seeded();
        repository.submission_state =
            RwLock::new(submission::MemorySubmissionState::from_draft(draft));
        repository
    }

    pub fn with_underwriting_source(source: apta_domain::UnderwritingSourceData) -> Self {
        let mut repository = Self::seeded();
        repository.underwriting_state =
            RwLock::new(underwriting::MemoryUnderwritingState::from_source(source));
        repository
    }
}

#[async_trait]
impl CaseRepository for MemoryCaseRepository {
    async fn list(&self) -> Result<Vec<ApplicationDetail>, StorageError> {
        Ok(self.cases.read().await.values().cloned().collect())
    }

    async fn get(&self, id: &str) -> Result<ApplicationDetail, StorageError> {
        self.cases
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| StorageError::NotFound(id.to_string()))
    }

    async fn upsert(&self, application: ApplicationDetail) -> Result<(), StorageError> {
        self.cases
            .write()
            .await
            .insert(application.summary.id.0.clone(), application);
        Ok(())
    }

    async fn append_audit_event(
        &self,
        _application_id: &str,
        _event: &TimelineEvent,
    ) -> Result<(), StorageError> {
        Ok(())
    }

    async fn upsert_receipt_record(&self, record: ReceiptRecord) -> Result<(), StorageError> {
        let request_id = record.request.request_id.clone();
        let submission_receipt = record.clone();
        let mut receipts = self.receipts.write().await;
        if let Some(existing) = receipts.get(&request_id)
            && existing.request_commitment != record.request_commitment
        {
            return Err(StorageError::ReceiptConflict(request_id));
        }
        receipts.insert(request_id, record);
        drop(receipts);
        self.submission_state
            .write()
            .await
            .update_receipt(&submission_receipt);
        self.underwriting_state
            .write()
            .await
            .update_receipt(&submission_receipt);
        Ok(())
    }

    async fn receipt_record(
        &self,
        request_id: &str,
    ) -> Result<Option<ReceiptRecord>, StorageError> {
        Ok(self.receipts.read().await.get(request_id).cloned())
    }
}

pub struct PostgresCaseRepository {
    pub(crate) pool: PgPool,
}

impl PostgresCaseRepository {
    pub async fn connect(database_url: &str) -> Result<Self, StorageError> {
        let pool = PgPool::connect(database_url).await?;
        sqlx::migrate!("../../migrations").run(&pool).await?;
        let repository = Self { pool };
        if repository.list().await?.is_empty() {
            for application in synthetic_cases() {
                repository.upsert(application).await?;
            }
        }
        Ok(repository)
    }
}

#[async_trait]
impl CaseRepository for PostgresCaseRepository {
    async fn list(&self) -> Result<Vec<ApplicationDetail>, StorageError> {
        let rows =
            sqlx::query("SELECT payload FROM application_snapshots ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await?;
        rows.into_iter()
            .map(|row| {
                let payload: Value = row.try_get("payload")?;
                Ok(serde_json::from_value(payload)?)
            })
            .collect()
    }

    async fn get(&self, id: &str) -> Result<ApplicationDetail, StorageError> {
        let row =
            sqlx::query("SELECT payload FROM application_snapshots WHERE application_id = $1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?
                .ok_or_else(|| StorageError::NotFound(id.to_string()))?;
        let payload: Value = row.try_get("payload")?;
        Ok(serde_json::from_value(payload)?)
    }

    async fn upsert(&self, application: ApplicationDetail) -> Result<(), StorageError> {
        let id = application.summary.id.0.clone();
        let stage = application.summary.stage_label.clone();
        let documents = application.documents.clone();
        let payload = serde_json::to_value(application)?;
        let mut transaction = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO application_snapshots (application_id, stage, payload) \
             VALUES ($1, $2, $3) \
             ON CONFLICT (application_id) DO UPDATE SET \
             stage = EXCLUDED.stage, payload = EXCLUDED.payload, updated_at = now()",
        )
        .bind(&id)
        .bind(stage)
        .bind(payload)
        .execute(&mut *transaction)
        .await?;
        for document in documents {
            let content = format!(
                "SYNTHETIC MORTGAGE DEMO ARTIFACT\nApplication: {id}\nDocument: {}\nType: {}\nVersion: {}\nThis is not a production customer document.",
                document.filename, document.kind, document.version
            )
            .into_bytes();
            let sha256 = Sha256::digest(&content)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            sqlx::query(
                "INSERT INTO document_objects \
                 (application_id, document_id, version, file_name, content_type, classification, sha256, content) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                 ON CONFLICT (application_id, document_id, version) DO NOTHING",
            )
            .bind(&id)
            .bind(&document.id)
            .bind(i32::from(document.version))
            .bind(&document.filename)
            .bind("application/octet-stream")
            .bind("synthetic_restricted_demo")
            .bind(sha256)
            .bind(content)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    async fn append_audit_event(
        &self,
        application_id: &str,
        event: &TimelineEvent,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO audit_events \
             (application_id, sequence, event_kind, safe_payload, receipt_sha256_short) \
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
        )
        .bind(application_id)
        .bind(event.sequence as i64)
        .bind(&event.kind)
        .bind(serde_json::to_value(event)?)
        .bind(&event.receipt_sha256_short)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn upsert_receipt_record(&self, record: ReceiptRecord) -> Result<(), StorageError> {
        let request_envelope = serde_json::to_value(&record.request)?;
        let receipt_envelope = record
            .receipt
            .as_ref()
            .map(serde_json::to_value)
            .transpose()?;
        let verification_result = record
            .verification
            .as_ref()
            .map(serde_json::to_value)
            .transpose()?;
        let receipt_id = record
            .receipt
            .as_ref()
            .map(|receipt| receipt.receipt_id.as_str());
        let result = sqlx::query(
            "INSERT INTO apta_evidence.receipt_records \
             (receipt_request_id, application_id, action, resource_type, resource_id, \
              provider_code, handling_mode, failure_policy, receipt_status, idempotency_key, \
              request_commitment_sha256, evidence_commitment_sha256, request_envelope, \
              receipt_id, receipt_envelope, verification_result, failure_code, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19) \
             ON CONFLICT (receipt_request_id) DO UPDATE SET \
              receipt_status = EXCLUDED.receipt_status, receipt_id = EXCLUDED.receipt_id, \
              receipt_envelope = EXCLUDED.receipt_envelope, \
              verification_result = EXCLUDED.verification_result, \
              failure_code = EXCLUDED.failure_code, updated_at = EXCLUDED.updated_at \
             WHERE apta_evidence.receipt_records.request_commitment_sha256 = \
                   EXCLUDED.request_commitment_sha256",
        )
        .bind(&record.request.request_id)
        .bind(&record.application_id)
        .bind(&record.request.subject.action)
        .bind(&record.request.subject.resource_type)
        .bind(&record.request.subject.resource_id)
        .bind(&record.provider)
        .bind(receipt_handling_label(&record.handling))
        .bind(receipt_failure_policy_label(&record.failure_policy))
        .bind(receipt_status_label(&record.status))
        .bind(&record.request.idempotency_key)
        .bind(record.request_commitment.as_str())
        .bind(record.request.evidence_commitment.as_str())
        .bind(request_envelope)
        .bind(receipt_id)
        .bind(receipt_envelope)
        .bind(verification_result)
        .bind(&record.failure_code)
        .bind(record.created_at)
        .bind(record.updated_at)
        .execute(&self.pool)
        .await?;
        if result.rows_affected() == 0 {
            return Err(StorageError::ReceiptConflict(record.request.request_id));
        }
        Ok(())
    }

    async fn receipt_record(
        &self,
        request_id: &str,
    ) -> Result<Option<ReceiptRecord>, StorageError> {
        let Some(row) = sqlx::query(
            "SELECT application_id, provider_code, handling_mode, failure_policy, receipt_status, \
                    request_commitment_sha256, request_envelope, receipt_envelope, \
                    verification_result, failure_code, created_at, updated_at \
             FROM apta_evidence.receipt_records WHERE receipt_request_id = $1",
        )
        .bind(request_id)
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };

        let request: apta_domain::ReceiptRequest =
            serde_json::from_value(row.try_get("request_envelope")?)?;
        let commitment = apta_domain::Sha256Commitment::parse(
            row.try_get::<String, _>("request_commitment_sha256")?,
        )
        .map_err(|error| {
            StorageError::Serialization(serde_json::Error::io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                error.to_string(),
            )))
        })?;
        let receipt = row
            .try_get::<Option<Value>, _>("receipt_envelope")?
            .map(serde_json::from_value)
            .transpose()?;
        let verification = row
            .try_get::<Option<Value>, _>("verification_result")?
            .map(serde_json::from_value)
            .transpose()?;
        Ok(Some(ReceiptRecord {
            application_id: row.try_get("application_id")?,
            provider: row.try_get("provider_code")?,
            handling: parse_receipt_handling(row.try_get("handling_mode")?)?,
            failure_policy: parse_receipt_failure_policy(row.try_get("failure_policy")?)?,
            status: parse_receipt_status(row.try_get("receipt_status")?)?,
            request,
            request_commitment: commitment,
            receipt,
            verification,
            failure_code: row.try_get("failure_code")?,
            created_at: row.try_get::<DateTime<Utc>, _>("created_at")?,
            updated_at: row.try_get::<DateTime<Utc>, _>("updated_at")?,
        }))
    }
}

pub(crate) fn receipt_status_label(status: &ReceiptStatus) -> &'static str {
    match status {
        ReceiptStatus::NotRequired => "not_required",
        ReceiptStatus::Pending => "pending",
        ReceiptStatus::Issued => "issued",
        ReceiptStatus::VerificationFailed => "verification_failed",
        ReceiptStatus::IssuanceFailed => "issuance_failed",
        ReceiptStatus::Reconciled => "reconciled",
    }
}

fn parse_receipt_status(value: String) -> Result<ReceiptStatus, StorageError> {
    match value.as_str() {
        "not_required" => Ok(ReceiptStatus::NotRequired),
        "pending" => Ok(ReceiptStatus::Pending),
        "issued" => Ok(ReceiptStatus::Issued),
        "verification_failed" => Ok(ReceiptStatus::VerificationFailed),
        "issuance_failed" => Ok(ReceiptStatus::IssuanceFailed),
        "reconciled" => Ok(ReceiptStatus::Reconciled),
        _ => Err(StorageError::InvalidReceiptRecord {
            field: "receipt_status",
            value,
        }),
    }
}

pub(crate) fn receipt_handling_label(handling: &ReceiptHandling) -> &'static str {
    match handling {
        ReceiptHandling::Synchronous => "synchronous",
        ReceiptHandling::Asynchronous => "asynchronous",
    }
}

fn parse_receipt_handling(value: String) -> Result<ReceiptHandling, StorageError> {
    match value.as_str() {
        "synchronous" => Ok(ReceiptHandling::Synchronous),
        "asynchronous" => Ok(ReceiptHandling::Asynchronous),
        _ => Err(StorageError::InvalidReceiptRecord {
            field: "handling_mode",
            value,
        }),
    }
}

pub(crate) fn receipt_failure_policy_label(policy: &ReceiptFailurePolicy) -> &'static str {
    match policy {
        ReceiptFailurePolicy::FailClosed => "fail_closed",
        ReceiptFailurePolicy::CommitThenReconcile => "commit_then_reconcile",
        ReceiptFailurePolicy::NotRequired => "not_required",
    }
}

fn parse_receipt_failure_policy(value: String) -> Result<ReceiptFailurePolicy, StorageError> {
    match value.as_str() {
        "fail_closed" => Ok(ReceiptFailurePolicy::FailClosed),
        "commit_then_reconcile" => Ok(ReceiptFailurePolicy::CommitThenReconcile),
        "not_required" => Ok(ReceiptFailurePolicy::NotRequired),
        _ => Err(StorageError::InvalidReceiptRecord {
            field: "failure_policy",
            value,
        }),
    }
}

pub fn synthetic_cases() -> Vec<ApplicationDetail> {
    let anchor = synthetic_anchor_case();
    let mut cases = vec![anchor.clone()];

    let variants = [
        (
            "app_demo_002",
            "APT-10431",
            "Daniel Kim",
            WorkflowStage::ClearToClose,
            "Clear to close",
            "Nina Patel",
            RiskLevel::Low,
            0,
            0,
            51_500_000,
            "Closing package · Jul 31, 2:00 PM",
        ),
        (
            "app_demo_003",
            "APT-10419",
            "Avery Morgan",
            WorkflowStage::Verification,
            "Processing",
            "Luis Romero",
            RiskLevel::Moderate,
            3,
            0,
            43_800_000,
            "VOE response · Today, 4:30 PM",
        ),
        (
            "app_demo_004",
            "APT-10436",
            "Priya Nair",
            WorkflowStage::Disclosures,
            "Disclosures",
            "Maya Chen",
            RiskLevel::Elevated,
            1,
            0,
            72_250_000,
            "Loan Estimate · 6h 12m",
        ),
        (
            "app_demo_005",
            "APT-10407",
            "Jordan Lee",
            WorkflowStage::PostCloseQc,
            "Post-close QC",
            "QC West",
            RiskLevel::Moderate,
            1,
            1,
            58_400_000,
            "UCD correction · Tomorrow",
        ),
        (
            "app_demo_006",
            "APT-10439",
            "Elena Garcia",
            WorkflowStage::Underwriting,
            "Underwriting",
            "Robert Ellis",
            RiskLevel::Low,
            2,
            0,
            39_500_000,
            "Underwriter SLA · 1d 4h",
        ),
    ];

    for (
        id,
        loan_number,
        name,
        stage,
        label,
        owner,
        risk,
        conditions,
        approvals,
        amount,
        deadline,
    ) in variants
    {
        let mut case = anchor.clone();
        case.summary.id = ApplicationId(id.into());
        case.summary.loan_number = loan_number.into();
        case.summary.borrower_display = name.into();
        case.summary.stage = stage;
        case.summary.stage_label = label.into();
        case.summary.owner = owner.into();
        case.summary.risk = risk;
        case.summary.open_conditions = conditions;
        case.summary.open_approvals = approvals;
        case.summary.amount_cents = amount;
        case.summary.next_deadline = deadline.into();
        case.borrower.display_name = name.into();
        case.borrower.applicant_ref = format!("borrower_{id}");
        case.loan.amount_cents = amount;
        apply_market_profile(&mut case, id);
        case.synthetic_data = true;
        cases.push(case);
    }
    cases
}

fn apply_market_profile(case: &mut ApplicationDetail, id: &str) {
    let loan_number = case.summary.loan_number.clone();
    for document in &mut case.documents {
        document.id = format!("{}_{}", id, document.id);
        document.filename = document
            .filename
            .replace("RN10428", &loan_number.replace('-', ""))
            .replace("10428", loan_number.trim_start_matches("APT-"));
        document.sha256_short =
            format!("{}…{}", &id[id.len().saturating_sub(3)..], document.version);
    }
    case.aus.casefile_id = format!("AUS-SYN-{}", loan_number.trim_start_matches("APT-"));
    case.versions.evidence_manifest_sha256_short = format!(
        "{}…{}",
        &id[..8],
        &loan_number[loan_number.len().saturating_sub(3)..]
    );

    match id {
        "app_demo_002" => {
            case.summary.team = "Central Retail · Pod 2".into();
            case.summary.product = "Conventional conforming 30-year fixed".into();
            case.borrower.ssn_masked = "•••-••-1037".into();
            case.borrower.fico = 764;
            case.borrower.employment = "Salaried · 4 years 8 months".into();
            case.loan.product = "Conventional conforming · 30-year fixed".into();
            case.loan.purchase_price_cents = 65_500_000;
            case.loan.down_payment_cents = 14_000_000;
            case.loan.rate_basis_points = 638;
            case.loan.agency = "Freddie Mac · Loan Product Advisor".into();
            case.property = market_property(
                "61•• Palo Verde Dr · Dallas, TX 752••",
                "Dallas, TX",
                "Dallas County",
                "752••",
                "Single-family detached",
                4,
                30,
                2_642,
                2017,
                0,
                66_200_000,
                65_500_000,
                "Zone X · flood insurance not required",
                "Clear · tax certificate received",
                "Binder accepted · escrow established",
                49_870_200,
                24_500,
            );
            case.calculations = market_calculations(
                "$13,920 / month",
                "34.6%",
                "78.6%",
                "7.1 months",
                "$96,410 eligible after close",
            );
            case.pricing = market_pricing("6.375%", "6.491%", "Aug 7, 2026 · 5:00 PM CT");
            case.aus.system = "Loan Product Advisor".into();
            case.aus.recommendation = "Accept · current".into();
            case.aus.stale = false;
            case.conditions.clear();
            case.approvals.clear();
            case.decision.summary =
                "All approval conditions cleared; final closing package is ready for dual control."
                    .into();
        }
        "app_demo_003" => {
            case.summary.team = "Southeast Retail · Pod 7".into();
            case.summary.amount_cents = 60_400_000;
            case.summary.product = "Conventional condominium 30-year fixed".into();
            case.borrower.ssn_masked = "•••-••-7744".into();
            case.borrower.fico = 738;
            case.borrower.employment = "Self-employed · 5 years 9 months".into();
            case.loan.amount_cents = 60_400_000;
            case.loan.product = "Conventional condominium · 30-year fixed".into();
            case.loan.purchase_price_cents = 75_500_000;
            case.loan.down_payment_cents = 15_100_000;
            case.loan.rate_basis_points = 650;
            case.property = market_property(
                "29•• Biscayne Bay Dr · Miami, FL 331••",
                "Miami, FL",
                "Miami-Dade County",
                "331••",
                "High-rise condominium",
                2,
                20,
                1_438,
                2009,
                128_400,
                76_000_000,
                75_500_000,
                "Zone AE · master and contents coverage review",
                "Assessment lien cleared",
                "Wind and flood master policies in review",
                65_211_000,
                52_200,
            );
            case.calculations = market_calculations(
                "$18,460 / month",
                "43.1%",
                "80.0%",
                "9.6 months",
                "$188,240 eligible after close",
            );
            case.pricing = market_pricing("6.500%", "6.662%", "Aug 19, 2026 · 5:00 PM ET");
            case.aus.recommendation = "Approve/Eligible · subject to project review".into();
            case.aus.stale = false;
            case.conditions = vec![
                market_condition(
                    "PRJ-412",
                    "Condominium project eligibility",
                    ConditionTiming::PriorToApproval,
                    "Condo desk",
                    true,
                ),
                market_condition(
                    "INS-330",
                    "Master wind and flood coverage",
                    ConditionTiming::PriorToApproval,
                    "Insurance desk",
                    false,
                ),
                market_condition(
                    "STR-219",
                    "Structural reserve study",
                    ConditionTiming::PriorToApproval,
                    "Condo desk",
                    false,
                ),
            ];
            case.approvals.clear();
            case.decision.disposition = Disposition::SuspendForInformation;
            case.decision.summary = "Borrower credit is supportable; project eligibility awaits condo, structural-reserve, and insurance review.".into();
        }
        "app_demo_004" => {
            case.summary.team = "Northeast Retail · Pod 3".into();
            case.summary.amount_cents = 97_500_000;
            case.summary.product = "High-balance condominium 30-year fixed".into();
            case.borrower.ssn_masked = "•••-••-9158".into();
            case.borrower.fico = 752;
            case.borrower.employment = "Salaried · 3 years 7 months".into();
            case.loan.amount_cents = 97_500_000;
            case.loan.product = "Conventional high-balance condominium · 30-year fixed".into();
            case.loan.purchase_price_cents = 130_000_000;
            case.loan.down_payment_cents = 32_500_000;
            case.loan.rate_lock_status = "Floating".into();
            case.loan.rate_lock_expires = "Not locked".into();
            case.property = market_property(
                "38•• Bergen Street · Brooklyn, NY 112••",
                "Brooklyn, NY",
                "Kings County",
                "112••",
                "Mid-rise condominium",
                2,
                20,
                1_192,
                2018,
                103_600,
                130_000_000,
                130_000_000,
                "Zone X · map determination ordered",
                "Municipal search pending",
                "Project policy not yet requested",
                110_000_000,
                81_300,
            );
            case.calculations = market_calculations(
                "$24,750 / month",
                "Pending",
                "75.0%",
                "Pending",
                "$512,880 initially verified",
            );
            case.pricing = market_pricing("Float", "Pending", "Not locked");
            case.aus.recommendation = "Not submitted · awaiting intent to proceed".into();
            case.aus.stale = false;
            case.conditions = vec![market_condition(
                "DISC-101",
                "Initial Loan Estimate",
                ConditionTiming::PriorToApproval,
                "Disclosure desk",
                false,
            )];
            case.approvals.clear();
            case.decision.disposition = Disposition::SuspendForInformation;
            case.decision.summary = "The six-piece application trigger started the Loan Estimate delivery clock; credit decisioning is not active.".into();
        }
        "app_demo_005" => {
            case.summary.team = "Southeast QC · Team 1".into();
            case.borrower.ssn_masked = "•••-••-6612".into();
            case.borrower.fico = 726;
            case.borrower.employment = "Salaried · 7 years 1 month".into();
            case.loan.purchase_price_cents = 73_000_000;
            case.loan.down_payment_cents = 14_600_000;
            case.loan.rate_basis_points = 663;
            case.loan.agency = "Freddie Mac · Loan Product Advisor".into();
            case.property = market_property(
                "14•• Bayshore Vista · Tampa, FL 336••",
                "Tampa, FL",
                "Hillsborough County",
                "336••",
                "Single-family detached",
                4,
                30,
                2_718,
                2008,
                0,
                73_800_000,
                73_000_000,
                "Zone AE · flood policy active",
                "Final policy pending",
                "Homeowners and flood coverage active",
                44_258_500,
                27_200,
            );
            case.calculations = market_calculations(
                "$15,680 / month",
                "37.8%",
                "80.0%",
                "6.8 months",
                "$124,220 eligible after close",
            );
            case.pricing = market_pricing("6.625%", "6.779%", "Funded Jul 25, 2026");
            case.aus.system = "Loan Product Advisor".into();
            case.aus.recommendation = "Accept · final feedback archived".into();
            case.aus.stale = false;
            case.conditions = vec![market_condition(
                "QC-641",
                "Correct UCD fee mapping",
                ConditionTiming::PostClose,
                "Delivery desk",
                false,
            )];
            case.decision.summary = "Credit remains approved and funded; delivery is blocked by a UCD fee mapping error.".into();
        }
        "app_demo_006" => {
            case.summary.team = "West Retail · Pod 4".into();
            case.summary.amount_cents = 99_500_000;
            case.summary.product = "Conventional high-balance 30-year fixed".into();
            case.borrower.ssn_masked = "•••-••-3049".into();
            case.borrower.fico = 792;
            case.borrower.employment = "Salaried · 8 years 3 months".into();
            case.loan.amount_cents = 99_500_000;
            case.loan.product = "Conventional high-balance · 30-year fixed".into();
            case.loan.purchase_price_cents = 134_000_000;
            case.loan.down_payment_cents = 34_500_000;
            case.loan.rate_basis_points = 625;
            case.property = market_property(
                "8•• Orchard Crest Ave · San Jose, CA 951••",
                "San Jose, CA",
                "Santa Clara County",
                "951••",
                "Townhome · planned unit development",
                3,
                25,
                1_612,
                2016,
                42_800,
                136_000_000,
                134_000_000,
                "Zone X · flood insurance not required",
                "PUD covenants accepted",
                "HO-6 and master policy verified",
                140_000_000,
                86_000,
            );
            case.calculations = market_calculations(
                "$25,420 / month",
                "36.9%",
                "74.3%",
                "14.8 months",
                "$382,600 eligible after close",
            );
            case.pricing = market_pricing("6.250%", "6.374%", "Aug 15, 2026 · 5:00 PM PT");
            case.aus.recommendation = "Approve/Eligible · current submission 3".into();
            case.aus.stale = false;
            case.conditions = vec![
                market_condition(
                    "INS-311",
                    "Final PUD master policy",
                    ConditionTiming::PriorToFunding,
                    "Insurance desk",
                    false,
                ),
                market_condition(
                    "AST-205",
                    "Final funds-to-close verification",
                    ConditionTiming::PriorToFunding,
                    "Processor",
                    false,
                ),
            ];
            case.approvals.clear();
            case.decision.summary = "High-balance loan is AUS eligible with strong credit, verified income, and sufficient reserves.".into();
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn market_property(
    address: &str,
    market: &str,
    county: &str,
    postal_code: &str,
    property_type: &str,
    bedrooms: u8,
    bathrooms_tenths: u8,
    living_area_sq_ft: u32,
    year_built: u16,
    monthly_hoa_cents: i64,
    appraised_value_cents: i64,
    expected_value_cents: i64,
    flood_zone: &str,
    title_status: &str,
    insurance_status: &str,
    market_median_sale_price_cents: i64,
    market_price_per_sq_ft_cents: i64,
) -> PropertyProfile {
    PropertyProfile {
        address_masked: address.into(),
        market: market.into(),
        county: county.into(),
        postal_code_masked: postal_code.into(),
        property_type: property_type.into(),
        units: 1,
        bedrooms,
        bathrooms_tenths,
        living_area_sq_ft,
        year_built,
        monthly_hoa_cents,
        appraised_value_cents,
        original_expected_value_cents: expected_value_cents,
        flood_zone: flood_zone.into(),
        title_status: title_status.into(),
        insurance_status: insurance_status.into(),
        market_reference: "Redfin Data Center / MLS and public records; synthetic subject".into(),
        market_median_sale_price_cents,
        market_price_per_sq_ft_cents,
        market_reference_as_of: "May 2026".into(),
    }
}

fn market_calculations(
    income: &str,
    dti: &str,
    ltv: &str,
    reserves: &str,
    reserve_rule: &str,
) -> Vec<CalculatedMetric> {
    vec![
        CalculatedMetric {
            id: "calc_income".into(),
            label: "Qualifying income".into(),
            value: income.into(),
            previous_value: None,
            status: WorkStatus::Complete,
            rule: "Verified qualifying income under versioned product policy".into(),
            evidence_ids: vec!["ev_income_base".into()],
        },
        CalculatedMetric {
            id: "calc_dti".into(),
            label: "Total DTI".into(),
            value: dti.into(),
            previous_value: None,
            status: WorkStatus::Complete,
            rule: "Monthly obligations divided by verified qualifying income".into(),
            evidence_ids: vec!["ev_income_base".into(), "ev_credit_debts".into()],
        },
        CalculatedMetric {
            id: "calc_ltv".into(),
            label: "LTV".into(),
            value: ltv.into(),
            previous_value: None,
            status: WorkStatus::Complete,
            rule: "Loan amount divided by lower of price or appraised value".into(),
            evidence_ids: vec!["ev_appraisal_value".into()],
        },
        CalculatedMetric {
            id: "calc_reserves".into(),
            label: "Verified reserves".into(),
            value: reserves.into(),
            previous_value: None,
            status: WorkStatus::Complete,
            rule: reserve_rule.into(),
            evidence_ids: vec!["ev_assets".into()],
        },
    ]
}

fn market_pricing(rate: &str, apr: &str, expiration: &str) -> PricingSnapshot {
    PricingSnapshot {
        product: "Conventional 30-year fixed".into(),
        interest_rate: rate.into(),
        apr: apr.into(),
        points: "0.250".into(),
        lock_status: if rate == "Float" {
            "Floating".into()
        } else {
            "Locked".into()
        },
        lock_expiration: expiration.into(),
        extension_cost: "Calculated by market and balance".into(),
        price_version: "price-2026.07.29-0915-local".into(),
    }
}

fn market_condition(
    code: &str,
    title: &str,
    timing: ConditionTiming,
    owner: &str,
    resubmission_required: bool,
) -> ConditionRecord {
    ConditionRecord {
        id: format!("cond_{}", code.to_ascii_lowercase().replace('-', "_")),
        code: code.into(),
        title: title.into(),
        description: format!("Provide and validate the evidence required to clear {title}."),
        timing,
        status: ConditionStatus::InReview,
        owner: owner.into(),
        due_at: "Current operating SLA".into(),
        source: "Versioned product and operations policy".into(),
        evidence_ids: vec![],
        resubmission_required,
        waiver_authority: "Per policy matrix".into(),
    }
}

fn synthetic_anchor_case() -> ApplicationDetail {
    let income_evidence = EvidenceRef {
        id: "ev_income_base".into(),
        sha256: "f5fa7d307d00493801f1c400d9dc894a3814d828f78349930ed10ca6c853d921".into(),
        source_kind: "paystub".into(),
        version: 1,
    };
    let appraisal_evidence = EvidenceRef {
        id: "ev_appraisal_value".into(),
        sha256: "fe5b539e1117cf16f51841db3c59af2efbeca2b25e5a34b41056a2bbd2295391".into(),
        source_kind: "appraisal".into(),
        version: 1,
    };

    ApplicationDetail {
        summary: ApplicationSummary {
            id: ApplicationId("app_demo_001".into()),
            loan_number: "APT-10428".into(),
            borrower_display: "Meera Shah".into(),
            purpose: "Purchase".into(),
            product: "Conventional 30-year fixed".into(),
            amount_cents: 114_500_000,
            stage: WorkflowStage::DecisionReview,
            stage_label: "Decision review".into(),
            owner: "Robert Ellis".into(),
            team: "West Retail · Pod 4".into(),
            risk: RiskLevel::Elevated,
            open_conditions: 3,
            open_approvals: 1,
            next_deadline: "Underwriter decision · 2h 18m".into(),
            lock_expires: Some("2026-08-12T17:00:00-07:00".into()),
            last_activity: "2026-07-29T10:42:18-07:00".into(),
        },
        borrower: BorrowerProfile {
            display_name: "Meera Shah".into(),
            applicant_ref: "borrower_demo_8f21".into(),
            ssn_masked: "•••-••-4821".into(),
            email_masked: "m••••@example.test".into(),
            phone_masked: "(***) ***-0194".into(),
            fico: 781,
            employment: "Salaried + restricted stock · 6 years 2 months".into(),
            occupancy: "Primary residence".into(),
            first_time_buyer: false,
        },
        loan: LoanRequest {
            purpose: "Purchase".into(),
            product: "Conventional high-balance · 30-year fixed".into(),
            term_months: 360,
            lien_position: "First lien".into(),
            amount_cents: 114_500_000,
            purchase_price_cents: 158_000_000,
            down_payment_cents: 43_500_000,
            rate_basis_points: 625,
            rate_lock_status: "Locked".into(),
            rate_lock_expires: "Aug 12, 2026 · 5:00 PM PT".into(),
            channel: "Retail".into(),
            agency: "Fannie Mae · Desktop Underwriter".into(),
        },
        property: PropertyProfile {
            address_masked: "24•• Twin Peaks Blvd · San Francisco, CA 941••".into(),
            market: "San Francisco, CA".into(),
            county: "San Francisco County".into(),
            postal_code_masked: "941••".into(),
            property_type: "Single-family detached".into(),
            units: 1,
            bedrooms: 3,
            bathrooms_tenths: 25,
            living_area_sq_ft: 1_486,
            year_built: 1941,
            monthly_hoa_cents: 0,
            appraised_value_cents: 152_000_000,
            original_expected_value_cents: 158_000_000,
            flood_zone: "Zone X · flood insurance not required".into(),
            title_status: "Preliminary report received · exceptions under review".into(),
            insurance_status: "Binder requested · replacement cost pending".into(),
            market_reference: "Redfin Data Center / MLS and public records".into(),
            market_median_sale_price_cents: 169_898_300,
            market_price_per_sq_ft_cents: 114_000,
            market_reference_as_of: "May 2026".into(),
        },
        calculations: vec![
            CalculatedMetric {
                id: "calc_income".into(), label: "Qualifying income".into(),
                value: "$27,083 / month".into(), previous_value: Some("$31,250 / month".into()),
                status: WorkStatus::NeedsReview,
                rule: "Restricted-stock income excluded: vesting history does not satisfy approved overlay".into(),
                evidence_ids: vec!["ev_income_base".into(), "ev_bonus_history".into()],
            },
            CalculatedMetric {
                id: "calc_dti".into(), label: "Total DTI".into(), value: "40.8%".into(),
                previous_value: Some("35.4%".into()), status: WorkStatus::Complete,
                rule: "Monthly obligations ÷ verified qualifying income".into(),
                evidence_ids: vec!["ev_income_base".into(), "ev_credit_debts".into()],
            },
            CalculatedMetric {
                id: "calc_ltv".into(), label: "LTV".into(), value: "75.3%".into(),
                previous_value: Some("72.5%".into()), status: WorkStatus::NeedsReview,
                rule: "Loan amount ÷ lower of purchase price or appraised value".into(),
                evidence_ids: vec!["ev_appraisal_value".into()],
            },
            CalculatedMetric {
                id: "calc_reserves".into(), label: "Verified reserves".into(), value: "11.2 months".into(),
                previous_value: None, status: WorkStatus::Complete,
                rule: "Eligible liquid assets after cash to close".into(),
                evidence_ids: vec!["ev_assets".into()],
            },
        ],
        pricing: PricingSnapshot {
            product: "Conventional high-balance 30-year fixed".into(), interest_rate: "6.250%".into(),
            apr: "6.391%".into(), points: "0.250".into(), lock_status: "Locked · 14 days remaining".into(),
            lock_expiration: "Aug 12, 2026 · 5:00 PM PT".into(), extension_cost: "$559 / day".into(),
            price_version: "price-2026.07.29-0915PT".into(),
        },
        aus: AusFinding {
            system: "Desktop Underwriter".into(), casefile_id: "DU-SYN-4828".into(),
            recommendation: "Approve/Eligible · resubmission required".into(), submission: 2,
            submitted_at: "2026-07-29T10:36:11-07:00".into(), data_snapshot: "loan-data-v18".into(),
            messages: vec![
                "Obtain documentation supporting qualifying base income.".into(),
                "Verify funds required to close and reserves.".into(),
                "Confirm high-balance product and county loan-limit eligibility.".into(),
            ],
            stale: true,
        },
        documents: vec![
            doc("doc_1003", "URLA / Form 1003", "URLA_APT10428_v3.pdf", 3, 12, WorkStatus::Complete, "Application data reconciled to ULAD mapping."),
            doc("doc_le", "Loan Estimate", "LE_APT10428_v2.pdf", 2, 3, WorkStatus::Complete, "Delivered with electronic receipt; tolerance baseline v2."),
            doc("doc_paystub", "Pay stub", "Paystub_Jul15_APT10428.pdf", 1, 2, WorkStatus::Complete, "Base earnings verified; restricted-stock income separately reviewed."),
            doc("doc_equity", "Equity compensation", "Equity_Vesting_History_APT10428.pdf", 1, 11, WorkStatus::NeedsReview, "Seventeen-month vesting history does not satisfy approved overlay."),
            doc("doc_bank", "Asset statement", "Brokerage_Jun_APT10428.pdf", 1, 9, WorkStatus::Complete, "Funds to close verified after restricted-stock exclusions."),
            doc("doc_credit", "Tri-merge credit", "Credit_APT10428_20260725.json", 1, 8, WorkStatus::Complete, "781 representative score; liabilities reconciled."),
            doc("doc_appraisal", "Uniform appraisal", "Appraisal_APT10428.pdf", 1, 41, WorkStatus::NeedsReview, "$1,520,000 opinion of value; 3.8% below purchase price."),
            doc("doc_title", "Preliminary title", "Title_APT10428.pdf", 1, 22, WorkStatus::Running, "Title exceptions being classified."),
        ],
        conditions: vec![
            ConditionRecord {
                id: "cond_income_01".into(), code: "INC-118".into(), title: "Restricted-stock income history".into(),
                description: "Document an eligible restricted-stock vesting history or qualify using base salary only.".into(),
                timing: ConditionTiming::PriorToApproval, status: ConditionStatus::InReview,
                owner: "Income desk".into(), due_at: "Today · 12:30 PM".into(), source: "High-balance overlay INC-118".into(),
                evidence_ids: vec!["ev_bonus_history".into()], resubmission_required: true,
                waiver_authority: "Senior underwriter".into(),
            },
            ConditionRecord {
                id: "cond_collateral_01".into(), code: "COL-224".into(), title: "Appraisal variance review".into(),
                description: "Complete collateral review after the appraised value came in 3.8% below contract.".into(),
                timing: ConditionTiming::PriorToDocuments, status: ConditionStatus::Requested,
                owner: "Collateral desk".into(), due_at: "Aug 1 · 5:00 PM".into(), source: "Collateral rule COL-224".into(),
                evidence_ids: vec!["ev_appraisal_value".into()], resubmission_required: false,
                waiver_authority: "Not waivable".into(),
            },
            ConditionRecord {
                id: "cond_ins_01".into(), code: "CLS-308".into(), title: "Hazard insurance binder".into(),
                description: "Provide binder with required coverage and mortgagee clause.".into(),
                timing: ConditionTiming::PriorToFunding, status: ConditionStatus::Requested,
                owner: "Closing desk".into(), due_at: "Aug 8 · 3:00 PM".into(), source: "Closing checklist CLS-308".into(),
                evidence_ids: vec![], resubmission_required: false, waiver_authority: "Closing manager".into(),
            },
            ConditionRecord {
                id: "cond_assets_01".into(), code: "AST-202".into(), title: "Large deposit source".into(),
                description: "Deposit source documented and accepted.".into(), timing: ConditionTiming::PriorToApproval,
                status: ConditionStatus::Cleared, owner: "Processor".into(), due_at: "Jul 28 · 5:00 PM".into(),
                source: "Asset review AST-202".into(), evidence_ids: vec!["ev_assets".into()],
                resubmission_required: false, waiver_authority: "Underwriter".into(),
            },
        ],
        deadlines: vec![
            DeadlineRecord { id: "clock_le".into(), label: "Loan Estimate delivered".into(), due_at: "Jul 25 · 11:59 PM".into(), satisfied_at: Some("Jul 24 · 9:14 AM".into()), status: DeadlineStatus::Satisfied, regulation: "TRID / Regulation Z".into(), blocking: true },
            DeadlineRecord { id: "clock_itp".into(), label: "Intent to proceed".into(), due_at: "Open".into(), satisfied_at: Some("Jul 24 · 3:06 PM".into()), status: DeadlineStatus::Satisfied, regulation: "TRID evidence".into(), blocking: true },
            DeadlineRecord { id: "clock_appraisal".into(), label: "Valuation copy delivery".into(), due_at: "Aug 7 · 11:59 PM".into(), satisfied_at: None, status: DeadlineStatus::Open, regulation: "Regulation B §1002.14".into(), blocking: true },
            DeadlineRecord { id: "clock_uw".into(), label: "Underwriter decision SLA".into(), due_at: "Today · 1:00 PM".into(), satisfied_at: None, status: DeadlineStatus::DueSoon, regulation: "Bank service level".into(), blocking: false },
            DeadlineRecord { id: "clock_lock".into(), label: "Rate lock expiration".into(), due_at: "Aug 12 · 5:00 PM".into(), satisfied_at: None, status: DeadlineStatus::Open, regulation: "Pricing control".into(), blocking: true },
        ],
        agent_runs: vec![
            agent("run_identity", AgentKind::IdentityAndFraud, WorkStatus::Complete, 482, "Identity checks passed; no sanctions or material fraud alerts.", 3, None),
            agent("run_docs", AgentKind::DocumentIntelligence, WorkStatus::Complete, 811, "Eight documents classified; 37 typed fields linked to source locations.", 37, Some("doc-intelligence-2026-07-approved")),
            agent("run_income", AgentKind::IncomeAndEmployment, WorkStatus::NeedsReview, 734, "Base income verified; restricted-stock vesting history conflicts with eligibility policy.", 8, Some("income-extract-2026-06-approved")),
            agent("run_assets", AgentKind::AssetsAndLiabilities, WorkStatus::Complete, 601, "Funds to close and 8.4 months reserves verified.", 11, Some("asset-reconcile-2026-04-approved")),
            agent("run_credit", AgentKind::Credit, WorkStatus::Complete, 529, "Credit response normalized; liabilities reconciled to application.", 14, None),
            agent("run_collateral", AgentKind::Collateral, WorkStatus::NeedsReview, 922, "Appraised value changed LTV and mortgage-insurance requirement.", 9, Some("appraisal-review-2026-05-approved")),
            agent("run_product", AgentKind::ProductEligibility, WorkStatus::Complete, 96, "High-balance fixed-rate product remains within the applicable 2026 county limit.", 6, None),
            agent("run_aus", AgentKind::AusIntegration, WorkStatus::NeedsReview, 1288, "DU Approve/Eligible is stale after material income and collateral changes.", 12, None),
            agent("run_compliance", AgentKind::Compliance, WorkStatus::Complete, 84, "Required disclosures are timely; valuation copy remains open.", 5, None),
        ],
        evidence: vec![
            EvidenceItem { id: "ev_income_base".into(), label: "Monthly base salary".into(), source: "Paystub_Jul15_APT10428.pdf · v1".into(), location: "Page 1 · Earnings table · Base pay".into(), observed_value: "$13,541.50 semi-monthly".into(), normalized_value: "$27,083.00 monthly".into(), confidence_basis_points: 9960, status: WorkStatus::Complete, used_by: vec!["Qualifying income".into(), "DTI".into(), "DU submission 3".into()], lineage: vec!["Document SHA 44f5…8622".into(), "Typed extraction field pay.current.base".into(), "Semi-monthly × 2 calculator".into(), "Income policy INC-101".into()] },
            EvidenceItem { id: "ev_bonus_history".into(), label: "Restricted-stock income history".into(), source: "Equity_Vesting_History_APT10428.pdf".into(), location: "Award history · Vesting section".into(), observed_value: "17 months documented".into(), normalized_value: "$0 eligible monthly RSU income".into(), confidence_basis_points: 9820, status: WorkStatus::NeedsReview, used_by: vec!["Qualifying income".into(), "Condition INC-118".into()], lineage: vec!["Equity statement extraction".into(), "VOE provider response v2".into(), "Vesting-history reconciliation".into(), "High-balance overlay INC-118".into()] },
            EvidenceItem { id: "ev_appraisal_value".into(), label: "Opinion of market value".into(), source: "Appraisal_APT10428.pdf · v1".into(), location: "Page 2 · Reconciliation · Final value".into(), observed_value: "$1,520,000".into(), normalized_value: "$1,520,000".into(), confidence_basis_points: 9990, status: WorkStatus::NeedsReview, used_by: vec!["LTV".into(), "Collateral review".into(), "Pricing review".into()], lineage: vec!["Appraisal SHA 37ed…0e9c".into(), "UAD field mapping".into(), "Comparable-sale consistency checks".into(), "LTV calculator v1.8.2".into()] },
            EvidenceItem { id: "ev_credit_debts".into(), label: "Monthly liabilities".into(), source: "Tri-merge credit response".into(), location: "Tradeline liability summary".into(), observed_value: "$6,982 / month".into(), normalized_value: "$6,982 / month".into(), confidence_basis_points: 10000, status: WorkStatus::Complete, used_by: vec!["DTI".into(), "DU submission 3".into()], lineage: vec!["Vendor response hash".into(), "Liability deduplication".into(), "Application reconciliation".into()] },
            EvidenceItem { id: "ev_assets".into(), label: "Eligible liquid assets".into(), source: "Brokerage_Jun_APT10428.pdf · v1".into(), location: "Pages 1–9 · balances and vesting".into(), observed_value: "$441,884".into(), normalized_value: "$418,740 eligible".into(), confidence_basis_points: 9910, status: WorkStatus::Complete, used_by: vec!["Cash to close".into(), "Reserves".into()], lineage: vec!["Statement extraction".into(), "Restricted-stock exclusion".into(), "Cash-to-close subtraction".into()] },
        ],
        approvals: vec![ApprovalRequest {
            id: "approval_uw_10428_v19".into(), title: "Material-change underwriting review".into(),
            requested_role: ApprovalRequirement::Underwriter, status: ApprovalStatus::Pending,
            reason: "Restricted-stock income was removed and the appraisal reduced collateral value. Review recalculated DTI/LTV, collateral variance, and refreshed AUS submission.".into(),
            created_at: "2026-07-29T10:42:18-07:00".into(), assigned_to: "Robert Ellis · Underwriter".into(),
            originator_actor_id: "processor_104".into(), decision_version: 19,
            unresolved_warnings: vec!["DU submission 2 is stale; submit loan-data-v19 before approval.".into(), "Mortgage insurance certificate remains outstanding.".into()],
            reviewer: None, reviewer_comment: None, decided_at: None,
        }],
        timeline: vec![
            event(101, "10:35:02 AM", "material_change", "Collateral agent", "Appraisal changed collateral value", "$1,520,000 value replaced the expected $1,580,000 value; dependent calculations marked stale.", WorkStatus::NeedsReview, vec!["ev_appraisal_value"]),
            event(102, "10:35:03 AM", "deterministic_effect", "LTV calculator", "LTV recalculated", "LTV changed from 72.5% to 75.3% using the lower appraised value.", WorkStatus::Complete, vec!["ev_appraisal_value"]),
            event(103, "10:35:04 AM", "condition_created", "Policy engine", "Condition COL-224 created", "Appraisal variance review required prior to documents.", WorkStatus::Complete, vec!["ev_appraisal_value"]),
            event(104, "10:36:11 AM", "external_tool_call", "AUS integration", "DU submission 2 received", "Approve/Eligible returned; result pinned to loan-data-v18.", WorkStatus::Complete, vec![]),
            event(105, "10:39:48 AM", "evidence_conflict", "Income agent", "Restricted-stock history conflict", "Evidence supports 17 months; policy requires a longer eligible vesting history.", WorkStatus::NeedsReview, vec!["ev_bonus_history"]),
            event(106, "10:39:49 AM", "deterministic_effect", "Income calculator", "RSU income removed from qualifying income", "Monthly qualifying income changed from $31,250 to $27,083; DTI recalculated to 40.8%.", WorkStatus::Complete, vec!["ev_income_base", "ev_bonus_history"]),
            event(107, "10:39:50 AM", "invalidation", "Orchestrator", "Dependent findings marked stale", "DU submission 2 and decision candidate v18 cannot be used after the income change.", WorkStatus::NeedsReview, vec![]),
            event(108, "10:42:18 AM", "approval_gate", "Approval service", "Human underwriting review required", "Decision package v19 queued with separation-of-duties enforcement.", WorkStatus::NeedsReview, vec!["ev_income_base", "ev_bonus_history", "ev_appraisal_value"]),
        ],
        versions: VersionManifest {
            workflow: "mortgage-conventional-purchase@1.4.0".into(), policy: "retail-conforming-ca@2026.07.15".into(),
            product: "conv-30fxd-first-lien@42".into(), pricing: "price-2026.07.29-0915PT".into(),
            aus_adapter: "du-adapter@3.4.2".into(), model: "document-suite@2026.07-approved".into(),
            tool_build: "apta-engine@demo.4".into(), evidence_manifest_sha256_short: "a91d5b77…c048".into(),
        },
        quality_control: QualityControlSummary {
            prefunding_status: WorkStatus::Pending, postclose_status: WorkStatus::Pending,
            hmda_status: WorkStatus::Complete, ucd_status: WorkStatus::Pending,
            uldd_status: WorkStatus::Pending, saleability_status: WorkStatus::NeedsReview,
            defect_severity: "No confirmed defect · 2 open pre-funding findings".into(),
        },
        decision: DecisionPackage {
            disposition: Disposition::ApproveWithConditions,
            summary: "Candidate remains eligible subject to refreshed DU findings, collateral variance review, and human review of restricted-stock income treatment.".into(),
            actual_reasons: vec![
                DecisionFactor { code: "INC-RSU".into(), description: "Restricted-stock income was excluded because the documented vesting history does not satisfy approved policy.".into(), policy_rule_id: "INC-118@2026.07.15".into(), evidence: vec![income_evidence] },
                DecisionFactor { code: "COL-VAR".into(), description: "The appraised value increased LTV and introduced a collateral variance review.".into(), policy_rule_id: "COL-224@2026.07.15".into(), evidence: vec![appraisal_evidence] },
            ],
            proposed_conditions: vec!["Refreshed DU findings".into(), "Appraisal variance review".into(), "Hazard insurance binder".into()],
            signed: false, decision_version: 19,
        },
        synthetic_data: true,
    }
}

fn doc(
    id: &str,
    kind: &str,
    filename: &str,
    version: u16,
    pages: u16,
    status: WorkStatus,
    summary: &str,
) -> DocumentRecord {
    DocumentRecord {
        id: id.into(),
        kind: kind.into(),
        filename: filename.into(),
        version,
        pages,
        status,
        received_at: "Jul 29, 2026".into(),
        as_of: Some("Jul 15, 2026".into()),
        expires_at: None,
        sha256_short: format!("{}…{}", &id[..id.len().min(6)], version),
        extraction_summary: summary.into(),
    }
}

fn agent(
    id: &str,
    kind: AgentKind,
    status: WorkStatus,
    duration_ms: u64,
    summary: &str,
    evidence_count: u32,
    model: Option<&str>,
) -> AgentRun {
    AgentRun {
        id: id.into(),
        label: kind.label().into(),
        agent: kind,
        status,
        started_at: "10:34 AM".into(),
        duration_ms,
        safe_summary: summary.into(),
        evidence_count,
        policy_snapshot_id: "retail-conforming-ca@2026.07.15".into(),
        model_snapshot_id: model.map(str::to_string),
    }
}

#[allow(clippy::too_many_arguments)]
fn event(
    sequence: u64,
    occurred_at: &str,
    kind: &str,
    actor: &str,
    title: &str,
    detail: &str,
    status: WorkStatus,
    evidence: Vec<&str>,
) -> TimelineEvent {
    TimelineEvent {
        sequence,
        occurred_at: occurred_at.into(),
        kind: kind.into(),
        actor: actor.into(),
        title: title.into(),
        safe_detail: detail.into(),
        status,
        evidence_ids: evidence.into_iter().map(str::to_string).collect(),
        receipt_sha256_short: format!("rcpt-{sequence:04x}…7e"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{CaseRepository, MemoryCaseRepository, synthetic_cases};

    #[tokio::test]
    async fn seeded_repository_returns_synthetic_cases() {
        let repository = MemoryCaseRepository::seeded();
        let cases = repository.list().await.expect("list cases");
        assert_eq!(cases.len(), 6);
        assert!(cases.iter().all(|case| case.synthetic_data));
        assert!(
            cases
                .iter()
                .all(|case| case.borrower.ssn_masked.contains('•'))
        );
    }

    #[test]
    fn anchor_case_has_real_mortgage_controls() {
        let case = synthetic_cases().remove(0);
        assert!(case.aus.stale);
        assert!(!case.conditions.is_empty());
        assert!(!case.deadlines.is_empty());
        assert_eq!(case.decision.decision_version, 19);
        assert!(
            case.decision
                .actual_reasons
                .iter()
                .flat_map(|factor| &factor.evidence)
                .all(|reference| reference.validate().is_ok())
        );
    }

    #[test]
    fn seeded_cases_span_distinct_realistically_calibrated_markets() {
        let cases = synthetic_cases();
        let markets = cases
            .iter()
            .map(|case| case.property.market.as_str())
            .collect::<BTreeSet<_>>();

        assert_eq!(markets.len(), 6);
        assert!(
            cases
                .iter()
                .all(|case| case.property.living_area_sq_ft > 1_000)
        );
        assert!(
            cases
                .iter()
                .all(|case| case.property.market_median_sale_price_cents > 40_000_000)
        );
        assert!(
            cases
                .iter()
                .all(|case| case.summary.loan_number.starts_with("APT-"))
        );
    }
}
