// Claude CLI provider — runs Arcana on the locally installed, signed-in Claude
// Code CLI (`claude -p`), on the user's Claude subscription. D-032.
//
// ── Shape ────────────────────────────────────────────────────────────────────
//
// One provider call is one `claude -p` process:
//
//   * `--tools ""` — none of the CLI's own tools. Arcana's engine runs every
//     tool, behind its own permission cards, sandbox and egress consent.
//   * `--safe-mode`, `--strict-mcp-config`, `--disable-slash-commands` — none
//     of the user's CLAUDE.md, hooks, plugins, skills or MCP servers.
//   * `--no-session-persistence`, an empty temporary working directory, the
//     system prompt in a file there and the transcript on stdin.
//   * `ANTHROPIC_API_KEY` / `ANTHROPIC_AUTH_TOKEN` removed from the child, so a
//     stray key cannot move the call off the subscription onto API billing.
//
// ── Tool calls are prompted, not native ──────────────────────────────────────
//
// The CLI exposes no client-defined tools, so the system prompt lists Arcana's
// tools and asks for `<arcana_tool_call>{"name","arguments"}</arcana_tool_call>`
// blocks. This file turns those blocks into ordinary tool calls and renders
// earlier calls and results back into the transcript. A block inside a code
// fence, inline code or a `>` quotation is text, not a call. A malformed block
// still becomes a call, whose input is the raw text as a JSON *string*, so the
// engine's own `invalid_tool_arguments` reply reaches the model (measured with Haiku 5.5, 2026-12-07: one round
// trip, well-formed call, stopped after the block as instructed).
//
// ── What never leaves this file ──────────────────────────────────────────────
//
// The CLI's stderr and its `result` text on failure can quote the prompt, file
// contents or account details. Neither is echoed into errors or telemetry:
// errors carry a fixed reason, and of stderr the host log gets only its size.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Semaphore;
use tracing::{debug, warn};

use super::traits::{Provider, StreamResult};
use super::types::{
    CompletionRequest, CompletionResponse, MessageContent, ModelInfo, ProviderStatus,
    RequestMessage, StreamChunk, ToolDefinition,
};
use super::usage::{ErrorClass, Usage};
use crate::errors::{ArcanaError, Result};

pub const PROVIDER_ID: &str = "claude-cli";
/// Catalogue ids are `claude-cli/<model>`; the CLI is given `<model>`.
pub const MODEL_PREFIX: &str = "claude-cli/";
/// Overrides where the CLI is looked for (a full path to `claude.exe`).
pub const CLI_PATH_ENV: &str = "ARCANA_CLAUDE_CLI";

const CALL_TIMEOUT: Duration = Duration::from_secs(300);
const STATUS_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_STDOUT_BYTES: usize = 8 * 1024 * 1024;
const MAX_STDERR_BYTES: usize = 64 * 1024;
const MAX_CONCURRENT_CALLS: usize = 4;
/// Measured: `modelUsage[...].maxOutputTokens` for Haiku 5.5 is 128,000.
const MAX_OUTPUT_TOKENS: u32 = 128_000;

const TOOL_OPEN: &str = "<arcana_tool_call>";
const TOOL_CLOSE: &str = "</arcana_tool_call>";

const NOT_FOUND: &str =
    "Claude CLI was not found. Install Claude Code, or set ARCANA_CLAUDE_CLI to the full path of claude.exe.";
const NOT_SIGNED_IN: &str =
    "Claude CLI is not signed in. Run `claude auth login` in a terminal, then try again.";

static CALL_PERMITS: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(MAX_CONCURRENT_CALLS));
static NEXT_CALL_ID: AtomicU64 = AtomicU64::new(1);

// ── Process boundary ─────────────────────────────────────────────────────────

/// One CLI run. Pure data, so the argument list and environment are testable
/// without spawning anything.
#[derive(Debug, Clone)]
pub struct CliInvocation {
    pub args: Vec<String>,
    pub stdin: String,
    pub env_set: Vec<(String, String)>,
    pub env_remove: Vec<String>,
    pub cwd: PathBuf,
}

#[derive(Debug, Clone)]
pub struct CliOutput {
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
}

