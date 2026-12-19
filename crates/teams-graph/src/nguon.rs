//! Sources: the order lists the user has set up, and which column plays which role in each.

use crate::loc::BoLoc;
use crate::models::CotChinh;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::str::FromStr;

/// What a column means. The user assigns roles per source; no column name is fixed in code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vai {
    TrangThai,
    Han,
    NguoiLam,
    NguoiCheck,
    DoKho,
    ChuY,
}

impl Vai {
    pub const TAT_CA: [Vai; 6] = [
        Vai::TrangThai,
        Vai::Han,
        Vai::NguoiLam,
        Vai::NguoiCheck,
        Vai::DoKho,
        Vai::ChuY,
    ];

    /// The name used in JSON, block config and tool arguments.
    pub fn ten(self) -> &'static str {
        match self {
            Vai::TrangThai => "trang_thai",
            Vai::Han => "han",
            Vai::NguoiLam => "nguoi_lam",
            Vai::NguoiCheck => "nguoi_check",
            Vai::DoKho => "do_kho",
            Vai::ChuY => "chu_y",
        }
    }
}

/// The name shown to the user.
impl fmt::Display for Vai {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Vai::TrangThai => "trạng thái",
            Vai::Han => "hạn",
            Vai::NguoiLam => "người làm",
            Vai::NguoiCheck => "người check",
            Vai::DoKho => "độ khó",
            Vai::ChuY => "chú ý",
        })
    }
}

impl FromStr for Vai {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        Vai::TAT_CA
            .into_iter()
            .find(|v| v.ten() == s)
            .ok_or_else(|| {
                let ten: Vec<&str> = Vai::TAT_CA.iter().map(|v| v.ten()).collect();
                format!("Không có vai cột `{s}`. Vai hợp lệ: {}", ten.join(", "))
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nguon {
    pub ten: String,
    pub nhom_id: String,
    pub kenh_id: String,
    pub site_id: String,
    pub list_id: String,
    pub list_url: String,
    /// Role to the list's internal column name.
    #[serde(default)]
    pub vai: BTreeMap<Vai, String>,
}

impl Nguon {
    /// The column with this role, or an error naming the source and the role (spec WF7).
    pub fn cot(&self, vai: Vai) -> Result<&str, String> {
        self.vai.get(&vai).map(String::as_str).ok_or_else(|| {
            format!(
                "Nguồn `{}` chưa gán cột cho vai {vai}. Gán trong tab Thiết lập (Cài đặt › Plugin › Teams).",
                self.ten
            )
        })
    }

    /// The role columns in the shape the list parser reads.
    pub fn cot_chinh(&self) -> CotChinh {
        let lay = |v| self.vai.get(&v).cloned();
        CotChinh {
            han: lay(Vai::Han),
            trang_thai: lay(Vai::TrangThai),
            do_kho: lay(Vai::DoKho),
            trien_khai: lay(Vai::NguoiLam),
            check: lay(Vai::NguoiCheck),
        }
    }

    /// A filter may only use roles this source has a column for.
    pub fn kiem_bo_loc(&self, loc: &BoLoc) -> Result<(), String> {
        let dung = [
            (Vai::TrangThai, &loc.trang_thai),
            (Vai::NguoiLam, &loc.nguoi_lam),
            (Vai::NguoiCheck, &loc.nguoi_check),
            (Vai::DoKho, &loc.do_kho),
        ];
        for (vai, gia_tri) in dung {
            if !gia_tri.is_empty() {
                self.cot(vai)?;
            }
        }
        Ok(())
    }
}

/// Content of `sources.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoNguon {
    pub nguon: Vec<Nguon>,
}

impl SoNguon {
    pub fn doc(thu_muc: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(thu_muc.join("sources.json")) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| format!("sources.json: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("sources.json: {e}")),
        }
    }

    pub fn ghi(&self, thu_muc: &Path) -> Result<(), String> {
        std::fs::create_dir_all(thu_muc).map_err(|e| e.to_string())?;
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(thu_muc.join("sources.json"), s).map_err(|e| e.to_string())
    }

    /// The source with this name, or an error listing the sources that exist (spec WF7).
    pub fn tim(&self, ten: &str) -> Result<&Nguon, String> {
        self.nguon.iter().find(|n| n.ten == ten).ok_or_else(|| {
            let co: Vec<&str> = self.nguon.iter().map(|n| n.ten.as_str()).collect();
            if co.is_empty() {
                format!("Không có nguồn `{ten}`: chưa khai nguồn nào. Thêm trong tab Thiết lập (Cài đặt › Plugin › Teams).")
            } else {
                format!("Không có nguồn `{ten}`. Nguồn hiện có: {}", co.join(", "))
            }
        })
    }

    fn tim_mut(&mut self, ten: &str) -> Result<&mut Nguon, String> {
        self.tim(ten)?;
        Ok(self
            .nguon
            .iter_mut()
            .find(|n| n.ten == ten)
            .expect("found above"))
    }

    fn kiem_ten_moi(&self, ten: &str) -> Result<(), String> {
        if ten.trim().is_empty() {
            return Err("Tên nguồn không được để trống".into());
        }
        if self.nguon.iter().any(|n| n.ten == ten) {
            return Err(format!("Tên nguồn `{ten}` đã được dùng"));
        }
        Ok(())
    }

    pub fn them(&mut self, moi: Nguon) -> Result<(), String> {
        self.kiem_ten_moi(&moi.ten)?;
        self.nguon.push(moi);
        Ok(())
    }

    pub fn doi_ten(&mut self, cu: &str, moi: &str) -> Result<(), String> {
        self.tim(cu)?;
        self.kiem_ten_moi(moi)?;
        self.tim_mut(cu)?.ten = moi.to_string();
        Ok(())
    }

    /// Assigns a column to a role; `None` takes the role away.
    pub fn gan_vai(&mut self, ten: &str, vai: Vai, cot: Option<&str>) -> Result<(), String> {
        let n = self.tim_mut(ten)?;
        match cot {
            Some(c) => n.vai.insert(vai, c.to_string()),
            None => n.vai.remove(&vai),
        };
        Ok(())
    }

    pub fn xoa(&mut self, ten: &str) -> Result<(), String> {
        self.tim(ten)?;
        self.nguon.retain(|n| n.ten != ten);
        Ok(())
    }
}
