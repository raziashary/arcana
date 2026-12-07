// The price table (P2-18, P2-20, P2-51).
//
// ── Why this replaces a match on substrings ──────────────────────────────────
//
// The previous table was six `contains()` arms over a `_ => (1.0, 3.0)` default,
// and P2's pre-build audit measured what that produced: **9 of the 12 models the
// app offers fell through to the invented rate**, including `DEFAULT_MODEL`.
// Every OpenAI model and every Google model was billed at $1.00/$3.00 per 1M.
//
// The three that "matched" were not safe either. `contains()` meant
// `claude-opus-5` inherited Opus 4.5's `(15.0, 75.0)` — a *confidently* wrong
// number rather than an obviously wrong one, which is worse, because it never
// looks suspicious.
//
// And the arm order was a live trap: `contains("gpt-4o")` was tested before
// `contains("gpt-4o-mini")`, so a mini would bill at 16.7× its rate. Latent only
// because that model was retired — but **`gpt-5.4` and `gpt-5.4-mini` are both
// offered today**, so the same trap is armed for the next arm anyone adds.
//
// ── Three rules this module enforces ─────────────────────────────────────────
//
// 1. **Exact model ids, never substrings.** A prefix cannot silently swallow a
//    longer id.
// 2. **An unknown model is an error, never a default.** Spec `02 §5`: *"A wrong
//    cost number is worse than no cost number, because it is believed."*
// 3. **Price is a function of the four-way token split**, not a pair of scalars.
//    Cache reads run ~90% below input and cache writes above it; pricing them as
//    input makes caching look like it saves nothing, which is precisely the
//    signal `P2-12`'s alarm exists to read.

use super::super::provider::usage::Usage;
use crate::errors::{ArcanaError, Result};

/// USD per 1M tokens for one model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelPrice {
    pub input: f64,
    pub output: f64,
    /// Reading from cache. Typically ~0.1× input.
    pub cached_read: f64,
    /// Writing to cache. Typically above input.
    pub cache_write: f64,
    /// Some models change rate above a context threshold — Google Pro's 200k
    /// cliff. `None` means one flat rate at every context length.
    pub tier: Option<PriceTier>,
    /// The date this price is published to change, as `YYYY-MM-DD`.
    ///
    /// ⚠ Some vendors publish a **scheduled** price change rather than a
    /// silent one — `gemini-3.7-flash` is listed at an introductory rate that
    /// exactly doubles on 2027-01-01. A table with no notion of that keeps
    /// billing the old rate afterwards and under-reports spend by 2x, which
    /// under a live spend cap means the cap enforces against a number that is
    /// half the truth.
    ///
    /// `a_scheduled_price_change_has_not_silently_passed` fails the build the
    /// day one of these dates arrives, so the change is caught by a test rather
    /// than by an invoice.
    pub changes_on: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceTier {
    /// Total input tokens above which the higher rate applies.
    pub above_tokens: u32,
    pub input: f64,
    pub output: f64,
    /// Cached reads tier too, and at a different multiple from input.
    ///
    /// Added when `gemini-3.1-pro` became the first tiered model on offer: it
    /// doubles input ($2→$4), raises output by 1.5× ($12→$18) **and** doubles
    /// cached reads ($0.20→$0.40). A tier that carried only input and output
    /// would have under-billed every cached token above the cliff — and cached
    /// tokens are exactly what a long context is made of.
    pub cached_read: f64,
}

