use crate::models::{CotChinh, CotList, DonTeams, TabTeams, ThoList};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone};
use regex::Regex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// Catalog id of Microsoft's own SharePoint app for Teams. The same for every tenant.
const SHAREPOINT_TEAMS_APP_ID: &str = "2a527703-1f6f-4559-a332-d8a7d288cd88";

fn is_non_spacing_mark(c: char) -> bool {
    ('\u{0300}'..='\u{036F}').contains(&c)
        || ('\u{1AB0}'..='\u{1AFF}').contains(&c)
        || ('\u{1DC0}'..='\u{1DFF}').contains(&c)
        || ('\u{20D0}'..='\u{20FF}').contains(&c)
        || ('\u{FE20}'..='\u{FE2F}').contains(&c)
}

pub fn bo_dau(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.nfd() {
        if !is_non_spacing_mark(ch) {
            match ch {
                'đ' | 'Đ' => out.push('d'),
                _ => out.push(ch),
            }
        }
    }
    out.nfc()
        .collect::<String>()
        .to_lowercase()
        .trim()
        .to_string()
}

pub fn html_decode(s: &str) -> String {
    let mut out = s
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    if out.contains("&#") {
        static RE_DEC: OnceLock<Regex> = OnceLock::new();
        let re = RE_DEC.get_or_init(|| Regex::new(r"&#(\d+);").unwrap());
        out = re
            .replace_all(&out, |c: &regex::Captures| {
                c[1].parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .map(|ch| ch.to_string())
                    .unwrap_or_else(|| c[0].to_string())
            })
            .into_owned();
    }
    out
}

pub fn bo_html(html: &str) -> String {
    if html.is_empty() {
        return String::new();
    }
    static RE_BR: OnceLock<Regex> = OnceLock::new();
    static RE_TAG: OnceLock<Regex> = OnceLock::new();
    static RE_SPACE: OnceLock<Regex> = OnceLock::new();
    static RE_NL: OnceLock<Regex> = OnceLock::new();

    let re_br = RE_BR.get_or_init(|| Regex::new(r"(?i)<(?:br|/p|/div)\s*/?>").unwrap());
    let re_tag = RE_TAG.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());
    let re_space = RE_SPACE.get_or_init(|| Regex::new(r"[ \t]+").unwrap());
    let re_nl = RE_NL.get_or_init(|| Regex::new(r"\s*\n\s*").unwrap());

    let s = re_br.replace_all(html, "\n");
    let s = re_tag.replace_all(&s, "");
    let s = html_decode(&s).replace('\u{00A0}', " ");
    let s = re_space.replace_all(&s, " ");
    let s = re_nl.replace_all(&s, "\n");
    s.trim().to_string()
}

pub fn doc_danh_sach(json: &str) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter_map(|it| {
            let id = it.get("id")?.as_str()?.to_string();
            let ten = it
                .get("displayName")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            if id.is_empty() { None } else { Some((id, ten)) }
        })
        .collect()
}

pub fn trang_sau(json: &str) -> Option<String> {
    serde_json::from_str::<Value>(json)
        .ok()?
        .get("@odata.nextLink")?
        .as_str()
        .map(String::from)
}

