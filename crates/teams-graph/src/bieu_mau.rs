//! The SharePoint form format of a list (header, sections, column kinds and colours), read
//! over SharePoint REST and turned into a neutral description. A format is kept in a file
//! for ten minutes, because every tab command is a new process (G13, N4).

use crate::don::web_cua_list;
use crate::graph_client::{GraphClient, YeuCau};
use crate::models::LoiTeams;
use crate::nguon::Nguon;
use crate::tai_khoan::thu_muc_du_lieu;
use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const NOMETADATA: &str = "application/json;odata=nometadata";
const SONG_GIAY: u64 = 600;
/// Colour of a choice or person that has none, or has a class this table does not know.
pub const TRUNG_TINH: &str = "#E1DFDD";

/// The names of the `sp-css-backgroundColor-Bg<Name>` classes, as colours.
const BANG_MAU: &[(&str, &str)] = &[
    ("Lavender", "#C9B6E4"),
    ("MintGreen", "#A8E6CF"),
    ("CornflowerBlue", "#9DB7F0"),
    ("LightGray", "#EDEBE9"),
    ("LightBlue", "#B3E0F7"),
    ("Coral", "#FF8C7A"),
    ("Gold", "#F2C94C"),
    ("Orange", "#F7A64B"),
    ("Cyan", "#7FDDE9"),
    ("Red", "#EF7B7B"),
    ("Green", "#8AD28A"),
    ("Yellow", "#F7E26B"),
    ("Pink", "#F5A9D0"),
    ("Purple", "#B79AE0"),
    ("Blue", "#7FB2F0"),
    ("Gray", "#C8C6C4"),
    // Seen on a real list; the shades are estimates, not Microsoft's own.
    ("LightPurple", "#D9C9F0"),
    ("Mauve", "#D8B4C8"),
    ("Peach", "#FFCBA4"),
];

fn loi(s: impl Into<String>) -> LoiTeams {
    LoiTeams::ThongThuong(s.into())
}

/// A piece of a header text: literal text, or the value of a column (internal name).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phan {
    Chu(String),
    Cot(String),
}

/// The header as the list defines it; the texts still wait for an item's values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DauMau {
    pub color: String,
    pub subtitle: Vec<Phan>,
    pub title: Vec<Phan>,
}

