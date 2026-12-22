//! `teams-plugin tab auto [nguon]`: manage and execute local Auto rules (spec `auto-quy-tac-bang-don`).
//! `thao_tac`: `ds`, `kiem`, `them`, `sua`, `bat`, `xoa`, `chay_thu`, `chay`.

use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use crate::tab_xem::mo_client;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::SystemTime;
use teams_graph::auto_rule::{
    HanhDong, Khi, SoAuto, dien_bien, doc_quy_tac_json, khop_dieu_kien, khop_tin, kiem_quy_tac,
};
use teams_graph::bieu_mau::bieu_mau_tai;
use teams_graph::bieu_thuc::bay_gio_may;
use teams_graph::chat::{html_mo_dau, html_tra_loi, tao_dinh_kem_the_adaptive};
use teams_graph::che_do_xem::o_chu as o_chu_sp;
use teams_graph::graph_client::{GraphClient, SCOPE_CHAT_DOC, SCOPE_CHAT_GUI, YeuCau};
use teams_graph::models::LoiTeams;
use teams_graph::nguon::SoNguon;
use teams_graph::song_song::chay_song_song;
use teams_graph::tai_khoan::{SoTaiKhoan, thu_muc_du_lieu};
use teams_graph::truy_van::{BoBa, CtxXml, viewxml};

