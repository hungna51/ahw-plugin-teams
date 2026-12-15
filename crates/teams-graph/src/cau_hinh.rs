//! Plugin settings AHW passes in the environment as `AHW_SETTING_<KEY>`.

use crate::tai_khoan::UngDung;

pub struct CauHinh {
    pub tenant_id: String,
    pub client_id: String,
    /// Company name for the User-Agent Microsoft asks for. May be empty.
    pub cong_ty: String,
    /// `https://login.microsoftonline.com`; a debug build takes `AHW_TEAMS_LOGIN_URL` for tests.
    pub goc_dang_nhap: String,
    /// `https://graph.microsoft.com`; a debug build takes `AHW_TEAMS_GRAPH_URL` for tests.
    pub goc_graph: String,
}

impl CauHinh {
    /// Missing tenant or client id is an error that points at the plugin settings (spec TK11).
    pub fn tu_moi_truong() -> Result<Self, String> {
        let can = |khoa: &str| {
            std::env::var(format!("AHW_SETTING_{}", khoa.to_uppercase()))
                .ok()
                .filter(|v| !v.trim().is_empty())
                .ok_or_else(|| {
                    format!("Thiếu `{khoa}`. Hãy điền trong trang cài đặt của plugin Teams.")
                })
        };
        Ok(Self {
            tenant_id: can("tenant_id")?,
            client_id: can("client_id")?,
            cong_ty: std::env::var("AHW_SETTING_CONG_TY").unwrap_or_default(),
            goc_dang_nhap: goc("AHW_TEAMS_LOGIN_URL", "https://login.microsoftonline.com"),
            goc_graph: goc("AHW_TEAMS_GRAPH_URL", "https://graph.microsoft.com"),
        })
    }

    pub fn ung_dung(&self) -> UngDung<'_> {
        UngDung {
            goc: &self.goc_dang_nhap,
            tenant_id: &self.tenant_id,
            client_id: &self.client_id,
        }
    }
}

fn goc(bien: &str, mac_dinh: &str) -> String {
    #[cfg(debug_assertions)]
    if let Ok(v) = std::env::var(bien) {
        return v;
    }
    let _ = bien;
    mac_dinh.to_string()
}
