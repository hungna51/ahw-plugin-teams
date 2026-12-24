//! One Graph client per signed-in account: tokens per scope, sending, paging.
//! The endpoint calls built on top of it come with the actions (tasks P7 to P9).

use crate::cau_hinh::CauHinh;
use crate::models::LoiTeams;
use crate::parse_graph::{doc_loi_graph, thieu_quyen, trang_sau};
use crate::tai_khoan::{LoiToken, TaiKhoan, TokenStore, doi_token};
use reqwest::{Client, Method, StatusCode};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const SCOPE_CHINH: &str = "offline_access User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All Sites.Read.All";
pub const SCOPE_GHI: &str = "offline_access Sites.ReadWrite.All";
pub const SCOPE_CHAT_DOC: &str = "offline_access ChannelMessage.Read.All";
pub const SCOPE_CHAT_GUI: &str = "offline_access ChannelMessage.Send";
pub const SCOPE_TEP_KENH: &str = "offline_access Channel.ReadBasic.All Sites.ReadWrite.All";
pub const SCOPE_DANH_BA: &str = "offline_access User.ReadBasic.All";
/// Needs admin consent, so it is asked for only when the member list is read.
pub const SCOPE_THANH_VIEN: &str = "offline_access ChannelMember.Read.All";

/// One request. `url` is a Graph path (`/me`) or an absolute URL (a next link, SharePoint REST).
pub struct YeuCau<'a> {
    pub method: Method,
    pub url: &'a str,
    pub scope: &'a str,
    pub body: Option<&'a str>,
    pub bytes: Option<&'a [u8]>,
    pub if_match: Option<&'a str>,
    pub accept: Option<&'a str>,
    /// `Content-Range` of one chunk of an upload session.
    pub content_range: Option<&'a str>,
    /// An upload-session URL carries its own authorization: no `Authorization` header.
    pub khong_token: bool,
    /// Longer than the 120 s of the client, for a request that carries a big file.
    pub timeout_giay: Option<u64>,
}

impl<'a> YeuCau<'a> {
    pub fn moi(method: Method, url: &'a str) -> Self {
        Self {
            method,
            url,
            scope: SCOPE_CHINH,
            body: None,
            bytes: None,
            if_match: None,
            accept: None,
            content_range: None,
            khong_token: false,
            timeout_giay: None,
        }
    }

    pub fn get(url: &'a str) -> Self {
        Self::moi(Method::GET, url)
    }

    pub fn post(url: &'a str, body: &'a str) -> Self {
        Self {
            body: Some(body),
            ..Self::moi(Method::POST, url)
        }
    }

    pub fn patch(url: &'a str, body: &'a str) -> Self {
        Self {
            body: Some(body),
            scope: SCOPE_GHI,
            ..Self::moi(Method::PATCH, url)
        }
    }

    pub fn scope(mut self, scope: &'a str) -> Self {
        self.scope = scope;
        self
    }

    pub fn accept(mut self, accept: &'a str) -> Self {
        self.accept = Some(accept);
        self
    }

    pub fn bytes(mut self, bytes: &'a [u8]) -> Self {
        self.bytes = Some(bytes);
        self
    }

    pub fn if_match(mut self, etag: &'a str) -> Self {
        self.if_match = Some(etag);
        self
    }
}

/// Honours `SSL_CERT_FILE` / `CURL_CA_BUNDLE`, for networks that inspect TLS.
pub fn http_client_builder() -> reqwest::ClientBuilder {
    let mut builder = Client::builder();
    let mut seen = std::collections::HashSet::new();
    for var in ["SSL_CERT_FILE", "CURL_CA_BUNDLE"] {
        let Some(path) = std::env::var_os(var) else {
            continue;
        };
        if path.is_empty() || !seen.insert(path.clone()) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let begin = "-----BEGIN CERTIFICATE-----";
        let end = "-----END CERTIFICATE-----";
        let mut rest = text.as_ref();
        let mut added = false;
        while let Some(i) = rest.find(begin) {
            let from = &rest[i..];
            let Some(j) = from.find(end) else {
                break;
            };
            let pem_end = j + end.len();
            if let Ok(cert) = reqwest::Certificate::from_pem(&from.as_bytes()[..pem_end]) {
                builder = builder.add_root_certificate(cert);
                added = true;
            }
            rest = &from[pem_end..];
        }
        if !added && let Ok(cert) = reqwest::Certificate::from_pem(&bytes) {
            builder = builder.add_root_certificate(cert);
        }
    }
    builder
}

pub struct GraphClient {
    http: Client,
    cau_hinh: CauHinh,
    kho: Box<dyn TokenStore>,
    tai_khoan: TaiKhoan,
    /// Access token and its expiry, per scope string.
    token: Mutex<HashMap<String, (String, Instant)>>,
    /// One refresh per scope at a time, so requests sent together ask for a token once.
    dang_xin: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// Where answers that rarely change are remembered (`nho_tam`); `None` remembers nothing.
    pub(crate) nho: Option<PathBuf>,
}