pub fn tim_url_list(s: &str) -> Option<String> {
    static RE_FB: OnceLock<Regex> = OnceLock::new();
    static RE_URL: OnceLock<Regex> = OnceLock::new();
    let re_fb = RE_FB.get_or_init(|| Regex::new(r"(?i)[?&]fileBrowser=([^&]+)").unwrap());
    let re_url = RE_URL
        .get_or_init(|| Regex::new(r#"(?i)https://[^\s"'&?#]+?/Lists/[^/\s"'&?#]+"#).unwrap());

    if let Some(c) = re_fb.captures(s)
        && let Ok(decoded) = urlencoding::decode(&c[1])
        && let Ok(v) = serde_json::from_str::<Value>(&decoded)
    {
        let by_path = v
            .get("entry")
            .and_then(|x| x.get("sharePoint"))
            .and_then(|x| x.get("byPath"));
        if let Some(bp) = by_path {
            let list = bp.get("list").and_then(|x| x.as_str()).unwrap_or("");
            let web = bp.get("web").and_then(|x| x.as_str()).unwrap_or("");
            if list.to_ascii_lowercase().contains("/lists/") {
                if list.to_ascii_lowercase().starts_with("http") {
                    return Some(list.to_string());
                }
                if let Ok(u) = reqwest::Url::parse(web)
                    && let Some(host) = u.host_str()
                {
                    return Some(format!("{}://{}{}", u.scheme(), host, list));
                }
            }
        }
    }

    let mut cur = s.to_string();
    for _ in 0..4 {
        if cur.is_empty() {
            break;
        }
        if let Some(m) = re_url.find(&cur) {
            return Some(m.as_str().to_string());
        }
        match urlencoding::decode(&cur) {
            Ok(next) if next != cur => cur = next.into_owned(),
            _ => break,
        }
    }
    None
}

pub fn doc_tab(json: &str) -> Vec<TabTeams> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .map(|t| {
            let cfg = t.get("configuration");
            let c1 = cfg
                .and_then(|x| x.get("contentUrl"))
                .and_then(|x| x.as_str())
                .unwrap_or("");
            let c2 = cfg
                .and_then(|x| x.get("websiteUrl"))
                .and_then(|x| x.as_str())
                .unwrap_or("");
            let c3 = cfg
                .and_then(|x| x.get("entityId"))
                .and_then(|x| x.as_str())
                .unwrap_or("");
            let c4 = t.get("webUrl").and_then(|x| x.as_str()).unwrap_or("");
            let chuoi = format!("{c1} {c2} {c3} {c4}");
            TabTeams {
                id: t
                    .get("id")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                ten: t
                    .get("displayName")
                    .and_then(|x| x.as_str())
                    .unwrap_or("?")
                    .to_string(),
                list_url: tim_url_list(&chuoi),
                entity_id: cfg
                    .and_then(|x| x.get("entityId"))
                    .and_then(|x| x.as_str())
                    .map(String::from),
                web_url: t.get("webUrl").and_then(|x| x.as_str()).map(String::from),
            }
        })
        .collect()
}

pub fn tach_site(list_url: &str) -> Result<(String, String), String> {
    let u = reqwest::Url::parse(list_url).map_err(|e| format!("URL danh sách lỗi: {e}"))?;
    let host = u.host_str().ok_or("URL thiếu host")?.to_string();
    let p = urlencoding::decode(u.path())
        .map(|x| x.into_owned())
        .unwrap_or_else(|_| u.path().to_string());
    let lower = p.to_ascii_lowercase();
    let duong = if let Some(i) = lower.find("/lists/") {
        p[..i].trim_end_matches('/').to_string()
    } else {
        String::new()
    };
    Ok((host, duong))
}

fn chuan_url(s: &str) -> String {
    urlencoding::decode(s)
        .map(|x| x.into_owned())
        .unwrap_or_else(|_| s.to_string())
        .trim_end_matches('/')
        .to_lowercase()
}

pub fn tim_list_id(json: &str, list_url: &str) -> Option<String> {
    let can = chuan_url(list_url);
    let v = serde_json::from_str::<Value>(json).ok()?;
    v.get("value")?
        .as_array()?
        .iter()
        .find(|l| chuan_url(l.get("webUrl").and_then(|x| x.as_str()).unwrap_or("")) == can)
        .and_then(|l| l.get("id"))
        .and_then(|x| x.as_str())
        .map(String::from)
}

pub fn tim_list_nguoi(json: &str) -> Option<String> {
    let v = serde_json::from_str::<Value>(json).ok()?;
    v.get("value")?
        .as_array()?
        .iter()
        .find(|l| {
            l.get("webUrl")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim_end_matches('/')
                .to_ascii_lowercase()
                .ends_with("/_catalogs/users")
        })
        .and_then(|l| l.get("id"))
        .and_then(|x| x.as_str())
        .map(String::from)
}

const COT_HE_THONG: &[&str] = &[
    "Attachments",
    "ContentType",
    "_ColorTag",
    "ComplianceAssetId",
    "Edit",
    "LinkTitle",
    "LinkTitleNoMenu",
    "DocIcon",
    "ItemChildCount",
    "FolderChildCount",
    "AppAuthor",
    "AppEditor",
];
const LOAI_COT: &[&str] = &[
    "personOrGroup",
    "dateTime",
    "choice",
    "lookup",
    "boolean",
    "number",
    "text",
];

pub fn doc_cot(json: &str) -> Vec<CotList> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let mut kq = Vec::new();
    for c in v
        .get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
    {
        let Some(ten) = c.get("name").and_then(|x| x.as_str()) else {
            continue;
        };
        if ten.is_empty()
            || c.get("hidden").and_then(|x| x.as_bool()) == Some(true)
            || COT_HE_THONG.contains(&ten)
            || ten.starts_with("teamsConversationMetadata")
            || ten.starts_with("_FormSourceId")
        {
            continue;
        }
        if c.get("readOnly").and_then(|x| x.as_bool()) == Some(true) && ten != "Title" {
            continue;
        }
        let tieu_de = c
            .get("displayName")
            .and_then(|x| x.as_str())
            .unwrap_or(ten)
            .to_string();
        let loai = LOAI_COT
            .iter()
            .copied()
            .find(|l| c.get(*l).map(|v| !v.is_null()).unwrap_or(false))
            .unwrap_or("khac")
            .to_string();
        let mut cot = CotList {
            ten: ten.to_string(),
            tieu_de,
            loai,
            bat_buoc: c.get("required").and_then(|x| x.as_bool()) == Some(true),
            ..Default::default()
        };
        if let Some(ch) = c.get("choice") {
            cot.lua_chon = ch
                .get("choices")
                .and_then(|x| x.as_array())
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(String::from))
                .collect();
            cot.chon_nhieu = ch.get("allowMultiple").and_then(|x| x.as_bool()) == Some(true)
                || ch.get("displayAs").and_then(|x| x.as_str()) == Some("checkBoxes");
        }
        if let Some(dt) = c.get("dateTime") {
            cot.co_gio = dt.get("format").and_then(|x| x.as_str()) == Some("dateTime");
        }
        if let Some(ng) = c.get("personOrGroup") {
            cot.chon_nhieu =
                ng.get("allowMultipleSelection").and_then(|x| x.as_bool()) == Some(true);
        }
        if let Some(tx) = c.get("text") {
            cot.chu_html = tx.get("textType").and_then(|x| x.as_str()) == Some("richText");
            cot.nhieu_dong = tx.get("allowMultipleLines").and_then(|x| x.as_bool()) == Some(true);
        }
        kq.push(cot);
    }
    kq
}