fn luc_hien_tai() -> String {
    bay_gio_may().format("%d/%m %H:%M").to_string()
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let nguon = chon_nguon_tab(&so_nguon, o_chu(&inputs, "nguon"), args.first().copied())?;
    let thao_tac = stdin["thao_tac"].as_str().unwrap_or("ds").replace('_', "-");
    let ten = stdin["ten"].as_str().unwrap_or("");

    if thao_tac == "ds" {
        let mut ghi_chu = Vec::new();
        let so = SoAuto::doc(&thu_muc).unwrap_or_else(|e| {
            ghi_chu.push(format!("Không đọc được auto-rules.json ({e})."));
            SoAuto::default()
        });
        return Ok(json!({
            "view": "auto_ds",
            "nguon": nguon.ten,
            "auto": so.ds_json(&nguon.list_id),
            "ghi_chu": ghi_chu,
            "thong_bao": "",
        }));
    }

    // Mutating operations read strictly so a corrupt file is never overwritten.
    let mut so = SoAuto::doc(&thu_muc)?;
    let thong_bao;
    let mut du_kien: Vec<Value> = Vec::new();
    let mut tb_app: Vec<String> = Vec::new();
    let mut wf_goi: Vec<Value> = Vec::new();

    match thao_tac.as_str() {
        "kiem" => {
            let qt = doc_quy_tac_json(&stdin["quy_tac"])?;
            let so_tk = SoTaiKhoan::doc(&thu_muc)?;
            let cots = match chon_tai_khoan_tab(&so_tk, "", None).and_then(mo_client) {
                Ok((gc, rt)) => rt
                    .block_on(bieu_mau_tai(&gc, nguon, &thu_muc, SystemTime::now()))
                    .ok()
                    .map(|m| m.cot),
                Err(_) => None,
            };
            kiem_quy_tac(&qt, cots.as_deref())?;
            thong_bao = format!("JSON hợp lệ cho quy tắc `{}`.", qt.ten.trim());
        }
        "them" => {
            let qt = doc_quy_tac_json(&stdin["quy_tac"])?;
            let so_tk = SoTaiKhoan::doc(&thu_muc)?;
            let cots = match chon_tai_khoan_tab(&so_tk, "", None).and_then(mo_client) {
                Ok((gc, rt)) => rt
                    .block_on(bieu_mau_tai(&gc, nguon, &thu_muc, SystemTime::now()))
                    .ok()
                    .map(|m| m.cot),
                Err(_) => None,
            };
            let qt_ten = qt.ten.trim().to_string();
            so.them(&nguon.list_id, qt, cots.as_deref())?;
            so.ghi(&thu_muc)?;
            thong_bao = format!("Đã thêm quy tắc `{qt_ten}` (mặc định tắt).");
        }
        "sua" => {
            let qt = doc_quy_tac_json(&stdin["quy_tac"])?;
            let so_tk = SoTaiKhoan::doc(&thu_muc)?;
            let cots = match chon_tai_khoan_tab(&so_tk, "", None).and_then(mo_client) {
                Ok((gc, rt)) => rt
                    .block_on(bieu_mau_tai(&gc, nguon, &thu_muc, SystemTime::now()))
                    .ok()
                    .map(|m| m.cot),
                Err(_) => None,
            };
            so.sua(&nguon.list_id, ten, qt, cots.as_deref())?;
            so.ghi(&thu_muc)?;
            thong_bao = format!("Đã cập nhật quy tắc `{ten}`.");
        }
        "bat" => {
            let bat = stdin["bat"].as_bool().unwrap_or(false);
            so.dat_bat(&nguon.list_id, ten, bat)?;
            so.ghi(&thu_muc)?;
            thong_bao = if bat {
                format!("Đã bật `{ten}` trên máy này.")
            } else {
                format!("Đã tắt `{ten}` trên máy này.")
            };
        }
        "xoa" => {
            so.xoa(&nguon.list_id, ten)?;
            so.ghi(&thu_muc)?;
            thong_bao = format!("Đã xóa quy tắc `{ten}`.");
        }
        "chay-thu" | "chay" => {
            let dry_run = thao_tac == "chay-thu";
            let Some(muc) = so
                .cua(&nguon.list_id)
                .iter()
                .find(|m| m.quy_tac.ten == ten)
                .cloned()
            else {
                return Err(format!("Không có quy tắc Auto `{ten}`"));
            };
            let luc = luc_hien_tai();
            let kq = chay_mot(&muc.quy_tac, &muc.da_xu_ly, nguon, &thu_muc, dry_run);
            match kq {
                Ok((tom_tat, ids_moi, dk, tb, wf)) => {
                    du_kien = dk;
                    tb_app = tb;
                    wf_goi = wf;
                    thong_bao = if dry_run {
                        format!("Chạy thử `{ten}`: {tom_tat}")
                    } else {
                        if let Some(m) = so.tim_mut(&nguon.list_id, ten) {
                            for id in ids_moi {
                                m.da_xu_ly.insert(id);
                            }
                            m.ghi_lich_su(luc, true, tom_tat.clone());
                        }
                        so.ghi(&thu_muc)?;
                        format!("Đã chạy `{ten}`: {tom_tat}")
                    };
                }
                Err(e) => {
                    if !dry_run {
                        if let Some(m) = so.tim_mut(&nguon.list_id, ten) {
                            m.ghi_lich_su(luc, false, format!("Lỗi: {e}"));
                        }
                        so.ghi(&thu_muc)?;
                    }
                    return Err(e);
                }
            }
        }
        t => {
            return Err(format!(
                "Thao tác `{t}` không có (ds, kiem, them, sua, bat, xoa, chay_thu, chay)"
            ));
        }
    }

    Ok(json!({
        "view": "auto_ds",
        "nguon": nguon.ten,
        "auto": so.ds_json(&nguon.list_id),
        "ghi_chu": [],
        "thong_bao": thong_bao,
        "du_kien": du_kien,
        "thong_bao_app": tb_app,
        "workflow_goi": wf_goi,
    }))
}

