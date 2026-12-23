//! `teams-plugin tab thong-bao`: polls recent messages and replies across all configured
//! sources, filters them by plugin settings (`tb_tat_ca`, `tb_don_ai`, `tb_chi_tag`), matches
//! threads to local orders in `kho.sqlite`, and returns bell notifications with order ids.

use crate::tab_auto::ma_chu_de_tu_tin;
use crate::tab_don::{chon_tai_khoan_tab, doc_stdin};
use crate::tab_xem::mo_client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::SystemTime;
use teams_graph::chat::moc_ms;
use teams_graph::graph_client::{SCOPE_CHAT_DOC, YeuCau};
use teams_graph::kho::{DonTomTat as DonInfo, ban_do_don_thong_bao};
use teams_graph::nguon::SoNguon;
use teams_graph::song_song::chay_song_song;
use teams_graph::tai_khoan::{SoTaiKhoan, thu_muc_du_lieu};

const MAX_DA_BAO: usize = 500;
const MAX_MOI_LUOT: usize = 15;
const CONCURRENCY: usize = 6;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct MocThongBao {
    co_moc: bool,
    moc_ms: i64,
    da_bao: Vec<String>,
}

fn doc_ban_do_don(thu_muc: &Path) -> BTreeMap<String, BTreeMap<String, DonInfo>> {
    ban_do_don_thong_bao(thu_muc)
}

#[derive(Clone, Copy)]
struct BoLocThongBao {
    tat_ca: bool,
    don_ai: bool,
    chi_tag: bool,
}

fn setting_bool(key: &str, default: bool) -> bool {
    match std::env::var(format!("AHW_SETTING_{}", key.to_uppercase())) {
        Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => true,
            "false" | "0" | "no" => false,
            _ => default,
        },
        Err(_) => default,
    }
}

fn bay_gio_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn doc_moc(thu_muc: &Path) -> MocThongBao {
    let p = thu_muc.join("listen").join("kenh-thong-bao.json");
    std::fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn ghi_moc(thu_muc: &Path, moc: &MocThongBao) {
    let dir = thu_muc.join("listen");
    let dich = dir.join("kenh-thong-bao.json");
    let tam = dich.with_extension("tmp");
    let ghi = (|| {
        std::fs::create_dir_all(&dir)?;
        std::fs::write(&tam, serde_json::to_vec(moc)?)?;
        std::fs::rename(&tam, &dich)
    })();
    if let Err(e) = ghi {
        eprintln!("không ghi được {}: {e}", dich.display());
    }
}

fn don_cua_ai(don: &DonInfo, ai_keys: &[String]) -> bool {
    if ai_keys.is_empty() {
        return false;
    }
    let lam = don.nguoi_lam.to_ascii_lowercase();
    let check = don.nguoi_check.to_ascii_lowercase();
    ai_keys
        .iter()
        .any(|k| lam.contains(k.as_str()) || check.contains(k.as_str()))
}

fn loai_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(120)
        .collect()
}

fn ten_nguoi_tag(m: &Value, toi_ids: &BTreeSet<String>) -> Vec<String> {
    let mut names = Vec::new();
    for g in m["mentions"].as_array().into_iter().flatten() {
        let uid = g["mentioned"]["user"]["id"].as_str().unwrap_or_default();
        if !toi_ids.contains(uid) {
            continue;
        }
        let ten = g["mentionText"]
            .as_str()
            .or_else(|| g["mentioned"]["user"]["displayName"].as_str())
            .unwrap_or("")
            .trim();
        if !ten.is_empty() && !names.iter().any(|x: &String| x == ten) {
            names.push(ten.to_string());
        } else if ten.is_empty() && !names.iter().any(|x: &String| x == uid) {
            names.push(uid.to_string());
        }
    }
    names
}

/// Lowercased order code of a title, without the `Re:` / `Về:` / `Fw:` in front of it
/// and without a trailing ` (2)`.
fn ma_cua_tieu_de(tieu_de: &str) -> String {
    // ASCII lowercasing matches the map key and keeps byte positions; `Ề` has the length of `ề`.
    let thuong = tieu_de.to_ascii_lowercase();
    let tim = thuong.replace('Ề', "ề");
    let dau = ["về:", "re:", "fw:"]
        .iter()
        .filter_map(|d| tim.rfind(d).map(|i| i + d.len()))
        .max()
        .unwrap_or(0);
    let ma = thuong[dau..].trim();
    match ma.strip_suffix(')').and_then(|m| m.rsplit_once(" (")) {
        Some((dau_ma, so)) if !so.is_empty() && so.bytes().all(|b| b.is_ascii_digit()) => {
            dau_ma.trim_end().to_owned()
        }
        _ => ma.to_owned(),
    }
}