/// Why a run produced no output to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliRunError {
    NotFound,
    Spawn,
    TimedOut,
    OutputTooLarge,
}

#[async_trait]
pub trait CliRunner: Send + Sync {
    async fn run(
        &self,
        invocation: CliInvocation,
        timeout: Duration,
    ) -> std::result::Result<CliOutput, CliRunError>;
}

/// Find the CLI: `ARCANA_CLAUDE_CLI`, then PATH, then the installer's default
/// `~/.local/bin`. Resolved per call, so installing the CLI while Arcana runs
/// works without a restart.
pub fn resolve_cli() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os(CLI_PATH_ENV) {
        let path = PathBuf::from(explicit);
        return path.is_file().then_some(path);
    }
    #[cfg(windows)]
    let on_path = crate::platform::command::find_on_path("claude", &["exe", "cmd"]);
    #[cfg(unix)]
    let on_path = crate::platform::command::find_unix_program("claude");
    #[cfg(not(any(windows, unix)))]
    let on_path: Option<PathBuf> = None;
    if on_path.is_some() {
        return on_path;
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let name = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    let candidate = Path::new(&home).join(".local").join("bin").join(name);
    candidate.is_file().then_some(candidate)
}

/// The real runner: a hidden child process with bounded output and a deadline.
pub struct ProcessRunner;

#[async_trait]
impl CliRunner for ProcessRunner {
    async fn run(
        &self,
        invocation: CliInvocation,
        timeout: Duration,
    ) -> std::result::Result<CliOutput, CliRunError> {
        let program = resolve_cli().ok_or(CliRunError::NotFound)?;
        let mut command = tokio::process::Command::new(&program);
        command
            .args(&invocation.args)
            .current_dir(&invocation.cwd)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        for key in &invocation.env_remove {
            command.env_remove(key);
        }
        for (key, value) in &invocation.env_set {
            command.env(key, value);
        }
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

        let mut child = command.spawn().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                CliRunError::NotFound
            } else {
                CliRunError::Spawn
            }
        })?;
        let mut stdin = child.stdin.take().ok_or(CliRunError::Spawn)?;
        let stdout = child.stdout.take().ok_or(CliRunError::Spawn)?;
        let stderr = child.stderr.take().ok_or(CliRunError::Spawn)?;
        let input = invocation.stdin.into_bytes();

        let work = async move {
            let write = async move {
                // A child that exits early closes the pipe; its exit status
                // and output say why, so a failed write is not the error.
                let _ = stdin.write_all(&input).await;
                let _ = stdin.shutdown().await;
            };
            let read_out = async move {
                let mut buffer = Vec::new();
                let _ = stdout
                    .take(MAX_STDOUT_BYTES as u64 + 1)
                    .read_to_end(&mut buffer)
                    .await;
                buffer
            };
            let read_err = async move {
                let mut buffer = Vec::new();
                let _ = stderr
                    .take(MAX_STDERR_BYTES as u64)
                    .read_to_end(&mut buffer)
                    .await;
                buffer
            };
            let ((), out, err) = tokio::join!(write, read_out, read_err);
            let status = child.wait().await;
            (out, err, status)
        };

        let (stdout, stderr, status) = tokio::time::timeout(timeout, work)
            .await
            .map_err(|_| CliRunError::TimedOut)?;
        if stdout.len() > MAX_STDOUT_BYTES {
            return Err(CliRunError::OutputTooLarge);
        }
        let exit_code = status.ok().and_then(|status| status.code());
        if exit_code != Some(0) {
            // Size only: stderr can carry prompt or file text that pattern
            // redaction would not catch.
            warn!(
                target: "arcana::provider::claude_cli",
                exit_code = exit_code.unwrap_or(-1),
                stderr_bytes = stderr.len(),
                "Claude CLI exited with an error"
            );
        }
        Ok(CliOutput { exit_code, stdout })
    }
}

// ── Prompt protocol ──────────────────────────────────────────────────────────

const DEFAULT_SYSTEM: &str =
    "You are a coding assistant working in the user's project through a host application.";

const TOOL_PROTOCOL: &str = "# Calling tools

You have tools. The host runs them on the user's machine and sends their results back to you in the next message. You cannot run anything yourself.

To call a tool, write a block exactly like this, containing one JSON object:

