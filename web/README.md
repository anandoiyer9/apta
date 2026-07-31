# Apta mortgage operations workbench

The workbench is the non-voice operating surface for the Rust mortgage control plane. It includes the pipeline, case workspace, workflow map, evidence lineage, approval center, compliance/delivery console, and redacted event wire.

The UI always identifies the included records as synthetic. When the Rust API is running at `NEXT_PUBLIC_RINA_API_BASE`, the header reports a live connection and controlled replay also invokes the backend. Without the API, the browser runs the same scripted presentation locally so the demo remains portable.

```bash
npm install
npm run dev
npm test
```

The local default is `http://127.0.0.1:8080`. Set `NEXT_PUBLIC_RINA_API_BASE` before building to use another API origin.