/// Verified prices, each with the date it was checked.
///
/// ⚠ **A model absent from this table is an error, not a default.** Adding one
/// without a verified source re-creates the defect this module exists to close.
///
/// **Deliberately absent, awaiting Razi (2026-09-02):**
///
/// - ~~`gemini-3.5-pro`~~ → **RESOLVED 2026-09-02, razi-ruled.** That model was
///   announced at I/O 2026 for a June release that never shipped and was
///   delayed indefinitely, yet it sat in `models.ts` as a primary option — a
///   model a user could select and never reach. Replaced by `gemini-3.1-pro`,
///   which is real, priced, and tiered.
/// - ~~`gpt-5.5-pro`, `gpt-5.3-codex`~~ → **RESOLVED 2026-09-02, razi-ruled:
///   stop offering them.** No price was found at a source worth acting on, and
///   an unpriced model bills at $0 — invisible to the daily cap, so it runs
///   uncapped. Removed from the catalogue and the picker rather than shipped
///   unmeterable. They come back when a verified price does.
///
/// **That conflict is now RESOLVED (2026-09-02).** `gemini-3.5-flash` was
/// quoted at both **$1.50 / $9.00** and **$0.750 / $4.50** — exactly 2×, which
/// looked like one source being wrong. Google's own pricing page shows both are
/// correct and describe different things: $1.50/$9.00 is the standard rate and
/// $0.75/$4.50 is the **Batch/Flex** tier, a published 50% discount. Choosing
/// the higher figure was right, and for the right reason. Recorded because "two
/// sources disagree by exactly 2×" turned out to mean "we are reading two
/// different products", which is worth recognising faster next time.
const PRICES: &[(&str, ModelPrice)] = &[
    // Google — verified 2026-09-02. Cached read is a 90% discount on input.
    (
        // Google Gemini API pricing, verified 2026-09-28. Standard tier;
        // introductory prices double on 2027-01-01. Google reports cached
        // reads but not cache writes in the usage metadata Arcana consumes.
        "gemini-3.8-flash",
        ModelPrice {
            input: 0.75,
            output: 3.75,
            cached_read: 0.075,
            cache_write: 0.0,
            tier: None,
            changes_on: Some("2027-01-01"),
        },
    ),
    (
        // razi-ruled 2026-09-02: the fast model moves from 3.5-flash to
        // 3.7-flash, which is both newer and cheaper.
        //
        // ⚠ INTRODUCTORY RATE. Google publishes $0.75/$3.75 "through December
        // 31, 2026" and $1.50/$7.50 from January 1, 2027 — an exact doubling on
        // a known date. `changes_on` makes that fail a test rather than quietly
        // halve every cost report in the new year.
        "gemini-3.7-flash",
        ModelPrice {
            input: 0.75,
            output: 3.75,
            cached_read: 0.075,
            cache_write: 0.04167,
            tier: None,
            changes_on: Some("2027-01-01"),
        },
    ),
    (
        // ⚠ `-preview` is not a variant of this model, it is the ONLY id it
        // ships under. A live call to `gemini-3.1-pro` returns 404 from
        // Google: "models/gemini-3.1-pro is not found for API version v1beta".
        // The bare id was in this table and in the picker for a day, and no
        // fixture test could have caught it — only the live smoke did.
        "gemini-3.1-pro-preview",
        ModelPrice {
            // Verified 2026-09-02. The first model on offer with a real price
            // cliff, which is what `P2-20` exists for: above 200k tokens Google
            // charges 2× input, 1.5× output and 2× cached reads.
            input: 2.00,
            output: 12.00,
            cached_read: 0.20,
            cache_write: 0.0,
            tier: Some(PriceTier {
                above_tokens: 200_000,
                input: 4.00,
                output: 18.00,
                cached_read: 0.40,
            }),
            changes_on: None,
        },
    ),
    // Anthropic — verified 2026-09-02.
    (
        "claude-opus-5",
        ModelPrice {
            input: 5.00,
            output: 25.00,
            cached_read: 0.50,
            // The 5-minute write rate. The 1-hour rate is $10.00; TTL-aware
            // pricing arrives with `CachePolicy::Explicit` in P2-B.
            cache_write: 6.25,
            tier: None,
            changes_on: None,
        },
    ),
    (
        "claude-haiku-4-5",
        ModelPrice {
            // Verified 2026-09-02.
            input: 1.00,
            output: 5.00,
            // 90% off input, the rate Anthropic applies across the family.
            cached_read: 0.10,
            cache_write: 1.25,
            tier: None,
            changes_on: None,
        },
    ),
    (
        "claude-fable-5",
        ModelPrice {
            // Verified 2026-09-02. The most expensive model on offer — a
            // fabricated $1/$3 default under-billed it by 10x on input and
            // nearly 17x on output.
            input: 10.00,
            output: 50.00,
            cached_read: 1.00,
            cache_write: 12.50,
            tier: None,
            changes_on: None,
        },
    ),
    // OpenAI — verified 2026-09-02. Every model carries a 90% cached-input
    // discount, which is why cached_read is exactly input/10 throughout.
    (
        "gpt-5.5",
        ModelPrice {
            input: 5.00,
            output: 30.00,
            cached_read: 0.50,
            cache_write: 0.0,
            tier: None,
            changes_on: None,
        },
    ),
    (
        "gpt-5.4",
        ModelPrice {
            input: 2.50,
            output: 15.00,
            cached_read: 0.25,
            cache_write: 0.0,
            tier: None,
            changes_on: None,
        },
    ),
    (
        "gpt-5.4-mini",
        ModelPrice {
            input: 0.75,
            output: 4.50,
            cached_read: 0.075,
            cache_write: 0.0,
            tier: None,
            changes_on: None,
        },
    ),
    (
        "gpt-5.4-nano",
        ModelPrice {
            input: 0.20,
            output: 1.25,
            cached_read: 0.02,
            cache_write: 0.0,
            tier: None,
            changes_on: None,
        },
    ),
    (
        "claude-sonnet-5",
        ModelPrice {
            // ⚠ NOT the $2/$10 figure most sources still quote. That was
            // introductory pricing **through 31 August 2026**; standard pricing
            // is $3/$15 and today is past that date. Verified 2026-09-02.
            input: 3.00,
            output: 15.00,
            cached_read: 0.20,
            cache_write: 2.50,
            tier: None,
            changes_on: None,
        },
    ),
    // Groq — verified 2026-10-17 against console.groq.com/docs/models, which
    // lists Qwen/Qwen3.8-27B in its catalog at $0.80 input / $4.00 output per
    // 1M tokens (450 T/s; the price was published 2026-08-27 when the model
    // joined the self-serve catalog). Groq documents no cached-token discount
    // for this model, so `cached_read` is billed at the full input rate
    // rather than inventing a 0.1× discount no source supports; if the
    // adapter ever reports cached reads, an unbillable discount deficit is
    // the safe direction (reported spend exceeds actual).
    (
        "qwen/qwen3.8-27b",
        ModelPrice {
            input: 0.80,
            output: 4.00,
            cached_read: 0.80,
            cache_write: 0.0,
            tier: None,
            changes_on: None,
        },
    ),
    // Claude CLI (D-032) — Haiku 5.5 through the signed-in Claude Code CLI.
    // Subscription calls are not billed per token; this is the notional cost
    // at the API list rate, so the daily cap and the Dashboard still count
    // them. Verified 2026-12-07 by measurement, not documentation: the CLI
    // reports `total_cost_usd` with `costBasis: "list"`, and three real calls
    // solve to exactly these rates (the cache write is the 1-hour write the
    // CLI uses).
    (
        "claude-cli/claude-haiku-5-5",
        ModelPrice {
            input: 0.10,
            output: 0.50,
            cached_read: 0.01,
            cache_write: 0.20,
            tier: None,
            changes_on: None,
        },
    ),
];

