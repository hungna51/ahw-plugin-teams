//! `teams-plugin tab thong-bao`: polls recent messages and replies across all configured
//! sources and returns bell notifications whenever any configured account is tagged or a
//! new message arrives from someone else.

use crate::tab_don::{chon_tai_khoan_tab, doc_stdin};
use crate::tab_xem::mo_client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;
use teams_graph::chat::moc_ms;
use teams_graph::graph_client::{SCOPE_CHAT_DOC, YeuCau};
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

fn xet_tin(
    nguon_ten: &str,
    m: &Value,
    toi_ids: &BTreeSet<String>,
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
    let nguoi = m["from"]["user"]["displayName"]
        .as_str()
        .unwrap_or("Ai đó")
        .trim();
    let nguoi = if nguoi.is_empty() { "Ai đó" } else { nguoi };
    let noi_dung = loai_html(m["body"]["content"].as_str().unwrap_or_default());
    let tags = ten_nguoi_tag(m, toi_ids);
    let co_tag = !tags.is_empty();
    let hanh_dong = if co_tag {
        format!("{nguoi} đã tag {} trong tin nhắn mới", tags.join(", "))
    } else {
        format!("tin nhắn mới từ {nguoi}")
    };
    let message = if noi_dung.is_empty() {
        format!("{nguon_ten}: {hanh_dong}")
    } else {
        format!("{nguon_ten}: {hanh_dong}: {noi_dung}")
    };
    Some((
        id.to_string(),
        ms,
        json!({
            "nguon": nguon_ten,
            "message": message,
            "co_tag": co_tag,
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

    let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
    let (gc, rt) = mo_client(tk)?;

    let mut found: Vec<(String, i64, Value)> = Vec::new();
    for n in &so_nguon.nguon {
        if n.nhom_id.is_empty() || n.kenh_id.is_empty() {
            continue;
        }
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
        for th in &threads {
            if let Some(item) = xet_tin(&n.ten, th, &toi_ids, moc_check, &da_bao_set) {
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
        for reps in all_reps {
            for r in &reps {
                if let Some(item) = xet_tin(&n.ten, r, &toi_ids, moc_check, &da_bao_set) {
                    found.push(item);
                }
            }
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
