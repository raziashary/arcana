// Vault commands — API key storage via the OS keychain.
//
// INV-12, asymmetric IPC: secrets travel INBOUND only.
//
// No command in this file returns key material. The frontend can store a
// secret, ask whether one exists, see the last four characters it just wrote,
// and delete it — but it can never read a stored secret back. This is what
// makes BYOK meaningful: a compromised or malicious frontend surface cannot
// exfiltrate the user's keys through the IPC bridge.
//
// `get_provider_key` and `get_github_pat` used to return the plaintext secret
// and were removed for exactly that reason (P0-09, ADR-LOG-RESTRUCT-0005).
//
// Rust code that needs the actual key calls `VaultManager::get` directly and
// in-process — provider construction in `agent_commands.rs`, `runner.rs` and
// friends. That is not an IPC surface and is unaffected by this rule.

use serde::{Deserialize, Serialize};

use crate::errors::Result;
#[cfg(not(feature = "e2e-ipc-receipt"))]
use crate::vault::keychain::{github_pat_key, provider_key, VaultBackend, VaultManager};

/// Providers whose keys are probed by `list_vault_entries`.
///
/// This deliberately includes ids that Arcana no longer uses. A key stored
/// under a retired provider is precisely the orphan this command exists to
/// surface — dropping the id from the list would hide the secret in the user's
/// keychain rather than let them delete it.
#[cfg(not(feature = "e2e-ipc-receipt"))]
const PROBED_PROVIDERS: &[&str] = &[
    // Current
    "anthropic",
    "openai",
    "google",
    "groq",
    // Retired or alternate spellings — probed so orphaned keys stay findable.
    "ollama",
    "gemini",
    // xAI/Grok was dropped from the supported set (Razi, 2026-09-01). Both
    // spellings stay probed: a user who already stored an xAI key must still
    // be able to see and delete it. Removing the id would hide the secret in
    // their keychain, which is the opposite of what this list is for.
    "xai",
    "grok",
];

/// Outcome of an inbound secret write.
///
/// Carries just enough for the UI to confirm the intended key was pasted, and
/// nothing more.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultWriteResult {
    pub ok: bool,
    /// The last four characters of the stored secret. Empty when the secret is
    /// too short for a mask to reveal proportionally little.
    pub masked_last4: String,
}

/// Presence of one vault entry. Deliberately has no value field.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultEntryStatus {
    /// The canonical keychain key, e.g. `provider.anthropic.api_key`.
    pub key: String,
    /// A human-facing label for the UI.
    pub label: String,
    pub present: bool,
    /// True when a key exists for a provider Arcana no longer supports, so the
    /// UI can offer to clean it up.
    pub orphaned: bool,
    /// Which store is actually holding this secret (`P2-71`).
    ///
    /// ⚠ This was absent, and `docsMore.ts:160` described protections the code
    /// did not implement. A user who believes their key is in the system
    /// keychain when it is in a file in their home directory has been misled
    /// about the one thing they would want to know before pasting it.
    pub backend: String,
    /// What that store actually protects against, stated plainly.
    pub backend_note: String,
}

/// Which credential store this machine is using, for the Settings header.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultBackendInfo {
    pub label: String,
    pub note: String,
    /// False when the encrypted-file fallback is in use, so the UI can mark it.
    pub is_os_keychain: bool,
}

/// Report the credential store in use (`P2-71`).
#[tauri::command]
pub fn vault_backend_info() -> VaultBackendInfo {
    #[cfg(feature = "e2e-ipc-receipt")]
    return VaultBackendInfo {
        label: "Isolated receipt profile".into(),
        note: "Credential storage is disabled in this isolated test build.".into(),
        is_os_keychain: false,
    };

    #[cfg(not(feature = "e2e-ipc-receipt"))]
    let b = VaultManager::backend();
    #[cfg(not(feature = "e2e-ipc-receipt"))]
    VaultBackendInfo {
        label: b.label().to_string(),
        note: b.security_note().to_string(),
        is_os_keychain: b.is_os_keychain(),
    }
}

