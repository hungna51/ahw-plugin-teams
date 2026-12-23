//! The three write actions. Each answer names the account that did the write (spec WF5).

use crate::hanh_dong::chu;
use serde_json::{Map, Value, json};
use std::path::Path;
use teams_graph::bieu_mau::quen_bieu_mau;
use teams_graph::chat::{
    body_mo_dau, body_mo_dau_the, body_tin_kem_tep, body_tra_loi, chuoi_cua_kenh, gan_mentions,
    html_mo_dau, tag_html, tao_dinh_kem_the_adaptive, ten_tep_khong_trung, them_hoi_thoai,
    thu_muc_tep_don,
};
use teams_graph::edit_order::{GiaTriSua, body_sua_don, kiem_tra};
use teams_graph::ghi::{ThanhVien, tim_thanh_vien};
use teams_graph::graph_client::GraphClient;
use teams_graph::models::{CotList, DonTeams, HoiThoai, LoiTeams, NguoiTag, TepChuyen};
use teams_graph::nguon::{Nguon, Vai};
use teams_graph::parse_graph::doc_ngay;

type Kq<T> = Result<T, LoiTeams>;

fn loi(s: impl Into<String>) -> LoiTeams {
    LoiTeams::ThongThuong(s.into())
}

/// A text argument or a list of them.
fn danh_sach(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() => vec![s.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect(),
        _ => Vec::new(),
    }
}

/// Reads the files named in `tep` (paths relative to the working folder) before anything is sent.
fn doc_tep(ts: &Map<String, Value>) -> Kq<Vec<(String, Vec<u8>)>> {
    danh_sach(ts.get("tep"))
        .iter()
        .map(|d| {
            let ten = Path::new(d)
                .file_name()
                .and_then(|t| t.to_str())
                .ok_or_else(|| loi(format!("Đường dẫn tệp không hợp lệ: {d}")))?;
            let noi_dung =
                std::fs::read(d).map_err(|e| loi(format!("Không đọc được tệp `{d}`: {e}")))?;
            Ok((ten.to_string(), noi_dung))
        })
        .collect()
}

/// The value to write to column `c`, from the JSON the caller gave for that role.
pub(crate) async fn gia_tri(
    gc: &GraphClient,
    n: &Nguon,
    c: &CotList,
    v: &Value,
    thanh_vien: &mut Option<Vec<ThanhVien>>,
) -> Kq<GiaTriSua> {
    let chuoi = |v: &Value| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    Ok(match c.loai.as_str() {
        "personOrGroup" => {
            let mut ids = Vec::new();
            for ai in danh_sach(Some(v)) {
                if thanh_vien.is_none() {
                    *thanh_vien = Some(gc.thanh_vien_kenh(n).await?);
                }
                let nguoi = tim_thanh_vien(thanh_vien.as_deref().unwrap_or_default(), &ai)?;
                ids.push(gc.ma_nguoi(n, &nguoi.email).await?);
            }
            GiaTriSua::Nguoi(ids)
        }
        _ if v.is_null() => GiaTriSua::Trong,
        "dateTime" => GiaTriSua::Ngay(Some(doc_ngay(&chuoi(v)).ok_or_else(|| {
            loi(format!(
                "{}: ngày không hợp lệ `{}` (dùng yyyy-MM-dd)",
                c.tieu_de,
                chuoi(v)
            ))
        })?)),
        "number" => GiaTriSua::So(Some(
            v.as_f64()
                .or_else(|| v.as_str()?.trim().parse().ok())
                .ok_or_else(|| loi(format!("{}: không phải số `{}`", c.tieu_de, chuoi(v))))?,
        )),
        "boolean" => GiaTriSua::Bool(
            v.as_bool()
                .ok_or_else(|| loi(format!("{}: cần true hoặc false", c.tieu_de)))?,
        ),
        _ if c.chon_nhieu => GiaTriSua::NhieuChu(danh_sach(Some(v))),
        _ => GiaTriSua::Chu(chuoi(v)),
    })
}

