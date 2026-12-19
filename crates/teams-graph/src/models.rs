use chrono::{DateTime, Local, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone)]
pub enum LoiTeams {
    /// The order was changed by someone else since it was read (HTTP 412).
    DonDaDoi(String),
    /// The account with this label has no usable refresh token.
    CanDangNhapLai(String),
    /// Microsoft is throttling: wait this many seconds.
    QuaTai(u64),
    /// The delta link is too old (HTTP 410): read the whole list again.
    DeltaHetHan,
    /// Connection failure, token endpoint trouble or a Graph 5xx: try again later.
    TamThoi(String),
    ThongThuong(String),
}

impl LoiTeams {
    pub fn msg(&self) -> String {
        match self {
            LoiTeams::DonDaDoi(s) | LoiTeams::ThongThuong(s) | LoiTeams::TamThoi(s) => s.clone(),
            LoiTeams::CanDangNhapLai(nhan) => format!("Tài khoản `{nhan}` cần đăng nhập lại"),
            LoiTeams::DeltaHetHan => "Mốc thay đổi của danh sách đã hết hạn".to_string(),
            LoiTeams::QuaTai(giay) => {
                format!("Microsoft đang giới hạn tần suất, thử lại sau {giay} giây")
            }
        }
    }
}

impl fmt::Display for LoiTeams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg())
    }
}

impl std::error::Error for LoiTeams {}

impl From<String> for LoiTeams {
    fn from(s: String) -> Self {
        LoiTeams::ThongThuong(s)
    }
}

impl From<&str> for LoiTeams {
    fn from(s: &str) -> Self {
        LoiTeams::ThongThuong(s.to_string())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabTeams {
    pub id: String,
    pub ten: String,
    pub list_url: Option<String>,
    pub entity_id: Option<String>,
    pub web_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CotList {
    pub ten: String,
    pub tieu_de: String,
    pub loai: String,
    pub lua_chon: Vec<String>,
    pub chon_nhieu: bool,
    pub co_gio: bool,
    pub chu_html: bool,
    pub nhieu_dong: bool,
    pub bat_buoc: bool,
}

impl CotList {
    pub fn sua_duoc(&self) -> bool {
        matches!(
            self.loai.as_str(),
            "number" | "choice" | "boolean" | "dateTime" | "personOrGroup"
        ) || (self.loai == "text" && !self.chu_html)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CotChinh {
    pub han: Option<String>,
    pub trang_thai: Option<String>,
    pub do_kho: Option<String>,
    pub trien_khai: Option<String>,
    pub check: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DonTeams {
    pub id: String,
    pub web_url: String,
    pub title: String,
    pub trang_thai: String,
    pub do_kho: String,
    pub trien_khai: String,
    pub check: String,
    pub etag: String,
    pub han: Option<DateTime<Local>>,
    pub tho: HashMap<String, serde_json::Value>,
    pub hoi_thoai_meta: String,
    pub hoi_thoai_cot: String,
    pub co_tep: bool,
    pub tat_ca: Vec<(String, String)>,
}

impl DonTeams {
    pub fn cua_toi(&self, ten: &str) -> bool {
        !ten.is_empty() && (self.trien_khai.contains(ten) || self.check.contains(ten))
    }

    pub fn gia_tri_cot(&self, tieu_de: &str) -> &str {
        self.tat_ca
            .iter()
            .find(|(k, _)| k == tieu_de)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThoList {
    pub cot: String,
    pub nguoi: Vec<String>,
    pub dong: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoiThoai {
    pub conv_id: String,
    pub channel_id: String,
    pub team_internal_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TepDinhKem {
    pub ten: String,
    pub duong_dan: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TinNhan {
    pub id: String,
    pub nguoi: String,
    pub chu: String,
    pub luc: Option<NaiveDateTime>,
    pub anh: Vec<String>,
    pub tep: Vec<TepDinhKem>,
    /// Title of each Adaptive card attached to the message.
    pub the: Vec<String>,
    pub html: String,
    pub goc_id: String,
    pub la_tin_nguoi: bool,
    /// Entra id of the sender (empty for an app or a system message).
    #[serde(default)]
    pub nguoi_id: String,
    #[serde(default)]
    pub cam_xuc: Vec<CamXuc>,
}

/// The reactions of one kind on a message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CamXuc {
    /// `like`, `heart`... or a unicode emoji, as Graph names it.
    pub loai: String,
    pub nguoi_id: Vec<String>,
    pub nguoi: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NguoiTag {
    pub id: String,
    pub ten: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnhChuyen {
    pub tam_id: String,
    pub loai_noi_dung: String,
    pub byte: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TepChuyen {
    pub ten: String,
    pub url: String,
    pub id: String,
}