/// Last four characters of a secret, or empty if it is too short to mask.
///
/// Below eight characters, four would be half the secret.
#[cfg(not(feature = "e2e-ipc-receipt"))]
fn masked_last4(secret: &str) -> String {
    let count = secret.chars().count();
    if count < 8 {
        return String::new();
    }
    secret.chars().skip(count - 4).collect()
}

/// Whether a provider id is one Arcana currently supports.
#[cfg(not(feature = "e2e-ipc-receipt"))]
fn is_supported_provider(id: &str) -> bool {
    matches!(id, "anthropic" | "openai" | "google" | "groq")
}

// ── Provider keys ────────────────────────────────────────────────────────────

/// Store a provider API key. Inbound only — the value is never returned.
///
/// ── Validation happens HERE, before the key is stored (`P2-23`, `P2-72`) ─────
///
/// `Settings.tsx` used to store a key and mark the provider active in one
/// action, then separately offer a "Test" button whose result it cleared on the
/// next save. So the state the app ran on was an **unvalidated** key, and the
/// only thing that could have told the user otherwise was a check they had to
/// remember to run and that the save then discarded.
///
/// A key is validated against the live provider before it is written. The
/// failure mode this closes is not exotic: a mistyped or truncated paste is
/// stored, becomes the active credential, and then every agent run fails with
/// a provider error that looks like an outage.
///
/// The validation call is `test_connection`, which each adapter implements as
/// its cheapest authenticated request — a models list, not a completion. It
/// costs nothing and it cannot be satisfied by a syntactically plausible key.
#[tauri::command]
pub async fn set_provider_key(provider: String, api_key: String) -> Result<VaultWriteResult> {
    #[cfg(feature = "e2e-ipc-receipt")]
    {
        let _ = (provider, api_key);
        return Err(crate::errors::ArcanaError::Agent(
            "credential storage is disabled in the isolated receipt build".into(),
        ));
    }

    #[cfg(not(feature = "e2e-ipc-receipt"))]
    {
        // A keyless provider (D-032) has nothing to store; a key kept under its
        // id would be an orphan no call ever reads.
        if !arcana_core::provider::factory::requires_key(&provider) {
            return Err(crate::errors::ArcanaError::Vault(
                "This provider uses your signed-in Claude Code CLI; Arcana stores no key for it."
                    .into(),
            ));
        }
        let trimmed = api_key.trim().to_string();
        if trimmed.is_empty() {
            return Err(crate::errors::ArcanaError::Vault(
                "Refusing to store an empty API key.".into(),
            ));
        }

        // Built from the shared factory rather than a fourth copy of the provider
        // match. An unknown id is refused here rather than stored: a key for a
        // provider we cannot construct is a key we can never use.
        let candidate = arcana_core::provider::factory::build(&provider, trimmed.clone())?;

        // A key is stored only after the provider confirms it. When the provider cannot
        // be reached the key is NOT stored: an offline user is told it is the connection,
        // and the unchecked key never becomes the active credential. The text returned
        // is fixed here (`key_check_failure`); provider response text never reaches the UI.
        match super::settings_commands::check_provider_metadata_connection(candidate.as_ref(), true)
            .await
        {
            Ok(arcana_core::provider::ProviderStatus::Connected) => {}
            Ok(arcana_core::provider::ProviderStatus::Error(why)) => {
                return Err(crate::errors::ArcanaError::Vault(key_check_failure(
                    &provider, &why,
                )));
            }
            Ok(_) | Err(_) => {
                return Err(crate::errors::ArcanaError::Vault(key_check_failure(
                    &provider, "",
                )));
            }
        }

        VaultManager::store(&provider_key(&provider), &trimmed)?;
        Ok(VaultWriteResult {
            ok: true,
            masked_last4: masked_last4(&trimmed),
        })
    }
}

/// What the user is told when a key could not be confirmed. `provider` is an id that
/// `provider::factory::build` already accepted; `why` is the adapter's status text and
/// is only compared, never copied into the result. The adapters report exactly
/// `Invalid API key` for a 401/403 and `Connection failed` for a transport failure.
#[cfg(not(feature = "e2e-ipc-receipt"))]
fn key_check_failure(provider: &str, why: &str) -> String {
    match why {
        "Invalid API key" => format!(
            "That key was not accepted by {provider}, so it has NOT been saved."
        ),
        "Connection failed" => format!(
            "Could not reach {provider}, so the key has NOT been saved. Check your internet connection and try again."
        ),
        _ => format!(
            "{provider} did not confirm the key, so it has NOT been saved. Try again in a moment."
        ),
    }
}

