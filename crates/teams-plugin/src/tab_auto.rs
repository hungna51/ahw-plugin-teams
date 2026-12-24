//! `teams-plugin tab auto [nguon]`: manage and execute local Auto rules (spec `auto-quy-tac-bang-don`).
//! `thao_tac`: `ds`, `kiem`, `them`, `sua`, `bat`, `xoa`, `chay_thu`, `chay`, `chay_den_han`.

use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use crate::tab_xem::mo_client;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;
use teams_graph::auto_rule::{
    HanhDong, Khi, MucAuto, SoAuto, dien_bien, doc_quy_tac_json, khop_dieu_kien, kiem_quy_tac,
};
use teams_graph::bieu_mau::bieu_mau_tai;
use teams_graph::bieu_thuc::bay_gio_may;
use teams_graph::che_do_xem::o_chu as o_chu_sp;
use teams_graph::models::LoiTeams;
use teams_graph::nguon::{Nguon, SoNguon};
use teams_graph::tai_khoan::{SoTaiKhoan, thu_muc_du_lieu};
use teams_graph::truy_van::{BoBa, CtxXml, viewxml};

/// What one run of a rule did (or would do).
#[derive(Default)]
pub(crate) struct KetQuaChay {
    pub tom_tat: String,
    /// Orders done, for the rules on orders; a new-message rule records each message itself.
    pub ids_moi: Vec<String>,
    pub du_kien: Vec<Value>,
    pub tb_app: Vec<String>,
    pub wf_goi: Vec<Value>,
}

fn luc_hien_tai() -> String {
    bay_gio_may().format("%d/%m %H:%M").to_string()
}