<arcana_tool_call>
{\"name\": \"TOOL_NAME\", \"arguments\": {\"param\": \"value\"}}
</arcana_tool_call>

Rules:
- You may write one short sentence before your tool calls. Put each call in its own block.
- After your last block, stop. Do not write or guess the result; it arrives in the next message.
- When you need no tool, answer normally with no block.
- Never put a block inside a code fence or a quotation; such blocks are not executed.";

const TRANSCRIPT_HEADER: &str = "The conversation so far follows. Messages from the user are in <user> blocks, your earlier replies in <assistant> blocks, and tool results from the host in <tool_result> blocks. Write your next reply as the assistant.";

/// Arcana's system prompt, followed by the tool protocol and tool list.
pub fn render_system(system: Option<&str>, tools: &[ToolDefinition]) -> String {
    let mut out = system
        .filter(|text| !text.trim().is_empty())
        .unwrap_or(DEFAULT_SYSTEM)
        .to_string();
    if tools.is_empty() {
        return out;
    }
    out.push_str("\n\n");
    out.push_str(TOOL_PROTOCOL);
    out.push_str("\n\n# Available tools\n");
    for tool in tools {
        out.push_str(&format!(
            "\n## {}\n{}\nArguments (JSON Schema): {}\n",
            tool.name,
            tool.description.trim(),
            tool.input_schema
        ));
    }
    out
}

/// Text from the transcript cannot open or close one of the protocol's own
/// blocks: a file that contains `</tool_result>` must not end the result early,
/// and a tool result that contains a call block must not read as a call.
/// Case-insensitive, so `<USER>` cannot pass for a turn boundary either.
fn neutralize(text: &str) -> String {
    const TAGS: [&str; 4] = ["arcana_tool_call", "tool_result", "assistant", "user"];
    // ASCII lowercasing keeps byte offsets, so a match in `lower` is a match
    // at the same offset in `text`.
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (index, _) in text.match_indices('<') {
        let rest = &lower[index + 1..];
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        if TAGS.iter().any(|tag| rest.starts_with(tag)) {
            out.push_str(&text[last..index]);
            out.push_str("&lt;");
            last = index + 1;
        }
    }
    out.push_str(&text[last..]);
    out
}

fn attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

/// The whole conversation as one prompt, written to the CLI's stdin.
pub fn render_transcript(messages: &[RequestMessage]) -> String {
    let mut out = String::from(TRANSCRIPT_HEADER);
    for message in messages {
        let role = if message.role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        let mut body = String::new();
        let mut results = String::new();
        for block in &message.content {
            match block {
                MessageContent::Text { text } => {
                    if !text.trim().is_empty() {
                        body.push_str(&neutralize(text.trim()));
                        body.push('\n');
                    }
                }
                // Provider-internal reasoning from another provider's turn is
                // not conversation; it is never replayed as text.
                MessageContent::Thinking { .. } => {}
                MessageContent::ToolUse { name, input, .. } => {
                    let call = json!({ "name": name, "arguments": input });
                    body.push_str(&format!(
                        "{TOOL_OPEN}\n{}\n{TOOL_CLOSE}\n",
                        neutralize(&call.to_string())
                    ));
                }
                MessageContent::ToolResult {
                    tool_use_id,
                    name,
                    content,
                    is_error,
                } => {
                    results.push_str(&format!(
                        "\n<tool_result name=\"{}\" id=\"{}\" is_error=\"{}\">\n{}\n</tool_result>\n",
                        attribute(name),
                        attribute(tool_use_id),
                        is_error,
                        neutralize(content)
                    ));
                }
            }
        }
        if !body.is_empty() {
            out.push_str(&format!("\n\n<{role}>\n{body}</{role}>"));
        }
        if !results.is_empty() {
            out.push('\n');
            out.push_str(&results);
        }
    }
    out.push('\n');
    out
}

// ── Reply parsing ────────────────────────────────────────────────────────────

/// One `<arcana_tool_call>` block from the model's reply.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedCall {
    pub name: String,
    /// `Some` when the block held a JSON object with an object (or absent)
    /// `arguments`; `None` when it did not, in which case `raw` is what the
    /// model wrote and the engine answers with `invalid_tool_arguments`.
    pub arguments: Option<Value>,
    pub raw: String,
}