#[tauri::command]
pub fn delete_provider_key(provider: String) -> Result<()> {
    #[cfg(feature = "e2e-ipc-receipt")]
    {
        let _ = provider;
        return Err(crate::errors::ArcanaError::Agent(
            "credential storage is disabled in the isolated receipt build".into(),
        ));
    }
    #[cfg(not(feature = "e2e-ipc-receipt"))]
    VaultManager::delete(&provider_key(&provider))
}

// ── GitHub PAT ───────────────────────────────────────────────────────────────

#[tauri::command]
pub fn set_github_pat(pat: String) -> Result<VaultWriteResult> {
    #[cfg(feature = "e2e-ipc-receipt")]
    {
        let _ = pat;
        return Err(crate::errors::ArcanaError::Agent(
            "credential storage is disabled in the isolated receipt build".into(),
        ));
    }

    #[cfg(not(feature = "e2e-ipc-receipt"))]
    {
        let trimmed = pat.trim();
        if trimmed.is_empty() {
            return Err(crate::errors::ArcanaError::Vault(
                "Refusing to store an empty GitHub PAT.".into(),
            ));
        }
        VaultManager::store(&github_pat_key(), trimmed)?;
        Ok(VaultWriteResult {
            ok: true,
            masked_last4: masked_last4(trimmed),
        })
    }
}

/// Whether a GitHub PAT is stored.
///
/// Replaces `get_github_pat`, which returned the token itself. `Settings.tsx`
/// only ever used it as a presence probe — and swallowed its errors, so
/// deleting it outright would have made the PAT badge read "none" forever
/// without any error surfacing.
#[tauri::command]
pub fn has_github_pat() -> Result<bool> {
    #[cfg(feature = "e2e-ipc-receipt")]
    return Ok(false);

    #[cfg(not(feature = "e2e-ipc-receipt"))]
    VaultManager::exists(&github_pat_key())
}

#[tauri::command]
pub fn delete_github_pat() -> Result<()> {
    #[cfg(feature = "e2e-ipc-receipt")]
    return Err(crate::errors::ArcanaError::Agent(
        "credential storage is disabled in the isolated receipt build".into(),
    ));
    #[cfg(not(feature = "e2e-ipc-receipt"))]
    VaultManager::delete(&github_pat_key())
}

// ── Enumeration ──────────────────────────────────────────────────────────────