#[allow(clippy::type_complexity)]
fn chay_mot(
    qt: &teams_graph::auto_rule::QuyTacAuto,
    da_xu_ly: &std::collections::BTreeSet<String>,
    nguon: &teams_graph::nguon::Nguon,
    thu_muc: &std::path::Path,
    dry_run: bool,
) -> Result<(String, Vec<String>, Vec<Value>, Vec<String>, Vec<Value>), String> {
    let hom_nay = bay_gio_may().date();
    let today_str = hom_nay.format("%Y-%m-%d").to_string();

    if let Khi::TinMoi { kenh_nguon } = &qt.khi {
        return chay_tin_moi(qt, kenh_nguon, da_xu_ly, nguon, thu_muc, dry_run);
    }

    let so_tk = SoTaiKhoan::doc(thu_muc)?;
    let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
    let (gc, rt) = mo_client(tk)?;
    let mo_ta = rt
        .block_on(bieu_mau_tai(&gc, nguon, thu_muc, SystemTime::now()))
        .map_err(|e| e.msg())?;

    let mut cols: Vec<String> = vec!["ID".into(), "Title".into()];
    for dk in &qt.dieu_kien {
        if !cols.contains(&dk.cot) && mo_ta.cot.iter().any(|c| c.ten == dk.cot) {
            cols.push(dk.cot.clone());
        }
    }
    for hd in &qt.lam {
        if let HanhDong::CapNhatCot { cot, .. } = hd
            && !cols.contains(cot)
            && mo_ta.cot.iter().any(|c| c.ten == *cot)
        {
            cols.push(cot.clone());
        }
    }
    let ctx = CtxXml {
        trang_thai: Err("chưa cấu hình vai trạng thái".into()),
        xong: &[],
    };
    let xml = viewxml(&BoBa::default(), &cols, &mo_ta.cot, &ctx, 200)?;
    let trang = rt
        .block_on(gc.doc_trang_xem(nguon, &xml, ""))
        .map_err(|e| e.msg())?;

    let mut ids_moi = Vec::new();
    let mut du_kien = Vec::new();
    let mut tb_app = Vec::new();
    let mut wf_goi = Vec::new();
    let mut so_o_dien = 0usize;

    for r in &trang.dong {
        let id = o_chu_sp(&r["ID"]);
        if id.is_empty() || da_xu_ly.contains(&id) {
            continue;
        }
        if !khop_dieu_kien(&qt.dieu_kien, r, hom_nay) {
            continue;
        }
        let ma_don = {
            let t = o_chu_sp(&r["Title"]);
            if t.is_empty() { id.clone() } else { t }
        };
        let mut fields: BTreeMap<String, Value> = BTreeMap::new();
        let mut actions_desc = Vec::new();
        for hd in &qt.lam {
            match hd {
                HanhDong::CapNhatCot { cot, gia_tri } => {
                    let v = if gia_tri == "@today" {
                        today_str.clone()
                    } else {
                        gia_tri.clone()
                    };
                    actions_desc.push(format!("điền {cot}={v}"));
                    fields.insert(cot.clone(), json!(v));
                }
                HanhDong::GuiTin {
                    kenh_dich,
                    noi_dung,
                } => {
                    let msg = dien_bien(noi_dung, &ma_don, &nguon.ten, &qt.ten);
                    actions_desc.push(format!("gửi tin tới {kenh_dich}: {msg}"));
                }
                HanhDong::ChuyenTiepTin { kenh_dich } => {
                    actions_desc.push(format!("chuyển tiếp tới {kenh_dich}"));
                }
                HanhDong::ThongBao { noi_dung } => {
                    let msg = dien_bien(noi_dung, &ma_don, &nguon.ten, &qt.ten);
                    actions_desc.push(format!("thông báo: {msg}"));
                    if !dry_run {
                        tb_app.push(msg);
                    }
                }
                HanhDong::ChayWorkflow { workflow } => {
                    actions_desc.push(format!("gọi workflow `{workflow}`"));
                    if !dry_run {
                        wf_goi.push(json!({
                            "workflow": workflow,
                            "ma_don": ma_don,
                            "nguon": nguon.ten,
                            "ten_quy_tac": qt.ten,
                        }));
                    }
                }
            }
        }
        if dry_run {
            du_kien.push(json!({
                "id": id,
                "ma_don": ma_don,
                "hanh_dong": actions_desc,
            }));
        } else {
            if !fields.is_empty() {
                let body = serde_json::to_string(&fields).map_err(|e| e.to_string())?;
                rt.block_on(gc.sua_don(nguon, &id, "*", &body))
                    .map_err(|e| e.msg())?;
                so_o_dien += 1;
            }
            ids_moi.push(id);
        }
    }

    let n = if dry_run {
        du_kien.len()
    } else {
        ids_moi.len()
    };
    let tom_tat = if dry_run {
        format!("dự kiến {n} đơn")
    } else if so_o_dien > 0 {
        format!("điền {so_o_dien} ô")
    } else if !wf_goi.is_empty() {
        format!("gọi {} workflow", wf_goi.len())
    } else {
        format!("{n} đơn")
    };
    Ok((tom_tat, ids_moi, du_kien, tb_app, wf_goi))
}

const FWD_MARK: &str = "[Chuyển tiếp từ ";
const FWD_HEADER_PREFIX: &str = "Trao đổi chuyển tiếp từ ";