impl ParsedCall {
    /// The argument text handed to the engine as the call's input JSON.
    ///
    /// For an invalid call this is the raw text encoded as a JSON string, never
    /// the raw text itself: a block like `{"name":"write_file","arguments":"x",
    /// "path":"a"}` is itself a JSON object, and passing it through would hand
    /// the tool `{name, arguments, path}` as if it were valid input.
    pub fn input_json(&self) -> String {
        match &self.arguments {
            Some(arguments) => arguments.to_string(),
            None => Value::String(self.raw.clone()).to_string(),
        }
    }
}

/// Byte ranges of fenced code blocks (``` lines), an unclosed fence running to
/// the end of the text.
fn fenced_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut open: Option<usize> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            match open.take() {
                Some(start) => ranges.push((start, offset + line.len())),
                None => open = Some(offset),
            }
        }
        offset += line.len();
    }
    if let Some(start) = open {
        ranges.push((start, text.len()));
    }
    ranges
}

fn parse_call(body: &str) -> ParsedCall {
    let mut trimmed = body.trim();
    // A model that wraps the JSON in its own fence inside the block.
    if trimmed.starts_with("```") {
        trimmed = trimmed
            .split_once('\n')
            .map_or("", |(_, rest)| rest)
            .trim_end()
            .trim_end_matches("```")
            .trim();
    }
    let raw = trimmed.to_string();
    if let Ok(Value::Object(object)) = serde_json::from_str::<Value>(trimmed) {
        let name = object
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let arguments = match object.get("arguments").or_else(|| object.get("input")) {
            None | Some(Value::Null) => Some(json!({})),
            Some(value @ Value::Object(_)) => Some(value.clone()),
            Some(_) => None,
        };
        if !name.is_empty() {
            return ParsedCall {
                name,
                arguments,
                raw,
            };
        }
    }
    ParsedCall {
        name: extract_name(trimmed).unwrap_or_else(|| "unknown_tool".to_string()),
        arguments: None,
        raw,
    }
}

/// `"name": "<value>"` from text that is not valid JSON.
fn extract_name(text: &str) -> Option<String> {
    let after_key = &text[text.find("\"name\"")? + "\"name\"".len()..];
    let after_colon = after_key.trim_start().strip_prefix(':')?.trim_start();
    let value = after_colon.strip_prefix('"')?;
    let name = &value[..value.find('"')?];
    (!name.is_empty()).then(|| name.to_string())
}

/// Split the reply into its visible text and its tool calls.
pub fn parse_reply(text: &str) -> (String, Vec<ParsedCall>) {
    let fences = fenced_ranges(text);
    // A block quoted rather than written: inside a fenced block, inside inline
    // code (an odd number of backticks earlier on its line) or on a `>` line.
    let quoted = |index: usize| {
        let line_start = text[..index].rfind('\n').map_or(0, |at| at + 1);
        let prefix = &text[line_start..index];
        fences.iter().any(|(s, e)| index >= *s && index < *e)
            || prefix.matches('`').count() % 2 == 1
            || prefix.trim_start().starts_with('>')
    };
    let mut visible = String::new();
    let mut calls = Vec::new();
    let mut cursor = 0;
    let mut search = 0;
    while let Some(found) = text[search..].find(TOOL_OPEN) {
        let start = search + found;
        if quoted(start) {
            search = start + TOOL_OPEN.len();
            continue;
        }
        visible.push_str(&text[cursor..start]);
        let body_start = start + TOOL_OPEN.len();
        let (body_end, next) = match text[body_start..].find(TOOL_CLOSE) {
            Some(close) => (body_start + close, body_start + close + TOOL_CLOSE.len()),
            None => (text.len(), text.len()),
        };
        calls.push(parse_call(&text[body_start..body_end]));
        cursor = next;
        search = next;
    }
    visible.push_str(&text[cursor..]);
    (visible.trim().to_string(), calls)
}

// ── CLI result ───────────────────────────────────────────────────────────────

/// What one successful CLI call produced, in Arcana's terms.
#[derive(Debug, Clone)]
pub struct CliReply {
    pub message_id: String,
    pub text: String,
    pub calls: Vec<(String, ParsedCall)>,
    pub stop_reason: String,
    pub usage: Usage,
}

