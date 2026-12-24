//! Signed-in accounts: labels in `accounts.json`, refresh tokens in a token store.

use crate::parse_graph::{doc_loi_graph, doc_scope_token, doc_token};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SERVICE: &str = "ahw-plugin-teams";
/// Windows Credential Manager refuses a secret longer than 1280 characters
/// (2560 bytes of UTF-16), measured by `tests/keyring_limit.rs`. A refresh
/// token is longer, so it is stored in pieces.
const MANH: usize = 1200;

/// Where refresh tokens live, keyed by account id. Never a plain file in a release build.
pub trait TokenStore {
    fn doc(&self, id: &str) -> Result<Option<String>, String>;
    fn ghi(&self, id: &str, token: &str) -> Result<(), String>;
    fn xoa(&self, id: &str) -> Result<(), String>;
}

/// The store to use. A debug build takes a JSON file from `AHW_TEAMS_TOKEN_STORE`
/// so tests can run the executable without the real credential store.
pub fn kho_token() -> Box<dyn TokenStore> {
    #[cfg(debug_assertions)]
    if let Some(tep) = std::env::var_os("AHW_TEAMS_TOKEN_STORE") {
        return Box::new(KhoTep(tep.into()));
    }
    Box::new(KhoKeyring)
}

/// Windows Credential Manager. Entry `<id>.n` holds `<version>:<piece count>` (a bare number is the
/// older layout), the pieces are `<id>.v<version>.<i>`. A write fills the slot of `O_GHI` that is not
/// in use and switches `<id>.n` last, so a write cut short leaves the old token whole. Two fixed slots,
/// because a version per write piled up until the credential store was full. Every access holds
/// `keyring.lock`: many plugin processes read and write at the same time.
pub struct KhoKeyring;

/// The two versions a write alternates between.
const O_GHI: [&str; 2] = ["a", "b"];

