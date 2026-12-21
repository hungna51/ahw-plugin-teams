//! Views of an order list (spec tab-don-che-do-xem): the views SharePoint has, the ones the
//! user makes in the app (saved on the machine only), reading the rows of a view, and grouping.

use crate::don::web_cua_list;
use crate::graph_client::{GraphClient, YeuCau};
use crate::models::LoiTeams;
use crate::nguon::Nguon;
use crate::parse_graph::bo_dau;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

const NOMETADATA: &str = "application/json;odata=nometadata";
/// Orders shown at most (CX8).
pub const TOI_DA_DON: usize = 500;
/// Pages read from one view at most (CX8).
pub const TOI_DA_TRANG: usize = 40;
pub const TOI_DA_COT: usize = 30;
pub const TOI_DA_TEN: usize = 80;

fn loi(s: impl Into<String>) -> LoiTeams {
    LoiTeams::ThongThuong(s.into())
}

/// A column of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cot {
    pub ten: String,
    pub tieu_de: String,
    pub loai: String,
}

/// A view SharePoint has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheDoSp {
    pub id: String,
    pub ten: String,
    pub mac_dinh: bool,
    pub cot: Vec<String>,
    pub truy_van: String,
    /// The `CustomFormatter` text of the view, which may hold `additionalRowClass` (G14).
    pub dinh_dang: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phep {
    Bang,
    Khac,
    Chua,
    Trong,
    KhacTrong,
    /// `gia_tri` is `from..to`, both `YYYY-MM-DD`.
    TrongKhoang,
    CuaToi,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DieuKien {
    pub cot: String,
    pub phep: Phep,
    #[serde(default)]
    pub gia_tri: String,
}

/// A view made in the app. Columns are internal names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheDoXem {
    pub ten: String,
    pub cot: Vec<String>,
    #[serde(default)]
    pub sap_xep: Vec<(String, bool)>,
    #[serde(default)]
    pub loc: Vec<DieuKien>,
    #[serde(default)]
    pub nhom: Vec<String>,
}

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn kieu_caml(loai: &str) -> &'static str {
    match loai {
        "Number" | "Currency" | "Integer" | "Counter" => "Number",
        "DateTime" => "DateTime",
        "Boolean" => "Boolean",
        "User" | "UserMulti" => "User",
        "Choice" | "MultiChoice" => "Choice",
        _ => "Text",
    }
}