/// `sua-don`: writes the columns of the roles named in `sua`. Checks everything first, so a
/// refused value sends no write. Someone else's edit in between: read again, try once more (spec WF8).
pub async fn sua_don(gc: &GraphClient, n: &Nguon, don: &str, ts: &Map<String, Value>) -> Kq<Value> {
    let sua = ts
        .get("sua")
        .and_then(Value::as_object)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| loi("Thiếu tham số `sua`: đối tượng vai cột → giá trị mới"))?;
    let (cots, d) = gc.tai_mot_don(n, don).await?;
    let mut thanh_vien = None;
    let mut doi: Vec<(&CotList, GiaTriSua)> = Vec::new();
    for (ten_vai, v) in sua {
        let vai: Vai = ten_vai.parse()?;
        let ten_cot = n.cot(vai)?;
        let c = cots.iter().find(|c| c.ten == ten_cot).ok_or_else(|| {
            loi(format!(
                "Nguồn `{}`: danh sách không còn cột `{ten_cot}` của vai {vai}",
                n.ten
            ))
        })?;
        let moi = gia_tri(gc, n, c, v, &mut thanh_vien).await?;
        if let Some(sai) = kiem_tra(c, &moi) {
            return Err(loi(sai));
        }
        doi.push((c, moi));
    }
    ghi_cac_cot(gc, n, don, &d.etag, &doi).await?;
    let vai_da_sua: Vec<&String> = sua.keys().collect();
    Ok(json!({ "don": don, "da_sua": vai_da_sua, "tai_khoan": gc.tai_khoan().nhan }))
}

/// Writes the changes in one PATCH. Someone else's edit meanwhile: read again, try once more.
/// The format of the list is forgotten after a write, so the next screen reads it again (G13 N4).
async fn ghi_cac_cot(
    gc: &GraphClient,
    n: &Nguon,
    don: &str,
    etag: &str,
    doi: &[(&CotList, GiaTriSua)],
) -> Kq<()> {
    let refs: Vec<(&CotList, &GiaTriSua)> = doi.iter().map(|(c, v)| (*c, v)).collect();
    let body = body_sua_don(&refs);
    if let Err(e) = gc.sua_don(n, don, etag, &body).await {
        if !matches!(e, LoiTeams::DonDaDoi(_)) {
            return Err(e);
        }
        let d = gc.tai_mot_don(n, don).await?.1;
        gc.sua_don(n, don, &d.etag, &body).await?;
    }
    quen_bieu_mau(&n.list_id);
    crate::kho_nen::sau_ghi(n, gc.tai_khoan());
    Ok(())
}

/// `luu`: writes the columns named in `cot` (internal name → new value; `null` empties the
/// column), and only those (G13 items 22, 26, 29).
pub async fn luu_cot(gc: &GraphClient, n: &Nguon, don: &str, ts: &Map<String, Value>) -> Kq<Value> {
    let cot_moi = ts
        .get("cot")
        .and_then(Value::as_object)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| loi("Không có ô nào đổi để lưu."))?;
    let (cots, d) = gc.tai_mot_don(n, don).await?;
    let mut thanh_vien = None;
    let mut doi: Vec<(&CotList, GiaTriSua)> = Vec::new();
    for (ten, v) in cot_moi {
        let c = cots
            .iter()
            .find(|c| &c.ten == ten)
            .ok_or_else(|| loi(format!("Cột `{ten}` không có hoặc không sửa được")))?;
        if !c.sua_duoc() {
            return Err(loi(format!("Cột `{ten}` không sửa trực tiếp được")));
        }
        let moi = gia_tri(gc, n, c, v, &mut thanh_vien).await?;
        if let Some(sai) = kiem_tra(c, &moi) {
            return Err(loi(sai));
        }
        doi.push((c, moi));
    }
    ghi_cac_cot(gc, n, don, &d.etag, &doi).await?;
    Ok(
        json!({ "don": don, "da_sua": cot_moi.keys().collect::<Vec<_>>(), "tai_khoan": gc.tai_khoan().nhan }),
    )
}

