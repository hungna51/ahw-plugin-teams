use crate::models::{
    AnhChuyen, CamXuc, DonTeams, HoiThoai, NguoiTag, TepChuyen, TepDinhKem, TinNhan,
};
use crate::parse_graph::{bo_html, doc_ngay, html_decode, url_mo_don};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

/// The thread of an order that lives in channel `kenh_id` (the source channel). Orders may also carry
/// threads of other channels (customer order notices, another team); a working message goes only
/// to the source channel's thread, never to those.
pub fn chuoi_cua_kenh(meta: &str, kenh_id: &str) -> Option<HoiThoai> {
    doc_hoi_thoai(meta)
        .into_iter()
        .find(|h| h.channel_id == kenh_id)
}

pub fn doc_hoi_thoai(meta: &str) -> Vec<HoiThoai> {
    if meta.trim().is_empty() {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_str::<Value>(meta) else {
        return Vec::new();
    };
    v.get("v1")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let conv_id = x.get("conversationId")?.as_str()?.to_string();
            let channel_id = x.get("channelId")?.as_str()?.to_string();
            let team_internal_id = x.get("teamId")?.as_str()?.to_string();
            if conv_id.is_empty() || channel_id.is_empty() || team_internal_id.is_empty() {
                None
            } else {
                Some(HoiThoai {
                    conv_id,
                    channel_id,
                    team_internal_id,
                })
            }
        })
        .collect()
}

pub fn them_hoi_thoai(meta: &str, moi: &HoiThoai) -> String {
    let mut ds: Vec<Value> = doc_hoi_thoai(meta)
        .into_iter()
        .chain(std::iter::once(moi.clone()))
        .map(|h| {
            json!({
                "conversationId": h.conv_id,
                "channelId": h.channel_id,
                "teamId": h.team_internal_id,
            })
        })
        .collect();
    let _ = &mut ds;
    json!({ "v1": ds }).to_string()
}

const PUBLIC_MEDIA_HOSTS: &[&str] = &[
    "giphy.com",
    "tenor.com",
    "tenor.co",
    "klipy.com",
    "mm.bing.net",
    "teams.cdn.office.net",
    "teams.cdn.live.net",
    "teams.cdn.office.us",
    "statics.teams.microsoft.com",
    "public.onecdn.static.microsoft",
];

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

pub fn la_url_hosted_content(url: &str) -> bool {
    let low = url.to_ascii_lowercase();
    low.starts_with("https://graph.microsoft.com/") && url.contains("/hostedContents/")
}

