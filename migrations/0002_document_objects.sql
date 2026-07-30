CREATE TABLE IF NOT EXISTS document_objects (
    application_id TEXT NOT NULL,
    document_id TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version > 0),
    file_name TEXT NOT NULL,
    content_type TEXT NOT NULL,
    classification TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    content BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (application_id, document_id, version),
    CONSTRAINT document_objects_application_fk
        FOREIGN KEY (application_id)
        REFERENCES application_snapshots (application_id)
        ON DELETE RESTRICT
);