/// The header of one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dau {
    pub title: String,
    pub subtitle: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nhom {
    pub tieu_de: String,
    /// Internal names, in the order of the form.
    pub cot: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LuaChon {
    pub gia_tri: String,
    pub mau: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cot {
    /// Internal name.
    pub ten: String,
    /// Display title.
    pub nhan: String,
    /// `text`, `multiline`, `number`, `date`, `datetime`, `choice`, `multichoice`, `person`,
    /// `link`; any other SharePoint type keeps its lower-case name.
    pub kieu: String,
    pub bat_buoc: bool,
    /// Read-only column, or rich text (shown as plain text, not edited).
    pub chi_doc: bool,
    pub rich_text: bool,
    pub lua_chon: Vec<LuaChon>,
    pub mau_nguoi: Option<String>,
    /// The column holds several values (`AllowMultipleValues`, or a `*Multi` type).
    #[serde(default)]
    pub nhieu: bool,
    /// Every value of a choice column, in the order of the list (colours are in `lua_chon`).
    #[serde(default)]
    pub gia_tri: Vec<String>,
}

impl Cot {
    pub fn mau_lua_chon(&self, gia_tri: &str) -> &str {
        self.lua_chon
            .iter()
            .find(|l| l.gia_tri == gia_tri)
            .map_or(TRUNG_TINH, |l| l.mau.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoTaBieuMau {
    pub dau: Option<DauMau>,
    pub nhom: Vec<Nhom>,
    pub cot: Vec<Cot>,
}

impl MoTaBieuMau {
    pub fn cot(&self, ten: &str) -> Option<&Cot> {
        self.cot.iter().find(|c| c.ten == ten)
    }

    /// The header of an item. `gia_tri` gives the text of a column by internal name.
    /// An empty title falls back to the Title column, then to the item key.
    pub fn dau_cua(&self, gia_tri: &dyn Fn(&str) -> String, ma_muc: &str) -> Dau {
        let ghep = |p: &[Phan]| -> String {
            p.iter()
                .map(|x| match x {
                    Phan::Chu(s) => s.clone(),
                    Phan::Cot(c) => gia_tri(c),
                })
                .collect()
        };
        let (mut title, subtitle, color) = self.dau.as_ref().map_or_else(
            || (String::new(), String::new(), String::new()),
            |d| (ghep(&d.title), ghep(&d.subtitle), d.color.clone()),
        );
        if title.trim().is_empty() {
            title = gia_tri("Title");
        }
        if title.trim().is_empty() {
            title = ma_muc.to_string();
        }
        Dau {
            title,
            subtitle,
            color,
        }
    }
}

/// HTML of a rich-text column as plain text.
pub fn html_ra_chu(html: &str) -> String {
    let xuong = Regex::new(r"(?i)<br\s*/?>|</p\s*>").unwrap();
    let the = Regex::new(r"<[^>]*>").unwrap();
    let thuc_the = Regex::new(r"&(#x[0-9a-fA-F]+|#[0-9]+|[a-zA-Z]+);").unwrap();
    let s = xuong.replace_all(html, "\n");
    let s = the.replace_all(&s, "");
    let s = thuc_the.replace_all(&s, |c: &Captures| {
        let ten = &c[1];
        let ma = if let Some(h) = ten.strip_prefix("#x") {
            u32::from_str_radix(h, 16).ok().and_then(char::from_u32)
        } else if let Some(d) = ten.strip_prefix('#') {
            d.parse().ok().and_then(char::from_u32)
        } else {
            match ten {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => None,
            }
        };
        ma.map_or_else(|| c[0].to_string(), String::from)
    });
    s.trim_end().to_string()
}

/// The colour of the class `sp-css-backgroundColor-Bg<ten>`, if the table has it. The one
/// place the table is read, for choices (G13) and for rows (G14).
pub fn mau_theo_ten(ten: &str) -> Option<&'static str> {
    BANG_MAU.iter().find(|(t, _)| *t == ten).map(|(_, m)| *m)
}

fn mau_cua_ten(ten: &str) -> &'static str {
    mau_theo_ten(ten).unwrap_or(TRUNG_TINH)
}

/// Pairs (value, colour) from the `cond ? class : rest` chain of a choice pill formatter.
fn gom_cap(v: &Value, ra: &mut Vec<LuaChon>) {
    match v {
        Value::Object(o) => {
            if o.get("operator").and_then(Value::as_str) == Some(":")
                && let Some([dk, lop, _]) = o
                    .get("operands")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                && dk.get("operator").and_then(Value::as_str) == Some("==")
                && let Some(lop) = lop.as_str()
                && let Some(i) = lop.find("sp-css-backgroundColor-Bg")
                && let Some(gia_tri) = dk.get("operands").and_then(Value::as_array).and_then(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .find(|s| !s.starts_with("[$"))
                })
            {
                let ten: String = lop[i + "sp-css-backgroundColor-Bg".len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                if !ra.iter().any(|l| l.gia_tri == gia_tri) {
                    ra.push(LuaChon {
                        gia_tri: gia_tri.to_string(),
                        mau: mau_cua_ten(&ten).to_string(),
                    });
                }
            }
            o.values().for_each(|x| gom_cap(x, ra));
        }
        Value::Array(a) => a.iter().for_each(|x| gom_cap(x, ra)),
        _ => {}
    }
}

/// A JSON text, or an object already; anything else is nothing.
fn json_cua(v: Option<&Value>) -> Option<Value> {
    match v? {
        Value::String(s) => serde_json::from_str(s).ok(),
        o @ Value::Object(_) => Some(o.clone()),
        _ => None,
    }
}

fn kieu_cua(loai: &str, dinh_dang: i64) -> String {
    match loai {
        "Text" => "text",
        "Note" => "multiline",
        "Number" | "Currency" => "number",
        "DateTime" if dinh_dang == 1 => "datetime",
        "DateTime" => "date",
        "Choice" => "choice",
        "MultiChoice" => "multichoice",
        "User" | "UserMulti" => "person",
        "URL" => "link",
        khac => return khac.to_ascii_lowercase(),
    }
    .to_string()
}

fn doc_cot(c: &Value) -> Option<Cot> {
    let chu = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let co = |k: &str| c.get(k).and_then(Value::as_bool).unwrap_or(false);
    let ten = chu("InternalName");
    if ten.is_empty() {
        return None;
    }
    let loai = chu("TypeAsString");
    let dinh_dang = c.get("DisplayFormat").map_or(0, |d| {
        d.as_i64()
            .or_else(|| d.as_str().and_then(|s| s.parse().ok()))
            .unwrap_or(0)
    });
    let dinh_dang_cot = json_cua(c.get("CustomFormatter"));
    let mut lua_chon = Vec::new();
    if matches!(loai.as_str(), "Choice" | "MultiChoice")
        && let Some(f) = &dinh_dang_cot
    {
        gom_cap(f, &mut lua_chon);
    }
    let mau_nguoi = matches!(loai.as_str(), "User" | "UserMulti")
        .then(|| {
            let m = dinh_dang_cot.as_ref()?["style"]["background-color"].as_str()?;
            (m.starts_with('#') && m.len() > 1 && m[1..].chars().all(|h| h.is_ascii_hexdigit()))
                .then(|| m.to_string())
        })
        .flatten();
    let rich_text = loai == "Note" && co("RichText");
    let gia_tri: Vec<String> = c
        .get("Choices")
        .and_then(|x| x.get("results").unwrap_or(x).as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    Some(Cot {
        nhieu: co("AllowMultipleValues") || loai.ends_with("Multi") || loai == "MultiChoice",
        gia_tri,
        nhan: chu("Title"),
        kieu: kieu_cua(&loai, dinh_dang),
        bat_buoc: co("Required"),
        chi_doc: co("ReadOnlyField") || rich_text,
        rich_text,
        lua_chon,
        mau_nguoi,
        ten,
    })
}

/// `'text' + [$Column] + …`: nothing else. `None` for any other expression.
fn doc_bieu_thuc(s: &str, ten_trong: &dyn Fn(&str) -> String) -> Option<Vec<Phan>> {
    let mut ra = Vec::new();
    let mut con = s.trim_start();
    loop {
        if let Some(q) = con.chars().next().filter(|c| matches!(c, '\'' | '"')) {
            let nua = &con[1..];
            let het = nua.find(q)?;
            ra.push(Phan::Chu(nua[..het].to_string()));
            con = &nua[het + 1..];
        } else {
            let nua = con.strip_prefix("[$")?;
            let het = nua.find(']')?;
            ra.push(Phan::Cot(ten_trong(&nua[..het])));
            con = &nua[het + 1..];
        }
        con = con.trim_start();
        match con.strip_prefix('+') {
            Some(sau) => con = sau.trim_start(),
            None if con.is_empty() => return Some(ra),
            None => return None,
        }
    }
}

fn gom_chu(v: &Value, ra: &mut Vec<String>) {
    if let Some(o) = v.as_object() {
        if let Some(t) = o.get("txtContent").and_then(Value::as_str) {
            ra.push(t.to_string());
        }
        if let Some(con) = o.get("children").and_then(Value::as_array) {
            con.iter().for_each(|x| gom_chu(x, ra));
        }
    }
}

/// First text is the small one (subtitle), the second the big one (title); a lone text is
/// the title. An element that is not a literal or a concatenation is dropped.
fn doc_dau(dau: &Value, cot: &[Cot]) -> DauMau {
    let ten_trong = |n: &str| -> String {
        cot.iter()
            .find(|c| c.ten == n)
            .or_else(|| cot.iter().find(|c| c.nhan == n))
            .map_or_else(|| n.to_string(), |c| c.ten.clone())
    };
    let mut chu = Vec::new();
    gom_chu(dau, &mut chu);
    let doc = |i: usize| -> Vec<Phan> {
        chu.get(i)
            .map(|t| match t.strip_prefix('=') {
                Some(bt) => doc_bieu_thuc(bt, &ten_trong).unwrap_or_default(),
                None => vec![Phan::Chu(t.clone())],
            })
            .unwrap_or_default()
    };
    let (subtitle, title) = if chu.len() == 1 {
        (Vec::new(), doc(0))
    } else {
        (doc(0), doc(1))
    };
    DauMau {
        color: dau["style"]["background-color"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        subtitle,
        title,
    }
}

fn doc_nhom(than: &Value, cot: &[Cot]) -> Vec<Nhom> {
    than["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let cac: Vec<String> = s["fields"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter_map(|n| cot.iter().find(|c| c.nhan == n.trim()))
                .map(|c| c.ten.clone())
                .collect();
            (!cac.is_empty()).then(|| Nhom {
                tieu_de: s["displayname"].as_str().unwrap_or("").to_string(),
                cot: cac,
            })
        })
        .collect()
}

/// Builds the description from the two REST answers.
pub fn dung_mo_ta(loai_noi_dung: &str, cac_cot: &str) -> MoTaBieuMau {
    let cot: Vec<Cot> = serde_json::from_str::<Value>(cac_cot)
        .ok()
        .and_then(|v| v["value"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(doc_cot)
        .collect();
    let dinh_dang = serde_json::from_str::<Value>(loai_noi_dung)
        .ok()
        .and_then(|v| {
            v["value"].as_array()?.iter().find_map(|l| {
                let f = json_cua(l.get("ClientFormCustomFormatter"))?;
                f.is_object().then_some(f)
            })
        });
    let dau = dinh_dang
        .as_ref()
        .and_then(|f| json_cua(f.get("headerJSONFormatter")))
        .map(|d| doc_dau(&d, &cot));
    let nhom = dinh_dang
        .as_ref()
        .and_then(|f| json_cua(f.get("bodyJSONFormatter")))
        .map(|t| doc_nhom(&t, &cot))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            vec![Nhom {
                tieu_de: String::new(),
                cot: cot
                    .iter()
                    .filter(|c| !(c.chi_doc && !c.rich_text))
                    .map(|c| c.ten.clone())
                    .collect(),
            }]
        });
    MoTaBieuMau { dau, nhom, cot }
}

fn tep_nho(thu_muc: &Path, list_id: &str) -> PathBuf {
    let sach: String = list_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    thu_muc.join("bieu_mau").join(format!("{sach}.json"))
}

#[derive(Serialize, Deserialize)]
struct Nho {
    luc: u64,
    mo_ta: MoTaBieuMau,
}

fn giay(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The format of the list of `n`: from the file when it is under ten minutes old, else
/// from SharePoint. `bay_gio` is a parameter so a test can move the clock.
pub async fn bieu_mau_tai(
    gc: &GraphClient,
    n: &Nguon,
    thu_muc: &Path,
    bay_gio: SystemTime,
) -> Result<MoTaBieuMau, LoiTeams> {
    let tep = tep_nho(thu_muc, &n.list_id);
    let bg = giay(bay_gio);
    if let Some(nho) = std::fs::read_to_string(&tep)
        .ok()
        .and_then(|s| serde_json::from_str::<Nho>(&s).ok())
        && bg >= nho.luc
        && bg - nho.luc < SONG_GIAY
    {
        return Ok(nho.mo_ta);
    }
    let (scope, web) = web_cua_list(&n.list_url)?;
    let goc = format!("{web}/_api/web/lists(guid'{}')", n.list_id);
    let doc = |url: String| {
        let (gc, scope) = (gc, scope.clone());
        async move {
            let yc = YeuCau {
                accept: Some(NOMETADATA),
                ..YeuCau::get(&url).scope(&scope)
            };
            gc.get_json(yc).await
        }
    };
    let (loai, cot) = tokio::join!(
        doc(format!(
            "{goc}/contenttypes?$select=Name,ClientFormCustomFormatter"
        )),
        doc(format!(
            "{goc}/fields?$filter=Hidden%20eq%20false&$select=InternalName,Title,TypeAsString,ReadOnlyField,CustomFormatter,Required,RichText,DisplayFormat,AllowMultipleValues,Choices"
        ))
    );
    let mo_ta = dung_mo_ta(&loai?, &cot?);
    // The memory is a help: a folder that cannot be written costs one more read next time.
    if let Ok(s) = serde_json::to_string(&Nho {
        luc: bg,
        mo_ta: mo_ta.clone(),
    }) && let Some(cha) = tep.parent()
        && std::fs::create_dir_all(cha).is_ok()
    {
        let _ = std::fs::write(&tep, s);
    }
    Ok(mo_ta)
}

pub async fn bieu_mau_cua_list(gc: &GraphClient, n: &Nguon) -> Result<MoTaBieuMau, LoiTeams> {
    let thu_muc = thu_muc_du_lieu().map_err(loi)?;
    bieu_mau_tai(gc, n, &thu_muc, SystemTime::now()).await
}

/// Whether the account may edit item `id`: the EditListItems bit of its effective permissions.
/// An error means the right could not be read (G13 item 21).
pub async fn co_quyen_sua(gc: &GraphClient, n: &Nguon, id: &str) -> Result<bool, LoiTeams> {
    let (scope, web) = web_cua_list(&n.list_url)?;
    let url = format!(
        "{web}/_api/web/lists(guid'{}')/items({})/effectiveBasePermissions",
        n.list_id,
        urlencoding::encode(id)
    );
    let yc = YeuCau {
        accept: Some(NOMETADATA),
        ..YeuCau::get(&url).scope(&scope)
    };
    let v: Value = serde_json::from_str(&gc.get_json(yc).await?).map_err(|e| loi(e.to_string()))?;
    // SharePoint sends the words as numbers, or as text in the older format.
    let thap = v["Low"]
        .as_u64()
        .or_else(|| v["Low"].as_str()?.parse().ok())
        .ok_or_else(|| loi("SharePoint không trả quyền của mục"))?;
    Ok(thap & 0x4 != 0)
}

/// Forgets the format of a list, so the next read asks SharePoint again.
pub fn quen_bieu_mau_tai(thu_muc: &Path, list_id: &str) {
    let _ = std::fs::remove_file(tep_nho(thu_muc, list_id));
}

pub fn quen_bieu_mau(list_id: &str) {
    if let Ok(thu_muc) = thu_muc_du_lieu() {
        quen_bieu_mau_tai(&thu_muc, list_id);
    }
}