/// Public HTTPS CDN URLs that Teams uses for GIFs, stickers, and static media.
/// Downloaded without any Microsoft Graph bearer token.
pub fn la_url_anh_cong_khai(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if !parsed.scheme().eq_ignore_ascii_case("https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
    {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    PUBLIC_MEDIA_HOSTS.iter().any(|d| host_matches(&host, d))
}

fn la_url_anh_ho_tro(url: &str) -> bool {
    la_url_hosted_content(url) || la_url_anh_cong_khai(url)
}

pub fn anh_trong_tin(html: &str) -> Vec<String> {
    static RE_IMG: OnceLock<Regex> = OnceLock::new();
    static RE_SRC: OnceLock<Regex> = OnceLock::new();
    static RE_ITEMTYPE: OnceLock<Regex> = OnceLock::new();
    let re_img = RE_IMG.get_or_init(|| Regex::new(r#"(?i)<img\b[^>]*>"#).unwrap());
    let re_src =
        RE_SRC.get_or_init(|| Regex::new(r#"(?i)\bsrc\s*=\s*(?:"([^"]+)"|'([^']+)')"#).unwrap());
    let re_itemtype = RE_ITEMTYPE
        .get_or_init(|| Regex::new(r#"(?i)\bitemtype\s*=\s*(?:"([^"]+)"|'([^']+)')"#).unwrap());
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for m in re_img.find_iter(html) {
        let tag = m.as_str();
        if let Some(it) = re_itemtype.captures(tag) {
            let v = it
                .get(1)
                .or_else(|| it.get(2))
                .map_or("", |x| x.as_str())
                .to_ascii_lowercase();
            if v.contains("schema.skype.com/emoji") {
                continue;
            }
        }
        let Some(c) = re_src.captures(tag) else {
            continue;
        };
        let raw_src = c.get(1).or_else(|| c.get(2)).map_or("", |x| x.as_str());
        let u = html_decode(raw_src).trim().to_string();
        if la_url_anh_ho_tro(&u) && seen.insert(u.clone()) {
            out.push(u);
        }
    }
    out
}

fn thu_thap_anh_adaptive(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("Image")
                && let Some(u) = map.get("url").and_then(Value::as_str)
            {
                out.push(u.trim().to_string());
            }
            for key in ["body", "items", "columns"] {
                if let Some(child) = map.get(key) {
                    thu_thap_anh_adaptive(child, out);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                thu_thap_anh_adaptive(item, out);
            }
        }
        _ => {}
    }
}

fn anh_tu_dinh_kem(m: &Value) -> Vec<String> {
    let mut raw_urls = Vec::new();
    for a in m
        .get("attachments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let ct = a
            .get("contentType")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if ct.starts_with("image/") {
            if let Some(u) = a.get("contentUrl").and_then(Value::as_str) {
                raw_urls.push(u.trim().to_string());
            }
            continue;
        }
        let parsed_owned;
        let card = match a.get("content") {
            Some(Value::String(s)) => {
                let Ok(v) = serde_json::from_str::<Value>(s) else {
                    continue;
                };
                parsed_owned = v;
                &parsed_owned
            }
            Some(v @ Value::Object(_)) => v,
            _ => continue,
        };
        if ct == "application/vnd.microsoft.card.hero"
            || ct == "application/vnd.microsoft.card.thumbnail"
        {
            for img in card
                .get("images")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(u) = img.get("url").and_then(Value::as_str) {
                    raw_urls.push(u.trim().to_string());
                }
            }
        } else if ct == "application/vnd.microsoft.card.adaptive" {
            thu_thap_anh_adaptive(card, &mut raw_urls);
        }
    }
    raw_urls
        .into_iter()
        .filter(|u| la_url_anh_ho_tro(u))
        .collect()
}

pub fn ma_share(url: &str) -> String {
    let b = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(url.as_bytes());
    format!("u!{b}")
}

pub fn kenh_pho_bien(don: &[DonTeams], so_kenh: usize) -> Vec<HoiThoai> {
    let mut counts: BTreeMap<String, (usize, HoiThoai)> = BTreeMap::new();
    for d in don {
        for h in doc_hoi_thoai(&d.hoi_thoai_meta) {
            let key = format!("{}|{}", h.channel_id, h.team_internal_id);
            let entry = counts.entry(key).or_insert_with(|| {
                (
                    0,
                    HoiThoai {
                        conv_id: String::new(),
                        channel_id: h.channel_id,
                        team_internal_id: h.team_internal_id,
                    },
                )
            });
            entry.0 += 1;
        }
    }
    let mut ds: Vec<(String, usize, HoiThoai)> = counts
        .into_iter()
        .map(|(k, (cnt, h))| (k, cnt, h))
        .collect();
    ds.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ds.into_iter().take(so_kenh).map(|x| x.2).collect()
}

pub fn html_tra_loi(chu: &str) -> String {
    chu.trim()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace("\r\n", "\n")
        .split('\n')
        .collect::<Vec<_>>()
        .join("<br>")
}

pub fn tag_html(chu: &str, tags: &[NguoiTag]) -> (String, Vec<Value>) {
    let mut html = html_tra_loi(chu);
    let mut uniq: HashMap<&str, &NguoiTag> = HashMap::new();
    for t in tags {
        if !t.id.is_empty() && !t.ten.is_empty() {
            uniq.entry(t.id.as_str()).or_insert(t);
        }
    }
    let mut ds: Vec<&NguoiTag> = uniq.into_values().collect();
    ds.sort_by_key(|a| std::cmp::Reverse(a.ten.len()));

    let mut mentions = Vec::new();
    for t in ds {
        let ten = html_tra_loi(&t.ten);
        let tim = format!("@{ten}");
        if !html.contains(&tim) {
            continue;
        }
        let id = mentions.len();
        html = html.replace(&tim, &format!("<at id=\"{id}\">{ten}</at>"));
        mentions.push(json!({
            "id": id,
            "mentionText": t.ten,
            "mentioned": {
                "user": {
                    "id": t.id,
                    "displayName": t.ten,
                    "userIdentityType": "aadUser"
                }
            }
        }));
    }
    (html, mentions)
}

use std::collections::HashMap;

pub fn gan_mentions(body_json: &str, mentions: &[Value]) -> String {
    if mentions.is_empty() {
        return body_json.to_string();
    }
    if let Ok(mut o) = serde_json::from_str::<Map<String, Value>>(body_json) {
        o.insert("mentions".into(), Value::Array(mentions.to_vec()));
        return Value::Object(o).to_string();
    }
    body_json.to_string()
}

pub fn html_mo_dau(title: &str, web_url: &str, chu: &str, html_chu: Option<&str>) -> String {
    let wu = url_mo_don(web_url);
    let ve = if wu.is_empty() {
        format!("<b>Về đơn {}</b>", html_tra_loi(title))
    } else {
        format!(
            "<b>Về đơn <a href=\"{}\">{}</a></b>",
            wu.replace('"', "%22"),
            html_tra_loi(title)
        )
    };
    format!(
        "<p>{ve}</p><p>{}</p>",
        html_chu
            .map(String::from)
            .unwrap_or_else(|| html_tra_loi(chu))
    )
}

pub fn body_mo_dau(html: &str, tab_id: Option<&str>, title: &str) -> String {
    if let Some(tid) = tab_id.filter(|s| !s.is_empty()) {
        let id = format!("tab::{tid}");
        return json!({
            "body": { "contentType": "html", "content": format!("{html}<attachment id=\"{id}\"></attachment>") },
            "attachments": [{
                "id": id,
                "contentType": "tabReference",
                "name": format!("Về: {title}"),
            }]
        })
        .to_string();
    }
    json!({ "body": { "contentType": "html", "content": html } }).to_string()
}

pub fn tao_dinh_kem_the_adaptive(title: &str, web_url: &str, id_the: &str) -> Value {
    let wu = url_mo_don(web_url);
    let mut the = json!({
        "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
        "type": "AdaptiveCard",
        "version": "1.4",
        "body": [{
            "type": "TextBlock",
            "text": format!("📋 Về: {title}"),
            "weight": "Bolder",
            "wrap": true,
        }]
    });
    if !wu.is_empty() {
        let mo = json!({
            "type": "Action.OpenUrl",
            "title": format!("Mở đơn {title}"),
            "url": wu,
        });
        the.as_object_mut()
            .unwrap()
            .insert("selectAction".into(), mo.clone());
        the.as_object_mut()
            .unwrap()
            .insert("actions".into(), json!([mo]));
    }
    json!({
        "id": id_the,
        "contentType": "application/vnd.microsoft.card.adaptive",
        "contentUrl": Value::Null,
        "name": Value::Null,
        "content": the.to_string(),
    })
}

pub fn body_mo_dau_the(html: &str, title: &str, web_url: &str, id_the: &str) -> String {
    let dk = tao_dinh_kem_the_adaptive(title, web_url, id_the);
    json!({
        "body": { "contentType": "html", "content": format!("{html}<attachment id=\"{id_the}\"></attachment>") },
        "attachments": [dk],
    })
    .to_string()
}

pub fn body_tin_kem_tep(
    chu: &str,
    tags: &[NguoiTag],
    anh: &[AnhChuyen],
    tep: &[TepChuyen],
    dau_html: Option<&str>,
    the_adaptive: Option<&Value>,
) -> String {
    let (html_tag, mentions) = tag_html(chu, tags);
    let mut sb = String::new();
    if let Some(d) = dau_html.filter(|s| !s.is_empty()) {
        sb.push_str(d);
    }
    if !html_tag.is_empty() {
        sb.push_str("<p>");
        sb.push_str(&html_tag);
        sb.push_str("</p>");
    }
    for a in anh {
        sb.push_str(&format!(
            "<p><img src=\"../hostedContents/{}/$value\" alt=\"image\"></p>",
            a.tam_id
        ));
    }
    let mut attachments: Vec<Value> = Vec::new();
    if let Some(the) = the_adaptive
        && let Some(id_the) = the
            .get("id")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
    {
        sb.push_str(&format!("<attachment id=\"{id_the}\"></attachment>"));
        attachments.push(the.clone());
    }
    for f in tep {
        let id = if f.id.is_empty() {
            uuid::Uuid::new_v4().to_string()
        } else {
            f.id.clone()
        };
        sb.push_str(&format!("<attachment id=\"{id}\"></attachment>"));
        attachments.push(json!({
            "id": id,
            "contentType": "reference",
            "contentUrl": f.url,
            "name": f.ten,
        }));
    }
    let mut o = Map::new();
    o.insert(
        "body".into(),
        json!({ "contentType": "html", "content": sb }),
    );
    if !anh.is_empty() {
        o.insert(
            "hostedContents".into(),
            Value::Array(
                anh.iter()
                    .map(|a| {
                        json!({
                            "@microsoft.graph.temporaryId": a.tam_id,
                            "contentBytes": B64.encode(&a.byte),
                            "contentType": a.loai_noi_dung,
                        })
                    })
                    .collect(),
            ),
        );
    }
    if !attachments.is_empty() {
        o.insert("attachments".into(), Value::Array(attachments));
    }
    gan_mentions(&Value::Object(o).to_string(), &mentions)
}

pub fn body_tra_loi(chu: &str, tags: &[NguoiTag]) -> String {
    let (html, mentions) = tag_html(chu, tags);
    let body = json!({ "body": { "contentType": "html", "content": html } }).to_string();
    gan_mentions(&body, &mentions)
}

/// First text of an Adaptive card attachment; the card body is a JSON string.
fn tieu_de_the(a: &Value) -> Option<String> {
    if a.get("contentType")?.as_str()? != "application/vnd.microsoft.card.adaptive" {
        return None;
    }
    let the: Value = serde_json::from_str(a.get("content")?.as_str()?).ok()?;
    let chu = the
        .get("body")?
        .as_array()?
        .iter()
        .find_map(|b| b.get("text")?.as_str())?;
    Some(chu.to_string())
}

/// The `reactions` of a message grouped by kind, in the order Graph lists them.
fn gom_cam_xuc(m: &Value) -> Vec<CamXuc> {
    let mut kq: Vec<CamXuc> = Vec::new();
    for r in m
        .get("reactions")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
    {
        let Some(loai) = r.get("reactionType").and_then(|x| x.as_str()) else {
            continue;
        };
        let u = r.get("user").and_then(|u| u.get("user"));
        let lay = |k: &str| {
            u.and_then(|u| u.get(k))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string()
        };
        let i = match kq.iter().position(|c| c.loai == loai) {
            Some(i) => i,
            None => {
                kq.push(CamXuc {
                    loai: loai.to_string(),
                    ..CamXuc::default()
                });
                kq.len() - 1
            }
        };
        kq[i].nguoi_id.push(lay("id"));
        kq[i].nguoi.push(lay("displayName"));
    }
    kq
}

fn doc_mot_tin(m: &Value) -> TinNhan {
    let from = m.get("from");
    let nguoi = from
        .and_then(|f| f.get("user"))
        .and_then(|u| u.get("displayName"))
        .or_else(|| {
            from.and_then(|f| f.get("application"))
                .and_then(|a| a.get("displayName"))
        })
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let body = m.get("body");
    let raw = body
        .and_then(|b| b.get("content"))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let is_html = body
        .and_then(|b| b.get("contentType"))
        .and_then(|x| x.as_str())
        == Some("html");
    let id = m
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let goc_id = m
        .get("replyToId")
        .and_then(|x| x.as_str())
        .map(String::from)
        .unwrap_or_else(|| id.clone());
    let tep = m
        .get("attachments")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter(|a| {
            a.get("contentType").and_then(|x| x.as_str()) == Some("reference")
                && !a
                    .get("contentUrl")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .is_empty()
        })
        .map(|a| TepDinhKem {
            ten: a
                .get("name")
                .and_then(|x| x.as_str())
                .unwrap_or("tệp")
                .to_string(),
            duong_dan: a
                .get("contentUrl")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
        })
        .collect();
    let the = m
        .get("attachments")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter_map(tieu_de_the)
        .collect();
    let nguoi_id = from
        .and_then(|f| f.get("user"))
        .and_then(|u| u.get("id"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let mut anh = if is_html {
        anh_trong_tin(raw)
    } else {
        Vec::new()
    };
    for u in anh_tu_dinh_kem(m) {
        if !anh.contains(&u) {
            anh.push(u);
        }
    }
    TinNhan {
        id,
        nguoi,
        nguoi_id,
        cam_xuc: gom_cam_xuc(m),
        the,
        chu: if is_html {
            bo_html(raw)
        } else {
            raw.to_string()
        },
        luc: m
            .get("createdDateTime")
            .and_then(|x| x.as_str())
            .and_then(doc_ngay)
            .map(|d| d.naive_local()),
        anh,
        tep,
        html: if is_html {
            raw.to_string()
        } else {
            html_tra_loi(raw)
        },
        goc_id,
        la_tin_nguoi: m
            .get("messageType")
            .and_then(|x| x.as_str())
            .unwrap_or("message")
            == "message",
    }
}

/// Milliseconds since 1970 of an ISO time such as a message's `createdDateTime`.
pub fn moc_ms(iso: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(iso.trim())
        .ok()
        .map(|t| t.timestamp_millis())
}

pub fn doc_tin(json: &str) -> Vec<TinNhan> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let items: Vec<&Value> = if let Some(arr) = v.get("value").and_then(|x| x.as_array()) {
        arr.iter().collect()
    } else if v.is_object() {
        vec![&v]
    } else {
        return Vec::new();
    };
    let mut kq: Vec<TinNhan> = items
        .into_iter()
        .filter(|m| {
            m.get("deletedDateTime")
                .map(|d| d.is_null())
                .unwrap_or(true)
        })
        .map(doc_mot_tin)
        .collect();
    kq.sort_by_key(|t| t.luc);
    kq
}

pub fn doc_tep(json: &str) -> Vec<TepDinhKem> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let ten = t.get("FileName")?.as_str()?.to_string();
            let duong_dan = t.get("ServerRelativeUrl")?.as_str()?.to_string();
            if ten.is_empty() || duong_dan.is_empty() {
                None
            } else {
                Some(TepDinhKem { ten, duong_dan })
            }
        })
        .collect()
}

pub fn url_tai_tep(web: &str, duong_dan: &str) -> String {
    let escaped = duong_dan.replace('\'', "''");
    format!(
        "{web}/_api/web/GetFileByServerRelativePath(decodedurl='{}')/$value",
        urlencoding::encode(&escaped)
    )
}

pub fn url_them_tep(web: &str, list_id: &str, item_id: &str, ten_tep: &str) -> String {
    let escaped = ten_tep.replace('\'', "''");
    format!(
        "{web}/_api/web/lists(guid'{list_id}')/items({})/AttachmentFiles/add(FileName='{}')",
        urlencoding::encode(item_id),
        urlencoding::encode(&escaped)
    )
}

pub fn ten_tep_khong_trung(ten: &str, da_co: &[String]) -> String {
    let invalid = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    let mut sach: String = ten
        .trim()
        .chars()
        .filter(|c| !invalid.contains(c) && (*c as u32) >= 32)
        .collect();
    sach = sach.trim().to_string();
    if sach.is_empty() {
        sach = "tep".into();
    }
    let tap: HashSet<String> = da_co.iter().map(|s| s.to_lowercase()).collect();
    if !tap.contains(&sach.to_lowercase()) {
        return sach;
    }
    let p = std::path::Path::new(&sach);
    let goc = p.file_stem().and_then(|s| s.to_str()).unwrap_or(&sach);
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    for i in 2.. {
        let thu = format!("{goc} ({i}){ext}");
        if !tap.contains(&thu.to_lowercase()) {
            return thu;
        }
    }
    unreachable!()
}

pub fn ten_tep_sharepoint(ten: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"["*:<>?/\\|#%]"#).unwrap());
    let s = re.replace_all(ten.trim(), "_").trim().to_string();
    if s.is_empty() { "tep".into() } else { s }
}

pub fn thu_muc_tep_don(title: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"["*:<>?/\\|#%]"#).unwrap());
    let s = re.replace_all(title.trim(), "_").trim().to_string();
    format!("Đơn {}", if s.is_empty() { "don" } else { &s })
}

pub fn doc_nguoi_tag(json: &str) -> Vec<NguoiTag> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let mut ds: Vec<NguoiTag> = v
        .get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter(|u| u.get("accountEnabled").and_then(|x| x.as_bool()) != Some(false))
        .filter_map(|u| {
            let id = u.get("id")?.as_str()?.to_string();
            let ten = u.get("displayName")?.as_str()?.to_string();
            if id.is_empty() || ten.is_empty() {
                None
            } else {
                Some(NguoiTag { id, ten })
            }
        })
        .collect();
    ds.sort_by(|a, b| a.ten.cmp(&b.ten));
    ds
}

pub fn dau_van_tay_tep(ds: &[TepDinhKem]) -> String {
    ds.iter()
        .map(|t| format!("{}|{}", t.ten, t.duong_dan))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn dau_van_tay_chuoi(ds: &[TinNhan]) -> String {
    ds.iter()
        .map(|t| {
            let luc = t
                .luc
                .map(|l| l.and_utc().timestamp().to_string())
                .unwrap_or_default();
            let tep = t
                .tep
                .iter()
                .map(|f| f.ten.as_str())
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{}|{}|{}|{}|{}|{}",
                t.id,
                luc,
                t.nguoi,
                t.chu,
                t.anh.len(),
                tep
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_tep_va_url_them_tep() {
        assert_eq!(
            ten_tep_khong_trung("ban:ve?.pdf", &["khac.pdf".into()]),
            "banve.pdf"
        );
        assert_eq!(
            ten_tep_khong_trung("A.PDF", &["a.pdf".into(), "a (2).pdf".into()]),
            "A (3).PDF"
        );
        assert_eq!(
            url_them_tep("https://h/sites/s", "L1", "5", "a'b.pdf"),
            "https://h/sites/s/_api/web/lists(guid'L1')/items(5)/AttachmentFiles/add(FileName='a%27%27b.pdf')"
        );
    }

    #[test]
    fn body_tin_kem_tep_du_anh_va_tag() {
        let body = body_tin_kem_tep(
            "xem @Nguyễn Văn A",
            &[NguoiTag {
                id: "u3".into(),
                ten: "Nguyễn Văn A".into(),
            }],
            &[AnhChuyen {
                tam_id: "1".into(),
                loai_noi_dung: "image/png".into(),
                byte: vec![1, 2],
            }],
            &[TepChuyen {
                ten: "bv.dxf".into(),
                url: "https://h/bv.dxf".into(),
                id: "id-tep-1".into(),
            }],
            None,
            Some(&tao_dinh_kem_the_adaptive(
                "130819",
                "https://h/DispForm.aspx?ID=5",
                "the-1",
            )),
        );
        let v: Value = serde_json::from_str(&body).unwrap();
        let html = v["body"]["content"].as_str().unwrap();
        assert!(html.contains(r#"<at id="0">Nguyễn Văn A</at>"#));
        assert!(html.contains("../hostedContents/1/$value"));
        assert!(html.contains(r#"<attachment id="id-tep-1"></attachment>"#));
        assert_eq!(v["attachments"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn anh_trong_tin_nhan_gif_va_chan_host_la() {
        let html = r#"
            <p><img src="https://media1.giphy.com/media/abc/giphy.gif" itemtype="http://schema.skype.com/Giphy"></p>
            <p><img src='https://media.tenor.com/xyz/cat.gif' alt="cat"></p>
            <p><img src="https://statics.teams.cdn.office.net/evergreen-assets/stickers/s1.png"></p>
            <p><img src="https://res.public.onecdn.static.microsoft/evergreen-assets/s2.gif"></p>
            <p><img src="https://statics.teams.cdn.office.net/evergreen-assets/emojis/smile.png" itemtype="http://schema.skype.com/Emoji"></p>
            <p><img src="https://evilgiphy.com/a.gif"></p>
            <p><img src="http://media.giphy.com/insecure.gif"></p>
            <p><img src="https://user:pass!@media.giphy.com/auth.gif"></p>
            <p><img src="https://example.com/nope.gif"></p>
        "#;
        assert_eq!(
            anh_trong_tin(html),
            vec![
                "https://media1.giphy.com/media/abc/giphy.gif",
                "https://media.tenor.com/xyz/cat.gif",
                "https://statics.teams.cdn.office.net/evergreen-assets/stickers/s1.png",
                "https://res.public.onecdn.static.microsoft/evergreen-assets/s2.gif",
            ]
        );
    }

    #[test]
    fn doc_tin_lay_gif_tu_attachments_va_card() {
        let tin = json!({
            "id": "m1",
            "messageType": "message",
            "createdDateTime": "2026-12-23T04:03:00Z",
            "from": {"user": {"displayName": "A"}},
            "body": {"contentType": "html", "content": ""},
            "attachments": [
                {"contentType": "image/gif", "contentUrl": "https://media.giphy.com/media/1/giphy.gif"},
                {"contentType": "application/vnd.microsoft.card.hero", "content": json!({"images": [{"url": "https://media.tenor.com/2/cat.gif"}]}).to_string()},
                {"contentType": "application/vnd.microsoft.card.adaptive", "content": json!({"type": "AdaptiveCard", "body": [{"type": "Image", "url": "https://i.giphy.com/3.gif"}]}).to_string()},
                {"contentType": "image/gif", "contentUrl": "https://evil.example/x.gif"}
            ]
        });
        let ds = doc_tin(&tin.to_string());
        assert_eq!(
            ds[0].anh,
            vec![
                "https://media.giphy.com/media/1/giphy.gif",
                "https://media.tenor.com/2/cat.gif",
                "https://i.giphy.com/3.gif",
            ]
        );
    }
}
