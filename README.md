# Arcana

**A desktop workspace where you build software with an AI team.** Ask in plain words. Arcana does
small jobs itself, while you watch and approve each step. Bigger jobs go on a task board, where a
fleet of workers picks them up, builds them in a sandbox and has each change reviewed before it
counts as done. Everything runs on your machine, against your repository, with your keys or
your Claude subscription.

![Arcana in action: a chat edit, the fleet working the task board, and Graph City](docs/images/demo.gif)

It is a [Tauri v2](https://tauri.app) app: a React/TypeScript interface over a Rust host and one
shared native engine. Nothing else has to run: no sidecar process, no server, no Docker.

- [What Arcana is](#what-arcana-is)
- [How it works](#how-it-works)
- [Three ways to chat](#three-ways-to-chat)
- [Delegate mode and the Arcana panel](#delegate-mode-and-the-arcana-panel)
- [A tour of the tabs](#a-tour-of-the-tabs)
- [Graph City](#graph-city)
- [What keeps it safe](#what-keeps-it-safe)
- [Development](#development)
- [Status and where to read next](#status-and-where-to-read-next)

## What Arcana is

Most AI coding tools give you a single assistant in a single conversation. Arcana gives you two
ways to work, and you can use both at once:

- **Pair with the assistant.** In **Chat**, the assistant reads your code, edits files and runs
  builds and tests. Every change and every command waits for you to click **Allow**.
- **Run a team.** Switch the chat to **Delegate** and describe what you want. The assistant turns
  it into tasks with acceptance criteria and puts them on a board. Then a fleet takes over: a
  Supervisor hands out the work, specialist workers build it, and a QC reviewer checks each
  change before it is done. You can follow all of it live in the **Arcana** panel, or go and do
  something else.

The team shares one memory, one picture of your code (the code graph) and one log, so any agent
can find out what another one did and why.

## How it works

![How Arcana works: chat, the direct path, and the board-supervisor-workers-QC loop](docs/images/diagrams/how-it-works.svg)

1. **You ask in Chat.** The **PA** menu at the top of Chat sets the assistant's mode.
2. **Direct path.** In Fast Development or Review, the assistant does the work in the same turn.
   It reads files, proposes edits, and runs build, test or lint through the workspace sandbox.
   You approve each call that writes, runs or reaches the network. Read-only calls go through
   without a prompt.
3. **Delegate path.** In Delegate, the assistant cannot touch files at all. It calls
   `create_task`, and the task lands on the board with a priority and acceptance criteria.
4. **The fleet picks it up.** Each worker is a *recipe*: a YAML file with instructions, a model, a
   permission mode and a cron schedule. The Supervisor runs every minute. It assigns ready tasks
   and answers worker requests. The Backend, Frontend and MCP builder workers check in every
   minute, Cleanup every two and Platform every five. A worker claims its task, works on a fleet
   branch and runs the build in the sandbox.
5. **QC decides.** The QC dispatcher runs every 30 seconds and starts one reviewer per task in
   QC Review. The reviewer reads the task's diff and its recorded build, runs the project's tests
   and lint itself (it may not build, and it gets no shell), and checks every acceptance
   criterion. If they all hold, the task is done. If not, it goes back as rejected, with the
   reason attached.

Each model call counts against a daily spend cap before it is sent. The memory, the code graph and
the logs are there for every agent and every later session.

## Three ways to chat

![The three chat modes and the tools each one gets](docs/images/diagrams/chat-modes.svg)

| Mode | Use it for | What the assistant can do |
|---|---|---|
| **Fast Development** | "Add this function and run the tests." | Everything: files, sandboxed project commands, git, subagents, the task board, memory. Every non-read call asks first. |
| **Review** | "Look at this change and tell me what is wrong with it." | The same tools as Fast Development. The prompt tells it to read and critique first and change little. |
| **Delegate** | "Build the export feature." Anything bigger than one sitting. | Only `create_task`, the planner and the memory tools. It cannot read, edit, run or commit, so all the real work goes through the board. |

![Fast Development: the assistant edits src/lib.rs and runs cargo test in the sandbox, with an Allow prompt per call](docs/images/chat-fast-dev.jpg)

## Delegate mode and the Arcana panel

Delegate mode keeps you in the role of the person who decides *what* gets built, not the one
typing it. Describe a goal. The assistant splits it into tasks, writes acceptance criteria and
files them. Then the chat is free again: ask about something else, or switch tabs.

![Delegate mode: the assistant files tasks instead of editing](docs/images/chat-delegate.jpg)

The **Arcana** tab is where you watch the fleet:

![The Arcana panel: worker roster, metrics, live monitor and the task board](docs/images/arcana-panel.jpg)

- **Worker roster.** One row per worker: the task it holds (or idle, paused, error), its type, and
  how long it has been on that task. A badge shows its run state: **RUN** while it is running,
  then **OK** or **ERR** for how the last run ended, with the error on hover.
- **Metrics strip.** Cost today, tokens, tasks closed, failed builds and the QC pass rate.
- **Six live views**, in a tab strip:
  - **Live Monitor**: a live card per agent, showing the tool it is running right now.
  - **Worker Requests**: questions a stuck worker sent to the Supervisor; the ones it could not
    answer come to you.
  - **Worker Affinity**: success rate and average time per worker and task type.
  - **Epics**: large goals the Supervisor split into phases.
  - **QC ROI**: review cost against build cost per task, flagged when review costs more.
  - **Fleet Chat**: messages between the workers.
- **Task board.** Columns for Ready, In Progress, QC Review, Needs Info, Rejected and Done Today.
  Each card shows its priority, the worker that holds it, its acceptance criteria, its epic and
  phase, what blocks it, its budget, and QC's reason when it was rejected. On a small window,
  collapse the Live Monitor (▼) to bring the board into view.

![The task board after the run below: #7 in Needs Info, #8 in Done Today](docs/images/task-board.jpg)

### A task's life on the board

![The task lifecycle from ready to done, with the rejected loop and the side states](docs/images/diagrams/task-lifecycle.svg)

A task only moves forward when there is evidence. A worker cannot mark its own work done. QC can
pass it only when the task has a recorded build that matches it. A worker that hits a wall does
not stall in silence: it files a request, and the task waits in **Needs Info** until the
Supervisor or you answer.

### A real run

The demo video records one Delegate run on a small Rust project, `tally`. Every agent ran on
**Claude CLI** with Claude Haiku 5.5: the chat, the Supervisor, the workers and QC.

1. In Delegate, the assistant filed two tasks after two **Allow** clicks: #7 adds `--min N`, and
   #8 adds `--json`. Because both change argument parsing, it wrote into #7's criteria that #7
   must land before #8.
2. The Supervisor assigned both to the Backend worker. The worker built each one, ran
   `cargo build` in the sandbox and committed it to the `arcana/fleet` branch.
3. A QC reviewer ran `cargo test` on each task. It passed #8, so #8 is **Done**. It sent #7 back
   because #8 had landed first, which broke #7's own ordering criterion. The rework then ran out
   of turns, so #7 now waits in **Needs Info** for a person.

QC held the work to its criteria as written, even where the order turned out not to matter. A
criterion that no longer fits stops the task for a person to decide; it is not skipped.

## A tour of the tabs

| | |
|---|---|
| ![IDE](docs/images/ide.jpg) | **IDE.** File tree, Monaco editor, symbol outline and a Git panel. **Run** builds and runs the current file's project in the sandbox, with a time limit. |
| ![Recipes](docs/images/recipes.jpg) | **Recipes.** Every worker is a YAML recipe: instructions, model, permission mode, schedule. The recipe is read from disk at every run, so an edit to its instructions takes effect on the next one. |
| ![Dashboard](docs/images/dashboard.jpg) | **Dashboard.** Spend against the daily budget, tokens per model, worker health and efficiency. |
| ![Logs](docs/images/logs.jpg) | **Logs.** Structured events, traces and metrics for every operation. Filter by run or task, then export. |
| ![Settings](docs/images/settings.jpg) | **Settings.** The workspace folder, providers and keys, per-workspace consent before content leaves the machine, and update status. |
| ![Docs](docs/images/docs.jpg) | **Docs.** The in-app reference for every tab. |

**Providers.** Google, Anthropic, OpenAI and Groq use an API key, which Arcana checks with the
provider and then keeps in the OS credential store. **Claude CLI** needs no key: it runs
`claude -p` on the Claude Code CLI you are already signed in to, so the calls count against your
Claude subscription rather than API billing.

## Graph City

The **Graph** tab reads a repository into a code graph: files, symbols, imports and calls, built
locally by the language extractors. The graph view lets you search it and follow the edges.
**City** draws the same graph in 3D. Each district is a community: a cluster of code that mostly
talks to itself. Each building is a node of the graph. Its height comes from its length in lines
and how many things it calls, and its footprint from its weight in the graph. Here is Arcana's own
repository:

![Graph view of the Arcana repository](docs/images/graph-view.jpg)

![Graph City of the Arcana repository](docs/images/graph-city.jpg)

The graph is also a tool. The chat assistant can search it (`graph_search`, `graph_node` and
others) to find a symbol and what depends on it before changing it.

## What keeps it safe

![The five guards: sandbox, egress consent, OS vault, daily spend cap, signed updates](docs/images/diagrams/safety.svg)

- **Commands run in a sandbox.** Builds, tests and lint, whether from a worker or the IDE, go
  through a process sandbox bound to the workspace, with a time limit. Cargo and npm dependencies
  are staged from the lockfile first, and the build then reads them offline. (The sandbox is
  Windows-only for v1; a Linux version is parked.)
- **Nothing leaves the machine without consent.** Sending workspace content to a provider or a
  connector needs a grant for that workspace and that destination. You can revoke it in Settings.
- **Keys stay in the credential store.** Keys travel in headers, never in URLs. Provider error
  bodies are not copied into errors or logs.
- **Spend is capped.** Every model on offer has a verified price, and each call reserves its worst
  case against today's budget before it is sent.
- **A task is not done until a build says so.** See [a task's life](#a-tasks-life-on-the-board).

## Development

### Architecture

![Architecture: interface, Tauri host, arcanactl and the shared arcana-core engine](docs/images/diagrams/architecture.svg)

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

### Run it locally

Install Rust, Node.js with npm, and the Tauri v2 prerequisites for your platform (on Windows: the
C++ build tools, the Windows SDK and WebView2). From the repository root:

```powershell
npm ci
npm run tauri dev
```

Stop the dev server when you are done, and check that port 1420 is free. The desktop runtime does
not need Python.

### Provider keys

Enter keys in **Settings → Providers**. The app reads keys from its vault, not from `.env`. To use
your Claude subscription, install the [Claude Code CLI](https://docs.claude.com/en/docs/claude-code),
run `claude auth login` once, then pick **Claude CLI** in Settings. Arcana looks for the CLI in
`ARCANA_CLAUDE_CLI`, then on `PATH`, then in `~/.local/bin`.

The ignored `.env` (template: [`.env.example`](.env.example)) is used only by the live-provider
tests. Those tests can be billable, so they run only when you enable them explicitly; they expect
`GOOGLE_API_KEY`. Ordinary development needs no other environment value.

### Checks

```powershell
npm run typecheck
npm run lint
npm test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace --all-targets --locked -- --test-threads=4
```

A full workspace test run takes about 40 minutes on a laptop. Run it with no provider keys set.
CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) runs the Rust, frontend and CLI checks,
then a build smoke on Windows and Linux and an end-to-end smoke on Linux. A recorded phase closure
does not prove a workflow passes today; the ship plan's status section says what was re-run.

### Building the installer

```powershell
$env:ARCANA_ALLOW_NO_UPDATER = '1'
npm run tauri build -- --bundles nsis
```

The NSIS installer lands in `target/release/bundle/nsis/`. It holds the application binary and
its uninstaller and nothing else; a gate in `ci_gate.rs` keeps it that way.

### Updates

Arcana installs an update only if both a SHA-256 checksum and an Ed25519 signature verify against
a key compiled into the binary. v1 has no update feed and no signing key yet. Its release build is
therefore made with `ARCANA_ALLOW_NO_UPDATER=1`: it refuses every update, and Settings says so.
The key and the release runbook are in [docs/updater-signing.md](docs/updater-signing.md).

## Status and where to read next

The target is a **Windows-only v1**. The coding path, the code graph, the desktop experience and
the Windows installer are built and have been checked in the real app. What is still open is in
the [ship plan](docs/restructurization/SHIP_PLAN.md), the one live plan, which also records which
checks were actually re-run. Only the owner can close the last items: a first run with a real
provider key, the clean-machine install test, and the code-signing certificate.

- [`docs/restructurization/SHIP_PLAN.md`](docs/restructurization/SHIP_PLAN.md): what v1 means, the working rules, the roadmap and the status.
- [`docs/restructurization/HARDENING_BACKLOG.md`](docs/restructurization/HARDENING_BACKLOG.md): work deferred until after v1, including Linux and macOS.
- [`docs/restructurization/DECISIONS.md`](docs/restructurization/DECISIONS.md): why things are the way they are.
- [`AGENTS.md`](AGENTS.md): conventions for anyone, human or tool, working in this repository.
- [`e2e/README.md`](e2e/README.md): the end-to-end harness.