impl CheDoXem {
    fn loai<'a>(cots: &'a [Cot], ten: &str) -> &'a str {
        cots.iter()
            .find(|c| c.ten == ten)
            .map_or("Text", |c| c.loai.as_str())
    }

    fn dieu_kien_caml(d: &DieuKien, cots: &[Cot]) -> String {
        let fr = format!("<FieldRef Name=\"{}\"/>", esc(&d.cot));
        let kieu = kieu_caml(Self::loai(cots, &d.cot));
        let v = esc(&d.gia_tri);
        let gt = |t: &str, x: &str| format!("<Value Type=\"{t}\">{x}</Value>");
        match d.phep {
            Phep::Bang => format!("<Eq>{fr}{}</Eq>", gt(kieu, &v)),
            Phep::Khac => format!("<Neq>{fr}{}</Neq>", gt(kieu, &v)),
            Phep::Chua => format!("<Contains>{fr}{}</Contains>", gt(kieu, &v)),
            Phep::Trong => format!("<IsNull>{fr}</IsNull>"),
            Phep::KhacTrong => format!("<IsNotNull>{fr}</IsNotNull>"),
            Phep::TrongKhoang => {
                let (tu, den) = d.gia_tri.split_once("..").unwrap_or(("", ""));
                let ngay = |x: &str| {
                    format!(
                        "<Value Type=\"DateTime\" IncludeTimeValue=\"FALSE\">{}</Value>",
                        esc(x)
                    )
                };
                format!(
                    "<And><Geq>{fr}{}</Geq><Leq>{fr}{}</Leq></And>",
                    ngay(tu),
                    ngay(den)
                )
            }
            Phep::CuaToi => format!(
                "<Eq><FieldRef Name=\"{}\" LookupId=\"TRUE\"/><Value Type=\"Integer\"><UserID/></Value></Eq>",
                esc(&d.cot)
            ),
        }
    }

    /// The `ViewXml` SharePoint runs. The group columns lead the sort order.
    pub fn viewxml(&self, cots: &[Cot]) -> String {
        let mut x = String::from("<View><ViewFields>");
        for c in &self.cot {
            x += &format!("<FieldRef Name=\"{}\"/>", esc(c));
        }
        x += "</ViewFields><Query>";
        let mut dk = self.loc.iter().map(|d| Self::dieu_kien_caml(d, cots));
        if let Some(dau) = dk.next() {
            x += &format!(
                "<Where>{}</Where>",
                dk.fold(dau, |a, c| format!("<And>{a}{c}</And>"))
            );
        }
        if !self.nhom.is_empty() {
            x += "<GroupBy Collapse=\"FALSE\">";
            for g in &self.nhom {
                x += &format!("<FieldRef Name=\"{}\"/>", esc(g));
            }
            x += "</GroupBy>";
        }
        let mut sap: Vec<(&str, bool)> = self.nhom.iter().map(|g| (g.as_str(), false)).collect();
        for (c, giam) in &self.sap_xep {
            if !self.nhom.contains(c) {
                sap.push((c, *giam));
            }
        }
        if !sap.is_empty() {
            x += "<OrderBy>";
            for (c, giam) in sap {
                let asc = if giam { "FALSE" } else { "TRUE" };
                x += &format!("<FieldRef Name=\"{}\" Ascending=\"{asc}\"/>", esc(c));
            }
            x += "</OrderBy>";
        }
        x + "</Query><RowLimit Paged=\"TRUE\">100</RowLimit></View>"
    }

    /// The view without the columns the list no longer has, and the names of those columns.
    pub fn bo_cot_mat(&self, cots: &[Cot]) -> (CheDoXem, Vec<String>) {
        let co = |c: &str| cots.iter().any(|x| x.ten == c);
        let mut mat = Vec::new();
        let mut giu = |c: &String| {
            let ok = co(c);
            if !ok && !mat.contains(c) {
                mat.push(c.clone());
            }
            ok
        };
        let v = CheDoXem {
            ten: self.ten.clone(),
            cot: self.cot.iter().filter(|c| giu(c)).cloned().collect(),
            sap_xep: self
                .sap_xep
                .iter()
                .filter(|(c, _)| giu(c))
                .cloned()
                .collect(),
            loc: self.loc.iter().filter(|d| giu(&d.cot)).cloned().collect(),
            nhom: self.nhom.iter().filter(|c| giu(c)).cloned().collect(),
        };
        (v, mat)
    }
}

fn khoa(s: &str) -> String {
    bo_dau(s.trim()).to_lowercase()
}

/// The column with this display title or internal name, accents and case ignored.
pub fn tim_cot<'a>(cots: &'a [Cot], s: &str) -> Option<&'a Cot> {
    let k = khoa(s);
    cots.iter()
        .find(|c| khoa(&c.tieu_de) == k || c.ten.to_lowercase() == s.trim().to_lowercase())
}

fn dong(s: &str) -> Vec<&str> {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).collect()
}

/// What the form of a view holds, as typed.
pub struct Form<'a> {
    pub ten: &'a str,
    pub cot: &'a str,
    pub sap_xep: &'a str,
    pub loc: &'a str,
    pub nhom1: &'a str,
    pub nhom2: &'a str,
}

fn cot_ten(cots: &[Cot], s: &str, ngu_canh: &str) -> Result<String, String> {
    tim_cot(cots, s)
        .map(|c| c.ten.clone())
        .ok_or_else(|| format!("{ngu_canh}: không có cột `{}` trong danh sách", s.trim()))
}