/// `dinh-tep`: attaches files to the order, renaming one that would clash with an existing attachment.
pub async fn dinh_tep(
    gc: &GraphClient,
    n: &Nguon,
    don: &str,
    ts: &Map<String, Value>,
) -> Kq<Value> {
    let tep = doc_tep(ts)?;
    if tep.is_empty() {
        return Err(loi("Thiếu tham số `tep`: đường dẫn tệp cần đính"));
    }
    let mut da_co: Vec<String> = gc
        .tep_cua_don(n, don)
        .await?
        .into_iter()
        .map(|t| t.ten)
        .collect();
    let mut da_dinh = Vec::new();
    for (ten, noi_dung) in tep {
        let ten = ten_tep_khong_trung(&ten, &da_co);
        let t = gc
            .them_tep_don(n, don, &ten, &noi_dung)
            .await
            .map_err(|e| {
                if da_dinh.is_empty() {
                    e
                } else {
                    loi(format!(
                        "{} (đã đính trước đó: {})",
                        e.msg(),
                        da_dinh.join(", ")
                    ))
                }
            })?;
        da_co.push(t.ten.clone());
        da_dinh.push(t.ten);
    }
    quen_bieu_mau(&n.list_id);
    crate::kho_nen::sau_ghi(n, gc.tai_khoan());
    Ok(json!({ "don": don, "tep": da_dinh, "tai_khoan": gc.tai_khoan().nhan }))
}

/// Teams refuses some cards; these are the answers after which the plain-link form is tried.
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

/// Starts the order's thread: a message with an "about this order" card, or a link if Teams refuses the card.
async fn tao_chuoi(
    gc: &GraphClient,
    n: &Nguon,
    d: &DonTeams,
    noi_dung: &str,
    tags: &[NguoiTag],
    tep: &[TepChuyen],
    mot_lan: bool,
) -> Kq<String> {
    let id_the = uuid::Uuid::new_v4().to_string();
    let (html_tag, mentions) = tag_html(noi_dung, tags);
    let kem_the = if tep.is_empty() {
        gan_mentions(
            &body_mo_dau_the(&format!("<p>{html_tag}</p>"), &d.title, &d.web_url, &id_the),
            &mentions,
        )
    } else {
        body_tin_kem_tep(
            noi_dung,
            tags,
            &[],
            tep,
            None,
            Some(&tao_dinh_kem_the_adaptive(&d.title, &d.web_url, &id_the)),
        )
    };
    match gc.dang_tin_dau(n, &kem_the).await {
        // After a 5xx the card may have been posted: a caller that asks for one post only
        // (`mot_lan`) gets the error instead of a second message.
        Err(e) if nen_thu_dang_link(&e) && !(mot_lan && e.msg().starts_with("Graph 5")) => {}
        khac => return khac,
    }
    let dau = html_mo_dau(&d.title, &d.web_url, noi_dung, Some(&html_tag));
    let dang_link = if tep.is_empty() {
        gan_mentions(&body_mo_dau(&dau, None, &d.title), &mentions)
    } else {
        body_tin_kem_tep(noi_dung, tags, &[], tep, Some(&dau), None)
    };
    gc.dang_tin_dau(n, &dang_link).await
}

/// Writes the new thread into the order's conversation column, so the next read finds it.
async fn ghi_chuoi_vao_don(
    gc: &GraphClient,
    n: &Nguon,
    d: &DonTeams,
    chuoi: &str,
    cot_moi: Option<&str>,
) -> Kq<()> {
    let cot = match (cot_moi, d.hoi_thoai_cot.is_empty()) {
        (Some(c), _) => c.to_string(),
        (None, false) => d.hoi_thoai_cot.clone(),
        (None, true) => gc
            .cot_hoi_thoai(n)
            .await?
            .ok_or_else(|| loi("danh sách không có cột hội thoại"))?,
    };
    let h = HoiThoai {
        conv_id: chuoi.to_string(),
        channel_id: n.kenh_id.clone(),
        team_internal_id: gc.internal_cua_nhom(n).await?,
    };
    let mut d = d.clone();
    for lan in 0..2 {
        let cu = if cot_moi.is_some() {
            ""
        } else {
            d.hoi_thoai_meta.as_str()
        };
        let body = json!({ cot.as_str(): them_hoi_thoai(cu, &h) }).to_string();
        match gc.sua_don(n, &d.id, &d.etag, &body).await {
            Err(LoiTeams::DonDaDoi(_)) if lan == 0 => d = gc.tai_mot_don(n, &d.id).await?.1,
            khac => return khac,
        }
    }
    Ok(())
}