fn nen_thu_dang_link(e: &LoiTeams) -> bool {
    [
        "Graph 400",
        "Graph 403",
        "Graph 422",
        "Graph 500",
        "Graph 502",
    ]
    .iter()
    .any(|p| e.msg().starts_with(p))
}

fn thoat_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Resolves the SharePoint DispForm URL for an order code (live query first, local cache fallback).
fn tim_url_don_theo_ma(
    gc: &GraphClient,
    rt: &tokio::runtime::Runtime,
    nguon: &teams_graph::nguon::Nguon,
    so_tk: &SoTaiKhoan,
    thu_muc: &std::path::Path,
    ma_don: &str,
) -> String {
    let ma = ma_don.trim();
    if ma.is_empty() || nguon.list_url.trim().is_empty() {
        return String::new();
    }
    let xml = format!(
        "<View><Query><Where><Eq><FieldRef Name='Title'/><Value Type='Text'>{}</Value></Eq></Where></Query><ViewFields><FieldRef Name='ID'/><FieldRef Name='Title'/></ViewFields><RowLimit>1</RowLimit></View>",
        thoat_xml(ma)
    );
    if let Ok(trang) = rt.block_on(gc.doc_trang_xem(nguon, &xml, ""))
        && let Some(r) = trang.dong.first()
    {
        let id = o_chu_sp(&r["ID"]);
        if !id.is_empty() {
            return format!(
                "{}/DispForm.aspx?ID={id}",
                nguon.list_url.trim_end_matches('/')
            );
        }
    }
    if teams_graph::kho::co_tep(thu_muc) {
        let label = so_tk
            .mac_dinh_workflow
            .as_deref()
            .or_else(|| so_tk.tai_khoan.first().map(|t| t.nhan.as_str()));
        if let Some(nhan) = label
            && let Ok(mut kho) =
                teams_graph::kho::Kho::mo(thu_muc, &nguon.list_id, &nguon.ten, nhan, &nguon.vai)
            && let Ok(kq) = kho.tim(ma, &[], 5)
        {
            for id in kq.ids {
                if let Ok(Some(bg)) = kho.lay(id)
                    && bg.ma.eq_ignore_ascii_case(ma)
                {
                    return format!(
                        "{}/DispForm.aspx?ID={id}",
                        nguon.list_url.trim_end_matches('/')
                    );
                }
            }
        }
    }
    String::new()
}

/// Builds the opening message payload when forwarding starts a new thread:
/// header line + Adaptive Card shortcut (matching OHTA Teams) + forwarded message body.
fn tao_payload_chuyen_tiep_moi(
    kenh_nguon: &str,
    head: &str,
    text: &str,
    subject: &str,
    web_url: &str,
    id_the: &str,
) -> (Value, Value) {
    let intro_html = format!(
        "<p><b>{}{}</b></p>",
        FWD_HEADER_PREFIX,
        html_tra_loi(kenh_nguon.trim())
    );
    let msg_html = format!(
        "<p><b>{}</b></p><p>{}</p>",
        html_tra_loi(head),
        html_tra_loi(text)
    );
    let card_payload = if !subject.is_empty() {
        let dk = tao_dinh_kem_the_adaptive(subject, web_url, id_the);
        json!({
            "subject": subject,
            "body": {
                "contentType": "html",
                "content": format!("{intro_html}<attachment id=\"{id_the}\"></attachment>{msg_html}"),
            },
            "attachments": [dk],
        })
    } else {
        json!({
            "body": {
                "contentType": "html",
                "content": format!("{intro_html}{msg_html}"),
            }
        })
    };
    let fallback_payload = if !subject.is_empty() {
        let dau = html_mo_dau(
            subject,
            web_url,
            text,
            Some(&format!("{intro_html}{msg_html}")),
        );
        json!({
            "subject": subject,
            "body": {
                "contentType": "html",
                "content": dau,
            }
        })
    } else {
        card_payload.clone()
    };
    (card_payload, fallback_payload)
}

type TeamChs = (String, String, Vec<(String, String)>);