/// Held while rules run, so a background run and "Chạy ngay" never overlap. `None`: another run
/// has it. The system frees it when the process ends.
fn khoa_chay(thu_muc: &Path) -> Result<Option<std::fs::File>, String> {
    let tep = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(thu_muc.join("auto-chay.lock"))
        .map_err(|e| format!("auto-chay.lock: {e}"))?;
    match tep.try_lock() {
        Ok(()) => Ok(Some(tep)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(format!("auto-chay.lock: {e}")),
    }
}

/// Runs a rule for real and writes its history. The caller holds `khoa_chay`.
fn chay_va_ghi(muc: &MucAuto, nguon: &Nguon, thu_muc: &Path) -> Result<KetQuaChay, String> {
    let ten = &muc.quy_tac.ten;
    let ghi = |doi: &dyn Fn(&mut MucAuto)| SoAuto::cap_nhat(thu_muc, &nguon.list_id, ten, doi);
    let luc = luc_hien_tai();
    // Written first: a run that is cut off waits for its interval like any other.
    ghi(&|m| m.chay_ms = chrono::Utc::now().timestamp_millis())?;
    match chay_mot(muc, nguon, thu_muc, false) {
        Ok(kq) => {
            ghi(&|m| {
                m.da_xu_ly.extend(kq.ids_moi.iter().cloned());
                m.ghi_lich_su(luc.clone(), true, kq.tom_tat.clone());
            })?;
            Ok(kq)
        }
        Err(e) => {
            let chu = format!("Lỗi: {}", e.msg());
            let tam = matches!(e, LoiTeams::TamThoi(_) | LoiTeams::QuaTai(_));
            ghi(&|m| {
                if tam {
                    m.ghi_loi_tam(luc.clone(), chu.clone());
                } else {
                    m.ghi_lich_su(luc.clone(), false, chu.clone());
                }
            })?;
            Err(e.msg())
        }
    }
}

/// `chay_den_han`: every rule that is on and due, in every source. The app calls it once a minute
/// from its start; an error stays in the rule's history and does not stop the next rule.
fn chay_den_han(so_nguon: &SoNguon, thu_muc: &Path) -> Result<Value, String> {
    let (mut tb_app, mut wf_goi) = (Vec::new(), Vec::new());
    if let Some(_khoa) = khoa_chay(thu_muc)? {
        let bay_gio = chrono::Utc::now().timestamp_millis();
        for (list_id, ds) in SoAuto::doc(thu_muc)?.danh_sach {
            let Some(nguon) = so_nguon.nguon.iter().find(|n| n.list_id == list_id) else {
                continue;
            };
            for muc in ds.iter().filter(|m| m.den_han(bay_gio)) {
                match chay_va_ghi(muc, nguon, thu_muc) {
                    Ok(kq) => {
                        tb_app.extend(kq.tb_app);
                        wf_goi.extend(kq.wf_goi);
                    }
                    Err(e) => {
                        let ten = &muc.quy_tac.ten;
                        let dung = SoAuto::doc(thu_muc)?
                            .cua(&list_id)
                            .iter()
                            .any(|m| &m.quy_tac.ten == ten && m.tam_dung_loi);
                        if dung {
                            tb_app.push(format!("Quy tắc Auto `{ten}` đã tạm dừng: {e}"));
                        }
                    }
                }
            }
        }
    }
    Ok(json!({
        "view": "auto_ds",
        "nguon": "",
        "auto": [],
        "ghi_chu": [],
        "thong_bao": "",
        "thong_bao_app": tb_app,
        "workflow_goi": wf_goi,
    }))
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let thao_tac = stdin["thao_tac"].as_str().unwrap_or("ds").replace('_', "-");
    if thao_tac == "chay-den-han" {
        return chay_den_han(&so_nguon, &thu_muc);
    }
    let nguon = chon_nguon_tab(&so_nguon, o_chu(&inputs, "nguon"), args.first().copied())?;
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
            let Some(muc) = so
                .cua(&nguon.list_id)
                .iter()
                .find(|m| m.quy_tac.ten == ten)
                .cloned()
            else {
                return Err(format!("Không có quy tắc Auto `{ten}`"));
            };
            if thao_tac == "chay-thu" {
                let kq = chay_mot(&muc, nguon, &thu_muc, true).map_err(|e| e.msg())?;
                thong_bao = format!("Chạy thử `{ten}`: {}", kq.tom_tat);
                du_kien = kq.du_kien;
            } else if let Some(_khoa) = khoa_chay(&thu_muc)? {
                let kq = chay_va_ghi(&muc, nguon, &thu_muc)?;
                so = SoAuto::doc(&thu_muc)?;
                thong_bao = format!("Đã chạy `{ten}`: {}", kq.tom_tat);
                tb_app = kq.tb_app;
                wf_goi = kq.wf_goi;
            } else {
                thong_bao = "Đang có một lượt Auto khác chạy, thử lại sau ít phút.".into();
            }
        }
        t => {
            return Err(format!(
                "Thao tác `{t}` không có (ds, kiem, them, sua, bat, xoa, chay_thu, chay, chay_den_han)"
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

fn chay_mot(
    muc: &MucAuto,
    nguon: &Nguon,
    thu_muc: &Path,
    dry_run: bool,
) -> Result<KetQuaChay, LoiTeams> {
    let (qt, da_xu_ly) = (&muc.quy_tac, &muc.da_xu_ly);
    if let Khi::TinMoi { kenh_nguon } = &qt.khi {
        return crate::chuyen_tin::chay(muc, kenh_nguon, nguon, thu_muc, dry_run);
    }
    let hom_nay = bay_gio_may().date();
    let today_str = hom_nay.format("%Y-%m-%d").to_string();

    let so_tk = SoTaiKhoan::doc(thu_muc)?;
    let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
    let (gc, rt) = mo_client(tk)?;
    let mo_ta = rt.block_on(bieu_mau_tai(&gc, nguon, thu_muc, SystemTime::now()))?;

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
    let trang = rt.block_on(gc.doc_trang_xem(nguon, &xml, ""))?;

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
                rt.block_on(gc.sua_don(nguon, &id, "*", &body))?;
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
    Ok(KetQuaChay {
        tom_tat,
        ids_moi,
        du_kien,
        tb_app,
        wf_goi,
    })
}

pub(crate) fn thoat_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Resolves the SharePoint DispForm URL for an order code (live query first, local cache fallback).
/// The address of the order `id` in the source's list.
pub(crate) fn tim_url_don(nguon: &Nguon, id: &str) -> String {
    if nguon.list_url.trim().is_empty() {
        return String::new();
    }
    format!(
        "{}/DispForm.aspx?ID={id}",
        nguon.list_url.trim_end_matches('/')
    )
}

/// The order with code `ma` in the store on this machine.
pub(crate) fn tim_id_don_trong_kho(
    nguon: &Nguon,
    so_tk: &SoTaiKhoan,
    thu_muc: &Path,
    ma: &str,
) -> Option<String> {
    if !teams_graph::kho::co_tep(thu_muc) {
        return None;
    }
    let nhan = so_tk
        .mac_dinh_workflow
        .as_deref()
        .or_else(|| so_tk.tai_khoan.first().map(|t| t.nhan.as_str()))?;
    let mut kho =
        teams_graph::kho::Kho::mo(thu_muc, &nguon.list_id, &nguon.ten, nhan, &nguon.vai).ok()?;
    let ids = kho.tim(ma, &[], 5).ok()?.ids;
    ids.into_iter()
        .find(|id| matches!(kho.lay(*id), Ok(Some(b)) if b.ma.eq_ignore_ascii_case(ma)))
        .map(|id| id.to_string())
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
