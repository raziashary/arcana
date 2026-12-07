# Decisions

New decision log, started 2026-11-03. Add an entry only when there was a real choice between alternatives.
Keep each one short: what was decided, by whom, why, and what it changes.

The 412 earlier entries (`ADR-LOG-RESTRUCT-0001`..`0412`, `ADR-0043`, `ADR-0044`, …) are in
[`archive/development/ADR_LOG.md`](archive/development/ADR_LOG.md). They remain valid history and code
comments may cite them; this file does not renumber or supersede them except where stated below.

## D-001 · Ship Arcana v1 as a Windows-only installer — 2026-11-03, Razi

Linux and macOS parity moves to the post-ship backlog. Unsupported execution stays fail-closed.
**Why:** the programme had spent weeks on sandbox parity and proof while P5, P6, P7 and P9 (the parts
a user sees) had not started. **Supersedes:** the cross-platform clause of the old `P9` goal and `P9-16`
as a v1 requirement; `ADR-LOG-RESTRUCT-0391` still holds for what it defers.

## D-002 · Close P4 on the middle path — 2026-11-03, Razi

Windows sandbox containment (`P4-18`, `P4-61`) is finished before P4 closes; observability depth,
continuity and worker-health depth move to the backlog. **Why:** containment is a safety boundary;
the rest is hardening. **Changes:** `P4_EXPANDED_GOAL.md` is no longer a ship requirement.

## D-003 · Slim the process — 2026-11-03, Razi

The master plan's `§0` rules are replaced by the nine rules in [`SHIP_PLAN.md`](SHIP_PLAN.md) §3.
Suspended: two audit subagents after every phase, adversarial verification before every phase,
per-phase learnings and public-brief refreshes, and an ADR plus receipt for every unit.
**Why:** about 62% of recent commits were tests or docs, and the plan itself had become the largest
artifact in the repo (about 2.5 MB of planning documents).

## D-004 · Archive the old planning tree — 2026-11-03, Razi

`docs/restructurization/development/`, `vision/`, `public-facing/` and the early `_verify` audits moved
to `archive/` with `git mv`; nothing deleted. `ui-anchor.md`, `memory-anchor.md`, the engineering learnings
and the project map moved to `reference/`. Two files that tests read were repointed: the gate register
(`archive/development/TESTING_GATES.md`, read by a `ci_gate.rs` test) and the P4-58 query inventory
(now `arcana-core/tests/fixtures/p4-58-query-inventory.md`).

## D-005 · Cuts confirmed, Linux/macOS work parked, Windows-first reaffirmed — 2026-11-03, Razi

Razi confirmed the proposed cuts in `SHIP_PLAN.md` (deferred: incremental graph updates `P5-08..13`, dark mode,
UI drift gate, reconnect replay, command type checking, performance bench, frontend reachability gate,
interaction-grammar gate, the production updater; kept: the daily spend ceiling `P2-21`). `P9-02`
(Windows code signing) is still an open ruling. The Linux smoke harness and macOS helper are committed on the
local branch `park/linux-macos-sandbox` (`bc54874`, unpushed). **Why Windows-only:** Razi's whole company runs
Windows, so the Windows harness is the product; nothing on `main` was removed to park the other platforms.

## D-006 · Terminal-control work stays in v1 scope — 2026-11-03, Razi (clarification) / Claude (edit, to confirm)

Razi clarified that most of the P4 effort was about not letting an agent run loose in the terminal. Code check:
none of it was lost (no code file deleted since `8356aea`; only a test path and e2e files changed). The plan was
however thin on the unfinished half: W9 (capability-scoped consent for the freeform shell, ADR-LOG-RESTRUCT-0401)
and attack testing of the command path sat in the backlog. They are added to `SHIP_PLAN.md` R1 as v1 items,
pending Razi's confirmation. This refines D-002 (the middle path), which named only `P4-18` and `P4-61`.

## D-007 · R0 done except one unreproduced flake: stale gates fixed, not weakened — 2026-11-03, Claude (to confirm)

The four red `ci_gate` tests were stale static scans. `tg_p1_05`, `tg_p3_03` and `tg_p3_14` read test code as
shipped code because they cut files at the first `#[cfg(test)]`; they now share `production_source`, which skips
modules declared under a `test` cfg and blanks each `#[cfg(test)]`/`#[cfg(all(test, …))]` item (brace-matched) instead
of cutting the file, so shipped code after a test-only helper, field or variant is now scanned too (25 of 351 files have such an item). No file is
excluded by name; self-tests run in both directions. The `e2e_probe` gate required DNS resolution and a runner that were removed on
purpose (commit `ef7c0eb`); it now pins the denial contract and re-activates the original rules if a runner
returns. **Retraction:** the earlier working note that these might be containment holes was wrong; none of the
four hid a hole. **Open:** one `fleet_offline` flake (a missing completion event in the log export) is
unreproduced in 40 runs and no production change was made for it; the test is not run by CI. Dependency installs
under the sandbox remain refused (`SHIP_PLAN.md` R1, ruling needed).


## D-008 · Dependency installs are staged from the lockfile — 2026-11-03, Razi

Razi ruled "Stage from lockfile" on the question raised in `SHIP_PLAN.md` R1: `project_command` refuses every
install except pinned Ruff, so a fresh project cannot build. The host will stage dependencies from the project's
lockfile, outside the sandbox and with the network open only for that step, then the build runs inside the
sandbox with the network denied. Design, the consent model and the first proof (a fresh npm and a fresh Cargo
project build under the sandbox) are the next R1 work; the refusal test stays until staging replaces it.

Razi confirmed (2026-11-03) that staged dependencies live in a **host-owned cache outside the workspace**, which the sandbox
reads through a read-only grant (a sandbox contract change). An independent audit of the first design (Haiku 5.5 High) found that a
cache inside the workspace would let the sandboxed build plant a config file that the next host staging run reads. Still open:
whether the approval shows and binds the package list and lockfile digest, and which toolchain comes first.

