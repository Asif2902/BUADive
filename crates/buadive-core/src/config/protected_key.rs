//! Protect nonempty provider keys for the signed-in Windows user. Older configuration
//! files containing plain strings are upgraded the next time settings are saved.
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Deserializer, Serializer};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    },
    core::PCWSTR,
};

const PREFIX: &str = "dpapi:v1:";

fn transform(input: &[u8], protect: bool) -> Result<Vec<u8>> {
    ensure!(!input.is_empty(), "Empty Windows credential");
    let input = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into()?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // DPAPI reads the input synchronously and owns the output until LocalFree.
    // Omitting CRYPTPROTECT_LOCAL_MACHINE keeps protection scoped to this user.
    unsafe {
        if protect {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        }
        ensure!(!out.pbData.is_null(), "Missing Windows credential data");
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(out.pbData.cast()));
        Ok(bytes)
    }
}

pub(super) fn serialize<S: Serializer>(key: &str, serializer: S) -> Result<S::Ok, S::Error> {
    if key.is_empty() {
        return serializer.serialize_str("");
    }
    let encrypted = transform(key.as_bytes(), true).map_err(serde::ser::Error::custom)?;
    serializer.serialize_str(&format!("{PREFIX}{}", STANDARD.encode(encrypted)))
}

fn unprotect(encoded: &str) -> Result<String> {
    Ok(String::from_utf8(transform(
        &STANDARD.decode(encoded)?,
        false,
    )?)?)
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let value = String::deserialize(deserializer)?;
    let Some(encoded) = value.strip_prefix(PREFIX) else {
        return Ok(value);
    };
    // Moving a profile to another PC must never send the protected blob to a provider
    // or cause the rest of the user's settings to be discarded.
    Ok(unprotect(encoded).unwrap_or_else(|_| {
        tracing::warn!("Windows could not unlock an API key. Re-enter it in provider settings.");
        String::new()
    }))
}

#[cfg(test)]
mod tests {
    use super::super::{AppConfig, ByokConfig, ProviderKind};

    #[test]
    fn default_and_named_keys_round_trip_without_plaintext() {
        let mut config = AppConfig::default();
        config.byok.openai_api_key = "default-test-key".into();
        config.byok.anthropic_api_key = "anthropic-test-key".into();
        config
            .add_account(ProviderKind::GeminiByok, "Work", "test")
            .unwrap();
        config.accounts[0].api.gemini_api_key = "named-test-key".into();
        let json = serde_json::to_string(&config).unwrap();
        assert!(!json.contains("test-key"));
        assert!(!format!("{config:?}").contains("test-key"));
        assert_eq!(json.matches(super::PREFIX).count(), 3);
        let restored: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.byok.openai_api_key, "default-test-key");
        assert_eq!(restored.byok.anthropic_api_key, "anthropic-test-key");
        assert_eq!(restored.api().gemini_api_key, "named-test-key");
    }

    #[test]
    fn legacy_keys_upgrade_and_an_unreadable_key_does_not_reset_other_settings() {
        let legacy: ByokConfig = serde_json::from_value(serde_json::json!({
            "openai_api_key": "legacy-test-key",
            "gemini_api_key": "dpapi:v1:invalid!",
            "gemini_base_url": "https://example.test"
        }))
        .unwrap();
        assert_eq!(legacy.openai_api_key, "legacy-test-key");
        assert!(legacy.gemini_api_key.is_empty());
        assert_eq!(legacy.gemini_base_url, "https://example.test");
        assert!(
            !serde_json::to_string(&legacy)
                .unwrap()
                .contains("legacy-test-key")
        );
    }
}