pub fn doc_ngay(s: &str) -> Option<DateTime<Local>> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Local));
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S%.fZ",
        "%Y-%m-%dT%H:%M:%SZ",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S",
        // What a `datetime` field of a form sends (G13 item 25).
        "%Y-%m-%dT%H:%M",
    ] {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(s, fmt) {
            if fmt.ends_with('Z') {
                return Some(chrono::Utc.from_utc_datetime(&ndt).with_timezone(&Local));
            }
            return Local.from_local_datetime(&ndt).single();
        }
    }
    if let Ok(nd) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        let ndt = nd.and_hms_opt(0, 0, 0)?;
        return Local.from_local_datetime(&ndt).single();
    }
    None
}

fn value_id_str(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        Some(s.to_string())
    } else if let Some(n) = v.as_i64() {
        Some(n.to_string())
    } else {
        v.as_u64().map(|n| n.to_string())
    }
}

pub fn gia_tri(
    f: &serde_json::Map<String, Value>,
    c: &CotList,
    ten_nguoi: &dyn Fn(&str) -> String,
) -> String {
    let v = f.get(&c.ten);
    if v.is_none() || v == Some(&Value::Null) {
        let key_id = format!("{}LookupId", c.ten);
        if let Some(id_val) = f.get(&key_id) {
            if let Some(ds) = id_val.as_array() {
                return ds
                    .iter()
                    .filter_map(value_id_str)
                    .map(|id| ten_nguoi(&id))
                    .collect::<Vec<_>>()
                    .join(", ");
            }
            if let Some(id) = value_id_str(id_val) {
                return ten_nguoi(&id);
            }
        }
        return String::new();
    }
    match v.unwrap() {
        Value::Array(ds) => ds
            .iter()
            .filter_map(|x| match x {
                Value::Object(o) => o
                    .get("LookupValue")
                    .or_else(|| o.get("Email"))
                    .and_then(|z| z.as_str())
                    .map(String::from),
                Value::String(s) => Some(s.clone()),
                _ => value_id_str(x),
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(o) => o
            .get("LookupValue")
            .or_else(|| o.get("Email"))
            .and_then(|x| x.as_str())
            .map(String::from)
            .unwrap_or_else(|| {
                o.get("LookupId")
                    .and_then(value_id_str)
                    .map(|id| ten_nguoi(&id))
                    .unwrap_or_default()
            }),
        Value::Bool(b) => if *b { "Có" } else { "Không" }.to_string(),
        Value::String(s) if c.loai == "dateTime" => doc_ngay(s)
            .map(|d| {
                d.format(if c.co_gio {
                    "%d/%m/%Y %H:%M"
                } else {
                    "%d/%m/%Y"
                })
                .to_string()
            })
            .unwrap_or_else(|| s.clone()),
        Value::String(s) => {
            if s.contains('<') {
                bo_html(s)
            } else {
                s.trim().to_string()
            }
        }
        other => other.to_string(),
    }
}

pub fn url_mo_don(web_url: &str) -> String {
    if web_url.is_empty() {
        return String::new();
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"/(\d+)_\.000$").unwrap());
    re.replace(web_url, "/DispForm.aspx?ID=$1").into_owned()
}

pub fn url_teams_mo_don(
    tab: Option<&TabTeams>,
    kenh_id: Option<&str>,
    item_id: &str,
    disp_form_url: &str,
    title: Option<&str>,
) -> String {
    let mut url_don = url_mo_don(disp_form_url);
    if url_don
        .to_ascii_lowercase()
        .starts_with("https://teams.microsoft.com/l/entity/")
    {
        static RE_WEB: OnceLock<Regex> = OnceLock::new();
        let re = RE_WEB.get_or_init(|| Regex::new(r"(?i)[?&]webUrl=([^&]+)").unwrap());
        if let Some(c) = re.captures(&url_don)
            && let Ok(dec) = urlencoding::decode(&c[1])
        {
            url_don = url_mo_don(&dec);
        }
    }
    let Some(tab) = tab else {
        return url_don;
    };
    if item_id.is_empty() {
        return url_don;
    }
    let entity_id = tab
        .entity_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(tab.id.as_str());

    let mut ctx = serde_json::Map::new();
    let goc = if let Some(wu) = tab.web_url.as_deref().filter(|w| {
        w.to_ascii_lowercase()
            .starts_with("https://teams.microsoft.com/l/entity/")
    }) {
        if let Some(hoi) = wu.find('?') {
            let query = &wu[hoi + 1..];
            static RE_CTX: OnceLock<Regex> = OnceLock::new();
            let re = RE_CTX.get_or_init(|| Regex::new(r"(?i)(?:^|&)context=([^&]+)").unwrap());
            if let Some(c) = re.captures(query)
                && let Ok(dec) = urlencoding::decode(&c[1])
                && let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&dec)
            {
                ctx = obj;
            }
            wu[..hoi].to_string()
        } else {
            wu.to_string()
        }
    } else if !entity_id.is_empty() {
        format!(
            "https://teams.microsoft.com/l/entity/{SHAREPOINT_TEAMS_APP_ID}/{}",
            urlencoding::encode(entity_id)
        )
    } else {
        return url_don;
    };

    ctx.insert(
        "subEntityId".to_string(),
        Value::String(item_id.to_string()),
    );
    if let Some(kid) = kenh_id.filter(|k| !k.is_empty())
        && ctx
            .get("channelId")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .is_empty()
    {
        ctx.insert("channelId".to_string(), Value::String(kid.to_string()));
    }
    let ctx_json = Value::Object(ctx).to_string();
    let web = if !url_don.is_empty() {
        url_don.as_str()
    } else {
        tab.list_url.as_deref().unwrap_or("")
    };
    let nhan = title.filter(|t| !t.is_empty()).unwrap_or(&tab.ten);
    format!(
        "{goc}?webUrl={}&label={}&context={}",
        urlencoding::encode(web),
        urlencoding::encode(nhan),
        urlencoding::encode(&ctx_json)
    )
}