fn as_u32(value: Option<&Value>) -> u32 {
    value
        .and_then(Value::as_u64)
        .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX))
}

fn classified(class: ErrorClass, message: &str) -> ArcanaError {
    ArcanaError::ProviderClassified {
        class,
        message: message.to_string(),
    }
}

/// Classify a failed CLI result. The `result` text is inspected, never
/// returned.
fn classify_failure(status: Option<i64>, result: &str) -> ArcanaError {
    let lower = result.to_ascii_lowercase();
    let signed_out = status == Some(401)
        || lower.contains("not logged in")
        || lower.contains("/login")
        || lower.contains("auth login")
        || lower.contains("invalid api key")
        || lower.contains("oauth token");
    if signed_out {
        return classified(ErrorClass::Fatal, NOT_SIGNED_IN);
    }
    if lower.contains("usage limit") || lower.contains("limit reached") {
        return classified(
            ErrorClass::QuotaExhausted,
            "Claude CLI: the subscription's usage limit is reached. It resets on its own; try again later.",
        );
    }
    match status {
        Some(429) => classified(ErrorClass::Retryable, "Claude CLI: rate limited (429)."),
        Some(529) => classified(
            ErrorClass::Overloaded,
            "Claude CLI: the model is overloaded (529).",
        ),
        Some(code) if (500..600).contains(&code) => classified(
            ErrorClass::Retryable,
            &format!("Claude CLI: the service returned {code}."),
        ),
        _ if lower.contains("overloaded") => classified(
            ErrorClass::Overloaded,
            "Claude CLI: the model is overloaded.",
        ),
        Some(code) => classified(
            ErrorClass::Fatal,
            &format!("Claude CLI call failed (status {code})."),
        ),
        None => classified(ErrorClass::Fatal, "Claude CLI call failed."),
    }
}

/// Read the CLI's `--output-format json` result.
pub fn parse_cli_output(output: &CliOutput) -> Result<CliReply> {
    let text = String::from_utf8_lossy(&output.stdout);
    let text = text.trim_start_matches('\u{feff}').trim();
    // The result is one JSON object; anything printed before it (a warning
    // line) is skipped by taking the last line that parses.
    let value = serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_object)
        .or_else(|| {
            text.lines()
                .rev()
                .find_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
                .filter(Value::is_object)
        })
        .ok_or_else(|| {
            classified(
                ErrorClass::Fatal,
                &format!(
                    "Claude CLI returned output Arcana could not read (exit code {}).",
                    output.exit_code.unwrap_or(-1)
                ),
            )
        })?;

    let result = value
        .get("result")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let is_error = value
        .get("is_error")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || value
            .get("subtype")
            .and_then(Value::as_str)
            .is_some_and(|subtype| subtype != "success");
    if is_error || result.starts_with("Claude AI usage limit reached") {
        let status = value.get("api_error_status").and_then(Value::as_i64);
        return Err(classify_failure(status, result));
    }

    let usage_value = value.get("usage");
    let field = |name: &str| as_u32(usage_value.and_then(|usage| usage.get(name)));
    // Thinking tokens are inside `output_tokens` (three measured calls price
    // exactly with them included), so `reasoning` stays zero rather than
    // billing them twice.
    let usage = Usage {
        input: field("input_tokens"),
        cached_read: field("cache_read_input_tokens"),
        cache_write: field("cache_creation_input_tokens"),
        output: field("output_tokens"),
        reasoning: 0,
        tool: 0,
    };

    let (text, parsed) = parse_reply(result);
    let calls: Vec<(String, ParsedCall)> = parsed
        .into_iter()
        .map(|call| {
            let id = format!(
                "cli-{}-{}",
                call.name,
                NEXT_CALL_ID.fetch_add(1, Ordering::Relaxed)
            );
            (id, call)
        })
        .collect();
    let stop_reason = match value.get("stop_reason").and_then(Value::as_str) {
        Some("max_tokens") => "max_tokens",
        _ if !calls.is_empty() => "tool_use",
        _ => "end_turn",
    }
    .to_string();
    let message_id = value
        .get("uuid")
        .or_else(|| value.get("session_id"))
        .and_then(Value::as_str)
        .map_or_else(|| "cli-message".to_string(), str::to_string);

    Ok(CliReply {
        message_id,
        text,
        calls,
        stop_reason,
        usage,
    })
}