fn kieu_cho_chua(loai: &str) -> bool {
    matches!(
        loai,
        "Text" | "Note" | "Choice" | "MultiChoice" | "Computed" | "URL"
    )
}

fn ngay_ok(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").is_ok()
}

fn doc_dieu_kien(cots: &[Cot], l: &str, n: usize) -> Result<DieuKien, String> {
    let ngu = format!("Bộ lọc, dòng {n}");
    let phan: Vec<&str> = l.split('|').map(str::trim).collect();
    if phan.len() < 2 || phan.len() > 3 {
        return Err(format!("{ngu}: cần dạng `cột | phép | giá trị`"));
    }
    let cot = tim_cot(cots, phan[0])
        .ok_or_else(|| format!("{ngu}: không có cột `{}` trong danh sách", phan[0]))?;
    let gia_tri = phan.get(2).copied().unwrap_or("").to_string();
    let phep = match khoa(phan[1]).as_str() {
        "=" => Phep::Bang,
        "≠" => Phep::Khac,
        "chua" => Phep::Chua,
        "trong" => Phep::Trong,
        "khac trong" => Phep::KhacTrong,
        "tu..den" => Phep::TrongKhoang,
        "cua toi" => Phep::CuaToi,
        _ => return Err(format!("{ngu}: phép `{}` không có", phan[1])),
    };
    let user = matches!(cot.loai.as_str(), "User" | "UserMulti");
    match phep {
        Phep::Bang | Phep::Khac if gia_tri.is_empty() => {
            return Err(format!("{ngu}: thiếu giá trị"));
        }
        Phep::Bang | Phep::Khac
            if matches!(cot.loai.as_str(), "Number" | "Currency" | "Integer")
                && gia_tri.parse::<f64>().is_err() =>
        {
            return Err(format!("{ngu}: `{gia_tri}` không phải số"));
        }
        Phep::Chua if !kieu_cho_chua(&cot.loai) => {
            return Err(format!(
                "{ngu}: phép chứa không hợp với cột kiểu {}",
                cot.loai
            ));
        }
        Phep::Chua if gia_tri.is_empty() => return Err(format!("{ngu}: thiếu giá trị")),
        Phep::CuaToi if !user => return Err(format!("{ngu}: `của tôi` chỉ dùng cho cột người")),
        Phep::TrongKhoang => {
            let ok = cot.loai == "DateTime"
                && gia_tri
                    .split_once("..")
                    .is_some_and(|(a, b)| ngay_ok(a) && ngay_ok(b));
            if !ok {
                return Err(format!(
                    "{ngu}: `từ..đến` cần cột ngày và giá trị dạng 2026-12-01..2026-12-31"
                ));
            }
        }
        _ => {}
    }
    Ok(DieuKien {
        cot: cot.ten.clone(),
        phep,
        gia_tri,
    })
}

impl Form<'_> {
    /// Checks the form against the list's columns. Names are checked by the caller.
    pub fn kiem(&self, cots: &[Cot]) -> Result<CheDoXem, String> {
        let ten = self.ten.trim();
        if ten.is_empty() {
            return Err("Chế độ xem phải có tên".into());
        }
        if ten.chars().count() > TOI_DA_TEN {
            return Err(format!("Tên dài quá {TOI_DA_TEN} ký tự"));
        }
        let ds_cot = dong(self.cot);
        if ds_cot.len() > TOI_DA_COT {
            return Err(format!("Chọn tối đa {TOI_DA_COT} cột"));
        }
        if ds_cot.is_empty() {
            return Err("Chọn ít nhất một cột hiện".into());
        }
        let cot = ds_cot
            .iter()
            .map(|c| cot_ten(cots, c, "Cột hiện"))
            .collect::<Result<Vec<_>, _>>()?;
        let mut sap_xep = Vec::new();
        for (i, l) in dong(self.sap_xep).into_iter().enumerate() {
            let (c, giam) = match l.rsplit_once(' ') {
                Some((c, h)) if khoa(h) == "giam" => (c, true),
                Some((c, h)) if khoa(h) == "tang" => (c, false),
                _ => (l, false),
            };
            sap_xep.push((cot_ten(cots, c, &format!("Sắp xếp, dòng {}", i + 1))?, giam));
        }
        let loc = dong(self.loc)
            .into_iter()
            .enumerate()
            .map(|(i, l)| doc_dieu_kien(cots, l, i + 1))
            .collect::<Result<Vec<_>, _>>()?;
        let mut nhom = Vec::new();
        for g in [self.nhom1, self.nhom2]
            .iter()
            .filter(|g| !g.trim().is_empty())
        {
            nhom.push(cot_ten(cots, g, "Nhóm")?);
        }
        Ok(CheDoXem {
            ten: ten.to_string(),
            cot,
            sap_xep,
            loc,
            nhom,
        })
    }
}

