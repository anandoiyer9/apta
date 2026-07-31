# Run the baseline and Weilliptic branches

## Fastest product demonstration

The `weilliptic` branch contains both lanes on its **Trust comparison** screen, so a single API and web process are enough for the presentation:

```bash
cd /Users/anandr/Documents/GitHub/rina-nirnaya
git switch weilliptic
cargo run -p rina-api
```

In a second terminal:

```bash
cd /Users/anandr/Documents/GitHub/rina-nirnaya/web
npm ci
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8080 npm run dev -- --port 3000
```

Open `http://localhost:3000`, choose **Trust comparison**, and select **Run both lanes**.

## Literal branch-against-branch comparison

Use detached Git worktrees so the branches never overwrite one another:

```bash
cd /Users/anandr/Documents/GitHub/rina-nirnaya
git fetch origin --tags
git worktree add --detach ../apta-main origin/main
git worktree add --detach ../apta-weilliptic origin/weilliptic
```

Run the baseline API and web app:

```bash
cd /Users/anandr/Documents/GitHub/apta-main
APP_BIND=127.0.0.1:8080 cargo run -p rina-api
```

```bash
cd /Users/anandr/Documents/GitHub/apta-main/web
npm ci
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8080 npm run dev -- --port 3000
```

Run the Weilliptic API and web app:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic
APP_BIND=127.0.0.1:8081 cargo run -p rina-api
```

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic/web
npm ci
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8081 npm run dev -- --port 3001
```

Compare `http://localhost:3000` for `main` with `http://localhost:3001` for `weilliptic`. Both APIs default to the same deterministic in-memory synthetic portfolio. This is preferable for a controlled comparison; do not point both processes at the same mutable PostgreSQL database.

To inspect only the source delta:

```bash
git diff --stat origin/main...origin/weilliptic
git log --oneline --left-right origin/main...origin/weilliptic
```

When finished:

```bash
git worktree remove ../apta-main
git worktree remove ../apta-weilliptic
```
