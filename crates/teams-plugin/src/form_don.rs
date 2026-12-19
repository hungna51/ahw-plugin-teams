//! The `form` frame of the order detail screen: the order laid out the way the list shows an
//! item on SharePoint (G13 B2, spec items 17 to 21, 25 to 28, 30, 32).

use serde_json::{Value, json};
use std::collections::HashSet;
use teams_graph::bieu_mau::{Cot, MoTaBieuMau, Nhom};
use teams_graph::ghi::ThanhVien;
use teams_graph::models::{CotList, DonTeams, TepDinhKem};
use teams_graph::nguon::Nguon;
use teams_graph::parse_graph::doc_ngay;

/// Name of the field that lists the attachments; no column has it.
pub const O_TEP: &str = "__tep";
const KIEU: [&str; 9] = [
    "text",
    "multiline",
    "number",
    "date",
    "datetime",
    "choice",
    "multichoice",
    "person",
    "link",
];
/// Every kind but `link` can be edited in the form.
const KIEU_SUA: [&str; 8] = [
    "text",
    "multiline",
    "number",
    "date",
    "datetime",
    "choice",
    "multichoice",
    "person",
];

pub struct VaoForm<'a> {
    pub nguon: &'a Nguon,
    pub tai_khoan: &'a str,
    pub don: &'a DonTeams,
    /// Columns as Graph gives them: the options and the raw values come from here.
    pub cots: &'a [CotList],
    pub mo_ta: &'a MoTaBieuMau,
    /// `None` when the attachments could not be read.
    pub tep: Option<&'a [TepDinhKem]>,
    pub thanh_vien: &'a Result<Vec<ThanhVien>, String>,
    /// The account may edit this item (G13 item 21).
    pub duoc_sua: bool,
}

/// The format when SharePoint's own cannot be read: every column Graph lists, in its order.
pub fn mo_ta_du_phong(cots: &[CotList]) -> MoTaBieuMau {
    let cot: Vec<Cot> = cots
        .iter()
        .map(|c| Cot {
            ten: c.ten.clone(),
            nhan: c.tieu_de.clone(),
            kieu: match c.loai.as_str() {
                "text" if c.nhieu_dong || c.chu_html => "multiline",
                "text" => "text",
                "number" => "number",
                "dateTime" if c.co_gio => "datetime",
                "dateTime" => "date",
                "choice" if c.chon_nhieu => "multichoice",
                "choice" => "choice",
                "personOrGroup" => "person",
                _ => "khac",
            }
            .into(),
            bat_buoc: false,
            chi_doc: !c.sua_duoc(),
            rich_text: c.chu_html,
            lua_chon: Vec::new(),
            mau_nguoi: None,
            nhieu: false,
            gia_tri: Vec::new(),
        })
        .collect();
    MoTaBieuMau {
        dau: None,
        nhom: vec![Nhom {
            tieu_de: String::new(),
            cot: cot.iter().map(|c| c.ten.clone()).collect(),
        }],
        cot,
    }
}

fn hex_ok(m: &str) -> bool {
    m.len() == 7 && m.starts_with('#') && m[1..].chars().all(|h| h.is_ascii_hexdigit())
}

/// A number as JSON, a whole one without the `.0`.
fn so_json(f: f64) -> Value {
    if f.fract() == 0.0 && f.abs() < 1e15 {
        json!(f as i64)
    } else {
        json!(f)
    }
}

fn gia_tri_cot(v: &VaoForm<'_>, c: &Cot, kieu: &str) -> Option<Value> {
    let chu = match (v.don.gia_tri_cot(&c.nhan), c.ten.as_str()) {
        ("", "Title") => v.don.title.as_str(),
        (g, _) => g,
    };
    let tho = v.don.tho.get(&c.ten);
    let chu_tho = || tho.and_then(Value::as_str).filter(|s| !s.is_empty());
    let ngay = || chu_tho().and_then(doc_ngay);
    match kieu {
        "number" => match tho {
            Some(n) if n.is_number() => Some(so_json(n.as_f64()?)),
            Some(Value::String(s)) => s.trim().parse().ok().map(so_json),
            _ => None,
        },
        "date" => ngay().map(|d| json!(d.format("%Y-%m-%d").to_string())),
        "datetime" => ngay().map(|d| json!(d.format("%Y-%m-%dT%H:%M").to_string())),
        "choice" => chu_tho().map(|s| json!(s)),
        "multichoice" => {
            let ds: Vec<&str> = tho
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty())
                .collect();
            (!ds.is_empty()).then(|| json!(ds))
        }
        "person" => {
            let ds: Vec<&str> = chu
                .split(", ")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            (!ds.is_empty()).then(|| json!(ds))
        }
        _ => (!chu.is_empty()).then(|| json!(chu)),
    }
}

