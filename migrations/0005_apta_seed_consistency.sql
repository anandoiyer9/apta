-- Align each decision with the same frozen evidence-manifest commitment used by
-- the workflow and agent-run records.
UPDATE apta_decisioning.underwriting_decisions d
SET evidence_manifest_sha256 = m.manifest_sha256
FROM apta_evidence.evidence_manifests m
WHERE m.application_id = d.application_id
  AND m.manifest_version = 1
  AND d.evidence_manifest_sha256 <> m.manifest_sha256;

-- Keep the normalized table timestamps useful in DBeaver sorting.
UPDATE apta_core.applications a
SET updated_at = greatest(
    a.stage_entered_at,
    coalesce((
        SELECT max(er.created_at)
        FROM apta_evidence.execution_records er
        WHERE er.application_id = a.application_id
    ), a.stage_entered_at)
);
