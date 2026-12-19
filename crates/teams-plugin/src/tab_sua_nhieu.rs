//! `teams-plugin tab sua-nhieu [nguon]`: one set of fields written to many orders (G14 v2 điều 14,
//! G16 điều 18 mục 8, M15). Only the fields in `o` are written; a multi-choice column takes the
//! whole new set; `null` clears. An order the account may not edit is skipped and reported.

use crate::ghi::gia_tri;
use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use crate::tab_xem::mo_client;
use serde_json::{Value, json};
use teams_graph::bieu_mau::{co_quyen_sua, quen_bieu_mau};
use teams_graph::edit_order::{GiaTriSua, body_sua_don, kiem_tra};
use teams_graph::ghi::TOI_DA_LO;
use teams_graph::models::CotList;
use teams_graph::nguon::{Nguon, SoNguon};
use teams_graph::song_song::chay_song_song;
use teams_graph::tai_khoan::{SoTaiKhoan, TaiKhoan, thu_muc_du_lieu};

/// Same cap as `ids` of a query.
const TOI_DA_ID: usize = 500;

/// After a write: forget the form format and let the local store catch up (G15 `sau_ghi`).
fn sau_khi_ghi(n: &Nguon, tk: &TaiKhoan) {
    quen_bieu_mau(&n.list_id);
    crate::kho_nen::sau_ghi(n, tk);
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let ids = doc_ids(&stdin["ids"])?;
    let o = stdin["o"]
        .as_object()
        .filter(|o| !o.is_empty())
        .ok_or("`o` phải là đối tượng {cột: giá trị} có ít nhất một cột")?;
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    let nguon = chon_nguon_tab(&so_nguon, o_chu(&inputs, "nguon"), args.first().copied())?;
    let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
    let (gc, rt) = mo_client(tk)?;
    let cots = rt
        .block_on(gc.cot_cua_list(&nguon.site_id, &nguon.list_id))
        .map_err(|e| e.msg())?;

    // Everything is checked before the first write, so a bad value writes nothing.
    let mut thanh_vien = None;
    let mut doi: Vec<(&CotList, GiaTriSua)> = Vec::new();
    for (ten, v) in o {
        let c = cots
            .iter()
            .find(|c| &c.ten == ten)
            .ok_or_else(|| format!("Cột `{ten}` không có trong danh sách"))?;
        if !c.sua_duoc() {
            return Err(format!("Cột `{}` không sửa được", c.tieu_de));
        }
        let moi = rt
            .block_on(gia_tri(&gc, nguon, c, v, &mut thanh_vien))
            .map_err(|e| e.msg())?;
        if let Some(sai) = kiem_tra(c, &moi) {
            return Err(sai);
        }
        if c.bat_buoc && la_trong(&moi) {
            return Err(format!("Cột `{}` bắt buộc, không để trống được", c.tieu_de));
        }
        doi.push((c, moi));
    }
    let body = body_sua_don(&doi.iter().map(|(c, v)| (*c, v)).collect::<Vec<_>>());

    let mut loi: Vec<Value> = Vec::new();
    let mut duoc: Vec<String> = Vec::new();
    // Up to 8 right checks at once.
    let fs: Vec<_> = ids.iter().map(|id| co_quyen_sua(&gc, nguon, id)).collect();
    for (id, kq) in ids.iter().zip(rt.block_on(chay_song_song(fs, 8))) {
        match kq {
            Ok(true) => duoc.push(id.clone()),
            Ok(false) => loi.push(json!({"id": id, "ly_do": "Không có quyền sửa đơn này"})),
            Err(e) => {
                loi.push(json!({"id": id, "ly_do": format!("Không đọc được quyền: {}", e.msg())}))
            }
        }
    }
    let mut da_sua: Vec<String> = Vec::new();
    for lo in duoc.chunks(TOI_DA_LO) {
        let kq = rt.block_on(gc.sua_lo(nguon, lo, &body));
        for (id, k) in lo.iter().zip(kq) {
            match k {
                Ok(()) => da_sua.push(id.clone()),
                Err(ly_do) => loi.push(json!({"id": id, "ly_do": ly_do})),
            }
        }
    }
    if !da_sua.is_empty() {
        sau_khi_ghi(nguon, tk);
    }
    Ok(json!({
        "view": "sua_nhieu",
        "nguon": nguon.ten,
        "tai_khoan": tk.nhan,
        "da_sua": da_sua,
        "loi": loi,
    }))
}

/// Nothing to write: the field would end up empty.
fn la_trong(v: &GiaTriSua) -> bool {
    match v {
        GiaTriSua::Trong | GiaTriSua::So(None) | GiaTriSua::Ngay(None) => true,
        GiaTriSua::Chu(s) => s.trim().is_empty(),
        GiaTriSua::NhieuChu(d) | GiaTriSua::Nguoi(d) => d.is_empty(),
        GiaTriSua::Bool(_) | GiaTriSua::So(Some(_)) | GiaTriSua::Ngay(Some(_)) => false,
    }
}

/// The ids, as text, without repeats; 1 to 500.
fn doc_ids(v: &Value) -> Result<Vec<String>, String> {
    let loi = || format!("`ids` phải là danh sách từ 1 đến {TOI_DA_ID} mã đơn");
    let arr = v.as_array().ok_or_else(loi)?;
    if arr.is_empty() || arr.len() > TOI_DA_ID {
        return Err(loi());
    }
    let mut thay = std::collections::HashSet::new();
    let mut ds: Vec<String> = Vec::new();
    for x in arr {
        let id = match x {
            Value::String(s) if !s.trim().is_empty() => s.trim().to_string(),
            Value::Number(n) => n.to_string(),
            _ => return Err(loi()),
        };
        if !id.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("Mã đơn `{id}` không hợp lệ"));
        }
        if thay.insert(id.clone()) {
            ds.push(id);
        }
    }
    Ok(ds)
}