impl GraphClient {
    pub fn new(
        cau_hinh: CauHinh,
        kho: Box<dyn TokenStore>,
        tai_khoan: TaiKhoan,
    ) -> Result<Self, LoiTeams> {
        // The decoration Microsoft asks of apps that call SharePoint.
        let ten = format!(
            "NONISV|{}|ahw-plugin-teams/{}",
            cau_hinh.cong_ty,
            env!("CARGO_PKG_VERSION")
        );
        let http = http_client_builder()
            .gzip(true)
            .timeout(Duration::from_secs(120))
            .user_agent(ten)
            .build()
            .map_err(|e| LoiTeams::ThongThuong(format!("Không tạo được HTTP client: {e}")))?;
        Ok(Self {
            http,
            cau_hinh,
            kho,
            tai_khoan,
            token: Mutex::default(),
            dang_xin: Mutex::default(),
            nho: None,
        })
    }

    pub fn tai_khoan(&self) -> &TaiKhoan {
        &self.tai_khoan
    }

    /// Drops the token a request was refused with, unless another request renewed it meanwhile.
    fn bo_token(&self, scope: &str, da_dung: &str) {
        let mut so = self.token.lock().unwrap();
        if so.get(scope).is_some_and(|(acc, _)| acc == da_dung) {
            so.remove(scope);
        }
    }

    fn access_con_han(&self, scope: &str) -> Option<String> {
        let so = self.token.lock().unwrap();
        so.get(scope)
            .filter(|(_, het)| Instant::now() < *het)
            .map(|(acc, _)| acc.clone())
    }

    /// Gets the token of `scope` ready while other requests run. An error shows on the request
    /// that needs it.
    pub async fn lay_san_quyen(&self, scope: &str) {
        let _ = self.lay_access(scope).await;
    }

    async fn lay_access(&self, scope: &str) -> Result<String, LoiTeams> {
        if let Some(acc) = self.access_con_han(scope) {
            return Ok(acc);
        }
        let khoa = self
            .dang_xin
            .lock()
            .unwrap()
            .entry(scope.to_string())
            .or_default()
            .clone();
        let _giu = khoa.lock().await;
        if let Some(acc) = self.access_con_han(scope) {
            return Ok(acc);
        }
        let moi = doi_token(
            &self.http,
            &self.cau_hinh.ung_dung(),
            scope,
            self.kho.as_ref(),
            &self.tai_khoan.id,
        )
        .await
        .map_err(|e| match e {
            LoiToken::CanDangNhapLai => LoiTeams::CanDangNhapLai(self.tai_khoan.nhan.clone()),
            LoiToken::MatMang(s) => LoiTeams::TamThoi(s),
            LoiToken::Khac(s) => LoiTeams::TamThoi(format!(
                "Không lấy được quyền `{scope}` cho tài khoản `{}`: {s}",
                self.tai_khoan.nhan
            )),
        })?;
        let thieu = thieu_quyen(&moi.scope, scope);
        if !thieu.is_empty() {
            return Err(LoiTeams::ThongThuong(format!(
                "Tài khoản `{}` chưa được cấp quyền {}. Quản trị viên cần cấp phép (Grant admin consent), rồi đăng nhập lại.",
                self.tai_khoan.nhan,
                thieu.join(", ")
            )));
        }
        let het = Instant::now() + Duration::from_secs(moi.het_sau.saturating_sub(120).max(60));
        self.token
            .lock()
            .unwrap()
            .insert(scope.to_string(), (moi.access.clone(), het));
        Ok(moi.access)
    }

    /// Base Graph API URL (overridden by `AHW_TEAMS_GRAPH_URL` in tests).
    pub(crate) fn goc_graph(&self) -> &str {
        &self.cau_hinh.goc_graph
    }