/// The options of a `choice`, `multichoice` or `person` field, with the value it has now
/// added when the list no longer offers it.
fn lua_chon(v: &VaoForm<'_>, c: &Cot, kieu: &str, hien_co: &Value) -> Vec<Value> {
    let mut gia_tri: Vec<String> = match kieu {
        "person" => v
            .thanh_vien
            .as_ref()
            .map(|tv| tv.iter().map(|t| t.ten.clone()).collect())
            .unwrap_or_default(),
        _ => match v.cots.iter().find(|g| g.ten == c.ten) {
            Some(g) if !g.lua_chon.is_empty() => g.lua_chon.clone(),
            _ => c.lua_chon.iter().map(|l| l.gia_tri.clone()).collect(),
        },
    };
    let dang_co = match hien_co {
        Value::String(s) => vec![s.as_str()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    for d in dang_co {
        if !gia_tri.iter().any(|g| g == d) {
            gia_tri.push(d.to_string());
        }
    }
    gia_tri
        .into_iter()
        .map(|g| {
            let mau = match kieu {
                "person" => c.mau_nguoi.as_deref(),
                _ => Some(c.mau_lua_chon(&g)),
            };
            let mut o = json!({ "value": g, "label": g });
            if let Some(m) = mau.filter(|m| hex_ok(m)) {
                o["color"] = json!(m);
            }
            o
        })
        .collect()
}

fn o_cua(v: &VaoForm<'_>, c: &Cot) -> Value {
    let kieu = if KIEU.contains(&c.kieu.as_str()) {
        c.kieu.as_str()
    } else {
        "text"
    };
    let sua = v.duoc_sua
        && !c.chi_doc
        && KIEU_SUA.contains(&kieu)
        && v.cots.iter().any(|g| g.ten == c.ten && g.sua_duoc())
        && !(kieu == "person" && v.thanh_vien.is_err());
    let mut o = json!({
        "name": c.ten,
        "label": c.nhan,
        "kind": kieu,
        "editable": sua,
        "required": sua && c.bat_buoc,
    });
    if let Some(gt) = gia_tri_cot(v, c, kieu) {
        if matches!(kieu, "choice" | "multichoice" | "person") {
            o["choices"] = json!(lua_chon(v, c, kieu, &gt));
        }
        o["value"] = gt;
    } else if matches!(kieu, "choice" | "multichoice" | "person") {
        o["choices"] = json!(lua_chon(v, c, kieu, &Value::Null));
    }
    o
}

fn lenh(v: &VaoForm<'_>, hanh_dong: &str) -> Value {
    json!([
        "teams-plugin.exe",
        "tab",
        "chi-tiet",
        v.nguon.ten,
        v.tai_khoan,
        hanh_dong,
        v.don.id
    ])
}

pub fn dung_form(v: &VaoForm<'_>) -> Value {
    let gia_tri_dau = |ten: &str| -> String {
        let chu = v.mo_ta.cot(ten).map_or("", |c| v.don.gia_tri_cot(&c.nhan));
        match (chu, ten) {
            ("", "Title") => v.don.title.clone(),
            _ => chu.to_string(),
        }
    };
    let dau = v.mo_ta.dau_cua(&gia_tri_dau, &v.don.id);
    let mut header = json!({
        "title": dau.title,
        "subtitle": dau.subtitle,
        // A link to the item as the list shows it (G13 item 30).
        "link": format!("{}/DispForm.aspx?ID={}", v.nguon.list_url.trim_end_matches('/'), v.don.id),
    });
    if hex_ok(&dau.color) {
        header["color"] = json!(dau.color);
    }

    let mut da_co = HashSet::new();
    let mut nhom: Vec<Value> = v
        .mo_ta
        .nhom
        .iter()
        .map(|n| {
            let o: Vec<Value> = n
                .cot
                .iter()
                .filter(|t| da_co.insert(t.as_str()))
                .filter_map(|t| v.mo_ta.cot(t))
                .map(|c| o_cua(v, c))
                .collect();
            json!({ "title": n.tieu_de, "fields": o })
        })
        .collect();
    if let Some(tep) = v.tep {
        let files: Vec<Value> = tep
            .iter()
            .map(|t| json!({ "name": t.ten, "value": t.duong_dan }))
            .collect();
        let mut o = json!({
            "name": O_TEP,
            "label": "Tệp đính kèm",
            "kind": "files",
            "editable": false,
            "open": { "command": lenh(v, "mo-tep") },
        });
        if !files.is_empty() {
            o["value"] = json!(files);
        }
        match nhom.last_mut() {
            Some(g) => g["fields"].as_array_mut().unwrap().push(o),
            None => nhom.push(json!({ "title": "", "fields": [o] })),
        }
    }
    json!({
        "title": "Đơn",
        "view": "form",
        "header": header,
        "groups": nhom,
        "save": { "command": lenh(v, "luu"), "label": "Lưu" },
    })
}