/// The group columns, sort and fields of a SharePoint view's CAML (a clone keeps these only).
pub fn doc_truy_van(truy_van: &str) -> (Vec<String>, Vec<(String, bool)>) {
    let ten = |s: &str| {
        let re = regex::Regex::new(r#"<FieldRef\s+Name=["']([^"']+)["']([^>]*)>"#).unwrap();
        re.captures_iter(s)
            .map(|c| {
                let giam = c[2].to_ascii_uppercase().contains("ASCENDING=\"FALSE\"")
                    || c[2].to_ascii_uppercase().contains("ASCENDING='FALSE'");
                (c[1].to_string(), giam)
            })
            .collect::<Vec<_>>()
    };
    let khoi = |tag: &str| {
        let re = regex::Regex::new(&format!(r"(?s)<{tag}[^>]*>(.*?)</{tag}>")).unwrap();
        re.captures(truy_van)
            .map(|c| c[1].to_string())
            .unwrap_or_default()
    };
    let nhom = ten(&khoi("GroupBy")).into_iter().map(|(c, _)| c).collect();
    (nhom, ten(&khoi("OrderBy")))
}

/// `views.json`: the views made in the app, per list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoCheDoXem {
    pub danh_sach: BTreeMap<String, Vec<CheDoXem>>,
}

impl SoCheDoXem {
    pub fn doc(thu_muc: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(thu_muc.join("views.json")) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| format!("views.json: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("views.json: {e}")),
        }
    }

    /// Writes a temporary file and renames it, so a failed write leaves the old file whole.
    pub fn ghi(&self, thu_muc: &Path) -> Result<(), String> {
        std::fs::create_dir_all(thu_muc).map_err(|e| format!("views.json: {e}"))?;
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tam = thu_muc.join("views.json.tmp");
        std::fs::write(&tam, s).map_err(|e| format!("views.json: {e}"))?;
        std::fs::rename(&tam, thu_muc.join("views.json")).map_err(|e| format!("views.json: {e}"))
    }

    pub fn cua(&self, list_id: &str) -> &[CheDoXem] {
        self.danh_sach.get(list_id).map_or(&[], Vec::as_slice)
    }

    pub fn cua_mut(&mut self, list_id: &str) -> &mut Vec<CheDoXem> {
        self.danh_sach.entry(list_id.to_string()).or_default()
    }
}

/// Where the rows of a view come from.
pub enum NguonXem {
    /// A SharePoint view, by id.
    Sp(String),
    /// A `ViewXml`.
    Xml(String),
}

impl GraphClient {
    fn rest_list(&self, n: &Nguon) -> Result<(String, String), LoiTeams> {
        let (scope, web) = web_cua_list(&n.list_url)?;
        Ok((scope, format!("{web}/_api/web/lists(guid'{}')", n.list_id)))
    }

