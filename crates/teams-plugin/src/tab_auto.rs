//! `teams-plugin tab auto [nguon]`: manage and execute local Auto rules (spec `auto-quy-tac-bang-don`).
//! `thao_tac`: `ds`, `kiem`, `them`, `sua`, `bat`, `xoa`, `chay_thu`, `chay`.

use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use crate::tab_xem::mo_client;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::SystemTime;
use teams_graph::auto_rule::{
    HanhDong, Khi, SoAuto, dien_bien, doc_quy_tac_json, khop_dieu_kien, kiem_quy_tac,
};
use teams_graph::bieu_mau::bieu_mau_tai;
use teams_graph::bieu_thuc::bay_gio_may;
use teams_graph::che_do_xem::o_chu as o_chu_sp;
use teams_graph::nguon::SoNguon;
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

    if matches!(qt.khi, Khi::TinMoi { .. }) {
        return Ok(("0 tin".to_string(), vec![], vec![], vec![], vec![]));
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