/// `gui-tin`: replies in the order's thread, or starts the thread when the order has none.
pub async fn gui_tin(gc: &GraphClient, n: &Nguon, don: &str, ts: &Map<String, Value>) -> Kq<Value> {
    gui_tin_vao(gc, n, don, ts, None).await
}

/// `gui-tin` into a given thread (the order window picks one of its two). Without `noi_dung` the
/// message may carry files only.
pub async fn gui_tin_vao(
    gc: &GraphClient,
    n: &Nguon,
    don: &str,
    ts: &Map<String, Value>,
    chuoi: Option<HoiThoai>,
) -> Kq<Value> {
    let tep_may = doc_tep(ts)?;
    let mut noi_dung = match (chu(ts, "noi_dung"), tep_may.is_empty()) {
        (Some(c), _) => c.to_string(),
        (None, false) if chuoi.is_some() => String::new(),
        _ => return Err(loi("Thiếu tham số `noi_dung`")),
    };
    let d = gc.tai_mot_don(n, don).await?.1;

    // Resolve every tag before anything is sent.
    let can_tag = danh_sach(ts.get("tag"));
    let mut tags = Vec::new();
    if !can_tag.is_empty() {
        let thanh_vien = gc.thanh_vien_kenh(n).await?;
        for ai in &can_tag {
            let t = tim_thanh_vien(&thanh_vien, ai)?;
            // A mention is made from `@Name` in the text; add it when the caller only listed the name.
            if !noi_dung.contains(&format!("@{}", t.ten)) {
                noi_dung = format!("@{} {noi_dung}", t.ten).trim_end().to_string();
            }
            tags.push(NguoiTag {
                id: t.id.clone(),
                ten: t.ten.clone(),
            });
        }
    }

    // The order window lists the threads itself (by its setting): no second guess here.
    let chuoi_cu = chuoi.or_else(|| {
        (!ts.contains_key("_cua_so"))
            .then(|| chuoi_cua_kenh(&d.hoi_thoai_meta, &n.kenh_id))
            .flatten()
    });
    let kenh = chuoi_cu
        .as_ref()
        .map_or(n.kenh_id.as_str(), |h| h.channel_id.as_str());
    let mut tep = Vec::new();
    for (ten, noi_dung_tep) in &tep_may {
        tep.push(
            gc.chep_tep_sang_kenh(n, kenh, &thu_muc_tep_don(&d.title), ten, noi_dung_tep)
                .await?,
        );
    }

    let mut ra = json!({ "don": don, "tai_khoan": gc.tai_khoan().nhan });
    match chuoi_cu {
        Some(h) => {
            let body = if tep.is_empty() {
                body_tra_loi(&noi_dung, &tags)
            } else {
                body_tin_kem_tep(&noi_dung, &tags, &[], &tep, None, None)
            };
            gc.dang_tra_loi(n, &h, &body).await?;
            ra["chuoi"] = json!(h.conv_id);
            ra["tao_chuoi_moi"] = json!(false);
        }
        None => {
            let mot_lan = ts.get("mot_lan").and_then(Value::as_bool) == Some(true);
            let chuoi = tao_chuoi(gc, n, &d, &noi_dung, &tags, &tep, mot_lan).await?;
            // The message is already out: failing to record the thread is a warning, not an error.
            if let Err(e) = ghi_chuoi_vao_don(gc, n, &d, &chuoi, chu(ts, "cot_chuoi_moi")).await {
                ra["canh_bao"] =
                    json!(format!("Đã gửi tin nhưng chưa ghi được chuỗi vào đơn: {e}"));
            }
            ra["chuoi"] = json!(chuoi);
            ra["tao_chuoi_moi"] = json!(true);
        }
    }
    Ok(ra)
}