fn run_error(error: CliRunError) -> ArcanaError {
    match error {
        CliRunError::NotFound => classified(ErrorClass::Fatal, NOT_FOUND),
        CliRunError::Spawn => classified(ErrorClass::Fatal, "Claude CLI could not be started."),
        // Not retried: a retry is another five-minute call.
        CliRunError::TimedOut => classified(
            ErrorClass::Fatal,
            &format!(
                "Claude CLI did not answer within {} seconds.",
                CALL_TIMEOUT.as_secs()
            ),
        ),
        CliRunError::OutputTooLarge => classified(
            ErrorClass::Fatal,
            "Claude CLI returned more output than Arcana accepts.",
        ),
    }
}

// ── Provider ─────────────────────────────────────────────────────────────────

/// Variables that would move the call off the signed-in subscription: an API
/// key or token (API billing), or another endpoint or cloud that would receive
/// the prompt and the subscription token.
fn removed_env() -> Vec<String> {
    [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_BASE_URL",
        "ANTHROPIC_CUSTOM_HEADERS",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
    ]
    .iter()
    .map(|name| (*name).to_string())
    .collect()
}

pub struct ClaudeCliProvider {
    runner: Arc<dyn CliRunner>,
}

impl Default for ClaudeCliProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl ClaudeCliProvider {
    pub fn new() -> Self {
        Self {
            runner: Arc::new(ProcessRunner),
        }
    }

    pub fn with_runner(runner: Arc<dyn CliRunner>) -> Self {
        Self { runner }
    }

    /// The argument list, stdin and environment for one completion. The system
    /// prompt is written to `workdir`.
    pub fn build_invocation(request: &CompletionRequest, workdir: &Path) -> Result<CliInvocation> {
        // Only a catalogued id reaches the command line.
        let model = request
            .model
            .strip_prefix(MODEL_PREFIX)
            .filter(|_| crate::provider::catalogue::entry(&request.model).is_some())
            .ok_or_else(|| {
                classified(
                    ErrorClass::Fatal,
                    &format!("'{}' is not a Claude CLI model.", request.model),
                )
            })?;
        let system_path = workdir.join("system.txt");
        std::fs::write(
            &system_path,
            render_system(request.system.as_deref(), &request.tools),
        )
        .map_err(|_| classified(ErrorClass::Fatal, "Could not prepare the Claude CLI call."))?;
        let max_output = request.max_tokens.clamp(1, MAX_OUTPUT_TOKENS);
        Ok(CliInvocation {
            args: [
                "-p",
                "--model",
                model,
                "--output-format",
                "json",
                "--tools",
                "",
                "--safe-mode",
                "--strict-mcp-config",
                "--no-session-persistence",
                "--disable-slash-commands",
                "--system-prompt-file",
            ]
            .iter()
            .map(|arg| (*arg).to_string())
            .chain(std::iter::once(system_path.to_string_lossy().into_owned()))
            .collect(),
            stdin: render_transcript(&request.messages),
            env_set: vec![
                ("DISABLE_AUTOUPDATER".into(), "1".into()),
                (
                    "CLAUDE_CODE_MAX_OUTPUT_TOKENS".into(),
                    max_output.to_string(),
                ),
            ],
            env_remove: removed_env(),
            cwd: workdir.to_path_buf(),
        })
    }

    async fn call(&self, request: &CompletionRequest) -> Result<CliReply> {
        let _permit = CALL_PERMITS
            .acquire()
            .await
            .map_err(|_| classified(ErrorClass::Fatal, "Claude CLI calls are shut down."))?;
        let workdir = tempfile::Builder::new()
            .prefix("arcana-claude-cli-")
            .tempdir()
            .map_err(|_| classified(ErrorClass::Fatal, "Could not prepare the Claude CLI call."))?;
        let invocation = Self::build_invocation(request, workdir.path())?;
        debug!(
            "Claude CLI call: model={} prompt_bytes={}",
            request.model,
            invocation.stdin.len()
        );
        let output = self
            .runner
            .run(invocation, CALL_TIMEOUT)
            .await
            .map_err(run_error)?;
        parse_cli_output(&output)
    }
}