impl KhoKeyring {
    /// Held until the returned file is dropped.
    fn khoa(ghi: bool) -> Result<std::fs::File, String> {
        let dir = thu_muc_du_lieu()?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let tep = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("keyring.lock"))
            .map_err(|e| e.to_string())?;
        if ghi { tep.lock() } else { tep.lock_shared() }.map_err(|e| e.to_string())?;
        Ok(tep)
    }

    fn muc(id: &str, hau_to: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, &format!("{id}.{hau_to}")).map_err(|e| e.to_string())
    }

    /// `(version, piece count)`; version is empty for the older layout. `None`: no token stored.
    fn doc_n(id: &str) -> Result<Option<(String, usize)>, String> {
        match Self::muc(id, "n")?.get_password() {
            Ok(n) => phan_n(&n)
                .map(Some)
                .ok_or_else(|| format!("credential `{id}.n` is not valid")),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn ten_manh(ban: &str, i: usize) -> String {
        if ban.is_empty() {
            i.to_string()
        } else {
            format!("v{ban}.{i}")
        }
    }

    fn xoa_muc(id: &str, hau_to: &str) -> Result<(), String> {
        match Self::muc(id, hau_to)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn xoa_ban(id: &str, ban: &str, n: usize) -> Result<(), String> {
        (0..n).try_for_each(|i| Self::xoa_muc(id, &Self::ten_manh(ban, i)))
    }
}

/// `"<version>:<count>"` or the older `"<count>"`.
fn phan_n(s: &str) -> Option<(String, usize)> {
    match s.split_once(':') {
        Some((ban, n)) => Some((ban.to_string(), n.parse().ok()?)),
        None => Some((String::new(), s.parse().ok()?)),
    }
}

impl TokenStore for KhoKeyring {
    /// A lost piece reads as no token: only signing in again brings it back.
    fn doc(&self, id: &str) -> Result<Option<String>, String> {
        let _khoa = Self::khoa(false)?;
        let Some((ban, n)) = Self::doc_n(id)? else {
            return Ok(None);
        };
        let mut token = String::new();
        for i in 0..n {
            match Self::muc(id, &Self::ten_manh(&ban, i))?.get_password() {
                Ok(m) => token += &m,
                Err(keyring::Error::NoEntry) => return Ok(None),
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok((n > 0).then_some(token))
    }

    fn ghi(&self, id: &str, token: &str) -> Result<(), String> {
        let _khoa = Self::khoa(true)?;
        let cu = Self::doc_n(id)?;
        let ban = match &cu {
            Some((b, _)) if b == O_GHI[0] => O_GHI[1],
            _ => O_GHI[0],
        };
        let ky_tu: Vec<char> = token.chars().collect();
        let manh: Vec<String> = ky_tu.chunks(MANH).map(|m| m.iter().collect()).collect();
        for (i, m) in manh.iter().enumerate() {
            Self::muc(id, &Self::ten_manh(ban, i))?
                .set_password(m)
                .map_err(|e| e.to_string())?;
        }
        // The switch: one entry, written last.
        Self::muc(id, "n")?
            .set_password(&format!("{ban}:{}", manh.len()))
            .map_err(|e| e.to_string())?;
        if let Some((ban_cu, n_cu)) = cu {
            let _ = Self::xoa_ban(id, &ban_cu, n_cu);
        }
        Ok(())
    }

    fn xoa(&self, id: &str) -> Result<(), String> {
        let _khoa = Self::khoa(true)?;
        if let Some((ban, n)) = Self::doc_n(id)? {
            Self::xoa_ban(id, &ban, n)?;
        }
        // Also what a write cut short left behind (a token is 2 pieces today).
        for ban in O_GHI {
            Self::xoa_ban(id, ban, 8)?;
        }
        Self::xoa_muc(id, "n")
    }
}

/// Test store: one JSON object in a file.
#[cfg(debug_assertions)]
struct KhoTep(PathBuf);

#[cfg(debug_assertions)]
impl KhoTep {
    fn tat_ca(&self) -> Result<BTreeMap<String, String>, String> {
        match std::fs::read_to_string(&self.0) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn luu(&self, m: &BTreeMap<String, String>) -> Result<(), String> {
        std::fs::write(
            &self.0,
            serde_json::to_string(m).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }
}

#[cfg(debug_assertions)]
impl TokenStore for KhoTep {
    fn doc(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.tat_ca()?.remove(id))
    }

    fn ghi(&self, id: &str, token: &str) -> Result<(), String> {
        let mut m = self.tat_ca()?;
        m.insert(id.to_string(), token.to_string());
        self.luu(&m)
    }

    fn xoa(&self, id: &str) -> Result<(), String> {
        let mut m = self.tat_ca()?;
        m.remove(id);
        self.luu(&m)
    }
}

/// Plugin data folder: outside the plugin folder, which AHW deletes on reinstall.
pub fn thu_muc_du_lieu() -> Result<PathBuf, String> {
    if let Some(d) = std::env::var_os("AHW_TEAMS_DATA") {
        return Ok(d.into());
    }
    let goc = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
    Ok(PathBuf::from(goc).join(SERVICE))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaiKhoan {
    pub nhan: String,
    /// Entra user id; the key in the token store.
    pub id: String,
    pub ten: String,
    pub email: String,
}

/// Which default a block or a tool falls back to when it names no label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacDinh {
    Workflow,
    Ai,
}

/// Content of `accounts.json`. Holds no token.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoTaiKhoan {
    pub tai_khoan: Vec<TaiKhoan>,
    pub mac_dinh_workflow: Option<String>,
    pub mac_dinh_ai: Option<String>,
}

impl SoTaiKhoan {
    pub fn doc(thu_muc: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(thu_muc.join("accounts.json")) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| format!("accounts.json: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("accounts.json: {e}")),
        }
    }

    pub fn ghi(&self, thu_muc: &Path) -> Result<(), String> {
        std::fs::create_dir_all(thu_muc).map_err(|e| e.to_string())?;
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(thu_muc.join("accounts.json"), s).map_err(|e| e.to_string())
    }

    /// The account with this label, or an error naming the labels that exist (spec WF1).
    pub fn tim(&self, nhan: &str) -> Result<&TaiKhoan, String> {
        self.tai_khoan
            .iter()
            .find(|t| t.nhan == nhan)
            .ok_or_else(|| {
                let co: Vec<&str> = self.tai_khoan.iter().map(|t| t.nhan.as_str()).collect();
                format!(
                    "Không có tài khoản nhãn `{nhan}`. Nhãn hiện có: {}",
                    if co.is_empty() {
                        "(chưa có)".into()
                    } else {
                        co.join(", ")
                    }
                )
            })
    }

    /// Adds an account. A label already in use is refused (spec TK3).
    pub fn them(&mut self, moi: TaiKhoan) -> Result<(), String> {
        if self.tai_khoan.iter().any(|t| t.nhan == moi.nhan) {
            return Err(format!("Nhãn `{}` đã được dùng", moi.nhan));
        }
        self.tai_khoan.push(moi);
        Ok(())
    }

    pub fn dat_mac_dinh(&mut self, vai: MacDinh, nhan: &str) -> Result<(), String> {
        self.tim(nhan)?;
        *self.o_mac_dinh(vai) = Some(nhan.to_string());
        Ok(())
    }

    /// Renames `cu` to `moi`, updating defaults that pointed at `cu` (spec TK3, TK9).
    pub fn doi_nhan(&mut self, cu: &str, moi: &str) -> Result<(), String> {
        let moi = moi.trim();
        if moi.is_empty() {
            return Err("Nhãn mới không được để trống.".into());
        }
        self.tim(cu)?;
        if cu == moi {
            return Ok(());
        }
        if self.tai_khoan.iter().any(|t| t.nhan == moi) {
            return Err(format!("Nhãn `{moi}` đã được dùng"));
        }
        for t in &mut self.tai_khoan {
            if t.nhan == cu {
                t.nhan = moi.to_string();
                break;
            }
        }
        for vai in [MacDinh::Workflow, MacDinh::Ai] {
            let o = self.o_mac_dinh(vai);
            if o.as_deref() == Some(cu) {
                *o = Some(moi.to_string());
            }
        }
        Ok(())
    }

    fn o_mac_dinh(&mut self, vai: MacDinh) -> &mut Option<String> {
        match vai {
            MacDinh::Workflow => &mut self.mac_dinh_workflow,
            MacDinh::Ai => &mut self.mac_dinh_ai,
        }
    }

    /// Removes the account and its token. A default that pointed at it becomes empty (spec TK10).
    pub fn dang_xuat(&mut self, nhan: &str, kho: &dyn TokenStore) -> Result<(), String> {
        let id = self.tim(nhan)?.id.clone();
        kho.xoa(&id)?;
        self.tai_khoan.retain(|t| t.nhan != nhan);
        for vai in [MacDinh::Workflow, MacDinh::Ai] {
            let o = self.o_mac_dinh(vai);
            if o.as_deref() == Some(nhan) {
                *o = None;
            }
        }
        Ok(())
    }

    pub fn dang_xuat_tat_ca(&mut self, kho: &dyn TokenStore) -> Result<(), String> {
        for t in &self.tai_khoan {
            kho.xoa(&t.id)?;
        }
        *self = Self::default();
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoiToken {
    /// No usable refresh token: the user must sign in again.
    CanDangNhapLai,
    /// The sign-in server did not answer: the text is ready to show.
    MatMang(String),
    Khac(String),
}

/// No answer from the sign-in server. The address holds the tenant and says nothing to the user.
fn mat_mang(e: reqwest::Error) -> LoiToken {
    LoiToken::MatMang(format!(
        "Không kết nối được máy chủ đăng nhập Microsoft: {}",
        e.without_url()
    ))
}

/// What the token endpoint needs besides the account.
pub struct UngDung<'a> {
    /// `https://login.microsoftonline.com`, or a fake server in tests.
    pub goc: &'a str,
    pub tenant_id: &'a str,
    pub client_id: &'a str,
}

/// What a refresh gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenMoi {
    pub access: String,
    /// Seconds until the access token expires.
    pub het_sau: u64,
    /// Scopes Microsoft actually granted.
    pub scope: String,
}

/// Appends why Microsoft refused a refresh to `%LOCALAPPDATA%\ahw-plugin-teams\dang-nhap-loi.log`:
/// "ask to sign in again" alone does not say whether the password changed, a policy forces a new
/// sign-in, or the token expired (the AADSTS code in the description tells). An error answer holds
/// no token. Best effort: a failure to write is ignored.
fn ghi_ly_do_dang_nhap(id: &str, ma: u16, loi: &serde_json::Value) {
    use std::io::Write;
    let Some(goc) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let dir = std::path::Path::new(&goc).join("ahw-plugin-teams");
    let mo_ta: String = loi["error_description"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .take(400)
        .collect();
    let dong = format!(
        "{} | tai_khoan={id} | http={ma} | error={} | codes={} | {}\n",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        loi["error"].as_str().unwrap_or_default(),
        loi["error_codes"],
        mo_ta.replace(['\r', '\n'], " ")
    );
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("dang-nhap-loi.log"))
    {
        let _ = f.write_all(dong.as_bytes());
    }
}

/// Trades the stored refresh token for an access token and stores the new refresh token.
/// Microsoft keeps the old refresh token valid, so processes racing here do not break each other.
pub async fn doi_token(
    http: &reqwest::Client,
    ung_dung: &UngDung<'_>,
    scope: &str,
    kho: &dyn TokenStore,
    id: &str,
) -> Result<TokenMoi, LoiToken> {
    // A refusal (`invalid_grant`) may only mean another process just replaced the refresh token
    // we were holding: look at the store again and try once more with what is there now.
    let mut refresh = kho
        .doc(id)
        .map_err(LoiToken::Khac)?
        .ok_or(LoiToken::CanDangNhapLai)?;
    let url = format!("{}/{}/oauth2/v2.0/token", ung_dung.goc, ung_dung.tenant_id);
    let (ma, than) = loop {
        let form = [
            ("grant_type", "refresh_token"),
            ("client_id", ung_dung.client_id),
            ("refresh_token", refresh.as_str()),
            ("scope", scope),
        ];
        let tra = http.post(&url).form(&form).send().await.map_err(mat_mang)?;
        let ma = tra.status();
        let than = tra.text().await.map_err(mat_mang)?;
        if !ma.is_success() {
            let loi = serde_json::from_str::<serde_json::Value>(&than).unwrap_or_default();
            // Only Microsoft answers over https; a test server must not write to the real log.
            if ung_dung.goc.starts_with("https://") {
                ghi_ly_do_dang_nhap(id, ma.as_u16(), &loi);
            }
            if loi["error"].as_str() == Some("invalid_grant")
                && let Ok(Some(nay)) = kho.doc(id)
                && nay != refresh
            {
                refresh = nay;
                continue;
            }
            return Err(match loi["error"].as_str() {
                Some("invalid_grant" | "interaction_required") => LoiToken::CanDangNhapLai,
                _ => LoiToken::Khac(doc_loi_graph(&than, ma.as_str())),
            });
        }
        break (ma, than);
    };
    let _ = ma;
    let (access, moi, het_sau) = doc_token(&than);
    if access.is_empty() {
        return Err(LoiToken::Khac(
            "token endpoint returned no access token".into(),
        ));
    }
    if !moi.is_empty() {
        kho.ghi(id, &moi).map_err(LoiToken::Khac)?;
    }
    Ok(TokenMoi {
        access,
        het_sau,
        scope: doc_scope_token(&than),
    })
}

#[cfg(test)]
mod tests_manh {
    use super::phan_n;

    #[test]
    fn n_entry_reads_the_new_and_the_older_layout() {
        assert_eq!(
            phan_n("1797854315939:3"),
            Some(("1797854315939".to_string(), 3))
        );
        assert_eq!(phan_n("2"), Some((String::new(), 2)));
        assert_eq!(phan_n("abc"), None);
        assert_eq!(phan_n("12:x"), None);
    }
}