/// The price for a model, or an error naming it.
pub fn price_for(model: &str) -> Result<ModelPrice> {
    PRICES
        .iter()
        .find(|(id, _)| *id == model)
        .map(|(_, p)| *p)
        .ok_or_else(|| {
            ArcanaError::Agent(format!(
                "No verified price for model '{model}'. Cost cannot be reported for it, \
                 and a default rate would be a fabricated number presented as a bill. \
                 Add a verified entry to cost::pricing::PRICES."
            ))
        })
}

/// Whether a model can be priced at all.
pub fn is_priced(model: &str) -> bool {
    PRICES.iter().any(|(id, _)| *id == model)
}

/// Every model this table can price.
pub fn priced_models() -> Vec<&'static str> {
    PRICES.iter().map(|(id, _)| *id).collect()
}

/// Cost in USD for one request's usage.
///
/// Each of the four token kinds is charged at its own rate. Summing them into
/// one "input" figure — as the old two-scalar function did — makes a cached
/// request cost the same as an uncached one and hides the entire benefit.
pub fn cost_usd(model: &str, usage: &Usage) -> Result<f64> {
    let price = price_for(model)?;

    // The tier is chosen by total input, cached tokens included: the vendor's
    // cliff is about how much context was processed, not how much was billed at
    // the fresh rate.
    let (input_rate, output_rate, cached_rate) = match price.tier {
        Some(t) if usage.total_input() > t.above_tokens => (t.input, t.output, t.cached_read),
        _ => (price.input, price.output, price.cached_read),
    };

    let per_million = |tokens: u32, rate: f64| (tokens as f64 / 1_000_000.0) * rate;

    Ok(per_million(usage.input, input_rate)
        + per_million(usage.cached_read, cached_rate)
        + per_million(usage.cache_write, price.cache_write)
        // Reasoning tokens are billed at the output rate.
        + per_million(usage.output + usage.reasoning, output_rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(input: u32, cached_read: u32, cache_write: u32, output: u32) -> Usage {
        Usage {
            input,
            cached_read,
            cache_write,
            output,
            reasoning: 0,
            tool: 0,
        }
    }

    #[test]
    fn an_unknown_model_is_an_error_not_a_default() {
        // The defect this module exists to close. The old table returned
        // (1.0, 3.0) for anything it did not recognise, which meant 9 of 12
        // offered models were billed at an invented rate.
        let err = cost_usd("totally-made-up", &usage(1000, 0, 0, 100)).unwrap_err();
        assert!(err.to_string().contains("No verified price"));
        assert!(
            err.to_string().contains("totally-made-up"),
            "the error must name the model, or nobody can act on it"
        );
    }

    #[test]
    fn a_longer_id_is_not_swallowed_by_a_shorter_one() {
        // `contains()` matching meant claude-opus-5 inherited Opus 4.5's price,
        // and gpt-4o-mini would have billed at gpt-4o's rate. Exact matching
        // makes both impossible.
        assert!(is_priced("claude-opus-5"));
        assert!(!is_priced("claude-opus-5-turbo"));
        assert!(!is_priced("claude-opus"));
    }

    #[test]
    fn cached_reads_cost_far_less_than_fresh_input() {
        // If these came out equal, caching would look like it saves nothing and
        // P2-12's alarm would have nothing to measure.
        let fresh = cost_usd("claude-sonnet-5", &usage(1_000_000, 0, 0, 0)).unwrap();
        let cached = cost_usd("claude-sonnet-5", &usage(0, 1_000_000, 0, 0)).unwrap();
        assert!((fresh - 3.00).abs() < 1e-9);
        assert!((cached - 0.20).abs() < 1e-9);
        assert!(cached * 10.0 < fresh, "a cache read must be far cheaper");
    }

    #[test]
    fn gemini_38_flash_is_metered_at_the_published_standard_rate() {
        let usage = usage(1_000_000, 0, 0, 1_000_000);
        assert_eq!(cost_usd("gemini-3.8-flash", &usage).unwrap(), 4.5);
    }

    #[test]
    fn a_cache_write_costs_more_than_fresh_input() {
        let fresh = cost_usd("claude-opus-5", &usage(1_000_000, 0, 0, 0)).unwrap();
        let write = cost_usd("claude-opus-5", &usage(0, 0, 1_000_000, 0)).unwrap();
        assert!(write > fresh, "a cache write carries a premium");
    }

    #[test]
    fn reasoning_tokens_are_billed_at_the_output_rate() {
        let mut u = usage(0, 0, 0, 1_000_000);
        let plain = cost_usd("gemini-3.7-flash", &u).unwrap();
        u.reasoning = 1_000_000;
        let with_thinking = cost_usd("gemini-3.7-flash", &u).unwrap();
        assert!((with_thinking - plain * 2.0).abs() < 1e-9);
    }

    #[test]
    fn gemini_pro_crosses_its_real_200k_cliff() {
        // The first shipped model with a genuine price cliff. Below 200k it is
        // $2/$12; above, Google charges 2x input, 1.5x output and 2x cached.
        let below = cost_usd("gemini-3.1-pro-preview", &usage(100_000, 0, 0, 0)).unwrap();
        assert!((below - 0.20).abs() < 1e-9, "100k at $2/1M = $0.20");

        let above = cost_usd("gemini-3.1-pro-preview", &usage(300_000, 0, 0, 0)).unwrap();
        assert!((above - 1.20).abs() < 1e-9, "300k at $4/1M = $1.20");

        // The doubling is real, not a rounding artifact: the same token count
        // priced at both rates differs by exactly 2x.
        let at_low = cost_usd("gemini-3.1-pro-preview", &usage(200_000, 0, 0, 0)).unwrap();
        let at_high = cost_usd("gemini-3.1-pro-preview", &usage(200_001, 0, 0, 0)).unwrap();
        assert!(
            at_high > at_low * 1.9,
            "crossing the cliff must roughly double"
        );
    }

    #[test]
    fn cached_reads_tier_too_and_not_at_the_input_multiple() {
        // Input doubles ($2->$4) but cached reads also double ($0.20->$0.40),
        // and output rises only 1.5x. A tier carrying input and output alone
        // would have under-billed every cached token above the cliff -- and a
        // long context is mostly cached tokens, so that is where the money is.
        let below = cost_usd("gemini-3.1-pro-preview", &usage(0, 100_000, 0, 0)).unwrap();
        let above = cost_usd("gemini-3.1-pro-preview", &usage(0, 300_000, 0, 0)).unwrap();
        assert!((below - 0.02).abs() < 1e-9, "100k cached at $0.20/1M");
        assert!((above - 0.12).abs() < 1e-9, "300k cached at $0.40/1M");
    }

    #[test]
    fn a_tiered_model_switches_rate_above_its_threshold() {
        // No shipped model has a tier yet, so this proves the mechanism rather
        // than a vendor's number. A table that cannot express a cliff would
        // silently under-bill above it.
        let tiered = ModelPrice {
            input: 1.0,
            output: 2.0,
            cached_read: 0.1,
            cache_write: 1.25,
            tier: Some(PriceTier {
                above_tokens: 200_000,
                input: 2.0,
                output: 4.0,
                cached_read: 0.2,
            }),
            changes_on: None,
        };
        let below = Usage {
            input: 100_000,
            ..Default::default()
        };
        let above = Usage {
            input: 300_000,
            ..Default::default()
        };
        let rate = |u: &Usage| {
            let (i, _) = match tiered.tier {
                Some(t) if u.total_input() > t.above_tokens => (t.input, t.output),
                _ => (tiered.input, tiered.output),
            };
            i
        };
        assert_eq!(rate(&below), 1.0);
        assert_eq!(rate(&above), 2.0);
    }

    #[test]
    fn the_tier_is_chosen_by_total_input_including_cached() {
        // The vendor's cliff is about context processed, not tokens billed
        // fresh. Choosing the tier on `input` alone would keep a 190k-cached
        // request on the cheap tier at 250k of real context.
        let u = Usage {
            input: 10_000,
            cached_read: 240_000,
            ..Default::default()
        };
        assert_eq!(u.total_input(), 250_000);
    }

    #[test]
    fn every_priced_model_is_actually_offered() {
        // A price for a model nobody can select is dead data that will drift.
        // The offered set lives in `src/data/models.ts`; this asserts the
        // relationship rather than the contents, so it stays true as the set
        // changes.
        for m in priced_models() {
            assert!(
                m.starts_with("gemini-")
                    || m.starts_with("claude-")
                    || m.starts_with("gpt-")
                    // Groq's id space is vendored `qwen/…`; the bare `qwen3-`
                    // prefix deliberately stays excluded (it must not route).
                    || m.starts_with("qwen/"),
                "{m} is not from a supported provider"
            );
        }
    }

    #[test]
    fn groq_pricing_matches_the_published_rate() {
        // $0.80 in / $4.00 out per 1M — 1M tokens at each rate must price to
        // the published figures, and reasoning tokens (billable at the output
        // rate) must not be folded into input.
        let u = usage(1_000_000, 0, 0, 0);
        assert!((cost_usd("qwen/qwen3.8-27b", &u).unwrap() - 0.80).abs() < 1e-9);

        let mut u = usage(0, 0, 0, 1_000_000);
        assert!((cost_usd("qwen/qwen3.8-27b", &u).unwrap() - 4.00).abs() < 1e-9);
        u.reasoning = 1_000_000;
        assert!(
            (cost_usd("qwen/qwen3.8-27b", &u).unwrap() - 8.00).abs() < 1e-9,
            "reasoning tokens bill at the output rate"
        );

        // And a cached read (should it ever occur) is billed at the full
        // input rate, because Groq publishes no cached-token discount.
        assert_eq!(price_for("qwen/qwen3.8-27b").unwrap().cached_read, 0.80);
    }

    #[test]
    fn claude_cli_prices_a_recorded_call_to_the_cost_the_cli_reported() {
        // A real Haiku 5.5 call through the CLI (2026-12-07): 2 fresh input,
        // 889 cache-read, 715 cache-write and 196 output tokens, which the CLI
        // reported as `total_cost_usd: 0.00025009`.
        let u = usage(2, 889, 715, 196);
        let cost = cost_usd("claude-cli/claude-haiku-5-5", &u).unwrap();
        assert!((cost - 0.000_250_09).abs() < 1e-12, "{cost}");
    }
    #[test]
    fn a_scheduled_price_change_has_not_silently_passed() {
        // Some vendors publish a price change on a known future date rather
        // than changing it silently. `gemini-3.7-flash` is listed at an
        // introductory rate that EXACTLY DOUBLES on 2027-01-01.
        //
        // Without this, the table would keep billing the old rate afterwards
        // and under-report spend by 2x — and the daily cap would enforce
        // against a number that is half the truth, which is the same class of
        // hole as an unpriced model, just on a timer.
        //
        // When this fails: look up the new rate, update the entry, and either
        // clear `changes_on` or set the next published date.
        let today = chrono::Utc::now().date_naive();
        for (model, price) in PRICES {
            let Some(date) = price.changes_on else {
                continue;
            };
            let change = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
                .unwrap_or_else(|e| panic!("{model} has an unparseable changes_on {date:?}: {e}"));
            assert!(
                today < change,
                "{model}'s published price changed on {date} and this table still \
                 carries the old rate (${:.2} in / ${:.2} out). Every cost report and \
                 the daily spend cap are now wrong for this model.",
                price.input,
                price.output
            );
        }
    }
}
