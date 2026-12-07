// The Provider trait — common interface for all LLM providers in PA mode.
// Pattern adopted from Goose's Provider trait (goose-main/crates/goose/src/providers/).

use super::types::{CompletionRequest, CompletionResponse, ModelInfo, ProviderStatus, StreamChunk};
use super::usage::ModelCapabilities;
use crate::errors::Result;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;

pub type StreamResult = Pin<Box<dyn Stream<Item = Result<StreamChunk>> + Send>>;

/// Bytes of serialized request per estimated token. Claude, GPT and Llama
/// tokenizers average 3.5 to 4 characters of English or code per token, and
/// JSON escaping only adds bytes, so dividing by 3 errs high for typical
/// prompts.
const ESTIMATE_BYTES_PER_TOKEN: u64 = 3;
/// Added to every estimate for what the serialized request does not show:
/// provider framing, role markers, and the tool protocol the Claude CLI
/// adapter adds to the system prompt.
const ESTIMATE_MARGIN_TOKENS: u64 = 2_048;

/// Estimated input tokens for `request`, from the size of its serialized form
/// (system prompt, messages and tool schemas). See
/// [`Provider::input_token_upper_bound`] for where it is used and what it is
/// not.
pub fn estimate_input_tokens(request: &CompletionRequest) -> u64 {
    let bytes = serde_json::to_vec(request).map_or(u64::MAX, |body| body.len() as u64);
    bytes
        .div_ceil(ESTIMATE_BYTES_PER_TOKEN)
        .saturating_add(ESTIMATE_MARGIN_TOKENS)
}

#[async_trait]
pub trait Provider: Send + Sync {
    /// Provider identifier (e.g. "anthropic", "openai")
    fn id(&self) -> &str;

    /// Human-readable display name
    fn name(&self) -> &str;

    /// All models available from this provider
    fn models(&self) -> Vec<ModelInfo>;

    /// What one **model** can do (`P2-03`).
    ///
    /// Keyed by model rather than by provider, because capability varies
    /// *within* a vendor and a provider-level answer is wrong for most of
    /// them: `claude-sonnet-5` caches above 1,024 tokens while
    /// `claude-opus-5` needs 4,096, and `gpt-5.4` reasons where
    /// `gpt-5.4-nano` does not.
    ///
    /// Defaulted to the shared catalogue, which is keyed by model id and is
    /// the same table `models()` is built from — so an adapter cannot answer
    /// this question differently from how it answers that one.
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        super::catalogue::capabilities_for(model)
    }

    /// The input tokens the run-token budget reserves for this exact request.
    ///
    /// Providers with an authoritative token count (Google's `countTokens`)
    /// override this and return that count. The default is an **estimate**,
    /// not a guaranteed bound: [`estimate_input_tokens`] of the serialized
    /// request, never more than the model's context window. The run ledger
    /// settles every reservation to the usage the provider reports, so an
    /// estimate that is low lets one call overshoot the run cap by its error,
    /// never more.
    ///
    /// It used to reserve the whole context window. Under the fleet's run
    /// caps (Supervisor 50K, worker 100K) that denied every recipe run on a
    /// provider without a count API before it started (D-033). The daily spend
    /// cap does not use this: it still prices the whole window.
    async fn input_token_upper_bound(&self, request: &CompletionRequest) -> Result<u64> {
        let window = self
            .models()
            .into_iter()
            .find(|model| model.id == request.model)
            .map(|model| u64::from(model.context_window))
            .filter(|tokens| *tokens > 0)
            .ok_or_else(|| {
                crate::errors::ArcanaError::Agent(
                    "run-token preflight cannot establish a safe input bound for this model"
                        .to_string(),
                )
            })?;
        Ok(estimate_input_tokens(request).min(window))
    }

    /// Non-streaming completion — used for short tasks, testing
    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse>;

    /// Streaming completion — primary path for agent loop
    async fn stream(&self, request: CompletionRequest) -> Result<StreamResult>;

    /// Test API key validity (cheap API call)
    async fn test_connection(&self) -> Result<ProviderStatus>;
}
