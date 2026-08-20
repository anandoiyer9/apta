# Apta mortgage operations workbench

The workbench is the non-voice operating surface for the Rust mortgage control plane. Its default experience is database-backed: an 80-file pipeline, loan decision file, visual agent communication map, human sign-off center, and fair-lending investigation workspace. Application submission, controlled underwriting, evidence graph, and the technical event wire remain available as focused control slices.

Every portfolio row, document preview, bureau report, appraisal comparable, policy retrieval, agent step, communication, recommendation, human task, and compliance record is loaded from the Rust API and PostgreSQL. The browser does not fabricate an operational workflow when the API is unavailable. The prior fixture-based views are retained only as an explicit rollback aid behind `NEXT_PUBLIC_APTA_LEGACY_UI=1`.

```bash
npm install
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8080 npm run dev -- --hostname 127.0.0.1
npm test
```

The local default is `http://127.0.0.1:8080`. Set `NEXT_PUBLIC_APTA_API_BASE` before building to use another API origin.