/// The reply as the stream the engine consumes: text in block 0, one block per
/// tool call, then usage and the stop reason.
pub fn reply_chunks(reply: &CliReply) -> Vec<StreamChunk> {
    let mut chunks = Vec::new();
    if !reply.text.is_empty() {
        chunks.push(StreamChunk::TextDelta {
            text: reply.text.clone(),
            block_index: 0,
        });
    }
    for (offset, (id, call)) in reply.calls.iter().enumerate() {
        let block_index = offset as u64 + 1;
        chunks.push(StreamChunk::ToolUseStart {
            id: id.clone(),
            name: call.name.clone(),
            block_index,
            opaque: None,
        });
        chunks.push(StreamChunk::ToolInputDelta {
            block_index,
            partial_json: call.input_json(),
        });
    }
    chunks.push(StreamChunk::MessageDelta {
        stop_reason: reply.stop_reason.clone(),
        usage: reply.usage,
    });
    chunks.push(StreamChunk::Done);
    chunks
}

#[async_trait]
impl Provider for ClaudeCliProvider {
    fn id(&self) -> &str {
        PROVIDER_ID
    }

    fn name(&self) -> &str {
        "Claude CLI"
    }

    fn models(&self) -> Vec<ModelInfo> {
        crate::provider::catalogue::models_for(PROVIDER_ID)
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        let reply = self.call(&request).await?;
        let mut content = Vec::new();
        if !reply.text.is_empty() {
            content.push(MessageContent::Text {
                text: reply.text.clone(),
            });
        }
        for (id, call) in &reply.calls {
            content.push(MessageContent::ToolUse {
                id: id.clone(),
                name: call.name.clone(),
                input: call
                    .arguments
                    .clone()
                    .unwrap_or_else(|| Value::String(call.raw.clone())),
                opaque: None,
            });
        }
        Ok(CompletionResponse {
            message_id: reply.message_id,
            content,
            stop_reason: reply.stop_reason,
            usage: reply.usage,
            model: request.model,
        })
    }

    async fn stream(&self, request: CompletionRequest) -> Result<StreamResult> {
        // The CLI answers once, at the end; the parsed reply is replayed as
        // chunks so the engine's single streaming path serves this provider.
        let reply = self.call(&request).await?;
        Ok(Box::pin(futures::stream::iter(
            reply_chunks(&reply).into_iter().map(Ok),
        )))
    }

    async fn test_connection(&self) -> Result<ProviderStatus> {
        let Ok(workdir) = tempfile::Builder::new()
            .prefix("arcana-claude-cli-")
            .tempdir()
        else {
            return Ok(ProviderStatus::Error(
                "Could not check the Claude CLI".into(),
            ));
        };
        let invocation = CliInvocation {
            args: vec!["auth".into(), "status".into()],
            stdin: String::new(),
            env_set: vec![("DISABLE_AUTOUPDATER".into(), "1".into())],
            env_remove: removed_env(),
            cwd: workdir.path().to_path_buf(),
        };
        let output = match self.runner.run(invocation, STATUS_TIMEOUT).await {
            Ok(output) => output,
            Err(CliRunError::NotFound) => return Ok(ProviderStatus::Error(NOT_FOUND.into())),
            Err(_) => return Ok(ProviderStatus::Error("Claude CLI did not answer".into())),
        };
        // `auth status` prints account details (email, organisation). Only the
        // one boolean is read; nothing else leaves this function.
        let text = String::from_utf8_lossy(&output.stdout);
        let logged_in = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}').trim())
            .ok()
            .and_then(|value| value.get("loggedIn").and_then(Value::as_bool));
        Ok(match logged_in {
            Some(true) => ProviderStatus::Connected,
            Some(false) => ProviderStatus::Error(NOT_SIGNED_IN.into()),
            None => ProviderStatus::Error("Claude CLI returned an unreadable status".into()),
        })
    }
}

#[cfg(test)]
#[path = "claude_cli_tests.rs"]
mod claude_cli_tests;
