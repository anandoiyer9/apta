-- Enforce the submission evidence freeze at the database boundary. The
-- application builds a manifest and its items inside one transaction, then
-- changes frozen from false to true before the application version is stored.

CREATE OR REPLACE FUNCTION apta_evidence.reject_frozen_manifest_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.frozen THEN
        RAISE EXCEPTION 'frozen evidence manifest cannot be updated or deleted: %', OLD.manifest_id
            USING ERRCODE = '55000';
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END;
$$;

CREATE TRIGGER trg_evidence_manifest_frozen
    BEFORE UPDATE OR DELETE ON apta_evidence.evidence_manifests
    FOR EACH ROW EXECUTE FUNCTION apta_evidence.reject_frozen_manifest_mutation();

CREATE OR REPLACE FUNCTION apta_evidence.reject_frozen_evidence_item_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    target_manifest_id TEXT;
    manifest_is_frozen BOOLEAN;
BEGIN
    target_manifest_id := CASE WHEN TG_OP = 'DELETE' THEN OLD.manifest_id ELSE NEW.manifest_id END;
    SELECT frozen INTO manifest_is_frozen
    FROM apta_evidence.evidence_manifests
    WHERE manifest_id = target_manifest_id;

    IF manifest_is_frozen THEN
        RAISE EXCEPTION 'evidence item belongs to frozen manifest: %', target_manifest_id
            USING ERRCODE = '55000';
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END;
$$;

CREATE TRIGGER trg_evidence_item_frozen
    BEFORE INSERT OR UPDATE OR DELETE ON apta_evidence.evidence_items
    FOR EACH ROW EXECUTE FUNCTION apta_evidence.reject_frozen_evidence_item_mutation();

COMMENT ON COLUMN apta_evidence.evidence_manifests.frozen IS
    'When true, PostgreSQL rejects manifest and evidence-item mutation or deletion.';
