# Post-ship hardening backlog

Work that was open in the old programme and is **not required for Arcana v1** (Windows-only; see
[`SHIP_PLAN.md`](SHIP_PLAN.md) §2). Nothing here is cancelled; it is ordered after the ship.
IDs and receipts point into [`archive/development/`](archive/development/).

## A. Platform parity (old `P9-16` / `TG9-06`, ADR-LOG-RESTRUCT-0391)

Linux and macOS must stay **fail-closed**: unsupported execution is refused until its gate is green.

- Linux and macOS installers and launch smoke (`P9-06`, `P9-07`), macOS notarisation (`P9-08`), Apple Developer ID (`P9-01`).
- Prove the P4 Fleet boundary on Linux/macOS: real build/test/lint/run intents, dependency staging,
  descendant read/write and network denial, timestamp corpus (`P9-16`).
- **Parked on the local branch `park/linux-macos-sandbox`** (commit `bc54874`, 2026-11-03, **not pushed**):
  `arcana-core/src/platform/process_sandbox/linux_smoke.rs` and `linux_smoke/` (about 4,400 lines, a
  `cfg(all(test, linux))` harness registered by 3 lines in `process_sandbox/mod.rs`), `native/macos-sandbox/`
  (macOS XPC helper, 126 lines of C) and `scripts/build-macos-sandbox.sh`. The branch is additive (9 files, no
  deletions) and unvalidated: it only compiles on Linux, rustfmt reports drift in `staging.rs`, and the macOS helper
  was never built. The Linux/macOS code already on `main` (`linux.rs`, the macOS paths in `mod.rs`) is unchanged.
- Not parked: `e2e/specs/workspace-consent.spec.ts` and the `e2e/wdio.conf.ts` edit are workspace-consent test
  tooling, still uncommitted in the working tree and not tied to Linux/macOS. Decide separately whether to commit them.

## B. Reliability and observability depth (old `P4_EXPANDED_GOAL.md`, `P4-50/51/53/54/56`)

Already built and kept: the Logs tab, telemetry labels and retention, startup retry count, dispatch lineage.
Still open:

- `P4-50` / `TG4-24`: full PA/fleet observability breadth (all four views, graph/MCP coverage, live-provider Fleet).
- `P4-51` / `TG4-25`: a versioned JSON error envelope for every built-in tool, through the production executor.
- `P4-53` / `TG4-27`: whole-app restart handoff and restore.
- `P4-54` / `TG4-28`: worker health with a production writer and reader, bounded temporary-worker creation,
  token usage end to end, two-worker interruption without duplicate effects.
- `P4-56` / `TG4-30`: independent attack testing of the non-command failure paths (retry loops, checkpoints and resume, supervisor reassignment, telemetry retention). The command and sandbox path was moved into `SHIP_PLAN.md` R1 on 2026-11-03.
- `P7-19` / `TG7-06`: automatic replay or reassignment after process loss.
- `P4-49` live-provider paid Fleet completion beyond the Calendar acceptance run.
- Telemetry-capture tests race (`src-tauri`, fixed 2026-11-06 with `test_support::capture_default`; `arcana-core` tests that use `with_default` have the same exposure and have not failed). With one dispatcher registered, `tracing-core` computes a callsite's interest from the registering thread's own default, so a thread with no subscriber can cache "never" for a shared callsite (`operation_timing`) and the capturing test reads nothing. It failed Linux CI twice (runs 41786764330 and 41839567401, the second on a docs-only commit) and not locally on Windows in 3 runs with 8 threads. The fix installs a process-wide `Registry` default so interest is the union. Not reproduced; the CI runs after this are the check.
- Desktop log flush on exit: `src-tauri/src/main.rs` holds `_log_guard`, but the Tauri event loop exits the process without dropping it, so the `LoggingGuards` drain (D-010) never runs there and the last events of a session can be lost. Flush from the `RunEvent::Exit` handler.
- npm staging, small edges from the R1 review: `copy_tree` has no size or depth bound, `already_staged` trusts the marker alone, `npm ci` stderr is read unbounded, and `sweep_stale_scratch` removes scratch older than one hour even if a very slow install still uses it.

