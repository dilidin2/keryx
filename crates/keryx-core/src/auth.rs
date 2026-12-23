//! Twitch authentication: thin adapter over the shared `twitch-auth` crate.
//!
//! Tokens live in the fleet store (`~/.local/state/argus/tokens/`), owned by
//! twitch-auth (lock + rotating refresh + atomic write). There is no local
//! token file and no local Device Code Flow: the crate bootstraps DCF on
//! first run.
//!
//! SCOPES NOTE: the fleet default BROADCASTER_SCOPES in twitch-auth covers
//! only the redemptions/chat scopes. Keryx also needs
//! moderator:read:followers, channel:read:subscriptions, bits:read,
//! channel:moderate, channel:read:predictions. The broadcaster token is
//! SHARED by the whole fleet, so keryx never writes a narrower scope set:
//! if the stored token lacks a required scope, keryx runs DCF once with the
//! UNION (fleet default + keryx additions), keeping every bot satisfied.

/// Scopes keryx needs on top of the fleet default.
pub const EXTRA_SCOPES: [&str; 5] = [
    "moderator:read:followers",
    "channel:read:subscriptions",
    "bits:read",
    "channel:moderate",
    "channel:read:predictions",
];

/// Union of the fleet default and keryx scopes, used as the DCF override
/// when the stored token is missing something.
pub fn union_scopes() -> String {
    let mut s = twitch_auth::store::BROADCASTER_SCOPES.to_string();
    for scope in EXTRA_SCOPES {
        if !s.split(' ').any(|x| x == scope) {
            s.push(' ');
            s.push_str(scope);
        }
    }
    s
}

fn has_all_scopes(token: &twitch_auth::TokenData) -> bool {
    let granted: Vec<&str> = token.scopes.split(' ').collect();
    EXTRA_SCOPES.iter().all(|s| granted.contains(s))
}

/// Returns a usable broadcaster access token, running the Device Code Flow
/// (via the shared crate) if none is stored or the stored scopes are
/// insufficient.
pub async fn valid_token() -> Result<String, String> {
    let account = twitch_auth::Account::Broadcaster;
    let needs_login = match twitch_auth::store::load(account) {
        None => true,
        Some(t) => !has_all_scopes(&t),
    };
    if needs_login {
        // DCF with the union scope string: one-time approval, store keeps
        // every fleet bot satisfied.
        let union = union_scopes();
        twitch_auth::login_async(account, &union)
            .await
            .map_err(|e| e.to_string())?;
    }
    twitch_auth::valid_token_async(account)
        .await
        .map_err(|e| e.to_string())
}

/// The OAuth client id (fleet app), needed for Helix headers.
pub fn client_id() -> Result<String, String> {
    twitch_auth::store::client_id().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn union_contains_all_required() {
        let u = union_scopes();
        for s in EXTRA_SCOPES {
            assert!(u.split(' ').any(|x| x == s), "missing {s}");
        }
        // fleet defaults preserved
        assert!(u.contains("channel:read:redemptions"));
        assert!(u.contains("user:write:chat"));
    }
}
