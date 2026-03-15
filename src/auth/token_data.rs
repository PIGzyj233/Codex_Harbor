use anyhow::{Context, anyhow, bail};
use base64::Engine;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct TokenData {
    #[serde(
        deserialize_with = "deserialize_id_token",
        serialize_with = "serialize_id_token"
    )]
    pub id_token: IdTokenInfo,
    pub access_token: String,
    pub refresh_token: String,
    pub account_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct IdTokenInfo {
    pub email: Option<String>,
    pub chatgpt_plan_type: Option<String>,
    pub chatgpt_user_id: Option<String>,
    pub chatgpt_account_id: Option<String>,
    pub raw_jwt: String,
}

#[derive(Deserialize)]
struct IdClaims {
    #[serde(default)]
    email: Option<String>,
    #[serde(rename = "https://api.openai.com/profile", default)]
    profile: Option<ProfileClaims>,
    #[serde(rename = "https://api.openai.com/auth", default)]
    auth: Option<AuthClaims>,
}

#[derive(Deserialize)]
struct ProfileClaims {
    #[serde(default)]
    email: Option<String>,
}

#[derive(Deserialize)]
struct AuthClaims {
    #[serde(default)]
    chatgpt_plan_type: Option<String>,
    #[serde(default)]
    chatgpt_user_id: Option<String>,
    #[serde(default)]
    user_id: Option<String>,
    #[serde(default)]
    chatgpt_account_id: Option<String>,
}

pub fn parse_chatgpt_jwt_claims(jwt: &str) -> anyhow::Result<IdTokenInfo> {
    let mut parts = jwt.split('.');
    let (_header_b64, payload_b64, _sig_b64) = match (parts.next(), parts.next(), parts.next()) {
        (Some(header), Some(payload), Some(sig))
            if !header.is_empty() && !payload.is_empty() && !sig.is_empty() =>
        {
            (header, payload, sig)
        }
        _ => bail!("invalid ID token format"),
    };

    let payload_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload_b64)
        .context("failed to decode ID token payload")?;
    let claims: IdClaims =
        serde_json::from_slice(&payload_bytes).context("failed to parse ID token claims")?;

    let email = claims
        .email
        .or_else(|| claims.profile.and_then(|profile| profile.email));

    let (chatgpt_plan_type, chatgpt_user_id, chatgpt_account_id) = match claims.auth {
        Some(auth) => (
            auth.chatgpt_plan_type,
            auth.chatgpt_user_id.or(auth.user_id),
            auth.chatgpt_account_id,
        ),
        None => (None, None, None),
    };

    Ok(IdTokenInfo {
        email,
        chatgpt_plan_type,
        chatgpt_user_id,
        chatgpt_account_id,
        raw_jwt: jwt.to_string(),
    })
}

fn deserialize_id_token<'de, D>(deserializer: D) -> Result<IdTokenInfo, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw_jwt = String::deserialize(deserializer)?;
    parse_chatgpt_jwt_claims(&raw_jwt).map_err(serde::de::Error::custom)
}

fn serialize_id_token<S>(id_token: &IdTokenInfo, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    if id_token.raw_jwt.is_empty() {
        return Err(serde::ser::Error::custom(anyhow!(
            "id_token.raw_jwt must not be empty"
        )));
    }
    serializer.serialize_str(&id_token.raw_jwt)
}