pub fn doc_don(
    json: &str,
    cots: &[CotList],
    chinh: &CotChinh,
    ten_nguoi: &dyn Fn(&str) -> String,
) -> Vec<DonTeams> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let mut kq = Vec::new();
    for it in v
        .get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
    {
        let Some(f) = it.get("fields").and_then(|x| x.as_object()) else {
            continue;
        };
        let gt = |ten_opt: Option<&str>| -> String {
            let Some(ten) = ten_opt else {
                return String::new();
            };
            let Some(c) = cots.iter().find(|x| x.ten == ten) else {
                return String::new();
            };
            gia_tri(f, c, ten_nguoi)
        };
        let (hoi_thoai_cot, hoi_thoai_meta) = f
            .iter()
            .find(|(k, _)| k.starts_with("teamsConversationMetadata"))
            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
            .unwrap_or_default();

        let trang_thai = gt(chinh.trang_thai.as_deref());

        let mut tho = HashMap::new();
        let mut tat_ca = Vec::new();
        for c in cots {
            let raw = f.get(&c.ten).cloned().or_else(|| {
                if c.loai == "personOrGroup" {
                    f.get(&format!("{}LookupId", c.ten)).cloned()
                } else {
                    None
                }
            });
            if c.sua_duoc()
                && let Some(rv) = raw
            {
                tho.insert(c.ten.clone(), rv);
            }
            let g = gia_tri(f, c, ten_nguoi);
            if !g.is_empty() {
                tat_ca.push((c.tieu_de.clone(), g));
            }
        }

        let han = chinh
            .han
            .as_deref()
            .and_then(|k| f.get(k))
            .and_then(|x| x.as_str())
            .and_then(doc_ngay);

        kq.push(DonTeams {
            id: it
                .get("id")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            etag: it
                .get("eTag")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            web_url: url_mo_don(it.get("webUrl").and_then(|x| x.as_str()).unwrap_or("")),
            hoi_thoai_meta,
            hoi_thoai_cot,
            co_tep: f.get("Attachments").and_then(|x| x.as_bool()) == Some(true),
            title: f
                .get("Title")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            trang_thai,
            do_kho: gt(chinh.do_kho.as_deref()),
            trien_khai: gt(chinh.trien_khai.as_deref()),
            check: gt(chinh.check.as_deref()),
            han,
            tho,
            tat_ca,
        });
    }
    kq
}