    /// The table views of the list that are not hidden.
    pub async fn doc_che_do_sp(&self, n: &Nguon) -> Result<Vec<CheDoSp>, LoiTeams> {
        let (scope, goc) = self.rest_list(n)?;
        let url = format!(
            "{goc}/views?$select=Id,Title,DefaultView,Hidden,ViewType,ViewType2,ViewQuery,CustomFormatter&$expand=ViewFields"
        );
        let yc = YeuCau {
            accept: Some(NOMETADATA),
            ..YeuCau::get(&url).scope(&scope)
        };
        let v: Value =
            serde_json::from_str(&self.get_json(yc).await?).map_err(|e| loi(e.to_string()))?;
        let chu = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
        Ok(v["value"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter(|x| {
                x["Hidden"] != true
                    && x["ViewType"]
                        .as_str()
                        .is_some_and(|t| t.eq_ignore_ascii_case("html"))
                    // Table views are `LISTFIXED` or `COMPACTLIST` (T0); calendar, board and
                    // gallery views are other kinds.
                    && x["ViewType2"]
                        .as_str()
                        .is_none_or(|t| t.is_empty() || t.to_ascii_uppercase().contains("LIST"))
            })
            .map(|x| CheDoSp {
                id: chu(x, "Id"),
                ten: chu(x, "Title"),
                mac_dinh: x["DefaultView"] == true,
                cot: x["ViewFields"]["Items"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|c| c.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                truy_van: chu(x, "ViewQuery"),
                dinh_dang: chu(x, "CustomFormatter"),
            })
            .collect())
    }

    pub async fn doc_cot_sp(&self, n: &Nguon) -> Result<Vec<Cot>, LoiTeams> {
        let (scope, goc) = self.rest_list(n)?;
        let url = format!("{goc}/fields?$select=InternalName,Title,TypeAsString,Hidden");
        let yc = YeuCau {
            accept: Some(NOMETADATA),
            ..YeuCau::get(&url).scope(&scope)
        };
        let v: Value =
            serde_json::from_str(&self.get_json(yc).await?).map_err(|e| loi(e.to_string()))?;
        Ok(v["value"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter(|x| x["Hidden"] != true)
            .map(|x| Cot {
                ten: x["InternalName"].as_str().unwrap_or("").to_string(),
                tieu_de: x["Title"].as_str().unwrap_or("").to_string(),
                loai: x["TypeAsString"].as_str().unwrap_or("").to_string(),
            })
            .collect())
    }

    /// The rows of a view, and whether the view has more rows than were read. Reading stops
    /// once more than `toi_da` rows are in, or after `TOI_DA_TRANG` pages.
    pub async fn doc_dong_xem(
        &self,
        n: &Nguon,
        nguon: &NguonXem,
        toi_da: usize,
    ) -> Result<(Vec<Value>, bool), LoiTeams> {
        let (scope, goc) = self.rest_list(n)?;
        let (mut url, than) = match nguon {
            NguonXem::Sp(id) => (
                format!(
                    "{goc}/RenderListDataAsStream?View={}",
                    urlencoding::encode(id)
                ),
                json!({"parameters": {"RenderOptions": 2}}),
            ),
            NguonXem::Xml(x) => (
                format!("{goc}/RenderListDataAsStream"),
                json!({"parameters": {"RenderOptions": 2, "ViewXml": x}}),
            ),
        };
        let than = than.to_string();
        let mut dong = Vec::new();
        let mut con_nua = false;
        for _ in 0..TOI_DA_TRANG {
            let yc = YeuCau {
                accept: Some(NOMETADATA),
                ..YeuCau::post(&url, &than).scope(&scope)
            };
            let v: Value =
                serde_json::from_str(&self.get_json(yc).await?).map_err(|e| loi(e.to_string()))?;
            dong.extend(v["Row"].as_array().cloned().unwrap_or_default());
            con_nua = false;
            match v["NextHref"].as_str().filter(|s| !s.is_empty()) {
                Some(sau) => {
                    con_nua = true;
                    if dong.len() > toi_da {
                        break;
                    }
                    url = format!("{goc}/RenderListDataAsStream{sau}");
                }
                None => break,
            }
        }
        Ok((dong, con_nua))
    }
}

/// One line of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dong {
    /// A group header: its text, how many orders it holds, and 1 or 2 for its depth (G14).
    Nhom {
        label: String,
        count: usize,
        level: u8,
    },
    Don {
        id: String,
        o: Vec<String>,
    },
}

fn ten_nguoi(v: &Value) -> String {
    for k in [
        "title",
        "Title",
        "lookupValue",
        "LookupValue",
        "DisplayName",
        "displayName",
    ] {
        if let Some(s) = v[k].as_str() {
            return s.to_string();
        }
    }
    String::new()
}

/// A cell as the user reads it (CX7).
pub fn o_chu(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => {
            let b = s.as_bytes();
            let ngay = b.len() >= 11 && b[4] == b'-' && b[7] == b'-' && b[10] == b'T';
            if ngay {
                s[..10].to_string()
            } else if s.contains('<') && s.contains('>') {
                // A rich-text column comes as HTML.
                static THE: std::sync::LazyLock<regex::Regex> =
                    std::sync::LazyLock::new(|| regex::Regex::new(r"<[^>]*>").unwrap());
                THE.replace_all(s, "")
                    .replace("&nbsp;", " ")
                    .trim()
                    .to_string()
            } else {
                s.clone()
            }
        }
        Value::Bool(b) => (if *b { "Có" } else { "Không" }).to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a
            .iter()
            .map(o_chu)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(_) => ten_nguoi(v),
    }
}

/// A cell on one short line: long or multi-line text would make the row tall (M-CX-01).
fn ngan(s: &str) -> String {
    const TOI_DA: usize = 80;
    let mot_dong = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if mot_dong.chars().count() > TOI_DA {
        format!("{}…", mot_dong.chars().take(TOI_DA).collect::<String>())
    } else {
        mot_dong
    }
}

/// The value of a column in a row. The title column `LinkTitle` is `Title` in a row (T0).
pub fn gia_tri<'a>(r: &'a Value, c: &str) -> &'a Value {
    if r[c].is_null() && c.starts_with("LinkTitle") {
        &r["Title"]
    } else {
        &r[c]
    }
}