/// Full order codes a thread names: subject, forwarded tab name, adaptive card text.
fn ma_tu_tieu_de(th: &Value) -> Vec<String> {
    let mut tieu_de = vec![th["subject"].as_str().unwrap_or_default().to_owned()];
    for att in th["attachments"].as_array().into_iter().flatten() {
        match att["contentType"].as_str() {
            Some("tabReference") => {
                tieu_de.extend(att["name"].as_str().map(str::to_owned));
            }
            Some("application/vnd.microsoft.card.adaptive") => {
                let card: Value = att["content"]
                    .as_str()
                    .and_then(|c| serde_json::from_str(c).ok())
                    .unwrap_or_default();
                for khoi in card["body"].as_array().into_iter().flatten() {
                    let Some(text) = khoi["text"].as_str() else {
                        continue;
                    };
                    let tim = text.to_lowercase();
                    if khoi["type"] == "TextBlock" && (tim.contains("về:") || tim.contains("re:"))
                    {
                        tieu_de.push(text.to_owned());
                    }
                }
            }
            _ => {}
        }
    }
    tieu_de
        .iter()
        .map(|t| ma_cua_tieu_de(t))
        .filter(|m| !m.is_empty())
        .collect()
}

/// The order of a thread, by the full code in its title. Digits in the text count only when there
/// is no title: cutting `132345-2` down to digits would open another order.
pub(crate) fn don_cua_chu_de<'a>(
    th: &Value,
    don_nguon: Option<&'a BTreeMap<String, DonInfo>>,
) -> Option<&'a DonInfo> {
    let don_nguon = don_nguon?;
    let ma = ma_tu_tieu_de(th);
    if ma.is_empty() {
        return don_nguon.get(&ma_chu_de_tu_tin(th).to_ascii_lowercase());
    }
    ma.iter().find_map(|m| don_nguon.get(m))
}

#[allow(clippy::too_many_arguments)]
fn xet_tin(
    nguon_ten: &str,
    m: &Value,
    don: Option<&DonInfo>,
    toi_ids: &BTreeSet<String>,
    ai_keys: &[String],
    loc: BoLocThongBao,
    moc_ms_val: i64,
    da_bao: &BTreeSet<String>,
) -> Option<(String, i64, Value)> {
    if m["deletedDateTime"].is_string() {
        return None;
    }
    if m["messageType"].as_str().unwrap_or("message") != "message" {
        return None;
    }
    let id = m["id"].as_str().unwrap_or_default();
    if id.is_empty() || da_bao.contains(id) {
        return None;
    }
    let ms = moc_ms(m["createdDateTime"].as_str().unwrap_or_default())?;
    if ms <= moc_ms_val {
        return None;
    }
    let tu_id = m["from"]["user"]["id"].as_str().unwrap_or_default();
    if toi_ids.contains(tu_id) {
        return None;
    }
    let tags = ten_nguoi_tag(m, toi_ids);
    let co_tag = !tags.is_empty();
    if !loc.tat_ca {
        if !loc.don_ai && !loc.chi_tag {
            return None;
        }
        if loc.chi_tag && !co_tag {
            return None;
        }
        if loc.don_ai && !don.is_some_and(|d| don_cua_ai(d, ai_keys)) {
            return None;
        }
    }

    let nguoi = m["from"]["user"]["displayName"]
        .as_str()
        .unwrap_or("Ai đó")
        .trim();
    let nguoi = if nguoi.is_empty() { "Ai đó" } else { nguoi };
    let noi_dung = loai_html(m["body"]["content"].as_str().unwrap_or_default());
    let hanh_dong = if co_tag {
        format!("{nguoi} đã tag {} trong tin nhắn mới", tags.join(", "))
    } else {
        format!("tin nhắn mới từ {nguoi}")
    };
    let tien_to = match don {
        Some(d) => format!("Đơn {}: {hanh_dong}", d.ma),
        None => format!("{nguon_ten}: {hanh_dong}"),
    };
    let message = if noi_dung.is_empty() {
        tien_to
    } else {
        format!("{tien_to}: {noi_dung}")
    };
    Some((
        id.to_string(),
        ms,
        json!({
            "nguon": nguon_ten,
            "message": message,
            "co_tag": co_tag,
            "don_id": don.map(|d| d.id.as_str()).unwrap_or(""),
            "don_ma": don.map(|d| d.ma.as_str()).unwrap_or(""),
        }),
    ))
}