    /// Sends one request. A 401/403 on a reused access token is retried once with a fresh one.
    /// Throttling is not retried here: the caller decides how to wait (`LoiTeams::QuaTai`).
    pub async fn gui(&self, yc: YeuCau<'_>) -> Result<reqwest::Response, LoiTeams> {
        let url = if yc.url.starts_with("http") {
            yc.url.to_string()
        } else {
            format!("{}/v1.0{}", self.cau_hinh.goc_graph, yc.url)
        };
        let mut lan = 0;
        let res = loop {
            let dung_lai = !yc.khong_token && self.token.lock().unwrap().contains_key(yc.scope);
            let mut req = self.http.request(yc.method.clone(), &url);
            let mut access = String::new();
            if !yc.khong_token {
                access = self.lay_access(yc.scope).await?;
                req = req.bearer_auth(&access);
            }
            if let Some(s) = yc.timeout_giay {
                req = req.timeout(Duration::from_secs(s));
            }
            if let Some(cr) = yc.content_range {
                req = req.header("Content-Range", cr);
            }
            if let Some(acc) = yc.accept {
                req = req.header("Accept", acc);
            }
            if let Some(im) = yc.if_match.filter(|s| !s.is_empty()) {
                req = req.header(
                    "If-Match",
                    if im.starts_with('"') {
                        im.to_string()
                    } else {
                        format!("\"{im}\"")
                    },
                );
            }
            if let Some(b) = yc.body {
                req = req
                    .header("Content-Type", "application/json; charset=utf-8")
                    .body(b.to_string());
            } else if let Some(bytes) = yc.bytes {
                req = req.body(bytes.to_vec());
            }
            let res = req.send().await.map_err(|e| {
                LoiTeams::TamThoi(format!("Lỗi kết nối Graph: {}", e.without_url()))
            })?;
            let tu_choi = matches!(
                res.status(),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            );
            if lan == 0 && dung_lai && tu_choi {
                self.bo_token(yc.scope, &access);
                lan += 1;
                continue;
            }
            break res;
        };
        let ma = res.status();
        if ma.is_success() {
            return Ok(res);
        }
        if ma == StatusCode::PRECONDITION_FAILED {
            return Err(LoiTeams::DonDaDoi(
                "Đơn vừa được người khác sửa trên Teams.".into(),
            ));
        }
        if matches!(
            ma,
            StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE
        ) {
            let cho = res
                .headers()
                .get("Retry-After")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse().ok());
            // No header: Microsoft's guidance is to back off; 30 s is the first step.
            return Err(LoiTeams::QuaTai(cho.unwrap_or(30)));
        }
        if ma == StatusCode::GONE {
            return Err(LoiTeams::DeltaHetHan);
        }
        let ly_do = ma.canonical_reason().unwrap_or("");
        let than = res.text().await.unwrap_or_default();
        let loi = if ma.is_server_error() {
            LoiTeams::TamThoi
        } else {
            LoiTeams::ThongThuong
        };
        Err(loi(format!(
            "Graph {}: {}",
            ma.as_u16(),
            doc_loi_graph(&than, ly_do)
        )))
    }

    /// Downloads to `dich`, whole or not at all: the bytes go to a file next to it, which takes
    /// its name at the end. `None` when there are more than `toi_da` bytes. Gives the size, which
    /// must be `dung` when the caller knows it.
    pub async fn tai_ve(
        &self,
        mut yc: YeuCau<'_>,
        dich: &Path,
        toi_da: u64,
        dung: Option<u64>,
    ) -> Result<Option<u64>, LoiTeams> {
        use tokio::io::AsyncWriteExt;
        let loi_ghi = |e: std::io::Error| {
            LoiTeams::ThongThuong(format!("Không ghi được `{}`: {e}", dich.display()))
        };
        // A big file on a slow line takes longer than the 120 s of an ordinary request.
        yc.timeout_giay = Some(1800);
        let mut res = self.gui(yc).await?;
        if res.content_length().is_some_and(|n| n > toi_da) {
            return Ok(None);
        }
        if let Some(cha) = dich.parent() {
            std::fs::create_dir_all(cha).map_err(loi_ghi)?;
        }
        let tam = crate::nho_tam::tep_tam(dich);
        let tai =
            async {
                let mut f = tokio::fs::File::create(&tam).await.map_err(loi_ghi)?;
                let mut dai = 0u64;
                while let Some(b) = res.chunk().await.map_err(|e| {
                    LoiTeams::TamThoi(format!("Lỗi kết nối Graph: {}", e.without_url()))
                })? {
                    dai += b.len() as u64;
                    if dai > toi_da {
                        return Ok(None);
                    }
                    f.write_all(&b).await.map_err(loi_ghi)?;
                }
                f.flush().await.map_err(loi_ghi)?;
                drop(f);
                if dung.is_some_and(|d| d != dai) {
                    return Err(LoiTeams::TamThoi(format!(
                        "Tải chưa đủ `{}`: {dai} byte, đáng lẽ {} byte",
                        dich.display(),
                        dung.unwrap_or(0)
                    )));
                }
                std::fs::rename(&tam, dich).map_err(loi_ghi)?;
                Ok(Some(dai))
            };
        let kq = tai.await;
        if !matches!(kq, Ok(Some(_))) {
            let _ = std::fs::remove_file(&tam);
        }
        kq
    }

    pub async fn get_json(&self, yc: YeuCau<'_>) -> Result<String, LoiTeams> {
        self.gui(yc)
            .await?
            .text()
            .await
            .map_err(|e| LoiTeams::ThongThuong(e.to_string()))
    }

    /// The page at `yc.url` and the pages its next links lead to, `toi_da` pages at most.
    pub async fn get_trang(&self, yc: YeuCau<'_>, toi_da: usize) -> Result<Vec<String>, LoiTeams> {
        let (scope, accept) = (yc.scope, yc.accept);
        let mut trang = vec![self.get_json(yc).await?];
        while trang.len() < toi_da
            && let Some(sau) = trang_sau(trang.last().unwrap())
        {
            trang.push(
                self.get_json(YeuCau {
                    accept,
                    ..YeuCau::get(&sau).scope(scope)
                })
                .await?,
            );
        }
        Ok(trang)
    }
}