/// Header of the cells, and the lines of the table with group headers (CX6).
pub fn dung_bang(
    cot_xem: &[String],
    nhom: &[String],
    cots: &[Cot],
    rows: &[Value],
) -> (Vec<String>, Vec<Dong>) {
    let tieu_de = |c: &str| {
        cots.iter()
            .find(|x| x.ten == c)
            .map_or(c.to_string(), |x| x.tieu_de.clone())
    };
    let rows = &rows[..rows.len().min(TOI_DA_DON)];
    let o_cua = |r: &Value, c: &str| o_chu(gia_tri(r, c));
    let don = |r: &Value| Dong::Don {
        id: o_chu(&r["ID"]),
        o: cot_xem.iter().map(|c| ngan(&o_cua(r, c))).collect(),
    };
    fn gom(
        rows: &[&Value],
        nhom: &[String],
        sau: usize,
        out: &mut Vec<Dong>,
        don: &dyn Fn(&Value) -> Dong,
    ) {
        let Some(c) = nhom.first() else {
            out.extend(rows.iter().map(|r| don(r)));
            return;
        };
        let mut nhom_con: Vec<(String, Vec<&Value>)> = Vec::new();
        for r in rows {
            let k = o_chu(gia_tri(r, c));
            match nhom_con.iter_mut().find(|(g, _)| *g == k) {
                Some((_, v)) => v.push(r),
                None => nhom_con.push((k, vec![r])),
            }
        }
        // A raw value can differ (a date with another time) while SharePoint shows the same text:
        // groups with the same shown text are one group, their sizes added.
        let mut theo_chu: Vec<(String, usize, Vec<&Value>)> = Vec::new();
        for (k, v) in nhom_con {
            // SharePoint sends the size and the shown text of a group on its first row (T0).
            let dem = v[0][format!("{c}.COUNT.group")]
                .as_str()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(v.len());
            let hien = v[0][format!("{c}.groupdisp")].as_str().unwrap_or("");
            let k = if !hien.is_empty() {
                hien.to_string()
            } else {
                k
            };
            let k = if k.is_empty() {
                "(Trống)".to_string()
            } else {
                k
            };
            match theo_chu.iter_mut().find(|(g, _, _)| *g == k) {
                Some((_, d, rows)) => {
                    *d += dem;
                    rows.extend(v);
                }
                None => theo_chu.push((k, dem, v)),
            }
        }
        for (k, dem, v) in theo_chu {
            out.push(Dong::Nhom {
                label: k,
                count: dem,
                level: (sau + 1) as u8,
            });
            gom(&v, &nhom[1..], sau + 1, out, don);
        }
    }
    let ds: Vec<&Value> = rows.iter().collect();
    let mut out = Vec::new();
    gom(&ds, nhom, 0, &mut out, &don);
    (cot_xem.iter().map(|c| tieu_de(c)).collect(), out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cot(ten: &str, tieu_de: &str) -> Cot {
        Cot {
            ten: ten.into(),
            tieu_de: tieu_de.into(),
            loai: "Text".into(),
        }
    }

    /// T0: SharePoint answers the title column `LinkTitle` under the key `Title`.
    #[test]
    fn the_title_column_is_read_from_title() {
        let cots = [cot("LinkTitle", "Mã"), cot("TT", "Trạng thái")];
        let rows = [json!({"ID": "1", "Title": "AB-1", "TT": "X"})];
        let (tieu, bang) = dung_bang(&["LinkTitle".into(), "TT".into()], &[], &cots, &rows);
        assert_eq!(tieu, ["Mã", "Trạng thái"]);
        assert_eq!(
            bang,
            [Dong::Don {
                id: "1".into(),
                o: vec!["AB-1".into(), "X".into()]
            }]
        );
    }

    #[test]
    fn a_long_multi_line_cell_becomes_one_short_line() {
        let cots = [cot("CY", "Chú ý")];
        let dai = format!("dòng một\n\ndòng hai {}", "x".repeat(200));
        let rows = [json!({"ID": "1", "CY": dai})];
        let (_, bang) = dung_bang(&["CY".into()], &[], &cots, &rows);
        let Dong::Don { o, .. } = &bang[0] else {
            panic!()
        };
        assert!(o[0].starts_with("dòng một dòng hai x") && !o[0].contains('\n'));
        assert_eq!(o[0].chars().count(), 81);
    }

    /// T0: a group's size and shown text come with its first row.
    #[test]
    fn a_group_uses_the_size_and_text_sharepoint_sends() {
        let cots = [cot("HAN", "Hạn")];
        let rows = [
            json!({"ID": "1", "HAN": "28/09/2026", "HAN.COUNT.group": "7", "HAN.groupdisp": "28/09/2026"}),
            json!({"ID": "2", "HAN": "28/09/2026"}),
        ];
        let (_, bang) = dung_bang(&["HAN".into()], &["HAN".into()], &cots, &rows);
        assert_eq!(
            bang[0],
            Dong::Nhom {
                label: "28/09/2026".into(),
                count: 7,
                level: 1
            }
        );
    }

    /// Two raw values (a date with a different time) that SharePoint shows as the same day are one group.
    #[test]
    fn groups_with_the_same_shown_text_are_one_group() {
        let cots = [cot("HAN", "Hạn")];
        let rows = [
            json!({"ID": "1", "HAN": "09/10/2026 7:00", "HAN.COUNT.group": "2", "HAN.groupdisp": "09/10/2026"}),
            json!({"ID": "2", "HAN": "09/10/2026 9:30", "HAN.COUNT.group": "2", "HAN.groupdisp": "09/10/2026"}),
        ];
        let (_, bang) = dung_bang(&["HAN".into()], &["HAN".into()], &cots, &rows);
        let heads: Vec<_> = bang
            .iter()
            .filter(|d| matches!(d, Dong::Nhom { .. }))
            .collect();
        assert_eq!(heads.len(), 1);
        assert_eq!(bang.len(), 3);
    }
}