Razi also ruled the approval **binds to the lockfile digest** and that **Cargo comes first, then npm**. Cargo is built
(`arcana-core/src/agent/builtin_tools/dependency_staging.rs`). A first `project_command install cargo` call reads the project
and returns the plan and a digest; the second call pins that digest (`plan_sha256`), shows the package list in the approval
(new `Tool::approval_details` hook) and is refused if anything it covers changed. The digest covers the `Cargo.lock` cargo
actually uses (the enclosing workspace's, not the nearest) and every `Cargo.toml` reachable through workspace members and path
dependencies. Staging refuses: non-crates.io sources or missing checksums; a `.cargo/config*` or `rust-toolchain*` file on the
path; links and junctions (including `..` after one); paths outside the workspace; a project excluded from, or not listed in,
its workspace; workspace patterns it cannot expand; and odd package names. The host `cargo fetch --locked` runs with a rebuilt
environment into a scratch directory that is renamed to `~/.arcana/dependency-cache/cargo/<digest>/` only after the files are
re-checked; sandboxed builds get `.../home` read-only with `CARGO_NET_OFFLINE=true`, and the sandbox accepts a read-only grant
only at exactly that shape. Proof: an ignored live test (`staged_cargo_dependencies_build_offline_inside_the_sandbox`) shows a
fresh project with a crates.io dependency fails to build in the sandbox until staged and then builds offline, and a hostile
`build.rs` cannot write into the cache. Two independent security reviews (Haiku 5.5 High) found a lockfile-binding bypass and
unbound manifests; both are fixed. **Accepted residuals:** a file swapped and restored during one fetch is not caught (the
second digest check only sees the end state; it needs a concurrent writer, and tool writes are serialised); the approval shows a
`Cargo.toml` count, not their paths; only `cargo` itself is killed on timeout; build evidence does not fingerprint the cache.

**npm (2026-11-04)** is built (`arcana-core/src/agent/builtin_tools/npm_staging.rs`), same two-call shape (`project_command
install npm`, then the call pinned to `plan_sha256`). It differs from Cargo in one way that matters: a build finds packages by
walking up to a `node_modules`, so a read-only grant to a cache elsewhere cannot serve them. The host therefore runs
`npm ci --ignore-scripts` in a scratch project written from the approved `package.json` and lockfile bytes, publishes the result
as `~/.arcana/dependency-cache/npm/<digest>/`, and **copies** it into `<project>/node_modules`. The cache is never granted to the
sandbox. Every stage re-copies (the build can edit `node_modules`, so a matching marker proves nothing), replaces only a
`node_modules` carrying Arcana's `.arcana-staged` marker, and refuses links and junctions. The digest covers `package.json` and
**every** lockfile present (`npm-shrinkwrap.json` wins over `package-lock.json`; both are bound and policy-checked). Refused before
any process starts: lockfileVersion below 2; any entry whose `resolved` is not exactly the canonical
`registry.npmjs.org/<name>/-/<unscoped>-<version>.tgz` for its own name and version, or lacks sha512 integrity (`inBundle` entries
included unless they have no `resolved` and their parent's lock entry lists them in `bundleDependencies`); aliases (`name` differing from the key), `link` entries, odd or
Windows-device path segments; dependency and `overrides` specs in `package.json` that are not plain version ranges (a leading dot, npm's spelling of a directory spec, included); any `.npmrc` on
the path; npm workspaces; pnpm, yarn, bun and go (still refused). `npm ci` also runs with `--allow-git/remote/file/directory=none`,
a rebuilt environment, empty user and global configs and no stdout capture. A security review (Haiku 5.5 High) found the `inBundle`
policy skip, spec and canonical-URL gaps and the always-recopy issue; all are fixed, with a Windows test that a junction planted
inside a replaced `node_modules` is never followed. Proof: an ignored live test
(`staged_npm_dependencies_build_offline_inside_the_sandbox`) stages `is-number`, runs the test intent offline in the sandbox,
and shows a repeat call restores a tampered tree. **Accepted residuals:** the sandboxed build can modify `node_modules` after
staging (the next stage restores it); a hard link in npm's output is not detected; a decompression-bomb package is bounded only
after it is written (2 GiB / 400k entries, scratch swept after an hour); a sandbox process that outlives its call could race the
copy; install scripts of staged packages never run, so packages that need them (for example `esbuild`) will not work.

## D-009 · W9 and P9-02 approved, Linux-only failing tests skipped, P4-49 later — 2026-11-04, Razi

Razi approved the two items that waited on a ruling and settled three others:

- **W9 v1** (the smaller version in `SHIP_PLAN.md` R1: typed git tools for the worker recipe, `bash` hidden from default Fleet
  workers, intent suite re-run through the production `execute` path) is in v1 scope.
- **P9-02** (Windows code-signing certificate) is approved as a v1 item. Obtaining the certificate is Razi's action; the
  installer build is wired to sign when one is available and ships unsigned (SmartScreen warning) until then.
- **Linux CI:** tests that fail only on Linux because the sandbox/platform behaviour they check exists on Windows only are
  skipped on Linux (`#[cfg(windows)]` or an `#[ignore]` with the reason), not fixed and not removed from Windows. This keeps
  the Linux CI job honest for the code that does run there; Linux stays parked for v1 (D-005). The CI job itself is unchanged.
- **P4-49** (Razi's Calendar acceptance) is deferred until Razi asks for it; R1 can close without it, and the plan row stays open.

## D-010 · Log writers drain before the process exits — 2026-11-04, build decision

The Fleet CLI offline suite failed in CI with the run successful but its last telemetry event missing from a 3.2 MB event
file. `tracing-appender`'s `WorkerGuard` waits at most one second for its worker on drop, and the worker redacts each record
(measured: 10,000 events emit in 245 ms and drain in 1.25 s in a debug build; the queue holds 128k lines, so overflow and the
existing drop counters are ruled out). Per the rule "change production logging only if the diagnostics point at the cause",
`LoggingGuards` now counts writes accepted and finished per queue and waits in `Drop`, up to 10 s in total across all queues,
until they match (plus lossy-queue drops) before the guards drop. This takes effect where `LoggingGuards` is actually dropped,
which is `arcanactl` returning from `main`. The desktop host keeps `_log_guard` in `main()` but leaves through Tauri's event loop,
which exits the process without unwinding `main`, so the drain does not run there; flushing on `RunEvent::Exit` is a backlog
item (`HARDENING_BACKLOG.md` B). Proof is a unit test with a
control (700 lines at 3 ms: lost with the guard alone, none lost with the wait); the CI flake itself is not reproduced locally,
so the next CI runs are the check. If `fleet_offline` fails again with the same signature, the cause was something else.

Also built the same day, no ruling needed: command-path attack tests (P4-56 narrowed), the execute-path intent suite (W9), and a
fix for Cargo lint through the registered tool (a plain workspace root against a verbatim project path made the Clippy config
walk climb out of the workspace; found by the new execute-path test). See `SHIP_PLAN.md` R1.

## D-011 · The Windows sandbox gates run locally, not on hosted runners — 2026-11-04, Razi

The hosted `windows-latest` job failed `project_command_stage_logs` (TG4-32) for six runs. Staging the PATH interpreter was a
real bug and is fixed (`resolve_stdlib_root` demanded a per-user Python install even for a `Lib` inside the prefix; it
surfaced as `command_spawn_failed` and took diagnostics at three layers to find). The next failure is not ours: Arcana's Windows
sandbox loads `processmodel.dll` (the experimental SBOX process API) and the hosted runner does not have it (os error 126), so
no sandboxed command can start there, and the sandbox correctly refuses to run unconfined. Razi chose **skip on hosted** over a
self-hosted Windows 11 runner. The TG4-32 step now runs on Linux only and the "Project command portability corpora" step runs
on every OS except Windows. **Consequences:** the Windows sandbox, the `npm.cmd` shim path and the Windows corpus (TG4-18, TG4-31,
TG4-32 on Windows) are proven only by running the suites on a Windows 11 machine (the 2026-11-04 local runs), not by CI; the
other Windows build-smoke steps after TG4-32 (TG4-19, P4-39, build) had never run on a hosted runner because the job stopped
at TG4-32, so they may still fail. A self-hosted runner stays the way to close this if Windows regressions slip through.

## D-012 · The macOS build-smoke leg is dropped from CI for v1 — 2026-11-07, Razi

The `build-smoke` matrix had a macOS leg (`macos-14`). In run `358fd74` it never started: GitHub refused the runner ("The
configuration 'macos-14-arm64-us-default' is not supported"), so no step ran and the whole run read as "cancelled". Before that
it had failed at "Structured telemetry identity and redaction" (exit 101, no panic text); that cause was never found. v1 is
Windows-only and macOS is parked, so Razi chose **drop the leg** over fixing it. The `build-smoke` matrix is now Windows and
Linux, and the `tg0_02_every_required_check_is_present_and_distinct` assertion in `ci_gate.rs` no longer requires `macos-14`.
**Consequences:** nothing in CI compiles or tests the app on macOS, and the unexplained telemetry test failure there stays
unexplained. `build-release.yml` still has a macOS DMG job; it only runs for releases and is parked with the rest of the macOS
work. Re-adding macOS (a matrix entry plus the `ci_gate.rs` assertion) is part of the post-v1 Linux/macOS parity work in
`HARDENING_BACKLOG.md`.

## D-013 · R2 (Graph) build plan after the adversarial audit — 2026-11-12, Razi for the tool surface, the rest mine

A read-only plan audit (Haiku 5.5 High) found the first R2 draft wrong in places that matter; the code confirmed each of the
following (`SHIP_PLAN.md` R2 keeps the task list, this entry records how it is built).
- **`update_graph` loses edges today.** It diffs only against `HEAD~1`, deletes each changed file's nodes, and the cascade
  removes edges from *unchanged* files that point into them; `build` then drops outbound edges to unchanged files. The UI calls
  it (`Graph.tsx`). Decision: it becomes a full re-index with non-destructive upserts and a key-set prune, which is the plan's own
  "re-index in full on change" (P5-08..13 stay deferred); the `incremental.rs` path is no longer used by the command.
- **Node identity depends on path spelling** (`qualified_name` of a file node is the raw path), so one DB path is not enough.
  Decision: canonicalise the workspace root once at every entry point and form every key from it; `graph_db_path` uses the
  shared `path_key` and `db::arcana_dir()`. S5-01 proves equal node and edge key sets across four spellings, not just one file.
- **Upsert and migration.** `ON CONFLICT(qualified_name) DO UPDATE` (with `updated_at`) for nodes; schema v7 adds a unique index on
  edges `(kind, source, target, file_path, line)` after removing duplicate rows, with an **unconditional** backup that honours the
  test redirect (Rule 13), and the version pins at 6 move in the same step. `INSERT OR REPLACE` on `snapshots` stays (no FK).
- **Graph text in the prompt is untrusted repository data.** It goes through the memory module's flattening and caps, FTS input is
  tokenised like `LexicalBackend::to_fts_query`, `module::` stubs are excluded, ordering has `qualified_name` tie-breaks, any graph
  error yields an empty block, and one composer serves both the normal and the override prompt path.
- **Tools: Razi ruled "interactive agent, working tools only".** Register only the tools that return a real answer, for interactive
  sessions only (not fleet workers, headless runs or QC). `detect_graph_changes` (runs `git` in the process directory),
  `get_graph_diff` (no snapshot producer), `get_graph_report` (placeholder) and `get_flow_criticality` (edges labelled as flows) go to
  the backlog until fixed. One `impl Tool` per tool, matching the codebase and the TG-P3-20 gate, not a table adapter. Definition
  bytes are measured before and after.
- **Legacy graph DBs:** a non-empty DB named by an old raw-spelling hash is copied (`VACUUM INTO`, no new rusqlite feature) to the
  canonical name; the legacy file is left alone. The one live graph DB on this machine is empty and backed up
  (`~/.arcana/backups/graph-43cee5c8d519-20261112-212330-before-r2-graph-work.db`).

## D-014 · R2 graph tools and the prompt block, as built — 2026-11-12, mine within D-013's ruling

Razi's ruling in D-013 was "interactive agent, working tools only". Building it changed three things the plan assumed; the plan
bends to the code (`SHIP_PLAN.md` R2 now says what shipped).

- **The 27 `graph_tools.rs` structs were not registered as they stood, and not by an oversight.** Every one loaded the whole node
  and edge tables per call, `list_callers` was a transitive closure, and the helpers they call (`query.rs`, `analyze.rs`,
  `flows.rs`, `changes.rs`) compared edge kinds with `"Calls"`, `"ImportsFrom"`, `"TestedBy"` while the extractor stores
  `"CALLS"`, `"IMPORTS_FROM"`, `"TESTED_BY"` (`EdgeKind`'s `Display`). Callers, callees, impact, flows and tests therefore returned
  nothing on any real graph. The literals are fixed (a real defect in code the Graph tab's commands also use), but the structs are
  not the tool surface. **Decision:** eight new bounded tools in `builtin_tools/graph_query_tools.rs` (`graph_search`,
  `graph_node`, `graph_callers`, `graph_callees`, `graph_impact`, `graph_file`, `graph_path`, `graph_overview`), one `impl Tool`
  each, all `ToolEffect::Read`, using the indexed per-node edge lookup, with caps and a reported `truncated`. They cost 3.9 KB of
  tool definitions per request (measured by a test, budget 5 KB). The 27 structs and `graph_prompts.rs` stay inert and unregistered:
  deleting files is Razi's call, so they are flagged in `HARDENING_BACKLOG.md` for deletion rather than removed.
- **Interactive only, by opt-in.** `AgentEngine::with_graph_tools()` registers them; its one production caller is the interactive
  path in `agent_commands.rs`, and not in Delegate mode. `register_for_mode` does not include them, so fleet workers, subagents,
  QC and headless runs are never offered tools that would answer "no graph". `TG-P5-18` pins the caller list, the published names,
  the Read effect, and that the file can neither write the graph nor touch the filesystem.
- **A tool never builds a graph or creates a file.** `location::find_existing` resolves the canonical path and reports none if the
  database is absent; the tool then returns `graph_not_built` with the next step. The prompt block uses the same function and
  opens the database read-only. A graph stored under a legacy spelling is adopted by the Graph tab (`locate`), not on read.
- **The extractor's Python patterns were wrong on PEP 8 code.** `^(\s*)def` lets `\s` match the blank lines above the `def`, so a
  top-level function after a blank line was labelled a "method", got no CONTAINS edge and had its `line_start` on the blank line
  (the same for classes and `from`/`import` lines; a JS `import` pattern had it too). Fixed to `[ \t]*`, with a regression test.
  This is why the first fixture's caller edge was missing; it would have understated every Python graph.
- **The extractor records calls only within one file** (`extract_python`, step 6). Cross-file dependence exists only as file-level
  `IMPORTS_FROM` edges. The tool descriptions say so, and `graph_impact` on a file name finds its importers. Cross-file call
  resolution is a larger extractor change and goes to the backlog, not into R2.
- **Graph block order:** `volatile_prompt` composes memory, then the graph block, then the roster; both the plain and the
  override path call it (`TG-P5-14`, and `TG-P3-44/45` now follows the composer).

End-of-phase review (2026-11-12, `implementation-reviewer`) and what I did with it (Razi asleep; I decided what the existing
rules already settle and recorded the rest):

- **A tool must not migrate.** `GraphStore::open` creates the directory, backs up and migrates an older graph (v7 deletes duplicate
  edge rows). The tools used it, contradicting "read-only". Now `GraphStore::open_current` opens read-only, checks the schema is
  the head, and creates or changes nothing; an older graph returns `graph_needs_rebuild` ("rebuild from the Graph tab"). The
  builder alone upgrades. `TG-P5-18` bans `GraphStore::open(`, `open_tuned`, `journal_mode` and `create_dir_all` in the tools file,
  and a test ages a real graph to v6, calls all eight tools and checks the version and the directory tree are unchanged. The
  mutation (back to `GraphStore::open`) fails that test.
- **`graph_impact` no longer promises tests.** Nothing in the extractor produces `TESTED_BY` edges (`EdgeKind::TestedBy` is never
  constructed), so the tests list was always empty. Removed from the output and the description; the consumers of that edge kind
  in `analyze.rs` and `changes.rs` stay until a producer exists (backlog G).
- **The prompt block no longer fans out through a file or class.** From a seed, a CONTAINS edge names members, but a node reached
  that way is not expanded through CONTAINS again, so alphabetical siblings of a match cannot fill the 12 slots. Test added
  (fails without the rule).
- **The graph block reaches every engine, as the memory block does.** It is part of the volatile prompt both the plain and the
  override path build, so fleet workers and subagents in a workspace with a graph also get the bounded block (3 KB, read-only,
  empty with no graph) but no tools. I judged this consistent with the memory block and useful orientation; recorded here as
  intended. Gating it behind an opt-in is a one-line change if Razi prefers.
- **Truncation is reported where it was silent:** `graph_search` with a `kind` filter, and an ambiguous or not-found symbol when the
  name index was cut off at its cap.
- **Claims corrected:** `find_existing` creates no graph database or `graphs` directory (it still ensures the app's `~/.arcana`,
  like every store); the module-stub gate now needs all five exclusions.

## D-015 · R3 start: the audit's findings, what was built first, and what waits for Razi — 2026-11-13, mine within the plan

A start-of-phase `plan-auditor` pass over R3 (read-only, against the code) found the plan's counts roughly right and its stated
causes partly wrong. What changed in the plan, and what I did:

- **Graph City's hang was not the Google Fonts fetch.** The CSP allows `fonts.googleapis.com` and `fonts.gstatic.com`. The hang was
  drei's `<Text>` (troika): it loads its default and unicode-fallback fonts from a CDN (`connect-src` allows only IPC) and starts a
  blob web worker (`index.html`'s CSP has no `worker-src`/`blob:`). The text never resolved, and each district and god-node
  landmark sat inside a `<Suspense fallback={null}>`, so the districts, walls and landmarks never drew. Reproduced in a browser
  under the shipped CSP (buildings only, no districts, two worker-CSP errors), then fixed: labels are DOM overlays
  (`city/CityLabel.tsx`, drei `<Html>`), with no font file and no fetch, and the districts render. **`TG-P6-02`** bans a drei
  `<Text>` import. Built with no new dependency and no download.
- **Still open under `P6-02`, Razi's call:** the app still loads IBM Plex from Google Fonts at runtime (works online, falls back to
  system fonts offline) while `ui-anchor.md` names Urbanist/Manrope/Roboto Mono. By the "code wins" rule the anchor is what is
  wrong; bundling IBM Plex needs a font download, which I will not do unasked. Options: (a) bundle IBM Plex (download the OFL
  files, add `@font-face`, drop the Google origins from both CSPs); (b) keep the runtime fetch and correct `ui-anchor.md`; (c) a
  system-font stack. I recommend (a).
- **The command contract has two gates now.** `TG-P6-10`: every `invoke('…')` in the frontend names a registered command (this is
  the "missing" side; the audit found one, `navigate_to_logs`, not two — fixed by switching the tab through `uiStore`, since tab
  navigation is a frontend concern; the Logs tab has no per-agent filter, so it opens unfiltered). `TG-P6-11`: the 49 commands that
  are registered and never invoked are a list that may only shrink (the plan said 47). **Deleting them is not done**: several back
  later R3 rows (`has_provider_key` for the P7-01 first-run check, `get_user_preferences` for P6-15 hydration,
  `get_daily_budget_summary` for P2-21), the git and checkpoint ones are possible undo UI (P7-12..14), and removing a registered
  command is a shipped-contract change. Razi decides which to delete once those rows are built.
- **Proof ids:** `S6-01..04` and `S7-01..03` exist only in the archived master plan as one-line bullets. `SHIP_PLAN.md` R3 states
  the real check for the rows built so far (`TG-P6-02`, `TG-P6-10`, `TG-P6-11`); each remaining row gets its runnable check when it starts.
- **Open owner decisions, not blocking the next build steps:** the font option above; whether the 3D city's colours are exempt from
  a no-literal-hex gate (recommend: allow hex only in the token file and one city palette module); the BYOK proof (recommend a
  mock-provider automated path plus one manual run with a real key); which of the 49 uncalled commands to delete; whether to wire
  the checkpoint commands as undo.
- **Counts re-derived from source (2026-11-13):** 255 registered commands, 206 distinct `invoke` names in non-test frontend code;
  709 hex literals in 80 files (plan: 75); 37 `listen` names; dead listeners and the 3,700 orphaned lines were not recounted by
  the audit (event names are Rust constants, so a literal search is invalid; "orphan" is undefined).

## D-016 · Razi's R3 rulings: bundle IBM Plex, one city palette, mock-provider proof, decide dead commands later — 2026-11-13, Razi

Asked and answered on 2026-11-13, after the D-015 audit.

- **Font: bundle IBM Plex.** Four Latin woff2 files (Mono 400/500, Sans 400/500, 70 KB in all) and the OFL licence were downloaded from the
  `@fontsource` packages on jsDelivr (v5.1.0, packaging of IBM's open-source Plex) into `src/assets/fonts/`. `globals.css` declares them with `@font-face`;
  the Google Fonts link and import are gone; both CSPs now say `font-src 'self'` and `style-src` has no external origin. `TG-P6-03` pins this
  (it fails if a CDN font reference returns). `ui-anchor.md` Typography is rewritten to match the shipped fonts. Non-Latin text falls back to system fonts.
- **Hex gate scope: exempt through one palette module.** When P6-01/04 are built, literal hex is allowed only in the token file and a single city
  palette module (three.js colours); everything else uses tokens.
- **First-run proof (P7-01..04): a mock-provider automated test, plus one manual run with a real key.** The manual run needs a key from Razi and
  is not run unattended; suites stay free of live credentials.
- **The 49 uncalled commands: decide after the P6/P7 rows.** `TG-P6-11` keeps them as a ratchet; deletion happens at the end of R3 for those still unused.

## D-017 · Razi's R3 rulings: confirm without undo, delete the inert graph code, delete uncalled commands, define orphans — 2026-11-13, Razi

Asked and answered on 2026-11-13, with the instruction to carry R3 through end to end.

- **Destructive actions (P7-12..14): confirm only, no undo in v1.** Each unconfirmed destructive action asks first and states what is lost. Checkpoint-backed undo
  (`git/checkpoint.rs`) is not wired; it goes to the post-ship backlog.
- **Delete `graph_tools.rs` and `graph_prompts.rs`** (unregistered since R2, superseded by `graph_query_tools.rs`), with their `mod` lines. The four parked tool ideas stay
  in `HARDENING_BACKLOG.md` section G.
- **The 49 uncalled commands: delete those with no caller anywhere** (no frontend, CLI or test). A command that looks like a planned v1 UI is kept and listed to Razi.
  `TG-P6-11`'s list shrinks to match.
  **Done 2026-11-13:** 41 commands deleted with their registrations and the `diff_commands` module (its only content was the workspace-consent helpers for the deleted
  `analyze_*` commands, tests included; the code is in git history if a diff-analysis UI returns). Kept: the 5 planned-v1-UI commands named in `SHIP_PLAN.md` and 3 that
  Rust still calls. `TG-P6-11` pins those 8.
- **Orphaned frontend code: "orphan" means a non-test file not imported, directly or transitively, from the app entry.** Those files are deleted, and the commit body lists them.

## D-018 · The daily spend cap ships off by default, and the first-run key step offers it — 2026-11-13, Razi

Asked and answered on 2026-11-13 while closing `P2-21`. The cap is built, tested and fail-closed (see the `P2-21` row), and a model it cannot price is refused. v1 keeps it **off by
default** so a stop is never a surprise, and the key-entry step of first run (`P7-01..04`) says the cap exists and offers to enable it at the $50 default. If that step is cut, this
decision must be revisited, since a paid-key app would then ship with the cap findable only in Settings.

## D-019 · The v1 palette is the anchor's light one, defined once — 2026-11-13, Razi (ruling), mine (mapping)

Asked on 2026-11-13 while building `P6-01/04`. The app carried **three palettes that disagreed**: the Industrial dark set in `globals.css` (`#0f0f17`, neon `#00FF88`), the
Night Owl blues in `tailwind.config.js` and most of the dashboard (`#011627`, `#637777`), and `ui-anchor.md`'s light pastel set, which was never implemented. Razi chose to restyle to the
**light palette**.

- **Tokens:** `globals.css` `:root` is rewritten to the anchor's light values; the compat aliases (`--bg-1`, `--text-3`, ...) keep their names, so the 2,377 existing `var(--...)` uses flip without edits. Fifteen
  names that components used but nothing defined (`--bg-3`, `--text-tertiary`, `--error`, ...) are now defined as aliases, each had been hiding behind a hex fallback. Tailwind's colours point at the variables.
- **Contrast deviations from the anchor, named:** accent `#2D6CDF`, success `#3C7A12`, danger `#D64550`, and muted text as an alpha of the ink colour. The anchor's own Stellar Blue, Sunny Herb, Nova Coral and Comet Blue fail
  as text on white (2.6 to 3:1); the anchor colour remains the fill or tint. `ui-anchor.md` records the table.
- **Literals:** 569 hex literals in 61 component files became `var(--token)` by a script that placed each by CSS property and lightness or hue (old Night Owl and Industrial values by exact table), with
  `color-mix` for the alpha forms and `--text-on-accent` for text on a solid fill; the on-fill cases were then reviewed by hand. The d3 graph and three.js cannot read a variable, so
  **`src/styles/palette.ts` is the one module of literals** (the city's dark scene `CITY`, the categorical colours, graph edge colours, the Monaco `arcana-light` theme). D-016 said "a single city palette module"; the
  scope is widened to every non-CSS consumer because the Graph tab and the editor had the same need. `TG-P6-04` allows hex only in the `:root` block and `palette.ts`.
- **Not implemented, recorded in `ui-anchor.md`:** the pastel gradient shell, glass surfaces, the 7px shape rule and the motion table. The anchor's colours are shipped; its other sections remain intent.
- **Verified:** the shell, Arcana, Settings and Logs tabs were rendered under a mock IPC layer and read as a coherent light UI (the Dashboard crashed under the mock's empty data, not from the change). The city
  scene keeps its dark palette unchanged. Not verified: every tab and state, the code viewer, the graph against real data, and a contrast audit of each component. An independent design review is queued for the end of R3.

## D-020 · Chrome and prose move to IBM Plex Sans; mono is for code only; the empty state says Arcana — 2026-11-13, Razi

Razi asked for the old "Oh My AIRS" heading to read "Arcana" and for a sleeker, Claude-Code-like type treatment, based on `docs/development/ui-specific/`
and the other UI references. Asked: Plex Sans for chrome with mono for code only (no download), or a new Inter bundle. Razi chose **Plex Sans, no new font**.

- **Why a flip and not a new face:** the audit found 307 `font-mono` classes, 90 inline `var(--font-mono)` and 192 `'monospace'` literals; the app spoke in mono
  almost everywhere, which is what read as heavy. Plex Sans is already bundled (D-016), so `TG-P6-03` and the CSP are untouched.
- **What changed:** 338 mono uses in 37 non-code files became sans (a script with an explicit keep-list); code, tool output, logs, the IDE tab, the
  Graph tab and the city stay mono. Base text gets line height 1.5, letter spacing -0.003em and medium weight on buttons, labels, tabs and headings.
  The Chat empty state reads "Arcana" (32px, weight 500, ink colour, not the accent).
- **Docs:** `ui-anchor.md` Typography states it; `ui_improvement.md` section 1.2 carries a supersession note instead of editing its hundreds of "IBM Plex Mono" rows.
- **Not done:** a visual pass over every tab, and per-element correction where a flipped element is really an ID or a path (those read fine in sans; any that
  should be mono can take `font-mono` back). 600 weight is not bundled, so `font-semibold` renders at 500.

## D-021 · Orphan frontend code: Plan and Plugin UI deleted, Memory UI kept to be mounted — 2026-11-13, Razi

D-017 defined an orphan as a non-test frontend file not imported, directly or transitively, from `src/main.tsx`. A scripted import walk found 30 candidates; five were
fonts and test setup (false positives: they are referenced from CSS and the test config). Deleting the three built-but-unmounted clusters would also have left about 30
backend commands uncalled, which D-017 would delete in turn, so Razi was asked per cluster and chose: **delete Plan and Plugin, keep Memory** (`memory-anchor.md` is a v1 design).

- **Deleted (21 files):** `PlanView`, `PlanTreeView`, `PlanCard`, `PlanDisplay` (with their CSS) and `planStore`; `PluginManager`, `ITDashboard`, `WorkerSetupWizard` and `pluginStore`;
  `PaModeToggle`; `McpHealthPanel` (the store behind it stays, the status bar uses it); and six city leftovers (`CityPostProcessing`, `ImpactParticles`, `RoadHoverTooltip`,
  `useCameraFlyTo`, `cityWorker`, `roadGenerator`).
- **Then 18 commands had no caller** and went by the D-017 rule: eight plan commands and ten plugin commands, with `plan_commands.rs` and `plugin_commands.rs`.
  The Rust side (`db/plans`, `arcana-core/src/plugin`) is untouched and is listed in `HARDENING_BACKLOG.md`.
- **Kept:** `MemorySidebar`, `MemoryStats` and `memoryStore` (their 12 commands stay called). They were unmounted and had no stylesheet (69 class names, none defined); a stylesheet was written and the panel is mounted from a "Memory" button in the Chat header (2026-11-13).

## D-022 · The inert Default Worker Budget setting is deleted — 2026-11-13, Razi

The Settings inventory (`P6-15..18`) traced every control to its reader. One had none: **Default Worker Budget** (tokens, USD, turns, warn percentage) wrote
`~/.arcana/runtime_config.json`, and the only reader was the Settings card itself. The module header and the card's comment both said the recipe runner applied the values
to tasks assigned without a budget; a search of every crate and the frontend found no such read. Razi chose to delete it rather than wire it (wiring would start stopping
tasks that run unlimited today) or label it.

- **Deleted:** the Settings card and section header, `runtimeConfigStore.ts`, `set_default_worker_budget`, `get_runtime_config`, `runtime_config.rs` and `startup_commands.rs`
  (empty without it). An existing `runtime_config.json` is left on disk and ignored.
- **What bounds spend instead:** the per-task budget set with `set_task_budget`, and the daily cap (D-018).
- **Method:** a claim in a comment that a value is "read by X" was checked by search, not trusted.

## D-023 · First run: key, folder, daily limit, Start — 2026-11-13, mine (design), Razi (cap offer, D-018)

Session creation fails without a workspace folder, so a key-only first run would have ended at an error toast. First run is therefore three short steps on one screen,
shown in the Chat tab while no session exists and the setup is incomplete (no stored key or no folder): **1 key, 2 folder, 3 daily limit**, then **Start**.

- **Key:** a password field with no "show" toggle; the backend checks it with the provider before storing it, and the field clears on success. Failure text names the
  next action and is scrubbed of the key. `set_provider_key` briefly gained `validated: bool`; **D-024 removed it**: an unreachable provider now refuses the save, so a stored key is always one the provider confirmed.
- **Daily limit (D-018):** the checkbox is **ticked at $50** and editable. D-018 said the cap ships off by default and first run offers it; a ticked box the user must pass
  through, with the sentence saying what it does, is the offer. Unticking leaves the stored setting untouched. If Razi prefers it unticked, it is one default.
- **Deleted:** `has_provider_key` (the fifth "planned v1 UI" command), since first run reads `has_key` from the provider list; the closed vault-IPC list in `vault_commands.rs`
  was updated deliberately. This shrinks the outbound vault surface.
- **Proof and gaps:** see `P7-01..04` in `SHIP_PLAN.md`. The vault change is one added boolean; the end-of-R3 independent review is asked to read the key path.

## D-024 · End-of-R3 independent review: what it found and what changed — 2026-11-14, Razi (offline key policy), mine (the rest)

Two read-only reviews ran over the 12 R3 commits (implementation, and the first-run key path). Everything below was checked against the cited files before it was acted on.

- **Offline key policy (Razi):** when the provider cannot be reached, saving a key is **refused**, not stored unchecked. The earlier "stored, with the uncertainty stated"
  path was unreachable anyway: every adapter reports a transport failure as `ProviderStatus::Error("Connection failed")`, so an offline user was told their key was
  wrong. `set_provider_key` now returns fixed text (`key_check_failure`): "not accepted" only for `Invalid API key`, "Could not reach {provider}... check your internet connection" for
  `Connection failed`, and a generic "did not confirm" otherwise. Provider text is compared, never echoed. `validated` is gone from `VaultWriteResult` (D-023 amended).
- **First run says where the key went:** the line "goes into the Windows credential vault" was a claim the code does not keep (`VaultManager::store` falls back to an
  encrypted file if the keychain write fails). First run now reads `vault_backend_info` after a save, says "Stored in {label}", and shows the backend's own warning when it is
  the encrypted-file fallback. Residual: `vault_backend_info` probes by a read, so a keychain whose write alone fails can still report the keychain (`HARDENING_BACKLOG.md`).
- **A regression I caused:** `update_worker_model_sync` had a live caller (`WorkerTable.tsx`) and was deleted as "uncalled". `TG-P6-10`/`TG-P6-11` missed it because the invoke
  scanner could not match a generic type argument that spans lines. The scanner now matches those; the table calls `update_worker_model`, which gained the existence check
  the deleted command had, and `UpdateModelSyncResult` is deleted. So the D-017 deletion was 40 uncalled commands plus this one folded into its sibling.
- **A regression I caused, e2e:** `analyze_diff` was deleted while `e2e/specs/workspace-consent.spec.ts` and the `p4-60` receipt probe invoked it, so the `e2e-smoke` job would
  have failed. The three diff-review calls and the `missing_and_revoked_diff_denied` claim (and its canary) are removed. What is lost: the native proof that diff review stays
  structural without consent. The agent-side tool keeps its own consent gate and tests (`analyze_diff_tool.rs`).
- **Cost alert:** moving the listener to `App` made it compare against the literal $50 seed until Dashboard first loaded the cap, and fire when the cap was off. It now reads the
  cap at start, refreshes it when Settings or first run changes it, fires only for an enabled cap, and keeps the last 50. **Still true:** nothing in `src` reads `budgetAlerts`,
  so no user sees the alert yet; surfacing it is the toast work (`P7-05..08`).
- **Settings key flow:** a failure after the key was stored (making the provider active) now says the key was saved; the Test result is a typed `{text, tone}` instead of a
  regex over the text ("disconnected" matched "connected"), and `testProvider` no longer throws on an error status.
- **Stale text fixed:** the in-app Docs tab no longer documents the deleted Default Worker Budget, `list_skills`, `import_skill`; the empty epic view no longer names `create_phased_task`; three module headers. The contrast gate now also measures the hover and selection tints over the page and cards.
- **Left as is:** `masked_last4` is returned but unused by the frontend (INV-12 gate checks only return types); dashboard refresh now runs app-wide on worker events
  (unmeasured, `HARDENING_BACKLOG.md`); some Memory modifier classes have no CSS rule (cosmetic).

## D-025 · A cancel is typed, and the daily-limit alert becomes a toast — 2026-11-18, mine

- **Typed cancel (`P7-09..11`):** the chat told a Stop from a failure by matching the engine's fixed sentence, so any failure whose text began with that sentence would be drawn as "Stopped.", and a reworded engine message would turn every Stop into a red error. `agent:error` now carries `kind`
  (`failed` or `cancelled`); the engine's two cancel exits call `TerminalEventGuard::cancelled`, every other exit stays `failed`, and `isCancellation` is deleted. A second terminal event is still suppressed. This is an addition to one payload both ends ship together, not a contract an outside consumer has.
- **Daily-limit toast (`P7-05..08`):** D-024 found that nothing showed the cost alert. It now raises one toast per day, cap and severity (a warning past the cap, an error past 110% of it) that says what to do (raise or turn off the limit in Settings). The alert array stays, bounded.
- **Not changed:** the other error classes are still matched by text (`HARDENING_BACKLOG.md`).

## D-026 · v1 builds its release installer with the updater off, by an explicit flag — 2026-11-18, Razi (policy), mine (the rest)

`P9-03`/`P9-04` ship v1 with the updater inert, but `updater/verify.rs` refuses to compile a release build without `ARCANA_UPDATE_PUBKEY`, so the installer could not be built at all
and no production key exists (generating one is Razi's action, `docs/updater-signing.md`). Razi chose an **explicit opt-out**: `ARCANA_ALLOW_NO_UPDATER=1` lets a release build compile with no key.

- The guard stays for everything else: with neither variable the release build still fails, with a message naming both; any value other than `1` does not opt out. `build.rs` reruns on a change of either.
- A build with the flag has no trust root, so no update can ever verify (`verify_signature` says "Updates are not enabled in this build"). Update checks were already off without `ARCANA_UPDATE_URL`.
- CI's `build-release.yml` still supplies the real key and is unchanged; the flag is for the v1 installer built before a key exists. When Razi generates the key, drop the flag.
- **Found while reading the build:** the installer is the NSIS one the Tauri bundler makes (`bundle.targets`), not a WiX MSI as `SHIP_PLAN.md` said; `installers/wix/build-msi.ps1` was installing the WiX toolset (a global `dotnet tool`) that nothing uses. The install step is removed, the plan's wording is corrected, and the unused `installers/wix/fragments/ArcanaExtensions.wxs` is in `HARDENING_BACKLOG.md`.

## D-027 · rfd 0.16 with the gtk3 backend replaces rfd 0.14, which took ashpd out of the build — 2026-11-18, mine (a forced dependency change, flagged for Razi)

CI's `Clippy` step (`rust-checks`, Linux) failed on every run from `d65263a` (2026-11-12) to `039393c` with "could not compile `ashpd`". The annotation that finally showed it came from `ef5a7df`. `ashpd 0.8.1` reaches the build through `rfd 0.14.1`, the workspace-folder picker; its never-type-fallback code compiles with a warning on rustc 1.98.1 here and is rejected by the newer stable CI uses. Nothing in the project's own code was wrong, which is why it passed on Windows.

- `src-tauri/Cargo.toml` now has `rfd = { version = "0.16", default-features = false, features = ["gtk3"] }`, the same backend `tauri-plugin-dialog` already asks for, so one `rfd` is built (the lock had 0.14.1 and 0.16.0) and `ashpd` and its `zbus` 3 / `zvariant` 4 tree leave `Cargo.lock` (`cargo tree -i ashpd` finds nothing). The old tokio/async-std comment is replaced, because the `xdg-portal` feature that caused it is off.
- Windows is unaffected in API terms (`rfd::AsyncFileDialog` in `workspace_commands.rs`), but the Windows binary now links rfd 0.16's Windows backend. **Checked:** `cargo clippy --workspace --all-targets --locked` passes. **Not checked:** the folder picker opened by hand, and a Linux build of the desktop crate (no GTK/WebKit dev packages here); the CI run after this commit is the Linux check. The installer recorded in `P9-05` was built before this change and is rebuilt before `P9-15`.
- Razi: this is a dependency change made to unblock CI, not a feature. Say if you would rather pin an older toolchain in CI instead.

## D-028 · Findings of the 2026-11-20 independent review, and four choices in the fixes — 2026-11-20, mine (flagged for Razi)

A read-only `implementation-reviewer` read the R3/R4 delta (`b91b6e5` to `611688c`) and found five issues. Each was checked against the code before acting.

- **`TG-P7-15` passed real copy.** Fixed: it now reads JSX text across lines and with `{..}` expressions, treats a sentence that ends in the word as prose, and no longer lets a `/*` inside a glob open a "comment"; it then found ten more uses, all reworded. **Choice:** `src/data/docsAll*` (the in-app Docs reference, about 64 technical uses) stayed outside the gate (superseded by D-030); only the names the interface itself shows (the Modes category, Worker Roster, Notify on error) were changed there. Rewording the reference text is documentation work with meaning at stake; say if you want it done.
- **An empty `ARCANA_UPDATE_PUBKEY` passed the D-026 release guard.** CI exports it from a secret, an unset secret is an empty string, and `option_env!` reports `Some("")`, so a release could ship an updater that verifies nothing (the build script already treated empty as unset). The embedded key is now `None` when empty (unit-tested). **Choice:** a build with no key also refuses the download command up front, with the same message verification gives, instead of fetching an installer it is certain to reject. The Update settings UI was not read for how it shows an inert updater; v1 ships with no update feed.
- **The Graph tab dropped the reload for a new workspace** (a guard skipped a load while another ran). Each load now takes a number and only the newest may write state.
- **`LabelDeclutter`** had only its pure rule tested, and the first version did nothing in the real app (wrong subtree). Wiring moved into `declutterLabels(root)` with jsdom tests, ties break by label text, and the real-app measurement (29 of 69 hidden, 0 overlaps) is the proof.
- **`TG-P9-09`** now also refuses an NSIS hook or template (and the WiX equivalents) that could add files unseen.
- Not acted on: the review's note that duplicate district folder names are possible (backlog), and that the label pass costs `getBoundingClientRect` per label every five frames (measured nothing; recorded).

## D-029 · An inert updater says so in Settings, and duplicate district names carry their id — 2026-11-20, mine (flagged for Razi)

Both follow from the D-028 review, which left them open.

- **Update settings.** A build with no signing key (`ARCANA_ALLOW_NO_UPDATER=1`, D-026) already refused to download. The Settings page still offered "Check for updates" and "You are up to date", which for such a build is false. A new Tauri command `updates_enabled` (registered; read by `UpdateSettings` through the update store) tells the page; when it is false the page shows "Updates are turned off in this version" and hides the channel, check and up-to-date block. `check_for_update` makes no network call in that case and returns an error saying updates are off (the independent review found that "nothing found" would read as "you are up to date" if the flag were not yet loaded); the page shows an error, never "up to date", after a failed check. **Choice:** v1 ships with no update feed, so the build Razi distributes will show the notice; a signed-update build is unchanged.
- **Found while reading it in the real release app:** the Update settings "Current version" line read the literal `__APP_VERSION__`. The constant was a quoted string, which Vite's `define` cannot replace (it replaces identifiers); it is now a declared identifier, with a render test that fails on the placeholder (mutation-checked). The page had shown the placeholder since the updater UI was written.
- **Duplicate district names.** Two folders called `src` made two identical labels. `districtLabels` adds the community id to every label that more than one district would carry (`SRC #12`, `SRC #31`); a label nobody shares is unchanged. The label is display only; the district id is untouched.

## D-030 · The in-app Docs reference says worker, assistant and Arcana, and the vocabulary gate covers it — 2026-11-20, mine (flagged for Razi)

D-028 left `src/data/docsAll*` (the Docs tab's reference text) outside `TG-P7-15`. Removing the exclusion made the gate find 45 prose uses of "agent". Each was reworded: "every agent" became "the assistant and every worker", "QC Agent" became "QC Worker", "Agent engine" became "Engine", "Agent UI" became "Interface", "multi-agent" was dropped, and so on. A diagram label was realigned. **Choice:** names of real things stay as they are, because the reference is where a reader learns them: `AgentEngine`, the `agent_role` and `agent_mode` fields, the hook events `AgentLoopStart` and `AgentLoopEnd`, `~/.arcana/agents/`, `qc-agent-poll`, and the sample recipe's own prompt ("You are the Supervisor Agent."), which is a quotation of file content. Say if you want those renamed; the first three are code, not copy.

**Correction, 2026-12-03:** the scanner reads a string or template literal only on one line, so the multi-line templates in `docsAll*` (two in `docsAllA.ts` hold diagrams, `docsAllB.ts` holds the sample recipe) were never scanned. A hand read found one prose use, in a diagram ("the tool loop every agent runs on"), now reworded; the diagram's module names (`agent/`, `agent · provider`) and the sample recipe prompt are code and file content and stay. The gate's doc comment now states the limit.

## D-031 · The workspace path is shown without the Windows extended-length prefix; label cost measured; the qc-agent id stays — 2026-12-03, mine (flagged for Razi)

- **Path display.** Screenshots of the rebuilt app showed the workspace as `\\?\C:\arcana\src` in Settings, the Graph toolbar, the IDE tree tooltip and the first-run screen. Windows canonicalisation returns that form, which is right for the code. A `displayPath` helper strips it for display only (3 tests, including the UNC form); paths sent to the host or compared are untouched.
- **Label declutter cost, measured in the real release app** on the 68-label City of `src`: 0.145 ms per pass over `[data-city-label]` with a rect read per label, run every fifth frame (about 0.03 ms per frame), frame time median 16.7 ms and p95 16.8 ms. The cost question from the D-028 review is closed for this size; a graph with thousands of districts has not been measured.
- **`qc-agent` stays.** The worker id is a stored identity (message tables, recipes, the QC tools, `qc-agent-poll`). Renaming it is a data migration across those, for a label shown once in the roster as `QC-AGENT`; a display-only mapping would be a new pattern used in every place that shows an id. Not done; say if you want either.

## D-032 · A `claude-cli` provider runs Arcana on the signed-in Claude Code CLI — 2026-12-07, Razi (build), mine (details)

Razi asked for a real provider (not a fallback) that runs the chat, workers and subagents through the locally installed Claude Code CLI on the owner's Claude subscription, starting with Claude Haiku 5.5, and expects to use it a lot for testing. The Groq key failed every turn with `413` (Arcana's system prompt and tool list exceed what one request may carry on that key's tier) and Google answered `503`; the Anthropic API needs a separate key.

- **Shape.** Provider id `claude-cli`, one model `claude-cli/claude-haiku-5-5`. One provider call is one `claude -p` process: no built-in tools (`--tools ""`), `--safe-mode` (none of the user's CLAUDE.md, hooks, plugins or MCP servers), no session saved, an empty temporary working directory, the system prompt in a file and the transcript on stdin. `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` are removed from the child so a stray key cannot move the call onto API billing.
- **Tool calls are prompted, not native.** The CLI exposes no client tools, so the system prompt lists Arcana's tools and asks for `<arcana_tool_call>{"name","arguments"}</arcana_tool_call>` blocks, which the adapter turns into ordinary tool calls; Arcana's own loop, permission cards, sandbox and consent stay in charge. Blocks inside code fences are ignored. A malformed or unknown call is still returned as a tool call so the engine's existing `invalid_tool_arguments` / `unknown_tool` replies reach the model. Measured with Haiku 5.5 on 2026-12-07: one tool round trip, well-formed call, stopped after the block as instructed.
- **Keyless.** This reverses the "no keyless provider" premise left by P2-11 (Ollama), for this one id. `provider::factory::stored_credential` is now the single place a caller gets a credential; it returns an empty one for a provider that needs no key and the vault key otherwise. `has_key` still means "a key is in the vault" (so first run is not completed by an installed CLI); a new `requires_key` field tells Settings to show sign-in status and the model list instead of a key box. Key storage refuses the id.
- **Prices are the API list rates for the same model, measured.** Subscription calls are not billed per token, but the daily cap and the Dashboard need a number. The CLI reports `total_cost_usd` at list rates (`costBasis: "list"`); solving three real calls gives Haiku 5.5 at $0.10 input, $0.50 output, $0.20 cache write (the 1-hour write the CLI uses) and $0.01 cache read per 1M tokens.
- **Context window 200K, deliberately below the measured 1M.** The cap reserves the whole window at the highest input rate on every call ($0.05 here instead of $0.20), and each step re-sends the full transcript, so earlier compaction keeps steps fast.
- **Bounds.** 300 s per call, 8 MiB of output, at most four CLI processes at once. "Not signed in" and subscription limits are classified so they are not retried into fresh calls.
- **Review, same day.** An independent read-only security review (Haiku 5.5 High) found one real defect and several gaps, each checked against the code. Fixed: a block such as `{"name":"write_file","arguments":"x","path":…}` is itself a JSON object, so an invalid call handed its whole envelope to the tool; invalid input is now the raw text as a JSON string, and an engine-level test (which fails with the old code) holds it. Also fixed: blocks in inline code or `>` quotations are text, as the prompt already said; tag neutralizing ignores case; stderr is logged by size only; `ANTHROPIC_BASE_URL`, custom headers and the Bedrock/Vertex switches are removed from the child too; only a catalogued model id reaches the command line. Checked live: with a canary `CLAUDE.md` in the working directory and `--safe-mode`, the model reports no instruction files and the whole input is 1,067 tokens. Deferred to the backlog: a process-tree kill, a CLI-only first run, cap settlement when usage is missing.

## D-033 · Fleet runs reserve an estimate of their input, not the whole context window — 2026-12-07, Razi (choice), mine (details)

Found by running the fleet on `claude-cli` for the first time. Every recipe run has a run-token cap (then Supervisor 50K, worker 100K, raised by D-034; `recipes::runner::worker_run_budget`), and before each call `RunTokenBudgetProvider` reserves the provider's input bound plus `max_tokens`. Only Google overrides `Provider::input_token_upper_bound` (it calls `countTokens`); the default reserved the model's whole context window, so a Supervisor call on a 200K-window model reserved 206,144 tokens and was denied before it started ("run-token reservation would exceed the configured cap (206144/50000)"), every minute. Tasks filed in Delegate mode stayed in Ready. The same held for Anthropic, OpenAI and Groq; the fleet had only ever run on Gemini, which hid it.

- **Choice (Razi, offered four ways):** an estimate for every provider without a count API, rather than for `claude-cli` only, a guaranteed byte bound (about 3.5× too high, so the Supervisor's ~21K-token prompt would still exceed 50K), or leaving it and running the fleet on Gemini.
- **What it does.** The trait default is now `estimate_input_tokens`: serialized request bytes ÷ 3 plus 2,048, never more than the context window; an unknown model still fails the preflight. Google keeps its exact count. The ledger still settles each reservation to the usage the provider reports.
- **What it gives up.** It is an estimate, not a bound. A prompt that tokenizes at fewer than 3 bytes per token beyond the margin lets one call overshoot a run cap by the error; the next reservation sees the settled total. The daily spend cap is unchanged and still prices the whole window.
- **Proof.** Three new `run_budget` tests: the logged Supervisor case (63 KB prompt, 50K cap, 200K window) now dispatches and settles to reported usage; the estimate grows with the request and stops at the window; an estimate over the cap is still denied before dispatch. The first two fail with the old default.

## D-034 · A default fleet run cap admits its own turn limit — 2026-12-07, mine (Razi delegated the call; ratified by Razi 2026-12-08)

Found re-recording the fleet after D-033. The Supervisor's first call now dispatched and settled to 24,398 tokens of reported usage (23,675 of it cache reads), and its second call was denied: 24,398 used + a 24,461-token estimate + 6,144 output = 55,003 over the 50K cap. The estimate was right; the cap was not. Every call re-sends the role's context (system prompt, tool schemas, board, then the work so far), and run caps count cached input, so a 50K Supervisor cap allowed two calls against a 10-turn limit. The archived Gemini runs of 2026-10-03/04 at 50K, 75K, 100K and 150K all stopped on the cap or the provider quota before the Supervisor created a child task, so no default-cap run ever reached a worker.

- **What it does.** Each default cap is its turn cap times a measured per-call figure: `budget::SUPERVISOR_CALL_TOKENS` = 32,000 (about 25K of context that barely grows, plus 6,144 output), so 10 × 32K = 320K; `budget::WORKER_CALL_TOKENS` = 48,000 (a worker's context grows as it reads and runs things, to about 38K by its 17th turn, plus 8,192 output), so 20 × 48K = 960K, under the 1M budget ceiling. Subagents use the worker default. Dollar caps are unchanged ($0.25, $0.50) and stay the spend limit, with the daily cap above them. A Supervisor CLI override and saved per-task caps still only tighten.
- **Why the worker figure was raised the same evening.** A first cut used 32K for both roles. In the live run that followed, the Supervisor assigned both tasks and one worker finished (`--min`, 20 turns, 574K tokens), but the other stopped after 17 turns at 596,737 tokens because its next reservation reached 643,166 against 640K. Once a worker claims a task the worker caps bound the task's whole life (`engine.rs`, claim_task budget activation), so that task could not continue.
- **Rejected.** Leaving cache reads out of the token count: providers that miss their cache (the archived Gemini runs logged 0 cached tokens) would still stop after two calls, and it changes what "tokens used" means on every task card. Raising only the Supervisor cap: workers would then stop mid-task.
- **What it gives up.** A run that loops can burn up to 320K/960K tokens before the token cap stops it, unless the turn or dollar cap stops it first. On `claude-cli` the measured list price of cache reads is so low that the turn cap is the effective limit.
- **Still open (backlog).** Because a claimed task is bounded by the smaller of the worker default and its own cap, a Supervisor `set_task_budget` resolution can never lift a task past the worker defaults, although the Supervisor's instructions describe raising caps above recorded usage.
- **Proof.** `budget::a_default_run_cap_admits_its_own_turn_limit` replays the logged Supervisor call for every turn of both default runs and the logged worker case (596,737 used, then 46,429 reserved). It fails at the old caps (checked by cutting the per-call figure to 5K, which denies the Supervisor's second call). Live run: see the status snapshot.

## D-035 · QC agents are not offered `bash` — 2026-12-08, mine (Razi delegated the call; ratified by Razi 2026-12-08)

Found in the first full fleet run on `claude-cli`. A QC review subagent (`subagent-qc-dispatcher-…`, role `qc-agent`) called `bash`. `bash` asks for a per-call approval even in Autonomous mode (`tool_executor::autonomous_bash_requires_permission_before_shell_execution`), and the frontend shows prompts only for the open chat session, so nobody saw it: the review stalled for 300 s and the call was refused (logged twice on 2026-12-07, at 16:16 and 18:33 UTC). W9 had withheld `bash` from default workers and their subagents for this reason and left QC with it only because QC was outside that change.

- **What it does.** `recipes::runner::is_unattended_fleet_role` covers `worker-*` and `qc-*`: those recipe runs are not offered `bash`, and neither are subagents they spawn, QC's reviewers included. QC reviews with the typed tools workers use (`project_command`, the git tools, file reads).
- **Not changed.** The Supervisor keeps `bash`, because the interactive assistant runs with the same role (backlog, D-033 entry); its recipe runs can still stall on a `bash` prompt. Surfacing background prompts in the UI is the other half and is not done.
- **Proof.** `withheld_tools_tests` now requires `bash` to be withheld from children of `qc-agent` and `qc-dispatcher`, and fails when the QC clause is removed (checked).

## D-036 · A QC reviewer may run the tests of the task it reviews — 2026-12-08, mine (Razi delegated the call; ratified by Razi 2026-12-08)

Found in the same run as D-035. The QC reviewer protocol requires "Run cargo test (Rust) OR pytest (Python). All tests must pass" and named `bash` for it. `bash` needs a prompt nobody can answer (D-035), and `project_command` refused the reviewer because it needs an in-progress task claimed by the caller's own role (`ToolContext::require_current_task_claim`), which a reviewer never holds. So no reviewer could run a test: the task #8 reviewer read the files, was refused, and stopped without a verdict, and both tasks stayed in `qc_review`. No earlier fleet run reached QC, so this was never exercised.

- **What it does.** `ToolContext::require_qc_review_claim` returns the task in `qc_review` whose `under_review_by` is the caller's session; `spawn_qc_review` writes the reviewer's own subagent id there, so the model cannot pick another task. In `project_command`, role `qc-agent` may run the `test` and `lint` intents with that claim, in the same sandbox as a worker's run. Builds, runs and installs stay with the claiming worker, and so do the file and Git tools (they still require the worker claim). The test or lint itself runs workspace code in the sandbox, as a worker's does, and that code can write inside the workspace. The reviewer protocol names `project_command` instead of `bash`.
- **Not changed.** The QC dispatcher also runs as `qc-agent` but never holds a review claim, so it is still refused. A reviewer testing while a worker edits the same workspace was already possible with the old protocol's intent and is unchanged.
- **Proof.** `project_command::a_qc_reviewer_may_test_only_the_task_it_holds_the_review_claim_on`: the claim resolves for the right session only, a worker has none, a build is refused, a reviewer without the claim is refused, and the claim ends when the task leaves `qc_review`. It fails when the QC branch is disabled (checked). Independent read-only security review before landing (Haiku 5.5, high effort, 2026-12-08): nothing blocking; the model cannot choose its role or session, and the dispatcher's `recipe-…` session never matches a reviewer id. Fixed from it: the comment and this entry had said every file mutation stays with the worker. Backlogged from it: a reviewer's claim outlives a task that leaves and re-enters `qc_review` while that reviewer is alive; a failed `upgrade_qc_claim` leaves the synthetic token, so that reviewer fails closed; reviews run in the shared workspace, so results can include another task's edits.
