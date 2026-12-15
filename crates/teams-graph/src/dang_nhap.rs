//! Browser sign-in: authorization code flow with PKCE for a public client.

use crate::parse_graph::{doc_loi_graph, doc_token};
use crate::tai_khoan::UngDung;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// Asked at sign-in. `ChannelMember.Read.All` is left out on purpose: it needs admin
/// consent, and asking here would block sign-in until an admin grants it. It is
/// requested only when the member list is read.
pub const SCOPE_DANG_NHAP: &str = "offline_access User.Read User.ReadBasic.All Team.ReadBasic.All Channel.ReadBasic.All \
     TeamsTab.Read.All Sites.ReadWrite.All ChannelMessage.Read.All ChannelMessage.Send";

pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
}

impl Pkce {
    pub fn moi() -> Self {
        // Two random UUIDs: 64 hex characters, 244 random bits.
        let ngau_nhien = || uuid::Uuid::new_v4().simple().to_string();
        let verifier = ngau_nhien() + &ngau_nhien();
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
        Self {
            verifier,
            challenge,
            state: ngau_nhien(),
        }
    }
}

/// The page to open in the browser. `prompt=select_account` lets the user add a second account.
pub fn url_dang_nhap(ung_dung: &UngDung<'_>, pkce: &Pkce, redirect: &str) -> String {
    let q = [
        ("client_id", ung_dung.client_id),
        ("response_type", "code"),
        ("redirect_uri", redirect),
        ("response_mode", "query"),
        ("scope", SCOPE_DANG_NHAP),
        ("state", &pkce.state),
        ("code_challenge", &pkce.challenge),
        ("code_challenge_method", "S256"),
        ("prompt", "select_account"),
    ];
    let q: Vec<String> = q
        .iter()
        .map(|(k, v)| format!("{k}={}", urlencoding::encode(v)))
        .collect();
    format!(
        "{}/{}/oauth2/v2.0/authorize?{}",
        ung_dung.goc,
        ung_dung.tenant_id,
        q.join("&")
    )
}

/// Trades the code from the redirect for `(access token, refresh token)`.
pub async fn doi_ma(
    http: &reqwest::Client,
    ung_dung: &UngDung<'_>,
    code: &str,
    verifier: &str,
    redirect: &str,
) -> Result<(String, String), String> {
    let form = [
        ("grant_type", "authorization_code"),
        ("client_id", ung_dung.client_id),
        ("code", code),
        ("redirect_uri", redirect),
        ("code_verifier", verifier),
        ("scope", SCOPE_DANG_NHAP),
    ];
    let url = format!("{}/{}/oauth2/v2.0/token", ung_dung.goc, ung_dung.tenant_id);
    let tra = http
        .post(url)
        .form(&form)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let ma = tra.status();
    let than = tra.text().await.map_err(|e| e.to_string())?;
    if !ma.is_success() {
        return Err(doc_loi_graph(&than, ma.as_str()));
    }
    let (access, refresh, _) = doc_token(&than);
    if access.is_empty() || refresh.is_empty() {
        return Err("Microsoft không trả đủ token (thiếu quyền offline_access?)".into());
    }
    Ok((access, refresh))
}

/// `(id, display name, email)` of the signed-in user.
pub async fn toi(
    http: &reqwest::Client,
    goc_graph: &str,
    access: &str,
) -> Result<(String, String, String), String> {
    let tra = http
        .get(format!("{goc_graph}/v1.0/me"))
        .bearer_auth(access)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let ma = tra.status();
    let than = tra.text().await.map_err(|e| e.to_string())?;
    if !ma.is_success() {
        return Err(doc_loi_graph(&than, ma.as_str()));
    }
    let v: serde_json::Value = serde_json::from_str(&than).map_err(|e| e.to_string())?;
    let lay = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let id = lay("id");
    if id.is_empty() {
        return Err("Microsoft không trả id người dùng".into());
    }
    let email = if lay("mail").is_empty() {
        lay("userPrincipalName")
    } else {
        lay("mail")
    };
    Ok((id, lay("displayName"), email))
}