pub fn id_nguoi_can(t: &ThoList) -> Vec<String> {
    let cot_nguoi: HashSet<String> = doc_cot(&t.cot)
        .into_iter()
        .filter(|c| c.loai == "personOrGroup")
        .map(|c| format!("{}LookupId", c.ten))
        .collect();
    let mut kq = HashSet::new();
    for trang in &t.dong {
        let Ok(v) = serde_json::from_str::<Value>(trang) else {
            continue;
        };
        for it in v
            .get("value")
            .and_then(|x| x.as_array())
            .into_iter()
            .flatten()
        {
            if let Some(f) = it.get("fields").and_then(|x| x.as_object()) {
                for (k, val) in f {
                    if !cot_nguoi.contains(k) {
                        continue;
                    }
                    if let Some(ds) = val.as_array() {
                        for x in ds {
                            if let Some(s) = value_id_str(x) {
                                kq.insert(s);
                            }
                        }
                    } else if let Some(s) = value_id_str(val) {
                        kq.insert(s);
                    }
                }
            }
        }
    }
    let mut out: Vec<String> = kq.into_iter().collect();
    out.sort();
    out
}

pub fn doc_nguoi(json: &str) -> HashMap<String, String> {
    let mut kq = HashMap::new();
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return kq;
    };
    for it in v
        .get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
    {
        let id = it.get("id").and_then(value_id_str);
        let ten = it
            .get("fields")
            .and_then(|x| x.get("Title"))
            .and_then(|x| x.as_str());
        if let (Some(id), Some(ten)) = (id, ten) {
            kq.insert(id, ten.to_string());
        }
    }
    kq
}