## C. Codebase audit workstreams (2026-10-18)

[`archive/development/AUDIT_2026-10-18_CODEBASE_REFACTOR_PLAN.md`](archive/development/AUDIT_2026-10-18_CODEBASE_REFACTOR_PLAN.md):
wave 0 and about 1.5 of 9 workstreams are done (W8 hook consent, part of W4/W6). Not started: W1 guards for
hand-kept tables, W2 dead-code deletion, W3 duplicate collapse, W5 test-harness integrity, W7 frontend
cleanup; W9 one vetted command surface (mechanism chosen in ADR-0401; moved into `SHIP_PLAN.md` R1 on 2026-11-03). Take items from here
when they block a ship task, not as a programme.

Approved but not done: generate the telemetry label set instead of hand-maintaining it; port the graph store
onto the shared migration ladder with a backup guard (this overlaps `P5-03`); decide the fate of `guard_and_validate`.

## D. Earlier-phase proof debt

The archived register shows open gates in P0 (4 of 5), P2 (10 of 17), P3 (34 of 41) even though those phases
are recorded closed ([`archive/development/TESTING_GATES.md`](archive/development/TESTING_GATES.md)).
Re-derive which still matter from the code before opening any. Notable: `P0-21` e2e harness scaffold and `S0-01`.

## E. Items deferred from the v1 roadmap

Cuts Razi confirmed on 2026-11-03 (rows without `v1` in `SHIP_PLAN.md`): incremental graph updates (`P5-08..13`), dark mode,
UI drift gate, reconnect replay, command type checking, Graph City performance bench, frontend reachability gate,
interaction-grammar gate, production updater key and signed updates (`P9-03/04/11..14`).

## F. Withdrawn, not deferred

The AutoDesign programme (`PD0`–`PD6`, design-only parts of `P4-G` and `P6`) was withdrawn on 2026-09-23.
History: [`archive/development/HISTORICAL_DESIGN_PROGRAMME.md`](archive/development/HISTORICAL_DESIGN_PROGRAMME.md).

## G. Graph leftovers from R2 (2026-11-12, see D-013 and D-014)

- **Deleted (D-017, 2026-11-13):** `graph_tools.rs` (27 unregistered structs) and `graph_prompts.rs` (five prompts that told the model to call them by name), superseded by `graph_query_tools.rs`. The four ideas that did not ship are the next item.
- **Four tool ideas parked until their producers are fixed:** `detect_graph_changes` (runs `git` in the process directory, not the
  workspace), `get_graph_diff` (nothing writes snapshots), `get_graph_report` (reads a placeholder file), `get_flow_criticality`
  (call chains labelled as flows). `query.rs`, `flows.rs`, `changes.rs` and `analyze.rs` now compare the right edge-kind strings
  but still load the whole graph per call; rewrite on the per-node edge lookup before any tool depends on them again.
- **Cross-file calls are not extracted.** The extractor emits `CALLS` only between functions of one file (a regex scan; the
  other languages rely on the same approach and have not been checked for the blank-line defect fixed for Python and JS imports
  in D-014). Cross-file dependence is file-level `IMPORTS_FROM` only, so `graph_callers` and `graph_impact` on a function stop at
  the file edge. Fixing this means name resolution across imports, a real extractor change.
- **Extractor fidelity:** the Python extractor sets `line_end` equal to `line_start` (the regex finds only the first line), so
  `graph_file` and the node details show one-line spans for Python; the other languages have not been checked.
- **Name resolution cost:** `graph_*` tools resolve a simple name through the 200 best search hits; a very common name in a huge
  graph can miss an exact match that ranks lower. Add an exact-name lookup on `nodes(name)` if it shows up.