/// List every vault entry, with presence only — never a value.
///
/// ── Two sources, because neither alone is complete (`P2-33`) ─────────────────
///
/// `keyring` offers no cross-platform enumeration, so this used to probe
/// `PROBED_PROVIDERS` alone: a secret stored under any other key was invisible,
/// with no way for the user to find or delete it. That is precisely the orphan
/// case the command exists for.
///
/// It now unions the hardcoded probe list with `VaultManager::enumerate`, which
/// reads a key-name index maintained on every write plus the fallback vault's
/// own keys. The probe list stays because an index can be lost — a user who
/// upgrades into this build has secrets stored before the index existed, and
/// the probe list is what still finds those.
#[tauri::command]
pub fn list_vault_entries() -> Result<Vec<VaultEntryStatus>> {
    // The test build's Settings UI must not probe or enumerate the developer's
    // OS keychain. The disposable receipt profile intentionally has no entries.
    #[cfg(feature = "e2e-ipc-receipt")]
    return Ok(Vec::new());

    #[cfg(not(feature = "e2e-ipc-receipt"))]
    {
        let backend = VaultManager::backend();
        let mut entries: Vec<VaultEntryStatus> = Vec::new();

        let mut seen: Vec<String> = Vec::new();
        let mut push = |entries: &mut Vec<VaultEntryStatus>,
                        seen: &mut Vec<String>,
                        key: String,
                        label: String,
                        orphaned_if_present: bool|
         -> Result<()> {
            if seen.contains(&key) {
                return Ok(());
            }
            seen.push(key.clone());
            let present = VaultManager::exists(&key)?;
            entries.push(VaultEntryStatus {
                key,
                label,
                present,
                orphaned: present && orphaned_if_present,
                backend: backend.label().to_string(),
                backend_note: backend.security_note().to_string(),
            });
            Ok(())
        };

        for id in PROBED_PROVIDERS {
            push(
                &mut entries,
                &mut seen,
                provider_key(id),
                format!("{id} API key"),
                !is_supported_provider(id),
            )?;
        }

        push(
            &mut entries,
            &mut seen,
            github_pat_key(),
            "GitHub personal access token".to_string(),
            false,
        )?;

        // Anything the index knows about that the probe list does not. These are
        // orphans by definition: nothing in the current product writes a key the
        // probe list has never heard of.
        for key in VaultManager::enumerate()? {
            let label = key
                .strip_prefix("provider.")
                .and_then(|r| r.strip_suffix(".api_key"))
                .map(|id| format!("{id} API key (unrecognised provider)"))
                .unwrap_or_else(|| format!("{key} (unrecognised entry)"));
            push(&mut entries, &mut seen, key, label, true)?;
        }

        Ok(entries)
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(all(test, not(feature = "e2e-ipc-receipt")))]
mod tests {
    use super::*;

    #[test]
    fn mask_shows_at_most_four_characters() {
        assert_eq!(masked_last4("sk-ant-api03-abcdefgh1234"), "1234");
        assert_eq!(masked_last4("12345678"), "5678");
    }

    #[test]
    fn mask_is_empty_for_secrets_too_short_to_mask() {
        // Four of seven characters would be most of the secret.
        assert_eq!(masked_last4("1234567"), "");
        assert_eq!(masked_last4("abc"), "");
        assert_eq!(masked_last4(""), "");
    }

    #[test]
    fn mask_handles_multibyte_secrets_without_panicking() {
        // Byte slicing here would panic on a char boundary.
        assert_eq!(masked_last4("kéyßµ-ünïcødé"), "cødé");
    }

    /// An unreachable provider is reported as the connection, a rejected key as the key,
    /// and anything else generically. Provider text never appears in the result.
    #[test]
    fn key_check_failure_names_the_cause_and_never_echoes_provider_text() {
        let offline = key_check_failure("anthropic", "Connection failed");
        assert!(offline.contains("Could not reach anthropic"), "{offline}");
        assert!(!offline.contains("not accepted"), "{offline}");
        assert!(offline.contains("NOT been saved"), "{offline}");

        let rejected = key_check_failure("openai", "Invalid API key");
        assert!(rejected.contains("not accepted by openai"), "{rejected}");

        let planted = "planted-private-body sk-live-123 HTTP 500";
        let other = key_check_failure("groq", planted);
        assert!(
            !other.contains("planted-private-body") && !other.contains("sk-live-123"),
            "{other}"
        );
        assert!(other.contains("NOT been saved"), "{other}");
    }

    #[test]
    fn retired_providers_are_reported_as_orphaned() {
        assert!(is_supported_provider("anthropic"));
        assert!(is_supported_provider("openai"));
        assert!(is_supported_provider("google"));
        assert!(!is_supported_provider("ollama"));
        assert!(!is_supported_provider("gemini"));
        // Dropped 2026-09-01. Still probed by PROBED_PROVIDERS so an existing
        // key stays findable, but no longer offered.
        assert!(!is_supported_provider("xai"));
        assert!(!is_supported_provider("grok"));
    }

    /// INV-12 as a check that can fail, across **every** command file.
    ///
    /// The rule: no `#[tauri::command]` that reads the vault may return a
    /// String-bearing type. `has_*` returns `bool`, `list_vault_entries`
    /// returns presence records, `test_provider_connection` returns a status —
    /// none of them can carry a secret out. The removed `get_provider_key` and
    /// `get_github_pat` both returned `Result<Option<String>>` straight from
    /// `VaultManager::get`, and both fail this test.
    ///
    /// Two rules, both narrow enough to mean something:
    ///   1. across **every** command file, the two removed function names must
    ///      not reappear;
    ///   2. within `vault_commands.rs`, the command set is closed and no
    ///      command returns a String-bearing type.
    ///
    /// Deliberately NOT a repo-wide "reads the vault ⇒ returns no String" rule.
    /// That was tried and is too coarse: `agent_commands::send_message` reads a
    /// key to construct a provider and returns `Ok(session_id)`, and
    /// `settings_commands::test_provider_connection` reads one and returns a
    /// status. Both are correct, and a gate that flags them gets switched off.
    /// A blanket ban on `Result<Option<String>>` is wrong for the same reason:
    /// `get_system_prompt` and `pick_workspace_dir` legitimately return one.
    ///
    /// Each file is truncated at its `#[cfg(test)]` marker, because this very
    /// assertion names the banned functions as string literals — a scan that
    /// matches its own source is the `"#[test]"`-in-a-literal trap that makes
    /// grep-based counters lie.
    #[test]
    fn no_command_returns_key_material() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands");
        let mut scanned = 0usize;

        for entry in std::fs::read_dir(&dir).expect("read src/commands") {
            let path = entry.expect("dir entry").path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("read command file");
            let production = source.split("#[cfg(test)]").next().unwrap_or_default();
            scanned += 1;
            let file = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();

            for banned in ["fn get_provider_key", "fn get_github_pat"] {
                assert!(
                    !production.contains(banned),
                    "{file}: `{banned}` returns plaintext key material across the IPC \
                     boundary and must not exist (INV-12, P0-09). Use a has_* probe."
                );
            }

            if file != "vault_commands.rs" {
                continue;
            }

            // Within the vault's own IPC surface, the command set is closed and
            // no command may return a String-bearing type.
            let mut found: Vec<String> = Vec::new();
            for block in production.split("#[tauri::command]").skip(1) {
                let header = block.split_once('{').map(|(h, _)| h).unwrap_or(block);

                // ⚠ Both `pub fn` and `pub async fn`.
                //
                // This split on `"pub fn "` alone until 2026-09-02, so the
                // moment `set_provider_key` became async for key validation it
                // VANISHED from this list — and the closed-set assertion below
                // reported it as a removal. The real hole is the other
                // direction: a new `pub async fn` command could have been added
                // to this file and never appeared here at all, which is exactly
                // the review this gate exists to force.
                let after = header
                    .split("pub async fn ")
                    .nth(1)
                    .or_else(|| header.split("pub fn ").nth(1));

                if let Some(rest) = after {
                    let name: String = rest
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    found.push(name);
                }

                // Only the RETURN type matters — parameters take `String`
                // routinely (a provider name, the key being stored), and that
                // direction is inbound and fine.
                if let Some((_, return_type)) = header.rsplit_once("->") {
                    assert!(
                        !return_type.contains("String"),
                        "{file}: a vault command returns a String-bearing type, which is \
                         how a secret leaves the process (INV-12):\n  -> {}",
                        return_type.trim()
                    );
                }
            }

            found.sort();
            let expected = [
                "delete_github_pat",
                "delete_provider_key",
                "has_github_pat",
                "list_vault_entries",
                "set_github_pat",
                "set_provider_key",
                // Reports WHICH credential store is in use (P2-71). Returns a
                // label and a security note, never key material — and the
                // return-type check above covers it the same as the rest.
                "vault_backend_info",
            ];
            assert_eq!(
                found, expected,
                "the vault IPC surface changed. This set is closed on purpose: adding a \
                 command here is the moment to check it cannot carry key material \
                 outbound (INV-12). Update this list deliberately."
            );
        }

        assert!(
            scanned > 20,
            "expected to scan the whole commands directory; scanned only {scanned} files"
        );
    }

    #[test]
    fn entry_status_carries_no_value_field() {
        let json = serde_json::to_string(&VaultEntryStatus {
            key: "provider.anthropic.api_key".into(),
            label: "anthropic API key".into(),
            present: true,
            orphaned: false,
            backend: "test".to_string(),
            backend_note: "test".to_string(),
        })
        .expect("serialize");

        assert!(
            !json.contains("value"),
            "VaultEntryStatus must never carry a value: {json}"
        );
        assert!(json.contains("present"));
    }
}