/// Finds `(team_id, channel_id, display_label)` by channel display name first,
/// then by team display name (picking its `General` or first channel).
fn tim_trong_danh_sach(
    teams_with_chs: &[TeamChs],
    ten: &str,
) -> Result<(String, String, String), String> {
    let want = ten.trim().to_lowercase();
    let mut team_match = None;
    for (tid, tname, chs) in teams_with_chs {
        if let Some((cid, cname)) = chs.iter().find(|(_, cn)| cn.trim().to_lowercase() == want) {
            return Ok((tid.clone(), cid.clone(), format!("{tname} / {cname}")));
        }
        if tname.trim().to_lowercase() == want && team_match.is_none() {
            let pick = chs
                .iter()
                .find(|(_, cn)| cn.eq_ignore_ascii_case("General"))
                .or_else(|| chs.first())
                .cloned();
            if let Some((cid, cname)) = pick {
                team_match = Some((tid.clone(), cid, format!("{tname} / {cname}")));
            }
        }
    }
    team_match.ok_or_else(|| format!("Không tìm thấy team/kênh `{ten}` trong Teams"))
}

/// Fetches channels for all joined teams in parallel to stay well under 30s.
async fn nap_tat_ca_kenh(gc: &GraphClient) -> Result<Vec<TeamChs>, String> {
    let teams = gc.nhom_cua_toi().await.map_err(|e| e.msg())?;
    let futs: Vec<_> = teams
        .iter()
        .map(|(tid, _)| async move { gc.kenh_cua_nhom(tid).await.unwrap_or_default() })
        .collect();
    let all_chs = chay_song_song(futs, 8).await;
    Ok(teams
        .into_iter()
        .zip(all_chs)
        .map(|((tid, tname), chs)| (tid, tname, chs))
        .collect())
}

fn bo_the_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_owned()
}

fn chuan_chu_de(s: &str) -> String {
    let mut t = s.trim().to_lowercase();
    loop {
        if let Some(rest) = t.strip_prefix("re:") {
            t = rest.trim().to_owned();
        } else if let Some(rest) = t.strip_prefix("fw:") {
            t = rest.trim().to_owned();
        } else {
            break;
        }
    }
    if let Some(pos) = t.rfind(" (")
        && t.ends_with(')')
        && t[pos + 2..t.len() - 1].chars().all(|c| c.is_ascii_digit())
    {
        t.truncate(pos);
    }
    t.trim().to_owned()
}

fn ma_chu_de(subject: &str, body_text: &str) -> String {
    let s = chuan_chu_de(subject);
    if !s.is_empty() {
        return s;
    }
    // Extract an order number (5+ consecutive digits) from the opening message body.
    let mut run = String::new();
    for ch in body_text.chars() {
        if ch.is_ascii_digit() {
            run.push(ch);
        } else {
            if run.len() >= 5 {
                return run;
            }
            run.clear();
        }
    }
    if run.len() >= 5 {
        return run;
    }
    String::new()
}

pub(crate) fn ma_chu_de_tu_tin(m: &Value) -> String {
    let body_txt = bo_the_html(m["body"]["content"].as_str().unwrap_or(""));
    let s = ma_chu_de(m["subject"].as_str().unwrap_or(""), &body_txt);
    if !s.is_empty() {
        return s;
    }
    if let Some(atts) = m["attachments"].as_array() {
        for att in atts {
            for k in ["name", "content", "contentUrl"] {
                if let Some(txt) = att[k].as_str() {
                    let found = ma_chu_de("", txt);
                    if !found.is_empty() {
                        return found;
                    }
                }
            }
        }
    }
    String::new()
}

fn co_dau_chuyen_tiep(text: &str, kenh_nguon: &str) -> bool {
    text.contains(FWD_MARK)
        || text.contains(FWD_HEADER_PREFIX)
        || text.starts_with(&format!("[{}]", kenh_nguon.trim()))
}

