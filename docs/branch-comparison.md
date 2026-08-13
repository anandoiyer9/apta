# Conventional versus Weilliptic comparison

The two demos should run from separate Git worktrees so each terminal has an independent
branch, build process, API port, and UI port. Do not switch one directory back and forth
while both servers are running.

## One-time worktree setup

From any directory outside the repository:

```bash
git -C /Users/anandr/Documents/GitHub/apta fetch origin --tags
git -C /Users/anandr/Documents/GitHub/apta worktree add /Users/anandr/Documents/GitHub/apta-main main
git -C /Users/anandr/Documents/GitHub/apta worktree add /Users/anandr/Documents/GitHub/apta-weilliptic weilliptic-v2
git -C /Users/anandr/Documents/GitHub/apta-main submodule update --init --recursive
git -C /Users/anandr/Documents/GitHub/apta-weilliptic submodule update --init --recursive
```

If either destination already exists, inspect it with `git worktree list` rather than
deleting it.

## Left side: conventional `main`

Terminal 1:

```bash
cd /Users/anandr/Documents/GitHub/apta-main
APP_BIND=127.0.0.1:8310 APP_CORS_ORIGINS=http://localhost:4310 cargo run -p apta-api
```

Terminal 2:

```bash
cd /Users/anandr/Documents/GitHub/apta-main/web
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8310 npm run dev -- --port 4310
```

Open `http://localhost:4310` on the left. This branch uses the explicitly labeled,
non-cryptographic `mock-local` receipt provider to demonstrate conventional application
custody and lifecycle semantics without claiming external finality.

## Right side: `weilliptic-v2`

Terminal 3:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic
./scripts/demo-weilliptic-live.sh
```

Terminal 4:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic/web
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8311 npm run dev -- --port 4311
```

Open `http://localhost:4311` on the right. Before presenting, run:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic
node scripts/preflight-weilliptic-live.mjs
```

Then restart Terminal 3 so the in-memory synthetic case returns to its initial state.

## Suggested live sequence

1. Put both browsers on **Under the hood** for the same synthetic case.
2. On the left, show readable inter-service payloads and correlation-based operational logs.
3. On the right, run **Issue workflow receipt** and open the returned receipt ID, wallet,
   block, batch, transaction index, request commitment, and result commitment.
4. Run **Protect live handoffs** and show the returned TCrypt tokens plus mask/unmask blocks.
5. Run **Open durable human gate** and show `Pending` at human underwriting authority plus
   the StepAgent and FlowRegistry blocks.
6. End with: “The mortgage workflow and human authority are the same. The difference
   between the left-hand side and the right-hand side is Weilliptic.”

Keep both demos framed as two valid architecture choices. The point is the additional
evidence and payload-protection layer, not that ordinary bank security controls are absent.
