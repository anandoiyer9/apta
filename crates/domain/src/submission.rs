use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    AuthoritySnapshot, EvidenceRef, PrincipalRef, ReceiptRecord, ReceiptStatus, Sha256Commitment,
};

pub const APPLICATION_SUBMITTED_EVENT_TYPE: &str = "mortgage.application.submitted.v1";
pub const APPLICATION_SUBMITTED_ACTION: &str = "mortgage.application.submitted.v1";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionStage {
    Draft,
    ApplicationInProgress,
    Submitted,
}

impl SubmissionStage {
    pub fn can_submit(&self) -> bool {
        matches!(self, Self::Draft | Self::ApplicationInProgress)
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionSectionKind {
    Borrower,
    Property,
    LoanTerms,
    EmploymentIncome,
    Assets,
    Liabilities,
    Declarations,
    Documents,
    Consents,
}

impl SubmissionSectionKind {
    pub const REQUIRED: [Self; 9] = [
        Self::Borrower,
        Self::Property,
        Self::LoanTerms,
        Self::EmploymentIncome,
        Self::Assets,
        Self::Liabilities,
        Self::Declarations,
        Self::Documents,
        Self::Consents,
    ];

    pub fn code(&self) -> &'static str {
        match self {
            Self::Borrower => "borrower",
            Self::Property => "property",
            Self::LoanTerms => "loan_terms",
            Self::EmploymentIncome => "employment_income",
            Self::Assets => "assets",
            Self::Liabilities => "liabilities",
            Self::Declarations => "declarations",
            Self::Documents => "documents",
            Self::Consents => "consents",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionCompletionStatus {
    Complete,
    Incomplete,
    NotApplicable,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionSectionStatus {
    pub section: SubmissionSectionKind,
    pub status: SectionCompletionStatus,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionConsentKind {
    CreditPull,
    ElectronicDisclosures,
    IncomeVerification,
    EmploymentVerification,
    AssetVerification,
}

impl SubmissionConsentKind {
    pub const REQUIRED: [Self; 5] = [
        Self::CreditPull,
        Self::ElectronicDisclosures,
        Self::IncomeVerification,
        Self::EmploymentVerification,
        Self::AssetVerification,
    ];

    pub fn code(&self) -> &'static str {
        match self {
            Self::CreditPull => "credit_pull",
            Self::ElectronicDisclosures => "electronic_disclosures",
            Self::IncomeVerification => "income_verification",
            Self::EmploymentVerification => "employment_verification",
            Self::AssetVerification => "asset_verification",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionConsentStatus {
    Granted,
    Declined,
    Withdrawn,
    Expired,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionConsent {
    pub consent_id: String,
    pub consent_type: SubmissionConsentKind,
    pub status: SubmissionConsentStatus,
    pub disclosure_version: String,
    pub granted_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
}

impl SubmissionConsent {
    pub fn is_effective_at(&self, at: DateTime<Utc>) -> bool {
        self.status == SubmissionConsentStatus::Granted
            && self.granted_at.is_some_and(|granted| granted <= at)
            && self.expires_at.is_none_or(|expires| expires > at)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissiblePurposeStatus {
    Active,
    Revoked,
    Expired,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PermissiblePurposeRecord {
    pub permissible_purpose_id: String,
    pub purpose_code: String,
    pub status: PermissiblePurposeStatus,
    pub policy_version: String,
    pub granted_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

impl PermissiblePurposeRecord {
    pub fn is_effective_at(&self, at: DateTime<Utc>) -> bool {
        self.status == PermissiblePurposeStatus::Active
            && self.granted_at <= at
            && self.expires_at.is_none_or(|expires| expires > at)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionBorrower {
    pub applicant_id: String,
    pub display_name: String,
    pub ssn_masked: String,
    pub email_masked: String,
    pub current_address: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionProperty {
    pub property_id: String,
    pub address: String,
    pub county: String,
    pub property_type: String,
    pub occupancy_type: String,
    pub contract_price_cents: i64,
    pub currency: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionLoanTerms {
    pub loan_id: String,
    pub product_code: String,
    pub purpose: String,
    pub loan_amount_cents: i64,
    pub down_payment_cents: i64,
    pub term_months: u16,
    pub amortization_type: String,
    pub occupancy_type: String,
    pub currency: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionFinancialSummary {
    pub employment_records: u32,
    pub income_sources: u32,
    pub asset_accounts: u32,
    pub liability_records: u32,
    pub declarations_complete: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionDocument {
    pub document_id: String,
    pub document_type: String,
    pub version: u32,
    pub file_name: String,
    pub status: String,
    pub classification: String,
    pub sha256: String,
}

impl SubmissionDocument {
    pub fn evidence_ref(&self) -> EvidenceRef {
        EvidenceRef {
            id: format!("document:{}:v{}", self.document_id, self.version),
            sha256: self.sha256.clone(),
            source_kind: "submitted_document".into(),
            version: self.version,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionDraft {
    pub application_id: String,
    pub loan_number: String,
    pub stage: SubmissionStage,
    pub aggregate_version: u64,
    pub latest_submission_version: u32,
    pub borrower: SubmissionBorrower,
    pub property: SubmissionProperty,
    pub loan_terms: SubmissionLoanTerms,
    pub financial_summary: SubmissionFinancialSummary,
    pub sections: Vec<SubmissionSectionStatus>,
    pub consents: Vec<SubmissionConsent>,
    pub permissible_purpose: Option<PermissiblePurposeRecord>,
    pub documents: Vec<SubmissionDocument>,
    pub updated_at: DateTime<Utc>,
}

impl SubmissionDraft {
    pub fn validate_for_submission(
        &self,
        actor: &SubmissionActor,
        consent_attestation: bool,
        submitted_at: DateTime<Utc>,
    ) -> Result<(), SubmissionValidationError> {
        if !actor.can_submit || actor.principal.id != self.borrower.applicant_id {
            return Err(SubmissionValidationError::UnauthorizedPrincipal);
        }
        if !self.stage.can_submit() {
            return Err(SubmissionValidationError::InvalidState {
                current: self.stage.clone(),
            });
        }
        if !consent_attestation {
            return Err(SubmissionValidationError::AttestationRequired);
        }

        let missing_sections = SubmissionSectionKind::REQUIRED
            .iter()
            .filter(|required| {
                !self.sections.iter().any(|section| {
                    &section.section == *required
                        && matches!(
                            section.status,
                            SectionCompletionStatus::Complete
                                | SectionCompletionStatus::NotApplicable
                        )
                })
            })
            .cloned()
            .collect::<Vec<_>>();
        if !missing_sections.is_empty() {
            return Err(SubmissionValidationError::MissingSections(missing_sections));
        }

        let missing_consents = SubmissionConsentKind::REQUIRED
            .iter()
            .filter(|required| {
                !self.consents.iter().any(|consent| {
                    &consent.consent_type == *required && consent.is_effective_at(submitted_at)
                })
            })
            .cloned()
            .collect::<Vec<_>>();
        if !missing_consents.is_empty() {
            return Err(SubmissionValidationError::MissingConsents(missing_consents));
        }

        if !self
            .permissible_purpose
            .as_ref()
            .is_some_and(|purpose| purpose.is_effective_at(submitted_at))
        {
            return Err(SubmissionValidationError::MissingPermissiblePurpose);
        }

        let required_documents = ["urla", "purchase_contract", "paystub", "bank_statement"];
        let missing_documents = required_documents
            .into_iter()
            .filter(|required| {
                !self.documents.iter().any(|document| {
                    document.document_type == *required
                        && matches!(document.status.as_str(), "received" | "accepted")
                })
            })
            .map(str::to_string)
            .collect::<Vec<_>>();
        if !missing_documents.is_empty() {
            return Err(SubmissionValidationError::MissingDocuments(
                missing_documents,
            ));
        }

        for document in &self.documents {
            document.evidence_ref().validate().map_err(|_| {
                SubmissionValidationError::InvalidDocumentCommitment(document.document_id.clone())
            })?;
        }
        Ok(())
    }

    pub fn immutable_snapshot(
        &self,
        submission_id: String,
        submitted_at: DateTime<Utc>,
    ) -> SubmissionSnapshot {
        SubmissionSnapshot {
            snapshot_schema: "apta.mortgage-application-submission/v1".into(),
            submission_id,
            application_id: self.application_id.clone(),
            submission_version: self.latest_submission_version + 1,
            aggregate_version: self.aggregate_version + 1,
            borrower: self.borrower.clone(),
            property: self.property.clone(),
            loan_terms: self.loan_terms.clone(),
            financial_summary: self.financial_summary.clone(),
            sections: self.sections.clone(),
            consents: self.consents.clone(),
            permissible_purpose: self
                .permissible_purpose
                .clone()
                .expect("validated submission has permissible purpose"),
            documents: self.documents.clone(),
            submitted_at,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionActor {
    pub principal: PrincipalRef,
    pub roles: Vec<String>,
    pub assurance_level: String,
    pub can_view: bool,
    pub can_submit: bool,
    pub can_reconcile_receipt: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmitApplicationCommand {
    pub application_id: String,
    pub principal_id: String,
    pub expected_version: u64,
    pub idempotency_key: String,
    pub correlation_id: String,
    pub consent_attestation: bool,
    pub submitted_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SubmitCommandCommitment<'a> {
    pub action: &'static str,
    pub application_id: &'a str,
    pub principal_id: &'a str,
    pub expected_version: u64,
    pub consent_attestation: bool,
}

impl SubmitApplicationCommand {
    pub fn commitment_material(&self) -> SubmitCommandCommitment<'_> {
        SubmitCommandCommitment {
            action: APPLICATION_SUBMITTED_ACTION,
            application_id: &self.application_id,
            principal_id: &self.principal_id,
            expected_version: self.expected_version,
            consent_attestation: self.consent_attestation,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionSnapshot {
    pub snapshot_schema: String,
    pub submission_id: String,
    pub application_id: String,
    pub submission_version: u32,
    pub aggregate_version: u64,
    pub borrower: SubmissionBorrower,
    pub property: SubmissionProperty,
    pub loan_terms: SubmissionLoanTerms,
    pub financial_summary: SubmissionFinancialSummary,
    pub sections: Vec<SubmissionSectionStatus>,
    pub consents: Vec<SubmissionConsent>,
    pub permissible_purpose: PermissiblePurposeRecord,
    pub documents: Vec<SubmissionDocument>,
    pub submitted_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ApplicationSubmittedV1 {
    pub application_id: String,
    pub submission_id: String,
    pub submission_version: u32,
    pub aggregate_version: u64,
    pub evidence_manifest_id: String,
    pub evidence_commitment: Sha256Commitment,
    pub completed_sections: Vec<String>,
    pub committed_document_count: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DomainEventEnvelope<T> {
    pub event_id: String,
    pub event_type: String,
    pub occurred_at: DateTime<Utc>,
    pub recorded_at: DateTime<Utc>,
    pub tenant_id: String,
    pub product: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    pub aggregate_version: u64,
    pub correlation_id: String,
    pub causation_id: String,
    pub workflow_instance_id: String,
    pub principal: PrincipalRef,
    pub authority_snapshot_id: String,
    pub data_classification: String,
    pub payload: T,
    pub evidence_refs: Vec<EvidenceRef>,
    pub policy_refs: Vec<String>,
    pub model_refs: Vec<String>,
    pub receipt_status: ReceiptStatus,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PreparedApplicationSubmission {
    pub command: SubmitApplicationCommand,
    pub command_commitment: Sha256Commitment,
    pub authority: AuthoritySnapshot,
    pub snapshot: SubmissionSnapshot,
    pub snapshot_commitment: Sha256Commitment,
    pub evidence_manifest_id: String,
    pub evidence_refs: Vec<EvidenceRef>,
    pub evidence_commitment: Sha256Commitment,
    pub event: DomainEventEnvelope<ApplicationSubmittedV1>,
    pub event_commitment: Sha256Commitment,
    pub outbox_id: String,
    pub workflow_id: String,
    pub workflow_step_id: String,
    pub receipt: ReceiptRecord,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxStatus {
    Pending,
    Published,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionStatusView {
    pub submission_id: String,
    pub application_id: String,
    pub submission_version: u32,
    pub aggregate_version: u64,
    pub submitted_at: DateTime<Utc>,
    pub snapshot_commitment: Sha256Commitment,
    pub evidence_manifest_id: String,
    pub evidence_commitment: Sha256Commitment,
    pub event_id: String,
    pub event_type: String,
    pub outbox_status: OutboxStatus,
    pub receipt: ReceiptRecord,
    pub idempotent_replay: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubmissionWorkspaceView {
    pub actor: SubmissionActor,
    pub application: SubmissionDraft,
    pub latest_submission: Option<SubmissionStatusView>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SubmissionCommitOutcome {
    Committed { submission_id: String },
    Duplicate { submission_id: String },
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum SubmissionValidationError {
    #[error("the authenticated principal is not authorized to submit this application")]
    UnauthorizedPrincipal,
    #[error("application cannot be submitted from state {current:?}")]
    InvalidState { current: SubmissionStage },
    #[error("borrower submission attestation is required")]
    AttestationRequired,
    #[error("required application sections are incomplete: {0:?}")]
    MissingSections(Vec<SubmissionSectionKind>),
    #[error("required consents are absent, expired, or not granted: {0:?}")]
    MissingConsents(Vec<SubmissionConsentKind>),
    #[error("an active mortgage-credit permissible purpose is required")]
    MissingPermissiblePurpose,
    #[error("required documents are absent or not received: {0:?}")]
    MissingDocuments(Vec<String>),
    #[error("document {0} does not have a valid canonical commitment")]
    InvalidDocumentCommitment(String),
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone, Utc};

    use crate::{PrincipalRef, PrincipalType, Sha256Commitment};

    use super::{
        PermissiblePurposeRecord, PermissiblePurposeStatus, SectionCompletionStatus,
        SubmissionActor, SubmissionBorrower, SubmissionConsent, SubmissionConsentKind,
        SubmissionConsentStatus, SubmissionDocument, SubmissionDraft, SubmissionFinancialSummary,
        SubmissionLoanTerms, SubmissionProperty, SubmissionSectionKind, SubmissionSectionStatus,
        SubmissionStage, SubmissionValidationError,
    };

    fn valid_draft() -> (SubmissionDraft, SubmissionActor, chrono::DateTime<Utc>) {
        let now = Utc
            .with_ymd_and_hms(2026, 8, 9, 12, 0, 0)
            .single()
            .expect("fixed time");
        let applicant_id = "borrower_app_submit_001";
        let actor = SubmissionActor {
            principal: PrincipalRef::new(PrincipalType::Human, applicant_id)
                .expect("safe principal"),
            roles: vec!["borrower".into()],
            assurance_level: "local_synthetic_session".into(),
            can_view: true,
            can_submit: true,
            can_reconcile_receipt: false,
        };
        let sections = SubmissionSectionKind::REQUIRED
            .into_iter()
            .map(|section| SubmissionSectionStatus {
                section,
                status: SectionCompletionStatus::Complete,
                completed_at: Some(now - Duration::minutes(5)),
            })
            .collect();
        let consents = SubmissionConsentKind::REQUIRED
            .into_iter()
            .enumerate()
            .map(|(index, consent_type)| SubmissionConsent {
                consent_id: format!("consent:submit:{index}"),
                consent_type,
                status: SubmissionConsentStatus::Granted,
                disclosure_version: "consent-2026.2".into(),
                granted_at: Some(now - Duration::minutes(10)),
                expires_at: Some(now + Duration::days(90)),
            })
            .collect();
        let documents = ["urla", "purchase_contract", "paystub", "bank_statement"]
            .into_iter()
            .enumerate()
            .map(|(index, document_type)| SubmissionDocument {
                document_id: format!("document_submit_{index}"),
                document_type: document_type.into(),
                version: 1,
                file_name: format!("{document_type}.pdf"),
                status: "accepted".into(),
                classification: "restricted_pii".into(),
                sha256: Sha256Commitment::from_bytes(document_type.as_bytes())
                    .as_str()
                    .trim_start_matches("sha256:")
                    .into(),
            })
            .collect();
        let draft = SubmissionDraft {
            application_id: "app_submit_001".into(),
            loan_number: "APT-10502".into(),
            stage: SubmissionStage::ApplicationInProgress,
            aggregate_version: 1,
            latest_submission_version: 0,
            borrower: SubmissionBorrower {
                applicant_id: applicant_id.into(),
                display_name: "Maya Thompson".into(),
                ssn_masked: "•••-••-4107".into(),
                email_masked: "m••••@borrower.example".into(),
                current_address: "Oakland, CA".into(),
            },
            property: SubmissionProperty {
                property_id: "property_submit_001".into(),
                address: "4700 Redwood Crest Way, Oakland, CA 94611".into(),
                county: "Alameda County".into(),
                property_type: "single_family".into(),
                occupancy_type: "primary_residence".into(),
                contract_price_cents: 140_000_000,
                currency: "USD".into(),
            },
            loan_terms: SubmissionLoanTerms {
                loan_id: "loan_submit_001".into(),
                product_code: "CONF-HB-30FX".into(),
                purpose: "purchase".into(),
                loan_amount_cents: 105_000_000,
                down_payment_cents: 35_000_000,
                term_months: 360,
                amortization_type: "fixed".into(),
                occupancy_type: "primary_residence".into(),
                currency: "USD".into(),
            },
            financial_summary: SubmissionFinancialSummary {
                employment_records: 1,
                income_sources: 1,
                asset_accounts: 2,
                liability_records: 2,
                declarations_complete: true,
            },
            sections,
            consents,
            permissible_purpose: Some(PermissiblePurposeRecord {
                permissible_purpose_id: "purpose_submit_001".into(),
                purpose_code: "mortgage_credit_application".into(),
                status: PermissiblePurposeStatus::Active,
                policy_version: "fcra-purpose-2026.1".into(),
                granted_at: now - Duration::minutes(10),
                expires_at: Some(now + Duration::days(90)),
            }),
            documents,
            updated_at: now - Duration::minutes(2),
        };
        (draft, actor, now)
    }

    #[test]
    fn complete_application_is_valid_for_submission() {
        let (draft, actor, now) = valid_draft();
        draft
            .validate_for_submission(&actor, true, now)
            .expect("valid submission");
    }

    #[test]
    fn submission_requires_consent_and_permissible_purpose() {
        let (mut draft, actor, now) = valid_draft();
        draft.consents[0].status = SubmissionConsentStatus::Withdrawn;
        assert!(matches!(
            draft.validate_for_submission(&actor, true, now),
            Err(SubmissionValidationError::MissingConsents(_))
        ));

        let (mut draft, actor, now) = valid_draft();
        draft.permissible_purpose = None;
        assert_eq!(
            draft.validate_for_submission(&actor, true, now),
            Err(SubmissionValidationError::MissingPermissiblePurpose)
        );
    }

    #[test]
    fn submission_rejects_incomplete_state_and_unauthorized_actor() {
        let (mut draft, actor, now) = valid_draft();
        draft.sections[0].status = SectionCompletionStatus::Incomplete;
        assert!(matches!(
            draft.validate_for_submission(&actor, true, now),
            Err(SubmissionValidationError::MissingSections(_))
        ));

        let (draft, mut actor, now) = valid_draft();
        actor.can_submit = false;
        assert_eq!(
            draft.validate_for_submission(&actor, true, now),
            Err(SubmissionValidationError::UnauthorizedPrincipal)
        );

        let (mut draft, actor, now) = valid_draft();
        draft.stage = SubmissionStage::Submitted;
        assert!(matches!(
            draft.validate_for_submission(&actor, true, now),
            Err(SubmissionValidationError::InvalidState { .. })
        ));
    }
}
