use std::{collections::BTreeMap, sync::Arc};

use async_trait::async_trait;
use rina_domain::{
    AgentKind, AgentRun, ApplicationDetail, ApplicationId, ApplicationSummary, ApprovalRequest,
    ApprovalRequirement, ApprovalStatus, AusFinding, BorrowerProfile, CalculatedMetric,
    ConditionRecord, ConditionStatus, ConditionTiming, DeadlineRecord, DeadlineStatus,
    DecisionFactor, DecisionPackage, Disposition, DocumentRecord, EvidenceItem, EvidenceRef,
    LoanRequest, PricingSnapshot, PropertyProfile, QualityControlSummary, RiskLevel, TimelineEvent,
    VersionManifest, WorkStatus, WorkflowStage,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use thiserror::Error;
use tokio::sync::RwLock;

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
}

pub type DynCaseRepository = Arc<dyn CaseRepository>;

pub struct MemoryCaseRepository {
    cases: RwLock<BTreeMap<String, ApplicationDetail>>,
}

impl MemoryCaseRepository {
    pub fn seeded() -> Self {
        let cases = synthetic_cases()
            .into_iter()
            .map(|case| (case.summary.id.0.clone(), case))
            .collect();
        Self {
            cases: RwLock::new(cases),
        }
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
}

pub struct PostgresCaseRepository {
    pool: PgPool,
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
}

pub fn synthetic_cases() -> Vec<ApplicationDetail> {
    let anchor = synthetic_anchor_case();
    let mut cases = vec![anchor.clone()];

    let variants = [
        (
            "app_demo_002",
            "RN-10431",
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
            "RN-10419",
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
            "RN-10436",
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
            "RN-10407",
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
            "RN-10439",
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
        case.synthetic_data = true;
        cases.push(case);
    }
    cases
}

fn synthetic_anchor_case() -> ApplicationDetail {
    let income_evidence = EvidenceRef {
        id: "ev_income_base".into(),
        sha256: "44f5d9c0e260b8a4c16bdbaed8ef8622".into(),
        source_kind: "paystub".into(),
    };
    let appraisal_evidence = EvidenceRef {
        id: "ev_appraisal_value".into(),
        sha256: "37edc6158e552fb8c77795f9e7370e9c".into(),
        source_kind: "appraisal".into(),
    };

    ApplicationDetail {
        summary: ApplicationSummary {
            id: ApplicationId("app_demo_001".into()),
            loan_number: "RN-10428".into(),
            borrower_display: "Meera Shah".into(),
            purpose: "Purchase".into(),
            product: "Conventional 30-year fixed".into(),
            amount_cents: 64_000_000,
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
            fico: 748,
            employment: "Salaried · 5 years 4 months".into(),
            occupancy: "Primary residence".into(),
            first_time_buyer: false,
        },
        loan: LoanRequest {
            purpose: "Purchase".into(),
            product: "Conventional conforming · 30-year fixed".into(),
            term_months: 360,
            lien_position: "First lien".into(),
            amount_cents: 64_000_000,
            purchase_price_cents: 80_000_000,
            down_payment_cents: 16_000_000,
            rate_basis_points: 638,
            rate_lock_status: "Locked".into(),
            rate_lock_expires: "Aug 12, 2026 · 5:00 PM PT".into(),
            channel: "Retail".into(),
            agency: "Fannie Mae · Desktop Underwriter".into(),
        },
        property: PropertyProfile {
            address_masked: "18•• Cedar Glen Ave · San Jose, CA 951••".into(),
            property_type: "Single-family detached".into(),
            units: 1,
            appraised_value_cents: 76_800_000,
            original_expected_value_cents: 80_000_000,
            flood_zone: "Zone X · flood insurance not required".into(),
            title_status: "Preliminary report received · exceptions under review".into(),
            insurance_status: "Binder requested".into(),
        },
        calculations: vec![
            CalculatedMetric {
                id: "calc_income".into(), label: "Qualifying income".into(),
                value: "$10,417 / month".into(), previous_value: Some("$11,667 / month".into()),
                status: WorkStatus::NeedsReview,
                rule: "Bonus excluded: less than 24-month documented history".into(),
                evidence_ids: vec!["ev_income_base".into(), "ev_bonus_history".into()],
            },
            CalculatedMetric {
                id: "calc_dti".into(), label: "Total DTI".into(), value: "42.7%".into(),
                previous_value: Some("38.1%".into()), status: WorkStatus::Complete,
                rule: "Monthly obligations ÷ verified qualifying income".into(),
                evidence_ids: vec!["ev_income_base".into(), "ev_credit_debts".into()],
            },
            CalculatedMetric {
                id: "calc_ltv".into(), label: "LTV".into(), value: "83.3%".into(),
                previous_value: Some("80.0%".into()), status: WorkStatus::NeedsReview,
                rule: "Loan amount ÷ lower of purchase price or appraised value".into(),
                evidence_ids: vec!["ev_appraisal_value".into()],
            },
            CalculatedMetric {
                id: "calc_reserves".into(), label: "Verified reserves".into(), value: "8.4 months".into(),
                previous_value: None, status: WorkStatus::Complete,
                rule: "Eligible liquid assets after cash to close".into(),
                evidence_ids: vec!["ev_assets".into()],
            },
        ],
        pricing: PricingSnapshot {
            product: "Conventional 30-year fixed".into(), interest_rate: "6.375%".into(),
            apr: "6.512%".into(), points: "0.250".into(), lock_status: "Locked · 14 days remaining".into(),
            lock_expiration: "Aug 12, 2026 · 5:00 PM PT".into(), extension_cost: "$312 / day".into(),
            price_version: "price-2026.07.29-0915PT".into(),
        },
        aus: AusFinding {
            system: "Desktop Underwriter".into(), casefile_id: "DU-SYN-4828".into(),
            recommendation: "Approve/Eligible · resubmission required".into(), submission: 2,
            submitted_at: "2026-07-29T10:36:11-07:00".into(), data_snapshot: "loan-data-v18".into(),
            messages: vec![
                "Obtain documentation supporting qualifying base income.".into(),
                "Verify funds required to close and reserves.".into(),
                "Mortgage insurance required above 80% LTV.".into(),
            ],
            stale: true,
        },
        documents: vec![
            doc("doc_1003", "URLA / Form 1003", "URLA_RN10428_v3.pdf", 3, 12, WorkStatus::Complete, "Application data reconciled to ULAD mapping."),
            doc("doc_le", "Loan Estimate", "LE_RN10428_v2.pdf", 2, 3, WorkStatus::Complete, "Delivered with electronic receipt; tolerance baseline v2."),
            doc("doc_paystub", "Pay stub", "Paystub_Jul15_SYNTHETIC.pdf", 1, 2, WorkStatus::NeedsReview, "Base earnings verified; bonus classified as variable income."),
            doc("doc_w2", "W-2", "W2_2025_SYNTHETIC.pdf", 1, 2, WorkStatus::Complete, "Employer and annual wages reconciled."),
            doc("doc_bank", "Asset statement", "Checking_Jun_SYNTHETIC.pdf", 1, 6, WorkStatus::Complete, "Funds to close verified; one large deposit sourced."),
            doc("doc_credit", "Tri-merge credit", "Credit_Synthetic_20260725.json", 1, 8, WorkStatus::Complete, "748 representative score; liabilities reconciled."),
            doc("doc_appraisal", "Uniform appraisal", "Appraisal_RN10428_SYNTHETIC.pdf", 1, 38, WorkStatus::NeedsReview, "$768,000 opinion of value; 4.0% below purchase price."),
            doc("doc_title", "Preliminary title", "Title_RN10428_SYNTHETIC.pdf", 1, 19, WorkStatus::Running, "Title exceptions being classified."),
        ],
        conditions: vec![
            ConditionRecord {
                id: "cond_income_01".into(), code: "INC-104".into(), title: "Variable income history".into(),
                description: "Document a 24-month history of bonus income or qualify using base salary only.".into(),
                timing: ConditionTiming::PriorToApproval, status: ConditionStatus::InReview,
                owner: "Income desk".into(), due_at: "Today · 12:30 PM".into(), source: "Bank overlay INC-104".into(),
                evidence_ids: vec!["ev_bonus_history".into()], resubmission_required: true,
                waiver_authority: "Senior underwriter".into(),
            },
            ConditionRecord {
                id: "cond_mi_01".into(), code: "COL-212".into(), title: "Mortgage insurance certificate".into(),
                description: "Obtain eligible MI coverage after the appraised value changed LTV to 83.3%.".into(),
                timing: ConditionTiming::PriorToDocuments, status: ConditionStatus::Requested,
                owner: "Processor".into(), due_at: "Aug 1 · 5:00 PM".into(), source: "Product eligibility rule COL-212".into(),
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
            agent("run_income", AgentKind::IncomeAndEmployment, WorkStatus::NeedsReview, 734, "Base income verified; bonus history conflicts with eligibility policy.", 8, Some("income-extract-2026-06-approved")),
            agent("run_assets", AgentKind::AssetsAndLiabilities, WorkStatus::Complete, 601, "Funds to close and 8.4 months reserves verified.", 11, Some("asset-reconcile-2026-04-approved")),
            agent("run_credit", AgentKind::Credit, WorkStatus::Complete, 529, "Credit response normalized; liabilities reconciled to application.", 14, None),
            agent("run_collateral", AgentKind::Collateral, WorkStatus::NeedsReview, 922, "Appraised value changed LTV and mortgage-insurance requirement.", 9, Some("appraisal-review-2026-05-approved")),
            agent("run_product", AgentKind::ProductEligibility, WorkStatus::Complete, 96, "Conforming fixed-rate product remains eligible subject to MI.", 6, None),
            agent("run_aus", AgentKind::AusIntegration, WorkStatus::NeedsReview, 1288, "DU Approve/Eligible is stale after material income and collateral changes.", 12, None),
            agent("run_compliance", AgentKind::Compliance, WorkStatus::Complete, 84, "Required disclosures are timely; valuation copy remains open.", 5, None),
        ],
        evidence: vec![
            EvidenceItem { id: "ev_income_base".into(), label: "Monthly base salary".into(), source: "Paystub_Jul15_SYNTHETIC.pdf · v1".into(), location: "Page 1 · Earnings table · Base pay".into(), observed_value: "$5,208.50 semi-monthly".into(), normalized_value: "$10,417.00 monthly".into(), confidence_basis_points: 9960, status: WorkStatus::Complete, used_by: vec!["Qualifying income".into(), "DTI".into(), "DU submission 3".into()], lineage: vec!["Document SHA 44f5…8622".into(), "Typed extraction field pay.current.base".into(), "Semi-monthly × 2 calculator".into(), "Income policy INC-101".into()] },
            EvidenceItem { id: "ev_bonus_history".into(), label: "Bonus income history".into(), source: "W-2 2025 + VOE response".into(), location: "VOE · Variable compensation section".into(), observed_value: "11 months documented".into(), normalized_value: "$0 eligible monthly bonus".into(), confidence_basis_points: 9820, status: WorkStatus::NeedsReview, used_by: vec!["Qualifying income".into(), "Condition INC-104".into()], lineage: vec!["W-2 extraction".into(), "VOE provider response v2".into(), "History reconciliation".into(), "Bank overlay INC-104".into()] },
            EvidenceItem { id: "ev_appraisal_value".into(), label: "Opinion of market value".into(), source: "Appraisal_RN10428_SYNTHETIC.pdf · v1".into(), location: "Page 2 · Reconciliation · Final value".into(), observed_value: "$768,000".into(), normalized_value: "$768,000".into(), confidence_basis_points: 9990, status: WorkStatus::NeedsReview, used_by: vec!["LTV".into(), "MI requirement".into(), "Pricing review".into()], lineage: vec!["Appraisal SHA 37ed…0e9c".into(), "UAD field mapping".into(), "Collateral consistency checks".into(), "LTV calculator v1.8.2".into()] },
            EvidenceItem { id: "ev_credit_debts".into(), label: "Monthly liabilities".into(), source: "Tri-merge credit response".into(), location: "Tradeline liability summary".into(), observed_value: "$4,446 / month".into(), normalized_value: "$4,446 / month".into(), confidence_basis_points: 10000, status: WorkStatus::Complete, used_by: vec!["DTI".into(), "DU submission 3".into()], lineage: vec!["Vendor response hash".into(), "Liability deduplication".into(), "Application reconciliation".into()] },
            EvidenceItem { id: "ev_assets".into(), label: "Eligible liquid assets".into(), source: "Checking_Jun_SYNTHETIC.pdf · v1".into(), location: "Pages 1–6 · ending balance and deposits".into(), observed_value: "$231,884".into(), normalized_value: "$223,106 eligible".into(), confidence_basis_points: 9910, status: WorkStatus::Complete, used_by: vec!["Cash to close".into(), "Reserves".into()], lineage: vec!["Statement extraction".into(), "Large deposit review".into(), "Cash-to-close subtraction".into()] },
        ],
        approvals: vec![ApprovalRequest {
            id: "approval_uw_10428_v19".into(), title: "Material-change underwriting review".into(),
            requested_role: ApprovalRequirement::Underwriter, status: ApprovalStatus::Pending,
            reason: "Qualifying bonus income was removed and the appraisal reduced collateral value. Review the recalculated DTI/LTV, MI condition, and refreshed AUS submission.".into(),
            created_at: "2026-07-29T10:42:18-07:00".into(), assigned_to: "Robert Ellis · Underwriter".into(),
            originator_actor_id: "processor_104".into(), decision_version: 19,
            unresolved_warnings: vec!["DU submission 2 is stale; submit loan-data-v19 before approval.".into(), "Mortgage insurance certificate remains outstanding.".into()],
            reviewer: None, reviewer_comment: None, decided_at: None,
        }],
        timeline: vec![
            event(101, "10:35:02 AM", "material_change", "Collateral agent", "Appraisal changed collateral value", "$768,000 value replaced the expected $800,000 value; dependent calculations marked stale.", WorkStatus::NeedsReview, vec!["ev_appraisal_value"]),
            event(102, "10:35:03 AM", "deterministic_effect", "LTV calculator", "LTV recalculated", "LTV changed from 80.0% to 83.3%; mortgage-insurance rule activated.", WorkStatus::Complete, vec!["ev_appraisal_value"]),
            event(103, "10:35:04 AM", "condition_created", "Policy engine", "Condition COL-212 created", "Mortgage insurance certificate required prior to documents.", WorkStatus::Complete, vec!["ev_appraisal_value"]),
            event(104, "10:36:11 AM", "external_tool_call", "AUS integration", "DU submission 2 received", "Approve/Eligible returned; result pinned to loan-data-v18.", WorkStatus::Complete, vec![]),
            event(105, "10:39:48 AM", "evidence_conflict", "Income agent", "Variable income history conflict", "VOE supports 11 months; policy requires a longer documented history for this income type.", WorkStatus::NeedsReview, vec!["ev_bonus_history"]),
            event(106, "10:39:49 AM", "deterministic_effect", "Income calculator", "Bonus removed from qualifying income", "Monthly qualifying income changed from $11,667 to $10,417; DTI recalculated to 42.7%.", WorkStatus::Complete, vec!["ev_income_base", "ev_bonus_history"]),
            event(107, "10:39:50 AM", "invalidation", "Orchestrator", "Dependent findings marked stale", "DU submission 2 and decision candidate v18 cannot be used after the income change.", WorkStatus::NeedsReview, vec![]),
            event(108, "10:42:18 AM", "approval_gate", "Approval service", "Human underwriting review required", "Decision package v19 queued with separation-of-duties enforcement.", WorkStatus::NeedsReview, vec!["ev_income_base", "ev_bonus_history", "ev_appraisal_value"]),
        ],
        versions: VersionManifest {
            workflow: "mortgage-conventional-purchase@1.4.0".into(), policy: "retail-conforming-ca@2026.07.15".into(),
            product: "conv-30fxd-first-lien@42".into(), pricing: "price-2026.07.29-0915PT".into(),
            aus_adapter: "du-adapter@3.4.2".into(), model: "document-suite@2026.07-approved".into(),
            tool_build: "rina-engine@04d1860+demo.3".into(), evidence_manifest_sha256_short: "a91d5b77…c048".into(),
        },
        quality_control: QualityControlSummary {
            prefunding_status: WorkStatus::Pending, postclose_status: WorkStatus::Pending,
            hmda_status: WorkStatus::Complete, ucd_status: WorkStatus::Pending,
            uldd_status: WorkStatus::Pending, saleability_status: WorkStatus::NeedsReview,
            defect_severity: "No confirmed defect · 2 open pre-funding findings".into(),
        },
        decision: DecisionPackage {
            disposition: Disposition::ApproveWithConditions,
            summary: "Candidate remains eligible subject to refreshed DU findings, mortgage insurance, and human review of variable-income treatment.".into(),
            actual_reasons: vec![
                DecisionFactor { code: "INC-HISTORY".into(), description: "Variable income was excluded because the documented history does not satisfy the approved income policy.".into(), policy_rule_id: "INC-104@2026.07.15".into(), evidence: vec![income_evidence] },
                DecisionFactor { code: "LTV-CHANGE".into(), description: "The appraised value increased LTV and introduced a mortgage-insurance requirement.".into(), policy_rule_id: "COL-212@2026.07.15".into(), evidence: vec![appraisal_evidence] },
            ],
            proposed_conditions: vec!["Refreshed DU findings".into(), "Mortgage insurance certificate".into(), "Hazard insurance binder".into()],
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
    }
}