- **Test flake:** `graph::build::observability_tests::production_graph_build_emits_correlated_operation_outcomes` fails in about
  one parallel module run in three and passes alone. It is the thread-local `with_default` callsite-interest race already noted
  in section B for `src-tauri`; `arcana-core` needs the same process-wide default (`capture_default`).
- **No `TESTED_BY` producer.** `analyze.rs`, `changes.rs` and `cluster.rs` read `TESTED_BY` edges that no extractor writes, so impact
  analysis never lists tests. Add a producer (test-file naming or call from a `Test` node) before surfacing test links again.
- **Per-call connection churn in the tools:** every `GraphStore` method opens a connection, so `graph_impact` (up to ~200 nodes) and
  `graph_path` (up to 5000 visited) open one per visited node, and `get_edges_for_node` has no `LIMIT`. Not measured. Give the
  store a held read connection for traversals if it shows up.
- **Pre-ladder graphs get no backup:** `GraphStore::open` backs up only a database with `user_version` 1..head, so a database at
  version 0 that already holds data runs the whole ladder, including the v7 duplicate-edge delete, without one. Whether such
  files exist is unverified. Builder path, not a reader; found in review.
- **Graph block bidi/zero-width characters** are not stripped from repository names (structure is safe; display could mislead).
- **Dead duplicate hydration:** `src-tauri/src/commands/settings_commands.rs::hydrate_active_provider` has no caller (the live copy is `arcana-core/src/runtime.rs::hydrate_state`, which also restores the system prompt). Delete it so the two cannot drift; found while checking `P6-15..18`.
- **Typed turn outcome, the rest (D-025):** `agent:error` now carries `kind` (`failed` or `cancelled`), so a Stop no longer depends on matching prose. The budget, auth, rate-limit and provider-down classes that `explainTurnError` still matches by text could become kinds the same way. The dead `agentLiveStore` listener on `agent:error` (it read `agent_id` and `error_message`, which the event does not carry) was removed on 2026-11-18; the Live Monitor still shows no turn errors from the chat path, because the event has no agent id to attach them to. Feed it from `session_id` if the Monitor should show chat turns.
- **Undo for destructive actions (D-017):** confirmation is the only protection in v1. Wire the checkpoint commands as undo where `git/checkpoint.rs` can reverse the action, with a proof per action. The three two-click buttons (clear tasks, clear logs, delete worker) confirm but do not say what is lost; move them to `confirmDestructive`.
- **`P5-08..13`** (true incremental update) stays deferred; `update_graph` is a full re-index (D-013).
- **Backend left behind by D-021:** the plan system (`src-shared`/`arcana-core` `db/plans`, plan events) and the plugin system (`arcana-core/src/plugin`) have no UI and no Tauri
  command now. Either delete them or give them a UI after v1; until then they are compiled, unreachable from the app, and carry their tests.