pub fn doc_toan_bo(t: &ThoList, chinh: &CotChinh) -> Vec<DonTeams> {
    let cots = doc_cot(&t.cot);
    let mut nguoi = HashMap::new();
    for trang in &t.nguoi {
        nguoi.extend(doc_nguoi(trang));
    }
    let tra_ten =
        |id: &str| -> String { nguoi.get(id).cloned().unwrap_or_else(|| format!("#{id}")) };
    let mut kq = Vec::new();
    for trang in &t.dong {
        kq.extend(doc_don(trang, &cots, chinh, &tra_ten));
    }
    kq
}

pub fn doc_token(json: &str) -> (String, String, u64) {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return (String::new(), String::new(), 0);
    };
    let acc = v
        .get("access_token")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let ref_t = v
        .get("refresh_token")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let exp = v
        .get("expires_in")
        .and_then(|x| x.as_u64().or_else(|| x.as_str()?.parse().ok()))
        .unwrap_or(0);
    (acc, ref_t, exp)
}

pub fn doc_scope_token(json: &str) -> String {
    serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|v| v.get("scope")?.as_str().map(String::from))
        .unwrap_or_default()
}

pub fn thieu_quyen(scope_tra_ve: &str, scope_yeu_cau: &str) -> Vec<String> {
    if scope_tra_ve.trim().is_empty() || scope_yeu_cau.trim().is_empty() {
        return Vec::new();
    }
    let mut da_cap = HashSet::new();
    for raw in scope_tra_ve.split_whitespace() {
        da_cap.insert(raw.to_lowercase());
        if let Some(pos) = raw.rfind('/')
            && pos + 1 < raw.len()
        {
            da_cap.insert(raw[pos + 1..].to_lowercase());
        }
    }
    let mut thieu = Vec::new();
    for raw in scope_yeu_cau.split_whitespace() {
        let low = raw.to_lowercase();
        if matches!(
            low.as_str(),
            "offline_access" | "openid" | "profile" | "email"
        ) || low.starts_with("http://")
            || low.starts_with("https://")
        {
            continue;
        }
        if !da_cap.contains(&low) {
            thieu.push(raw.to_string());
        }
    }
    thieu
}