pub fn chay(_args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin().unwrap_or_else(|_| json!({}));
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    let toi_ids: BTreeSet<String> = so_tk.tai_khoan.iter().map(|t| t.id.clone()).collect();
    if so_nguon.nguon.is_empty() || toi_ids.is_empty() {
        return Ok(json!({ "view": "thong_bao", "thong_bao": [] }));
    }

    let loc = BoLocThongBao {
        tat_ca: stdin["tb_tat_ca"]
            .as_bool()
            .unwrap_or_else(|| setting_bool("tb_tat_ca", false)),
        don_ai: stdin["tb_don_ai"]
            .as_bool()
            .unwrap_or_else(|| setting_bool("tb_don_ai", false)),
        chi_tag: stdin["tb_chi_tag"]
            .as_bool()
            .unwrap_or_else(|| setting_bool("tb_chi_tag", true)),
    };
    if !loc.tat_ca && !loc.don_ai && !loc.chi_tag {
        return Ok(json!({ "view": "thong_bao", "thong_bao": [] }));
    }

    let mut ai_keys = Vec::new();
    if let Some(ai_label) = so_tk.mac_dinh_ai.as_deref()
        && let Ok(tk) = so_tk.tim(ai_label)
    {
        for s in [&tk.ten, &tk.email] {
            let v = s.trim().to_ascii_lowercase();
            if !v.is_empty() && !ai_keys.contains(&v) {
                ai_keys.push(v);
            }
        }
    }

    let tu_luc_override = stdin["tu_luc"].as_str().and_then(moc_ms);
    let mut state = doc_moc(&thu_muc);
    if !state.co_moc && tu_luc_override.is_none() {
        state.co_moc = true;
        state.moc_ms = bay_gio_ms();
        ghi_moc(&thu_muc, &state);
        return Ok(json!({ "view": "thong_bao", "thong_bao": [] }));
    }

    let moc_check = tu_luc_override.unwrap_or(state.moc_ms);
    let da_bao_set: BTreeSet<String> = if tu_luc_override.is_some() {
        BTreeSet::new()
    } else {
        state.da_bao.iter().cloned().collect()
    };

    let ban_do = doc_ban_do_don(&thu_muc);
    let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
    let (gc, rt) = mo_client(tk)?;

    let mut found: Vec<(String, i64, Value)> = Vec::new();
    for n in &so_nguon.nguon {
        if n.nhom_id.is_empty() || n.kenh_id.is_empty() {
            continue;
        }
        let don_nguon = ban_do.get(&n.ten);
        let url = format!(
            "/teams/{}/channels/{}/messages?$top=15",
            urlencoding::encode(&n.nhom_id),
            urlencoding::encode(&n.kenh_id)
        );
        let Ok(raw) = rt.block_on(gc.get_json(YeuCau::get(&url).scope(SCOPE_CHAT_DOC))) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let threads = v["value"].as_array().cloned().unwrap_or_default();
        let thread_don: Vec<Option<&DonInfo>> = threads
            .iter()
            .map(|th| don_cua_chu_de(th, don_nguon))
            .collect();

        for (th, don) in threads.iter().zip(&thread_don) {
            if let Some(item) = xet_tin(
                &n.ten,
                th,
                *don,
                &toi_ids,
                &ai_keys,
                loc,
                moc_check,
                &da_bao_set,
            ) {
                found.push(item);
            }
        }
        let rep_futs: Vec<_> = threads
            .iter()
            .filter_map(|th| {
                if th["deletedDateTime"].is_string() {
                    return None;
                }
                let tid = th["id"].as_str()?.to_owned();
                let (st, sc) = (n.nhom_id.clone(), n.kenh_id.clone());
                let gc_ref = &gc;
                Some(async move {
                    let rurl = format!(
                        "/teams/{}/channels/{}/messages/{}/replies?$top=20",
                        urlencoding::encode(&st),
                        urlencoding::encode(&sc),
                        urlencoding::encode(&tid)
                    );
                    let Ok(rraw) = gc_ref
                        .get_json(YeuCau::get(&rurl).scope(SCOPE_CHAT_DOC))
                        .await
                    else {
                        return Vec::new();
                    };
                    serde_json::from_str::<Value>(&rraw)
                        .ok()
                        .and_then(|rv| rv["value"].as_array().cloned())
                        .unwrap_or_default()
                })
            })
            .collect();
        let all_reps = rt.block_on(chay_song_song(rep_futs, CONCURRENCY));
        let mut rep_idx = 0usize;
        for (th, don) in threads.iter().zip(&thread_don) {
            if th["deletedDateTime"].is_string() || th["id"].as_str().is_none() {
                continue;
            }
            if let Some(reps) = all_reps.get(rep_idx) {
                for r in reps {
                    if let Some(item) = xet_tin(
                        &n.ten,
                        r,
                        *don,
                        &toi_ids,
                        &ai_keys,
                        loc,
                        moc_check,
                        &da_bao_set,
                    ) {
                        found.push(item);
                    }
                }
            }
            rep_idx += 1;
        }
    }

    found.sort_by_key(|(_, ms, _)| *ms);
    let mut max_ms = state.moc_ms;
    let mut out = Vec::new();
    for (id, ms, val) in found.into_iter().take(MAX_MOI_LUOT) {
        if ms > max_ms {
            max_ms = ms;
        }
        if tu_luc_override.is_none() && !state.da_bao.contains(&id) {
            state.da_bao.push(id);
        }
        out.push(val);
    }

    if tu_luc_override.is_none() {
        state.co_moc = true;
        state.moc_ms = max_ms;
        if state.da_bao.len() > MAX_DA_BAO {
            let cut = state.da_bao.len() - MAX_DA_BAO;
            state.da_bao.drain(0..cut);
        }
        ghi_moc(&thu_muc, &state);
    }

    Ok(json!({
        "view": "thong_bao",
        "thong_bao": out,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ban_do(ma: &[&str]) -> BTreeMap<String, DonInfo> {
        ma.iter()
            .enumerate()
            .map(|(i, m)| {
                let don = DonInfo {
                    id: (i + 1).to_string(),
                    ma: m.to_string(),
                    nguoi_lam: String::new(),
                    nguoi_check: String::new(),
                };
                (m.to_ascii_lowercase(), don)
            })
            .collect()
    }

    fn tim(th: &Value, ma: &[&str]) -> Option<String> {
        don_cua_chu_de(th, Some(&ban_do(ma))).map(|d| d.ma.clone())
    }

    fn tra_loi_tab(ten: &str) -> Value {
        json!({
            "subject": "",
            "body": { "content": "<attachment id=\"a\"></attachment>" },
            "attachments": [
                { "contentType": "reference", "name": "261215 abc.zip",
                  "contentUrl": "https://x/261215%20abc.zip" },
                { "contentType": "tabReference", "content": null, "name": ten },
            ],
        })
    }

    #[test]
    fn tra_loi_tab_co_hau_to() {
        let th = tra_loi_tab("Re: 132378-A");
        assert_eq!(
            tim(&th, &["261215", "132378-A"]).as_deref(),
            Some("132378-A")
        );
    }

    #[test]
    fn the_adaptive() {
        let card = json!({
            "type": "AdaptiveCard",
            "body": [{ "type": "TextBlock", "text": "📋 Về: 132166-1" }],
        });
        let th = json!({
            "subject": null,
            "body": { "content": "<p>Trao đổi chuyển tiếp từ OHTA-受注</p><attachment id=\"a\"></attachment>" },
            "attachments": [{ "contentType": "application/vnd.microsoft.card.adaptive",
                              "name": null, "content": card.to_string() }],
        });
        assert_eq!(tim(&th, &["132166-1"]).as_deref(), Some("132166-1"));
    }

    #[test]
    fn khong_noi_nham_don_khac() {
        let th = tra_loi_tab("Re: 132345-2");
        assert_eq!(
            tim(&th, &["132345", "132345-2"]).as_deref(),
            Some("132345-2")
        );
        assert_eq!(tim(&th, &["132345"]), None);
    }

    #[test]
    fn ma_co_chu_va_tien_to() {
        let th = tra_loi_tab("Về: C129192");
        assert_eq!(tim(&th, &["C129192"]).as_deref(), Some("C129192"));
        let th = json!({ "subject": "VỀ: Fw: 130297-Ｃ " });
        assert_eq!(tim(&th, &["130297-Ｃ"]).as_deref(), Some("130297-Ｃ"));
        let th = json!({ "subject": "RE: 132378-A" });
        assert_eq!(tim(&th, &["132378-A"]).as_deref(), Some("132378-A"));
    }

    #[test]
    fn bo_so_dem_cuoi_tieu_de() {
        let th = json!({ "subject": "RE: 132378-A (2)" });
        assert_eq!(tim(&th, &["132378-A"]).as_deref(), Some("132378-A"));
    }

    #[test]
    fn khong_co_tieu_de_thi_lay_so_trong_noi_dung() {
        let th = json!({ "subject": null, "body": { "content": "<p>đơn 132378 nhé</p>" } });
        assert_eq!(tim(&th, &["132378"]).as_deref(), Some("132378"));
    }

    #[test]
    fn thong_bao_co_don() {
        let mut th = tra_loi_tab("Re: 132378-A");
        th["id"] = json!("1");
        th["createdDateTime"] = json!("2026-12-22T00:00:00Z");
        th["from"] = json!({ "user": { "id": "u", "displayName": "An" } });
        let map = ban_do(&["132378-A"]);
        let loc = BoLocThongBao {
            tat_ca: true,
            don_ai: false,
            chi_tag: false,
        };
        let (_, _, v) = xet_tin(
            "nguon",
            &th,
            don_cua_chu_de(&th, Some(&map)),
            &BTreeSet::new(),
            &[],
            loc,
            0,
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(v["don_id"], "1");
        assert_eq!(v["don_ma"], "132378-A");
        assert!(v["message"].as_str().unwrap().starts_with("Đơn 132378-A:"));
    }
}
