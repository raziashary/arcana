# Arcana

Arcana is a personal desktop workspace for software development with an AI team. You talk to an assistant in Chat; a fleet of workers (Supervisor, Backend, Frontend, Platform, MCP builder, Cleanup and QC) takes tasks from a local task board, builds in a sandbox, and has its work reviewed before it counts as done. Memory, a code graph of your repository and a log of everything that happened stay available to later turns.

It is a [Tauri v2](https://tauri.app) app: a React/TypeScript interface over a Rust host and one shared native engine. There is no sidecar process and no service to start.

![Graph City: the repository's code graph drawn as districts and buildings](docs/images/graph-city.jpg)

## Status

The target is a **Windows-only v1**. The coding path, the code graph, the desktop experience and the Windows installer are built and have been read in the real app; what is still open is listed in the [ship plan](docs/restructurization/SHIP_PLAN.md), which is the one live plan and records which checks were actually re-run. Work deferred until after v1 (including Linux and macOS support) is in the [hardening backlog](docs/restructurization/HARDENING_BACKLOG.md), and the reasons behind the choices are in [DECISIONS](docs/restructurization/DECISIONS.md).

Items only the owner can close: a first run with a real provider key, the clean-machine install test, and the code-signing certificate. v1 ships with updates turned off (see [Updates](#updates)).

## A tour

| | |
|---|---|
| ![Worker roster](docs/images/worker-roster.jpg) | **Arcana.** The worker roster, a live monitor of what each worker is doing, the task board, worker requests, epics and fleet chat. |
| ![IDE](docs/images/ide.jpg) | **IDE.** File tree, Monaco editor, symbol outline, Git panel, and a Run button that builds and runs the file's project in the sandbox with a time limit. |
| ![Recipes](docs/images/recipes.jpg) | **Recipes.** Each worker's schedule and instructions as a YAML recipe the scheduler runs on its own cron beat. |
| ![Dashboard](docs/images/dashboard.jpg) | **Dashboard.** Cost against a daily budget, tokens, worker health and efficiency. Empty states say what produces the numbers. |
| ![Logs](docs/images/logs.jpg) | **Logs.** Structured events, traces and metrics for every operation, filterable by run or task, exportable. |
| ![Settings](docs/images/settings.jpg) | **Settings.** The workspace folder, per-workspace consent before content leaves the machine, provider keys in the OS credential store, and update status. |
| ![Docs](docs/images/docs.jpg) | **Docs.** The in-app reference for every tab. |

Two tabs are not pictured: **Chat**, where a session with the assistant starts, and **Graph**, which has a graph view as well as the City shown above.

## How it fits together

```mermaid
flowchart LR
    UI["React tabs and Zustand stores<br/>src/"] -->|Tauri commands and events| Host["Tauri host<br/>src-tauri/"]
    Host --> Core["Engine, tools, recipes, task board,<br/>memory, graph, providers, SQLite<br/>arcana-core/"]
    CLI["arcanactl<br/>src-cli/"] --> Core
    Core --> Shared["Shared types and data access<br/>src-shared/"]
    Host --> Vault["OS credential store"]
    Core --> Providers["Google · Anthropic · OpenAI · Groq · Claude CLI"]
```

| Path | What it holds |
|---|---|
| `src/` | The interface: `tabs/` (one file per tab), `components/`, `stores/`, `data/` (the in-app Docs text and the model list), `styles/`. |
| `src-tauri/` | Tauri commands, app lifecycle, vault integration, the updater, and `ci_gate.rs`, the codified gate tests. |
| `arcana-core/` | The native engine: `agent/` (tool loop and tools), `provider/`, `recipes/`, `db/`, `memory/`, `graph/`, `platform/` (command resolution and the process sandbox), `egress_consent`, `observability/`. |
| `src-cli/` | `arcanactl`, the command-line front end on the same core. |
| `src-shared/` | Types and database access shared by the host and the CLI. |
| `e2e/` | The WebdriverIO smoke that drives the built binary ([e2e/README.md](e2e/README.md)). |
| `installers/`, `scripts/` | Packaging inputs and build scripts. |
| `docs/` | The plan and its reference material ([restructurization](docs/restructurization/README.md)), the original product description ([development](docs/development/)), and `images/`. |

### What it will and will not do

- **Commands run in a sandbox.** Builds, tests and lint from a worker or the IDE go through a process sandbox bound to the workspace (Windows today; the Linux implementation exists and is parked for v1). Dependencies are staged from a lockfile for Cargo and npm; builds then read them offline.
- **Nothing leaves the machine without consent.** Sending workspace content to a provider or the GitHub connector needs a per-workspace, per-destination grant in Settings, which can be revoked there.
- **Keys stay in the credential store.** Provider keys go in through Settings and are held by the OS credential manager. Keys travel in headers, never in URLs, and provider error bodies are not echoed into errors or logs.
- **A task is not done until a build says so.** The QC gate reads recorded build evidence for the claimed task.

## Local development

Install Rust, Node.js with npm, and the Tauri v2 prerequisites for your platform (on Windows: the C++ build tools, the Windows SDK and WebView2). From the repository root:

```powershell
npm ci
npm run typecheck
npm run lint
npm test
npm run build
cargo check --workspace --locked
npm run tauri dev
```

Stop the dev server when you are done and check that port 1420 is free. Python is not needed by the desktop runtime.

### Provider keys

Enter a key in **Settings → Providers**; the desktop app reads keys from its vault, not from `.env`. The ignored `.env` (template: [`.env.example`](.env.example)) is only for the explicitly enabled, potentially billable live-provider tests, which expect `GOOGLE_API_KEY`. No other environment value is needed for ordinary development.

### Checks

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace --all-targets --locked -- --test-threads=4
```

A full workspace test run takes about 40 minutes on a laptop; run it with no provider keys set. The frontend suite is Vitest (`npm test`). CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) runs Rust, frontend and CLI checks, then a build smoke on Windows and Linux and an end-to-end smoke on Linux. A recorded phase closure is not proof that a workflow passes today; the ship plan's status section says what was re-run.

### Building the installer

```powershell
$env:ARCANA_ALLOW_NO_UPDATER = '1'
npm run tauri build -- --bundles nsis
```

The NSIS installer lands in `target/release/bundle/nsis/`. It carries the application binary and its uninstaller and nothing else (a gate in `ci_gate.rs` keeps it that way).

### Updates

Arcana installs an update only if both a SHA-256 checksum and an Ed25519 signature verify against a key compiled into the binary. v1 has no update feed and no signing key yet, so its release build is made with `ARCANA_ALLOW_NO_UPDATER=1`, refuses every update, and says so in Settings. The key and release runbook are in [docs/updater-signing.md](docs/updater-signing.md).

## Where to read next

- [`docs/restructurization/SHIP_PLAN.md`](docs/restructurization/SHIP_PLAN.md): what v1 means, the working rules, the roadmap and the status.
- [`docs/restructurization/README.md`](docs/restructurization/README.md): the index of the plan, reference material and archive.
- [`AGENTS.md`](AGENTS.md): conventions for anyone, human or tool, working in this repository.
- [`e2e/README.md`](e2e/README.md): the end-to-end harness.