#[allow(clippy::type_complexity)]
fn chay_tin_moi(
    qt: &teams_graph::auto_rule::QuyTacAuto,
    kenh_nguon: &str,
    da_xu_ly: &std::collections::BTreeSet<String>,
    nguon: &teams_graph::nguon::Nguon,
    thu_muc: &std::path::Path,
    dry_run: bool,
) -> Result<(String, Vec<String>, Vec<Value>, Vec<String>, Vec<Value>), String> {
    let so_tk = SoTaiKhoan::doc(thu_muc)?;
    // Strictly use the AI account (never the main/workflow account).
    let ai_nhan = so_tk
        .mac_dinh_ai
        .as_deref()
        .ok_or("Chưa đặt tài khoản AI mặc định trong tab Tài khoản Teams")?;
    let tk = so_tk.tim(ai_nhan)?;
    let (gc, rt) = mo_client(tk)?;
    let hom_nay = bay_gio_may().date();

    let all_chs = rt.block_on(nap_tat_ca_kenh(&gc))?;
    let (src_tid, src_cid, _src_label) = tim_trong_danh_sach(&all_chs, kenh_nguon)?;
    // Pre-resolve every destination channel AND its recent thread subjects once.
    let mut dst_map: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut dst_threads: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for hd in &qt.lam {
        let dst_name = match hd {
            HanhDong::ChuyenTiepTin { kenh_dich } | HanhDong::GuiTin { kenh_dich, .. } => {
                Some(kenh_dich.as_str())
            }
            _ => None,
        };
        if let Some(dn) = dst_name
            && !dst_map.contains_key(dn)
        {
            let (dt, dc, _) = tim_trong_danh_sach(&all_chs, dn)?;
            let mut sub_map = BTreeMap::new();
            let durl = format!(
                "/teams/{}/channels/{}/messages?$top=30",
                urlencoding::encode(&dt),
                urlencoding::encode(&dc)
            );
            if let Ok(draw) = rt.block_on(gc.get_json(YeuCau::get(&durl).scope(SCOPE_CHAT_DOC)))
                && let Ok(dv) = serde_json::from_str::<Value>(&draw)
                && let Some(arr) = dv["value"].as_array()
            {
                for m in arr {
                    if m["deletedDateTime"].is_string() {
                        continue;
                    }
                    let Some(id) = m["id"].as_str() else {
                        continue;
                    };
                    let subj = ma_chu_de_tu_tin(m);
                    if !subj.is_empty() {
                        sub_map.entry(subj).or_insert_with(|| id.to_owned());
                    }
                }
            }
            dst_map.insert(dn.to_owned(), (dt, dc));
            dst_threads.insert(dn.to_owned(), sub_map);
        }
    }

    let url = format!(
        "/teams/{}/channels/{}/messages?$top=10",
        urlencoding::encode(&src_tid),
        urlencoding::encode(&src_cid)
    );
    let raw = rt
        .block_on(gc.get_json(YeuCau::get(&url).scope(SCOPE_CHAT_DOC)))
        .map_err(|e| e.msg())?;
    let v: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let threads = v["value"].as_array().cloned().unwrap_or_default();

    // Fetch replies for all threads in parallel.
    let rep_futs: Vec<_> = threads
        .iter()
        .map(|th| {
            let tid = th["id"].as_str().unwrap_or("").to_owned();
            let (st, sc) = (src_tid.clone(), src_cid.clone());
            let gc_ref = &gc;
            async move {
                if tid.is_empty() || th["deletedDateTime"].is_string() {
                    return Vec::new();
                }
                let rurl = format!(
                    "/teams/{}/channels/{}/messages/{}/replies?$top=10",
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
            }
        })
        .collect();
    let all_replies = rt.block_on(chay_song_song(rep_futs, 8));

    let mut items: Vec<(String, String, String, String)> = Vec::new();
    for (th, reps) in threads.iter().zip(all_replies) {
        if th["deletedDateTime"].is_string() {
            continue;
        }
        let Some(tid) = th["id"].as_str() else {
            continue;
        };
        let body_html = th["body"]["content"].as_str().unwrap_or("");
        let text = bo_the_html(body_html);
        let subject = ma_chu_de_tu_tin(th);
        if !text.is_empty() && !co_dau_chuyen_tiep(&text, kenh_nguon) {
            let sender = th["from"]["user"]["displayName"]
                .as_str()
                .unwrap_or("Teams")
                .to_owned();
            items.push((tid.to_owned(), sender, subject.clone(), text));
        }
        for rep in reps {
            if rep["deletedDateTime"].is_string() {
                continue;
            }
            let Some(rid) = rep["id"].as_str() else {
                continue;
            };
            let rhtml = rep["body"]["content"].as_str().unwrap_or("");
            let rtext = bo_the_html(rhtml);
            if !rtext.is_empty() && !co_dau_chuyen_tiep(&rtext, kenh_nguon) {
                let rsender = rep["from"]["user"]["displayName"]
                    .as_str()
                    .unwrap_or("Teams")
                    .to_owned();
                items.push((rid.to_owned(), rsender, subject.clone(), rtext));
            }
        }
    }

    let mut ids_moi = Vec::new();
    let mut du_kien = Vec::new();
    let mut tb_app = Vec::new();
    let mut wf_goi = Vec::new();
    let mut url_cache: BTreeMap<String, String> = BTreeMap::new();
    let mut so_tin = 0usize;
    let first_run = da_xu_ly.is_empty();
    let luc = luc_hien_tai();

    for (msg_id, sender, subject, text) in items {
        let key = format!("tin:{msg_id}");
        if da_xu_ly.contains(&key) {
            continue;
        }
        if !khop_tin(&qt.dieu_kien, &text, hom_nay) {
            continue;
        }
        // Cap per-run forwards so a brand-new rule doesn't time out flooding old messages.
        if !dry_run && first_run && so_tin >= 5 {
            ids_moi.push(key);
            continue;
        }
        let mut actions_desc = Vec::new();
        for hd in &qt.lam {
            match hd {
                HanhDong::ChuyenTiepTin { kenh_dich } => {
                    let norm_subj = chuan_chu_de(&subject);
                    let reply_to = dst_threads
                        .get(kenh_dich)
                        .and_then(|m| m.get(&norm_subj))
                        .cloned();
                    actions_desc.push(if reply_to.is_some() {
                        format!("trả lời vào chuỗi `{subject}` ở {kenh_dich}")
                    } else {
                        format!("đăng mới ở {kenh_dich}")
                    });
                    if !dry_run {
                        let (dst_tid, dst_cid) = &dst_map[kenh_dich];
                        let head = format!("[{}] {sender} · {luc}", kenh_nguon.trim());
                        if let Some(parent_id) = reply_to {
                            let payload = json!({
                                "body": {
                                    "contentType": "html",
                                    "content": format!(
                                        "<p><b>{}</b></p><p>{}</p>",
                                        html_tra_loi(&head),
                                        html_tra_loi(&text)
                                    ),
                                }
                            });
                            let purl = format!(
                                "/teams/{}/channels/{}/messages/{}/replies",
                                urlencoding::encode(dst_tid),
                                urlencoding::encode(dst_cid),
                                urlencoding::encode(&parent_id)
                            );
                            rt.block_on(gc.gui(
                                YeuCau::post(&purl, &payload.to_string()).scope(SCOPE_CHAT_GUI),
                            ))
                            .map_err(|e| e.msg())?;
                        } else {
                            let web_url = if subject.is_empty() {
                                String::new()
                            } else {
                                url_cache
                                    .entry(norm_subj.clone())
                                    .or_insert_with(|| {
                                        tim_url_don_theo_ma(
                                            &gc, &rt, nguon, &so_tk, thu_muc, &subject,
                                        )
                                    })
                                    .clone()
                            };
                            let id_the = uuid::Uuid::new_v4().to_string();
                            let (card_payload, fallback_payload) = tao_payload_chuyen_tiep_moi(
                                kenh_nguon, &head, &text, &subject, &web_url, &id_the,
                            );
                            let purl = format!(
                                "/teams/{}/channels/{}/messages",
                                urlencoding::encode(dst_tid),
                                urlencoding::encode(dst_cid)
                            );
                            let raw = match rt.block_on(
                                gc.get_json(
                                    YeuCau::post(&purl, &card_payload.to_string())
                                        .scope(SCOPE_CHAT_GUI),
                                ),
                            ) {
                                Err(e) if !subject.is_empty() && nen_thu_dang_link(&e) => rt
                                    .block_on(
                                        gc.get_json(
                                            YeuCau::post(&purl, &fallback_payload.to_string())
                                                .scope(SCOPE_CHAT_GUI),
                                        ),
                                    )
                                    .map_err(|e2| e2.msg())?,
                                Err(e) => return Err(e.msg()),
                                Ok(r) => r,
                            };
                            if !norm_subj.is_empty()
                                && let Ok(rv) = serde_json::from_str::<Value>(&raw)
                                && let Some(new_id) = rv["id"].as_str()
                            {
                                dst_threads
                                    .entry(kenh_dich.clone())
                                    .or_default()
                                    .entry(norm_subj.clone())
                                    .or_insert_with(|| new_id.to_owned());
                            }
                        }
                        so_tin += 1;
                    }
                }
                HanhDong::GuiTin {
                    kenh_dich,
                    noi_dung,
                } => {
                    let msg = dien_bien(noi_dung, &msg_id, &nguon.ten, &qt.ten);
                    actions_desc.push(format!("gửi tin tới {kenh_dich}"));
                    if !dry_run {
                        let (dst_tid, dst_cid) = &dst_map[kenh_dich];
                        let payload = json!({
                            "body": {
                                "contentType": "html",
                                "content": format!("<p>{}</p>", html_tra_loi(&msg)),
                            }
                        });
                        let purl = format!(
                            "/teams/{}/channels/{}/messages",
                            urlencoding::encode(dst_tid),
                            urlencoding::encode(dst_cid)
                        );
                        rt.block_on(
                            gc.gui(YeuCau::post(&purl, &payload.to_string()).scope(SCOPE_CHAT_GUI)),
                        )
                        .map_err(|e| e.msg())?;
                        so_tin += 1;
                    }
                }
                HanhDong::ThongBao { noi_dung } => {
                    let msg = dien_bien(noi_dung, &msg_id, &nguon.ten, &qt.ten);
                    actions_desc.push(format!("thông báo: {msg}"));
                    if !dry_run {
                        tb_app.push(msg);
                    }
                }
                HanhDong::ChayWorkflow { workflow } => {
                    actions_desc.push(format!("gọi workflow `{workflow}`"));
                    if !dry_run {
                        wf_goi.push(json!({
                            "workflow": workflow,
                            "ma_don": msg_id,
                            "nguon": nguon.ten,
                            "ten_quy_tac": qt.ten,
                        }));
                    }
                }
                HanhDong::CapNhatCot { .. } => {}
            }
        }
        if dry_run {
            du_kien.push(json!({
                "id": msg_id,
                "nguoi_gui": sender,
                "chu_de": subject,
                "noi_dung": text,
                "hanh_dong": actions_desc,
            }));
        } else {
            ids_moi.push(key);
        }
    }

    let tom_tat = if dry_run {
        format!("dự kiến {} tin", du_kien.len())
    } else {
        format!("{so_tin} tin")
    };
    Ok((tom_tat, ids_moi, du_kien, tb_app, wf_goi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forwarded_new_thread_has_header_and_adaptive_card_shortcut() {
        let (card, fallback) = tao_payload_chuyen_tiep_moi(
            "OHTA-受注",
            "[OHTA-受注] 岡田 · 22/12 09:42",
            "PDFを",
            "132378",
            "https://contoso.sharepoint.com/lists/orders/DispForm.aspx?ID=42",
            "card-1",
        );
        assert_eq!(card["subject"], "132378");
        let content = card["body"]["content"].as_str().unwrap();
        assert!(content.contains("Trao đổi chuyển tiếp từ OHTA-受注"));
        assert!(content.contains("<attachment id=\"card-1\"></attachment>"));
        assert!(content.contains("[OHTA-受注] 岡田 · 22/12 09:42"));
        assert!(content.contains("PDFを"));
        assert!(
            content.find("Trao đổi chuyển tiếp từ").unwrap()
                < content
                    .find("<attachment id=\"card-1\"></attachment>")
                    .unwrap()
        );
        let att = &card["attachments"][0];
        assert_eq!(
            att["contentType"],
            "application/vnd.microsoft.card.adaptive"
        );
        let card_json: Value = serde_json::from_str(att["content"].as_str().unwrap()).unwrap();
        assert_eq!(card_json["body"][0]["text"], "📋 Về: 132378");
        assert_eq!(card_json["actions"][0]["title"], "Mở đơn 132378");
        assert_eq!(
            card_json["actions"][0]["url"],
            "https://contoso.sharepoint.com/lists/orders/DispForm.aspx?ID=42"
        );
        let fb_content = fallback["body"]["content"].as_str().unwrap();
        assert!(fb_content.contains("DispForm.aspx?ID=42"));
        assert!(co_dau_chuyen_tiep(
            "Trao đổi chuyển tiếp từ OHTA-受注\n[OHTA-受注] 岡田",
            "OHTA-受注"
        ));
    }
}