- **Update channel is not persisted:** the Settings channel selector (stable, beta, nightly) is component state passed to each manual `check_for_update`; the automatic check does not use it and it resets on restart. Persist it, or drop the selector, when the updater is worked on (R4 ships stable only).
- **Where a key actually landed (D-024):** `vault_backend_info` and `list_vault_entries` report the backend by a read probe, while `VaultManager::store` can fall back to the encrypted file when only the write fails. Make `store` return the backend it used and show that.
- **App-wide dashboard refresh (D-024):** `dashboardStore` refreshes (five invokes) on every `agent:done`, `task:changed` worker tick and `worker:tick-end` for the whole session, where it used to do so only while Dashboard was open. Measure it with a busy fleet; debounce if it shows.
- **Contrast over `bg-code` tints (D-024):** accent, danger and success text fall to 4.1 to 4.4:1 if a hover or selection tint is ever drawn over the lavender `bg-code`; no such row exists today.
- **Unused WiX fragment (D-026):** `installers/wix/fragments/ArcanaExtensions.wxs` is referenced by nothing; the installer is NSIS. Delete it, and rename `installers/wix/` to `installers/windows/` when the scripts are next touched.
- **Real-app run findings (2026-11-18, left open):** the Windows keychain is per user, not per `USERPROFILE`, so a run with a scratch profile still sees the real Google key (first run showed "A Google key is stored"); isolate by test credentials, not by profile. The workspace path is shown with the `\\?\` verbatim prefix in the Graph toolbar and the community list shows full paths in older graphs; show a normalised path. A build reports 446 nodes and 532 edges extracted but the store holds 417 and 248 (duplicate identities collapsing, D-013); the build result should say what was stored.
- **Toolchain staging progress (P7), mostly done 2026-12-03:** staging logs `toolchain_staging_started` before the long step and, for cargo and npm, `toolchain_staging_progress` every 15 s (unit-tested with a paused clock). Still missing: the Python runtime stage is synchronous and logs only its start; no task-card or progress-bar surface; the ticks have not been watched arriving in the Logs tab during a real staging run.
- **Review leftovers (2026-11-20, D-028):** the Graph City declutter ranks districts only by area (same-named districts now carry their community id, D-029; the Update settings notice for an inert updater is also D-029, read in code and tests but not yet re-read in the rebuilt app); the worker id `qc-agent` is a stored name that shows on screen; telemetry-capture tests (`consent_database_operations_emit_private_result_aware_timings`, `analytics::db::token_usage_*`, `get_memory::observability_tests`) capture zero events, and the logging `the_drain_wait_delivers_a_backlog...` test loses events, **only under heavy overload**: 0 failures in 25 runs of `egress_consent observability --test-threads=16` alone, but 6 to 7 of 8 runs failed with three such loops at once (2026-12-03). The full workspace run at 4 threads passes. Tried and **not** a fix: rebuilding tracing's callsite interest cache inside `capture_json_events` (the zero-capture failures stayed, so it was reverted); the cause is open; the CI Linux failure of `production_multi_project_spawn_failure_cannot_be_hidden_by_passing_sibling` was a test that only knew Cargo's older build-directory layout (CI's Cargo 1.100 nests output as `build/<package>/<hash>/out`); the test now handles both, and the CI result for that fix is not yet seen. Lesson: CI installs the newest stable, local toolchains lag it, so a test that reads Cargo's on-disk layout can pass locally and stall on CI.
- **City district labels collide at overview zoom (2026-11-18):** with 70 districts over a 417-node graph the DOM labels overlap and read as noise until zoomed in. Hide or thin labels by district size and distance. Names themselves are now distinct (`graph::cluster` fix); a graph built before it keeps its old names until rebuilt, and the City shows the folder of any name that carries a path.
- **Tests that hold a fixed calendar date (found 2026-12-03):** the CLI analytics reader test seeded rows at `2026-09-01` and expected the 90-day retained export to include them; it started failing on 2026-12-01 (fixed, d165c9f: dates are now relative to the test's own clock). About ten other files under `arcana-core/src` and `src-shared` still hold `2026-0x-` literals in tests (`analytics/db.rs`, `db/runs.rs`, `db/tasks.rs`, `db/workers.rs`, `db/timestamps.rs`, `hooks/db.rs`, memory tools); none has been shown to fail, but any that sits next to a `date('now', ...)` window can age out the same way. Check them when the next full workspace run is read.
- **Claude CLI provider leftovers (D-032 review, 2026-12-07):** the CLI child is killed with `kill_on_drop`, which stops only the direct child; a Windows Job Object would also stop descendants (none seen: the CLI runs with no tools of its own). A first run with only the Claude CLI cannot finish, because first run asks for a stored key; let it accept a signed-in CLI (via `test_connection`) when the owner wants that. `complete()` settles the daily cap on reported usage, so a success result without a `usage` object would record zero (never seen; the CLI always reports it). The Groq key on this account failed every chat turn with a bare `413` (the request exceeds the key tier's tokens-per-minute limit); the app should say that, not just the status.
- **Found running the demo on `claude-cli` (2026-12-07, D-033):** (1) the interactive assistant runs as `AgentIdentity::supervisor()` by design (`agent_commands.rs`), so the Live Monitor's SUPERVISOR card and telemetry `agent_role` show the chat assistant's tool calls as the Supervisor's; telling the two apart needs a role of its own for the assistant, which touches tool and permission policy keyed on the role. (2) `procedural_memory_tests::cancellation_during_provider_body_drops_stream_and_keeps_conservative_reservations` failed once on its 250 ms cancellation-latency assertion during a 4-thread run of the engine, provider, budget and runner tests, then passed alone and in two reruns of the engine group: a timing assertion that a loaded machine can miss. (3) With Haiku 5.5 a Fast Development turn first tried `cargo test` through `bash` (refused output), then `project_command`, which passed; it also said the workspace "is not a git repo" when it is. Model behaviour to watch, not an adapter defect.
- **A budget resolution cannot lift a task past the worker defaults (found 2026-12-07, D-034):** when a worker claims a task, the engine applies `worker_cap.restricted_by(task_budget)` to the task's lifetime tokens and turns (`engine.rs`, claim_task budget activation). The Supervisor's `set_task_budget` with `resolve_exceeded=true` raises only the task cap, so a task held at the worker default (960K tokens or 20 turns) is denied again on its next claim, although `recipes/defaults.rs` tells the Supervisor to raise caps above recorded usage. Either let a resolved task cap replace the worker default, up to the budget ceiling, or tell the Supervisor to split or re-scope the task instead. Seen live: task #6 stopped at 596,737 tokens under the first 640K cut. Separately, `claude-cli` workers made one tool call per turn although the protocol allows several, which makes the 20-turn cap tight (the `--min` task used all 20).
- **Background permission prompts are never shown (found 2026-12-08, D-035):** `agentStore` drops any `agent:permission-request` whose `session_id` is not the open chat session, so a prompt from a recipe run or subagent waits `PERMISSION_TIMEOUT` (300 s) unseen and is refused. D-035 stops QC being offered `bash`; the Supervisor recipe can still hit it. Either show background prompts (with the requesting role and task) or refuse at once in unattended sessions. Also: `delete_task` fails with `FOREIGN KEY constraint failed` once a task has a worker request or message (`worker_requests`/`worker_messages` reference `tasks` with NO ACTION), so a task that was escalated cannot be deleted from the board.
- **QC review claim edges (review of D-036, 2026-12-08):** `under_review_by` is cleared only when the reviewer ends, so a live reviewer keeps its claim if the task leaves `qc_review` and comes back; clear it on every transition out of `qc_review`. A failed `upgrade_qc_claim` leaves the `qc-rev-task…` token and that reviewer is refused every test (fails closed); retry or release the claim. Reviews run in the shared workspace, so a reviewer's tests can include another task's uncommitted edits; review against a snapshot of the task's commit.
- **Found finishing the demo (2026-12-08):** (1) At the default window size (1200x729) the open Live Monitor pushes the Arcana panel's task board below the fold and nothing scrolls to it; collapsing the monitor (▼) shows it. Give the board a minimum height or make the panel scroll. (2) The chat session list shows "0 msgs" for sessions that have messages, and a "thinking…" row stays under a finished Delegate answer. (3) The system recipes `qc-dispatcher` and `fleet-smoke` name `gemini-3.8-flash`; on `claude-cli` the runner falls back to the active model with a warning, so every run was Haiku, but the Recipes tab shows the Gemini name. Derive a recipe's model from the active provider unless the owner pins one. (4) The QC rejection of #7 followed the criterion as written (it had to land before #8, which landed first); the Supervisor's ordering went unenforced because both tasks were ready at once. Either make "land before" a `blocked_by` dependency when the task is filed, or have QC ask the Supervisor before rejecting on order alone. (5) From the review of the QC toast fix: `qc:decision` is emitted only by the `update_task_status` tool, for `qc_review` to `done` or `rejected`. A review that ends `failed` or `build_failed` raises no toast (a product call: map them to "rejected" or leave them), and the Tauri status command and `arcanactl task complete` can move a task to `done` with no event.