pub fn doc_loi_graph(text: &str, reason: &str) -> String {
    let mut kq = String::new();
    if let Ok(v) = serde_json::from_str::<Value>(text)
        && let Some(e) = v.get("error")
    {
        let code = e.get("code").and_then(|x| x.as_str()).unwrap_or("").trim();
        let msg = e
            .get("message")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim();
        let inner = e
            .get("innerError")
            .and_then(|x| x.get("message"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim();
        let mut parts = Vec::new();
        if !code.is_empty()
            && (msg.is_empty() || !msg.to_lowercase().contains(&code.to_lowercase()))
        {
            parts.push(format!("[{code}]"));
        }
        if !msg.is_empty() {
            parts.push(msg.to_string());
        }
        if !inner.is_empty()
            && (msg.is_empty() || !msg.to_lowercase().contains(&inner.to_lowercase()))
        {
            parts.push(inner.to_string());
        }
        if !parts.is_empty() {
            kq = parts.join(" ");
        }
    }
    if kq.trim().is_empty() {
        kq = if text.trim().is_empty() {
            reason.to_string()
        } else {
            text.trim().to_string()
        };
    }
    if kq.chars().count() > 400 {
        let s: String = kq.chars().take(400).collect();
        return format!("{s}…");
    }
    kq
}

/// The people of one person column of an item, one entry each (no joining, so a name with a
/// comma stays whole). `tra_ten` turns a user-list id into a display name.
pub fn ten_nguoi_cot(
    f: &serde_json::Map<String, Value>,
    ten: &str,
    tra_ten: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let ten_cua = |x: &Value| match x {
        Value::Object(o) => o
            .get("LookupValue")
            .or_else(|| o.get("Email"))
            .and_then(Value::as_str)
            .map(String::from)
            .or_else(|| {
                o.get("LookupId")
                    .and_then(value_id_str)
                    .map(|i| tra_ten(&i))
            }),
        Value::String(s) => Some(s.clone()),
        _ => value_id_str(x).map(|i| tra_ten(&i)),
    };
    let (goc, la_id) = match f.get(ten).filter(|v| !v.is_null()) {
        Some(v) => (Some(v), false),
        None => (f.get(&format!("{ten}LookupId")), true),
    };
    let ds: Vec<&Value> = match goc {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(v) => vec![v],
        None => Vec::new(),
    };
    ds.into_iter()
        .filter_map(|x| {
            if la_id {
                value_id_str(x).map(|i| tra_ten(&i))
            } else {
                ten_cua(x)
            }
        })
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bo_dau_tieng_viet() {
        assert_eq!(
            bo_dau("  Hạn Hoàn Thành — Đã xong "),
            "han hoan thanh — da xong"
        );
    }

    #[test]
    fn tim_url_list_tu_file_browser() {
        let s = r#"https://teams.microsoft.com/FileBrowser.aspx?fileBrowser=%7B%22entry%22%3A%7B%22sharePoint%22%3A%7B%22byPath%22%3A%7B%22list%22%3A%22%2Fsites%2FA%2FLists%2FB%22%2C%22web%22%3A%22https%3A%2F%2Fcontoso.sharepoint.com%2Fsites%2FA%22%7D%7D%7D%7D"#;
        assert_eq!(
            tim_url_list(s).as_deref(),
            Some("https://contoso.sharepoint.com/sites/A/Lists/B")
        );
    }

    #[test]
    fn scope_va_loi_graph() {
        assert_eq!(
            thieu_quyen(
                "ChannelMessage.Read.All",
                "offline_access ChannelMessage.Send"
            ),
            vec!["ChannelMessage.Send"]
        );
        assert!(
            thieu_quyen(
                "https://graph.microsoft.com/channelmessage.send",
                "offline_access ChannelMessage.Send"
            )
            .is_empty()
        );
        assert_eq!(
            doc_loi_graph(
                r#"{"error":{"code":"Forbidden","message":"Missing scope"}}"#,
                ""
            ),
            "[Forbidden] Missing scope"
        );
    }
}
