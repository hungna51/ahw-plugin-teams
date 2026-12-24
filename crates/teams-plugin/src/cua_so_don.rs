//! The order window (G16, `docs/hop-dong-cua-so-don.md`): `teams-plugin tab cua-so-don <lenh>
//! [nguon [tai_khoan]]`, one JSON object on stdin, one JSON object on stdout. The commands read
//! one order for the form, handle its attachments, save changed fields, and run its chat.

use crate::form_don::{VaoForm, dung_form, mo_ta_du_phong};
use crate::hanh_dong::tin_json;
use crate::tab_bang_don::dinh_nghia;
use crate::tab_chi_tiet::{AnhTin, ghi_anh, mo_tep, tai_anh_cuc_bo, thu_muc_anh, thu_muc_tai};
use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin};
use crate::tab_xem::mo_client;
use serde_json::{Map, Value, json};
use std::path::{Component, Path};
use teams_graph::bieu_mau::{bieu_mau_cua_list, co_quyen_sua, quen_bieu_mau};
use teams_graph::chat::{doc_hoi_thoai, ma_share, ten_tep_khong_trung};
use teams_graph::don::NoiKenh;
use teams_graph::graph_client::{GraphClient, SCOPE_CHAT_DOC, SCOPE_CHINH, YeuCau};
use teams_graph::models::{HoiThoai, LoiTeams, TepDinhKem, TinNhan};
use teams_graph::nguon::{Nguon, SoNguon, Vai};
use teams_graph::nho_tam::GIAY_LAM_MOI;
use teams_graph::parse_graph::{bo_dau, html_decode};
use teams_graph::song_song::chay_song_song;
use teams_graph::tai_khoan::{SoTaiKhoan, thu_muc_du_lieu};

/// One file of an attachment or of a message: at most 25 MB (G16 items 18.6, 23.4).
const TOI_DA_BYTE: u64 = 25 * 1024 * 1024;
/// Files of one message (G16 item 23.4).
const TOI_DA_TEP_TIN: usize = 10;
/// Threads of one order (G16 item 21.1).
const TOI_DA_CHUOI: usize = 2;
/// Minimal reaction set supported by the app: heart only.
/// All reactions read from Teams are collapsed into `heart`, counting each person once.
pub const BO_CAM_XUC: [&str; 1] = ["heart"];
/// The order column that holds the thread ids, unless the setting `cot_chuoi` names others.
const COT_CHUOI: &str = "teamsConversationMetadata";

type Kq<T> = Result<T, String>;

fn chu<'a>(o: &'a Map<String, Value>, k: &str) -> &'a str {
    o.get(k).and_then(Value::as_str).map_or("", str::trim)
}

fn can(o: &Map<String, Value>, k: &str) -> Kq<String> {
    match o.get(k) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        Some(Value::Number(n)) => Ok(n.to_string()),
        _ => Err(format!("Thiếu tham số `{k}`")),
    }
}

fn ds_chu(o: &Map<String, Value>, k: &str) -> Vec<String> {
    match o.get(k) {
        Some(Value::String(s)) if !s.trim().is_empty() => vec![s.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect(),
        _ => Vec::new(),
    }
}

/// The columns that hold the thread ids: the setting, else the Teams column.
fn cot_chuoi() -> Vec<String> {
    let ds: Vec<String> = std::env::var("AHW_SETTING_COT_CHUOI")
        .unwrap_or_default()
        .split([',', ';'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if ds.is_empty() {
        vec![COT_CHUOI.into()]
    } else {
        ds
    }
}

/// The threads of an order (at most 2), read from the raw fields of the item.
async fn chuoi_cua_don(gc: &GraphClient, n: &Nguon, don: &str) -> Kq<Vec<(String, HoiThoai)>> {
    Ok(chuoi_va_cot(gc, n, don).await?.0)
}

/// The threads, and the field that a new thread goes to: the first column of the setting.
async fn chuoi_va_cot(
    gc: &GraphClient,
    n: &Nguon,
    don: &str,
) -> Kq<(Vec<(String, HoiThoai)>, Option<String>)> {
    let url = format!(
        "/sites/{}/lists/{}/items/{}?$expand=fields",
        n.site_id,
        n.list_id,
        urlencoding::encode(don)
    );
    let js = gc.get_json(YeuCau::get(&url)).await.map_err(|e| e.msg())?;
    let v: Value = serde_json::from_str(&js).map_err(|e| e.to_string())?;
    let Some(f) = v["fields"].as_object() else {
        return Ok((Vec::new(), None));
    };
    let cot_dau = cot_chuoi().first().and_then(|c| {
        let mut k: Vec<&String> = f.keys().filter(|k| k.starts_with(c.as_str())).collect();
        k.sort();
        k.first().map(|s| s.to_string())
    });
    Ok((chuoi_trong_muc(f), cot_dau))
}

/// The threads named by the raw fields of an item, at most 2.
fn chuoi_trong_muc(f: &Map<String, Value>) -> Vec<(String, HoiThoai)> {
    let mut ket: Vec<(String, HoiThoai)> = Vec::new();
    for ten in cot_chuoi() {
        let mut khoa: Vec<&String> = f.keys().filter(|k| k.starts_with(ten.as_str())).collect();
        khoa.sort();
        for k in khoa {
            for h in doc_hoi_thoai(f[k].as_str().unwrap_or("")) {
                if !ket.iter().any(|(_, x)| x.conv_id == h.conv_id) {
                    ket.push((k.clone(), h));
                }
            }
        }
    }
    ket.truncate(TOI_DA_CHUOI);
    ket
}

/// The thread named by `chuoi` (a conversation id), else the first.
fn chon_chuoi<'a>(
    ds: &'a [(String, HoiThoai)],
    o: &Map<String, Value>,
) -> Kq<&'a (String, HoiThoai)> {
    match chu(o, "chuoi") {
        "" => ds
            .first()
            .ok_or_else(|| "Đơn chưa có chuỗi trò chuyện.".to_string()),
        id => ds
            .iter()
            .find(|(_, h)| h.conv_id == id)
            .ok_or_else(|| format!("Đơn không có chuỗi `{id}`.")),
    }
}

/// Names that `<at>` tags mention in a message, in order.
fn nguoi_nhac(html: &str) -> Vec<String> {
    html.split("<at")
        .skip(1)
        // `<attachment` also starts with `<at`: a real tag is `<at>` or `<at ...>`.
        .filter(|p| p.starts_with(|c: char| c == '>' || c.is_whitespace()))
        .filter_map(|p| {
            p.split_once('>')?
                .1
                .split_once("</at>")
                .map(|(t, _)| html_decode(t.trim()))
        })
        .filter(|t| !t.is_empty())
        .collect()
}

/// Collapses all reactions on a message into a single `heart` summary,
/// deduplicating people by `nguoi_id` (falling back to display name when id is empty).
fn gom_ve_tim(t: &TinNhan, toi: &str) -> Vec<Value> {
    let mut da_dem = std::collections::HashSet::new();
    let mut nguoi = Vec::new();
    let mut so = 0usize;
    let mut cua_toi = false;
    for (ci, c) in t.cam_xuc.iter().enumerate() {
        for (pi, id) in c.nguoi_id.iter().enumerate() {
            let ten = c.nguoi.get(pi).map(String::as_str).unwrap_or("").trim();
            if !toi.is_empty() && id == toi {
                cua_toi = true;
            }
            let khoa = if !id.is_empty() {
                format!("id:{id}")
            } else if !ten.is_empty() {
                format!("name:{ten}")
            } else {
                format!("anon:{ci}:{pi}")
            };
            if da_dem.insert(khoa) {
                so += 1;
                if !ten.is_empty() {
                    nguoi.push(ten.to_owned());
                }
            }
        }
    }
    if so == 0 {
        Vec::new()
    } else {
        vec![json!({
            "loai": "heart",
            "so": so,
            "cua_toi": cua_toi,
            "nguoi": nguoi,
        })]
    }
}

fn json_tin(t: &TinNhan, toi: &str, anh: AnhTin) -> Value {
    let mut o = tin_json(t);
    o["anh"] = json!(anh.co);
    o["anh_thieu"] = (anh.thieu.iter())
        .map(|(url, dich)| json!({ "url": url, "dich": dich }))
        .collect();
    o["nguoi_id"] = json!(t.nguoi_id);
    o["la_toi"] = json!(!toi.is_empty() && t.nguoi_id == toi);
    o["goc_id"] = json!(t.goc_id);
    o["nhac"] = json!(nguoi_nhac(&t.html));
    o["cam_xuc"] = json!(gom_ve_tim(t, toi));
    o
}

/// The files at `duong`: each one's path, name and size. A missing file fails the whole call.
fn xem_tep(duong: &[String]) -> Kq<Vec<(String, String, u64)>> {
    duong
        .iter()
        .map(|d| {
            let ten = Path::new(d)
                .file_name()
                .and_then(|t| t.to_str())
                .ok_or_else(|| format!("Đường dẫn tệp không hợp lệ: {d}"))?;
            let dai = std::fs::metadata(d)
                .map_err(|e| format!("Không đọc được tệp `{d}`: {e}"))?
                .len();
            Ok((d.clone(), ten.to_string(), dai))
        })
        .collect()
}

fn qua_lon(ten: &str) -> String {
    format!("{ten} lớn hơn 25 MB nên không đính kèm được")
}

async fn doc(gc: &GraphClient, n: &Nguon, don: &str) -> Kq<Value> {
    let (don_cot, thanh_vien, mo_ta, quyen) = tokio::join!(
        gc.tai_mot_don(n, don),
        gc.thanh_vien_kenh(n),
        bieu_mau_cua_list(gc, n),
        co_quyen_sua(gc, n, don)
    );
    let (cots, d) = don_cot.map_err(|e| e.msg())?;
    let thanh_vien = thanh_vien.map_err(|e| e.msg());
    let mo_ta = mo_ta.unwrap_or_else(|_| mo_ta_du_phong(&cots));
    let quyen = quyen.map_err(|e| e.msg());
    let duoc_sua = quyen.as_ref().is_ok_and(|b| *b);
    let form = dung_form(&VaoForm {
        nguon: n,
        tai_khoan: &gc.tai_khoan().nhan,
        don: &d,
        cots: &cots,
        mo_ta: &mo_ta,
        tep: None,
        thanh_vien: &thanh_vien,
        duoc_sua,
    });
    Ok(json!({
        "lenh": "doc",
        "nguon": n.ten,
        "tai_khoan": gc.tai_khoan().nhan,
        "don": { "id": d.id, "ma": d.title, "etag": d.etag, "url": d.web_url },
        "form": { "groups": form["groups"] },
        // Only a place for AHW's AI frame; the plugin runs no AI. `ma_don` = the Title column.
        "tab": [{ "ten": "ai", "nhan": "AI", "khung": "job", "sau": "chat", "ma_don": d.title }],
        "cot": mo_ta.cot.iter().map(dinh_nghia).collect::<Vec<_>>(),
        "quyen": { "sua": duoc_sua, "loi": quyen.err() },
        "thanh_vien_loi": thanh_vien.err(),
    }))
}

/// Fails closed: a right that is missing, or cannot be read, refuses the write.
async fn kiem_quyen(gc: &GraphClient, n: &Nguon, don: &str) -> Kq<()> {
    match co_quyen_sua(gc, n, don).await {
        Ok(true) => Ok(()),
        Ok(false) => Err("Bạn không có quyền sửa đơn này.".into()),
        Err(e) => Err(format!(
            "Không đọc được quyền sửa đơn nên không ghi: {}",
            e.msg()
        )),
    }
}

async fn luu(gc: &GraphClient, n: &Nguon, don: &str, o: &Map<String, Value>) -> Kq<Value> {
    let cot = o
        .get("cot")
        .and_then(Value::as_object)
        .filter(|c| !c.is_empty())
        .ok_or("Không có ô nào đổi để lưu.")?;
    kiem_quyen(gc, n, don).await?;
    let mut ts = Map::new();
    ts.insert("cot".into(), Value::Object(cot.clone()));
    let ra = crate::ghi::luu_cot(gc, n, don, &ts)
        .await
        .map_err(|e| e.msg())?;
    Ok(json!({ "lenh": "luu", "don": don, "da_sua": ra["da_sua"], "tai_khoan": ra["tai_khoan"] }))
}

async fn tep_ds(gc: &GraphClient, n: &Nguon, don: &str) -> Kq<Value> {
    let ds = gc.tep_cua_don(n, don).await.map_err(|e| e.msg())?;
    let hoi = ds.iter().map(|t| gc.thong_tin_tep(n, t)).collect();
    let mut tep = Vec::new();
    for (t, tt) in ds.iter().zip(chay_song_song(hoi, 6).await) {
        let (kich_thuoc, thoi_gian) = tt.map_err(|e| e.msg())?;
        tep.push(json!({
            "ten": t.ten, "kich_thuoc": kich_thuoc, "thoi_gian": thoi_gian, "duong_dan": t.duong_dan,
        }));
    }
    Ok(json!({ "lenh": "tep-ds", "tep": tep }))
}

async fn tep_them(
    gc: &GraphClient,
    n: &Nguon,
    don: &str,
    tep: &[(String, String, u64)],
) -> Kq<Value> {
    kiem_quyen(gc, n, don).await?;
    let mut bo_qua = Vec::new();
    let mut hop_le = Vec::new();
    for t in tep {
        match t.2 {
            0 => bo_qua.push(json!({ "ten": t.1, "ly_do": format!("{} là tệp rỗng nên không đính kèm được", t.1) })),
            d if d > TOI_DA_BYTE => bo_qua.push(json!({ "ten": t.1, "ly_do": qua_lon(&t.1) })),
            _ => hop_le.push(t),
        }
    }
    let mut da_dinh = Vec::new();
    if !hop_le.is_empty() {
        let mut ts = Map::new();
        ts.insert(
            "tep".into(),
            json!(hop_le.iter().map(|t| &t.0).collect::<Vec<_>>()),
        );
        let ra = crate::ghi::dinh_tep(gc, n, don, &ts)
            .await
            .map_err(|e| e.msg())?;
        for (t, ten) in hop_le
            .iter()
            .zip(ra["tep"].as_array().into_iter().flatten())
        {
            da_dinh.push(json!({ "ten": ten, "kich_thuoc": t.2 }));
        }
    }
    Ok(json!({ "lenh": "tep-them", "da_dinh": da_dinh, "bo_qua": bo_qua }))
}

async fn tep_xoa(gc: &GraphClient, n: &Nguon, don: &str, ten: &str) -> Kq<Value> {
    kiem_quyen(gc, n, don).await?;
    gc.xoa_tep_don(n, don, ten)
        .await
        .map_err(|e| match e.msg() {
            m if m.starts_with("Graph 404") => format!("Đơn không có tệp `{ten}`."),
            m => m,
        })?;
    quen_bieu_mau(&n.list_id);
    Ok(json!({ "lenh": "tep-xoa", "da_xoa": ten }))
}

/// Downloads one attachment to the download folder; a file over 25 MB is refused.
async fn tep_mo(gc: &GraphClient, n: &Nguon, don: &str, duong: &str, thu_muc: &Path) -> Kq<Value> {
    if duong.is_empty() {
        return Err("Thiếu tham số `duong_dan`".into());
    }
    let ds = gc.tep_cua_don(n, don).await.map_err(|e| e.msg())?;
    let t = ds
        .iter()
        .find(|t| t.duong_dan == duong)
        .ok_or_else(|| format!("Không tìm thấy tệp `{duong}` trên đơn."))?;
    let (dai, _) = gc.thong_tin_tep(n, t).await.map_err(|e| e.msg())?;
    if dai > TOI_DA_BYTE {
        return Err(format!("{} lớn hơn 25 MB nên không mở được", t.ten));
    }
    let (tb, ten, dich) = mo_tep(gc, n, don, duong, thu_muc).await?;
    Ok(
        json!({ "lenh": "tep-mo", "ten": ten, "duong_dan_may": dich.to_string_lossy(), "thong_bao": tb }),
    )
}

fn ten_va_vung_kenh(noi: &NoiKenh, n: &Nguon, h: &HoiThoai) -> (String, String) {
    let (ten, ten_nhom) = (noi.ten_kenh.clone(), noi.ten_nhom.clone());
    let up = ten.to_ascii_uppercase();
    let nhom_up = ten_nhom.to_ascii_uppercase();
    // Both teams can have a channel containing "注文書" (e.g. `OHTA-受注 / 注文書` vs `OFT / 注文書 - 新規`).
    let vung = if ten_nhom.contains("受注")
        || ten.contains("受注")
        || up.ends_with("-JP")
        || up == "JP"
        || (ten.trim() == "注文書" && !nhom_up.contains("OFT"))
    {
        "JP"
    } else if nhom_up.contains("OFT")
        || ten.contains("新規")
        || up.ends_with("-VN")
        || up == "VN"
        || (!n.kenh_id.is_empty() && h.channel_id == n.kenh_id)
    {
        "VN"
    } else if !h.channel_id.is_empty() && !n.kenh_id.is_empty() {
        "JP"
    } else {
        ""
    };
    let hien_thi = match (ten_nhom.is_empty(), ten.is_empty()) {
        (false, false) => format!("{ten_nhom} / {ten}"),
        (true, false) => ten,
        (false, true) => ten_nhom,
        (true, true) => String::new(),
    };
    (hien_thi, vung.to_owned())
}

/// One thread and where it is. A channel that Teams does not know where it was remembered is
/// looked up again once.
async fn doc_mot_chuoi(
    gc: &GraphClient,
    n: &Nguon,
    h: &HoiThoai,
) -> Result<(NoiKenh, Result<Vec<TinNhan>, LoiTeams>), LoiTeams> {
    let noi = gc.noi_cua_kenh(n, &h.channel_id).await?;
    let tin = gc.tai_chuoi_o(&noi.nhom_id, h).await;
    let lac = tin.as_ref().is_err_and(|e| {
        let m = e.msg();
        ["Graph 400", "Graph 403", "Graph 404"]
            .iter()
            .any(|d| m.starts_with(d))
    });
    if noi.tu_nho
        && lac
        && let Some(moi) = gc.hoi_lai_kenh(n, &h.channel_id).await
        && moi.nhom_id != noi.nhom_id
    {
        let tin = gc.tai_chuoi_o(&moi.nhom_id, h).await;
        return Ok((moi, tin));
    }
    Ok((noi, tin))
}

/// The threads of an order. `anh: false` answers with the text and names the pictures still to
/// download (`tai`); `thu_muc_anh` is where the app keeps them.
async fn chat_doc(
    gc: &GraphClient,
    n: &Nguon,
    don: &str,
    o: &Map<String, Value>,
    thu_muc: &Path,
) -> Kq<Value> {
    let toi = gc.tai_khoan().id.clone();
    let noi_anh = match chu(o, "thu_muc_anh") {
        "" => thu_muc_anh(thu_muc, don),
        d => d.into(),
    };
    let tai = o.get("anh") != Some(&Value::Bool(false));
    let (cua_don, ()) = tokio::join!(chuoi_cua_don(gc, n, don), gc.lay_san_quyen(SCOPE_CHAT_DOC));
    let cua_don = cua_don?;
    let doc = cua_don.iter().map(|(_, h)| doc_mot_chuoi(gc, n, h));
    let doc = chay_song_song(doc.collect(), TOI_DA_CHUOI).await;
    let mut chuoi = Vec::new();
    for ((cot, h), kq) in cua_don.iter().zip(doc) {
        let (noi, tin) = kq.map_err(|e| e.msg())?;
        let (ten_kenh, vung) = ten_va_vung_kenh(&noi, n, h);
        let tin = match tin {
            Ok(t) => t,
            // One thread that Graph cannot return must not hide the other thread of the order.
            Err(e) if e.msg().starts_with("Graph 404") => {
                chuoi.push(json!({
                    "id": h.conv_id, "kenh": h.channel_id, "ten_kenh": ten_kenh, "vung": vung, "cot": cot, "tin": [],
                    "loi": "Không đọc được chuỗi này (Graph 404: tin hoặc kênh không còn, hoặc tài khoản đang dùng không thuộc kênh)."
                }));
                continue;
            }
            Err(e) => return Err(e.msg()),
        };
        let anh = tai_anh_cuc_bo(gc, n, &noi_anh, &tin, tai).await;
        let tin: Vec<Value> = tin
            .iter()
            .zip(anh)
            .map(|(t, a)| json_tin(t, &toi, a))
            .collect();
        chuoi.push(json!({ "id": h.conv_id, "kenh": h.channel_id, "ten_kenh": ten_kenh, "vung": vung, "cot": cot, "tin": tin }));
    }
    Ok(json!({
        "lenh": "chat-doc",
        "toi": { "id": toi, "ten": gc.tai_khoan().ten },
        "bo_cam_xuc": BO_CAM_XUC,
        "chuoi": chuoi,
    }))
}

/// Finds the JP order channel (`OHTA-受注 / 注文書`, excluding the source VN channel `n.kenh_id`).
async fn tim_kenh_jp(gc: &GraphClient, n: &Nguon) -> Kq<(String, String)> {
    let teams = gc.nhom_cua_toi().await.map_err(|e| e.msg())?;
    let mut fallback = None;
    for (tid, tname) in teams {
        let chs = gc.kenh_cua_nhom(&tid).await.unwrap_or_default();
        for (cid, cname) in chs {
            if !n.kenh_id.is_empty() && cid == n.kenh_id {
                continue;
            }
            let up = cname.to_ascii_uppercase();
            let tup = tname.to_ascii_uppercase();
            if (tname.contains("受注") || cname.contains("受注"))
                && (cname.trim() == "注文書" || cname.contains("受注"))
            {
                return Ok((tid, cid));
            }
            if fallback.is_none()
                && ((cname.trim() == "注文書" && !tup.contains("OFT"))
                    || up.ends_with("-JP")
                    || up == "JP")
            {
                fallback = Some((tid.clone(), cid));
            }
        }
    }
    fallback.ok_or_else(|| {
        "Không tìm thấy kênh JP (OHTA-受注 / 注文書) để tạo cuộc hội thoại mới.".to_owned()
    })
}

async fn chat_gui(gc: &GraphClient, n: &Nguon, don: &str, o: &Map<String, Value>) -> Kq<Value> {
    let (h, cot_dau) = chuoi_va_cot(gc, n, don).await?;
    // Explicit `vung` with empty `chuoi` means the UI is creating a new thread in that channel.
    // Omitting both `chuoi` and `vung` keeps the legacy behavior (picking the order's existing thread).
    let chon = match (chu(o, "chuoi"), chu(o, "vung"), h.is_empty()) {
        ("", "", false) => Some(chon_chuoi(&h, o)?.1.clone()),
        ("", _, _) => None,
        _ => Some(chon_chuoi(&h, o)?.1.clone()),
    };
    let mut ts = o.clone();
    ts.remove("chuoi");
    let vung = ts
        .remove("vung")
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    // The window lists the threads itself. Only pass `cot_chuoi_moi` for the very first thread
    // so adding a second thread appends to the order's existing conversation metadata.
    ts.insert("_cua_so".into(), json!(true));
    if chon.is_none()
        && h.is_empty()
        && let Some(c) = cot_dau
    {
        ts.insert("cot_chuoi_moi".into(), json!(c));
    }
    let mut target = n.clone();
    if chon.is_none() && vung.eq_ignore_ascii_case("JP") {
        let (jp_tid, jp_cid) = tim_kenh_jp(gc, n).await?;
        target.nhom_id = jp_tid;
        target.kenh_id = jp_cid;
    }
    let ra = crate::ghi::gui_tin_vao(gc, &target, don, &ts, chon)
        .await
        .map_err(|e| e.msg())?;
    Ok(
        json!({ "lenh": "chat-gui", "chuoi": ra["chuoi"], "tao_chuoi_moi": ra["tao_chuoi_moi"], "tai_khoan": ra["tai_khoan"], "canh_bao": ra["canh_bao"] }),
    )
}

async fn chat_cam_xuc(gc: &GraphClient, n: &Nguon, don: &str, o: &Map<String, Value>) -> Kq<Value> {
    let (loai, tin) = (can(o, "loai")?, can(o, "tin")?);
    let bat = match o.get("bat") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("`bat` phải là true hoặc false".into()),
    };
    let chuoi = can(o, "chuoi")?;
    if bat && !BO_CAM_XUC.contains(&loai.as_str()) {
        return Err(format!(
            "Biểu cảm `{loai}` chưa được hỗ trợ. Dùng một trong: {}",
            BO_CAM_XUC.join(", ")
        ));
    }
    let ds = chuoi_cua_don(gc, n, don).await?;
    let (_, h) = ds
        .iter()
        .find(|(_, h)| h.conv_id == chuoi)
        .ok_or_else(|| format!("Đơn không có chuỗi `{chuoi}`."))?;
    if bat {
        gc.dat_cam_xuc(n, h, &tin, &loai, true)
            .await
            .map_err(|e| e.msg())?;
    } else {
        let toi = gc.tai_khoan().id.as_str();
        let mut cua_toi_loai = Vec::new();
        let read_ok = match gc.tai_mot_tin(n, h, &tin).await {
            Ok(msg) => {
                for r in msg
                    .get("reactions")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let uid = r
                        .get("user")
                        .and_then(|u| u.get("user"))
                        .and_then(|u| u.get("id"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let rt = r
                        .get("reactionType")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    if !toi.is_empty()
                        && uid == toi
                        && !rt.is_empty()
                        && !cua_toi_loai.iter().any(|x| x == rt)
                    {
                        cua_toi_loai.push(rt.to_owned());
                    }
                }
                true
            }
            Err(_) => false,
        };
        if !read_ok {
            gc.dat_cam_xuc(n, h, &tin, &loai, false)
                .await
                .map_err(|e| e.msg())?;
        } else if !cua_toi_loai.is_empty() {
            let mut ok = 0usize;
            let mut first_err = None;
            for rt in cua_toi_loai {
                match gc.dat_cam_xuc(n, h, &tin, &rt, false).await {
                    Ok(()) => ok += 1,
                    Err(e) => {
                        if first_err.is_none() {
                            first_err = Some(e.msg());
                        }
                    }
                }
            }
            if ok == 0
                && let Some(err) = first_err
            {
                return Err(err);
            }
        }
    }
    Ok(json!({ "lenh": "chat-cam-xuc", "tin": tin, "loai": loai, "bat": bat }))
}

async fn chat_thanh_vien(gc: &GraphClient, n: &Nguon, o: &Map<String, Value>) -> Kq<Value> {
    let loc = bo_dau(chu(o, "loc"));
    let toi_da = match o.get("toi_da") {
        None => 50,
        Some(v) => match v.as_u64() {
            Some(x) if (1..=200).contains(&x) => x as usize,
            _ => return Err("`toi_da` phải là số nguyên từ 1 đến 200".into()),
        },
    };
    let ds: Vec<Value> = gc
        .thanh_vien_kenh(n)
        .await
        .map_err(|e| e.msg())?
        .into_iter()
        .filter(|t| bo_dau(&t.ten).contains(&loc))
        .take(toi_da)
        .map(|t| json!({ "ten": t.ten, "email": t.email, "id": t.id }))
        .collect();
    Ok(json!({ "lenh": "chat-thanh-vien", "thanh_vien": ds }))
}

/// Sanitizes a chat attachment filename for Windows while preserving its extension.
fn ten_tep_chat_an_toan(raw: &str, url: &str) -> Kq<String> {
    let fallback = url
        .split(['?', '#'])
        .next()
        .and_then(|s| s.rsplit('/').next())
        .map(|s| {
            urlencoding::decode(s)
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| s.to_owned())
        })
        .unwrap_or_default();
    let candidate = if raw.trim().is_empty() {
        fallback.as_str()
    } else {
        raw.trim()
    };
    let candidate = if candidate.is_empty() {
        "tep"
    } else {
        candidate
    };
    let base = Path::new(candidate)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("tep");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim_end_matches(['.', ' ']).to_owned();
    if cleaned.is_empty() {
        return Err("Tên tệp không hợp lệ.".into());
    }
    Ok(cleaned)
}

/// Downloads a file referenced in a Teams chat message into the download folder and returns its local path.
async fn chat_tep_mo(
    gc: &GraphClient,
    n: &Nguon,
    o: &Map<String, Value>,
    thu_muc: &Path,
) -> Kq<Value> {
    let url = can(o, "url")?;
    let ten_tep = ten_tep_chat_an_toan(chu(o, "ten"), &url)?;
    let dich_dir = thu_muc_tai(thu_muc);
    let share = ma_share(&url);

    // Try Microsoft Graph Shares API first (supports Teams reference attachments).
    let meta_url = format!("/shares/{share}/driveItem?$select=name,size");
    if let Ok(raw) = gc.get_json(YeuCau::get(&meta_url).scope(SCOPE_CHINH)).await
        && let Ok(v) = serde_json::from_str::<Value>(&raw)
        && let Some(sz) = v["size"].as_u64()
    {
        if sz > TOI_DA_BYTE {
            return Err(qua_lon(&ten_tep));
        }
        let co = dich_dir.join(&ten_tep);
        if sz > 0
            && let Ok(m) = std::fs::metadata(&co)
            && m.is_file()
            && m.len() == sz
        {
            return Ok(json!({
                "lenh": "chat-tep-mo",
                "ten": ten_tep,
                "duong_dan_may": co.to_string_lossy(),
                "thong_bao": format!("Tệp `{ten_tep}` đã có sẵn."),
            }));
        }
    }

    let bytes = gc.tai_tep_chat(n, &url).await.map_err(|e| e.msg())?;
    if bytes.len() as u64 > TOI_DA_BYTE {
        return Err(qua_lon(&ten_tep));
    }

    std::fs::create_dir_all(&dich_dir)
        .map_err(|e| format!("Không tạo được thư mục tải `{}`: {e}", dich_dir.display()))?;
    let existing = dich_dir.join(&ten_tep);
    if let Ok(m) = std::fs::metadata(&existing)
        && m.is_file()
        && m.len() == bytes.len() as u64
        && std::fs::read(&existing).is_ok_and(|old| old == bytes)
    {
        return Ok(json!({
            "lenh": "chat-tep-mo",
            "ten": ten_tep,
            "duong_dan_may": existing.to_string_lossy(),
            "thong_bao": format!("Tệp `{ten_tep}` đã có sẵn."),
        }));
    }

    let da_co: Vec<String> = std::fs::read_dir(&dich_dir)
        .map_err(|e| format!("Không đọc được thư mục tải `{}`: {e}", dich_dir.display()))?
        .filter_map(|e| e.ok()?.file_name().to_str().map(String::from))
        .collect();
    let ten_luu = ten_tep_khong_trung(&ten_tep, &da_co);
    let dich = dich_dir.join(&ten_luu);
    std::fs::write(&dich, &bytes)
        .map_err(|e| format!("Không ghi được `{}`: {e}", dich.display()))?;
    Ok(json!({
        "lenh": "chat-tep-mo",
        "ten": ten_luu,
        "duong_dan_may": dich.to_string_lossy(),
        "thong_bao": format!("Đã tải `{ten_luu}`."),
    }))
}

/// One download the app asks for (`tai`).
struct Viec {
    loai: LoaiViec,
    /// Where on Teams: the path of an attachment, else the address of a picture or chat file.
    nguon: String,
    /// Where on this computer; the app chooses it.
    dich: std::path::PathBuf,
    /// The version the app has there, from the `dau` of an earlier answer.
    dau: String,
}

#[derive(Clone, Copy, PartialEq)]
enum LoaiViec {
    Anh,
    Don,
    Chat,
}

fn doc_viec(o: &Map<String, Value>) -> Kq<Vec<Viec>> {
    let ds = o.get("viec").and_then(Value::as_array);
    ds.ok_or("Thiếu tham số `viec`")?
        .iter()
        .map(|v| {
            let o = v.as_object().ok_or("`viec` phải là danh sách đối tượng")?;
            let (loai, khoa) = match chu(o, "loai") {
                "anh" => (LoaiViec::Anh, "url"),
                "don" => (LoaiViec::Don, "duong_dan"),
                "chat" => (LoaiViec::Chat, "url"),
                l => return Err(format!("`loai` không có: {l}")),
            };
            let dich = std::path::PathBuf::from(chu(o, "dich"));
            let vong = dich.components().any(|c| c == Component::ParentDir);
            if !dich.is_absolute() || vong || dich.file_name().is_none() {
                return Err(format!(
                    "`dich` phải là đường dẫn đầy đủ tới tệp: `{}`",
                    dich.display()
                ));
            }
            Ok(Viec {
                loai,
                nguon: can(o, khoa)?,
                dich,
                dau: chu(o, "dau").to_string(),
            })
        })
        .collect()
}

/// Runs one download: `{duong_dan_may, kich_thuoc, dau}`, with `khong_doi` when the file on this
/// computer is that version already, or `{qua_lon, kich_thuoc}` when it is over `toi_da`.
async fn tai_mot(gc: &GraphClient, n: &Nguon, v: &Viec, toi_da: u64) -> Result<Value, LoiTeams> {
    let (dai, dau) = match v.loai {
        LoaiViec::Anh => {
            let bytes = gc.tai_bytes_url(n, &v.nguon).await?;
            let file = ghi_anh(&v.dich, &bytes).map_err(LoiTeams::ThongThuong)?;
            return Ok(
                json!({ "duong_dan_may": file.to_string_lossy(), "kich_thuoc": bytes.len() }),
            );
        }
        LoaiViec::Don => {
            let t = TepDinhKem {
                duong_dan: v.nguon.clone(),
                ..TepDinhKem::default()
            };
            let (dai, luc) = gc.thong_tin_tep(n, &t).await?;
            (Some(dai), format!("{dai}|{luc}"))
        }
        LoaiViec::Chat => {
            let url = format!(
                "/shares/{}/driveItem?$select=name,size,eTag",
                ma_share(&v.nguon)
            );
            match gc.get_json(YeuCau::get(&url)).await {
                Ok(js) => {
                    let m: Value = serde_json::from_str(&js).unwrap_or_default();
                    let dai = m["size"].as_u64();
                    let etag = m["eTag"].as_str().unwrap_or("");
                    let dau = match dai {
                        Some(d) if !etag.is_empty() => format!("{d}|{etag}"),
                        _ => String::new(),
                    };
                    (dai, dau)
                }
                Err(e @ (LoiTeams::QuaTai(_) | LoiTeams::CanDangNhapLai(_))) => return Err(e),
                // The source's own SharePoint may still give the file, below.
                Err(_) => (None, String::new()),
            }
        }
    };
    if !dau.is_empty() && dau == v.dau && v.dich.is_file() {
        return Ok(
            json!({ "duong_dan_may": v.dich.to_string_lossy(), "kich_thuoc": dai, "dau": dau, "khong_doi": true }),
        );
    }
    let qua = |dai: Option<u64>| Ok(json!({ "qua_lon": true, "kich_thuoc": dai, "dau": dau }));
    if dai.is_some_and(|d| d > toi_da) {
        return qua(dai);
    }
    let da_tai = match v.loai {
        LoaiViec::Don => gc.tai_tep_ve(n, &v.nguon, &v.dich, toi_da, dai).await?,
        _ => {
            let muc = format!("/shares/{}/driveItem/content", ma_share(&v.nguon));
            match gc.tai_ve(YeuCau::get(&muc), &v.dich, toi_da, None).await {
                Ok(d) => d,
                Err(e @ (LoiTeams::QuaTai(_) | LoiTeams::CanDangNhapLai(_))) => return Err(e),
                Err(e) => {
                    // The first answer is the reason when the site does not give it either.
                    let b = gc.tai_bytes_url(n, &v.nguon).await.map_err(|_| e)?;
                    if b.len() as u64 > toi_da {
                        None
                    } else {
                        teams_graph::nho_tam::ghi_nguyen(&v.dich, &b).map_err(|e| {
                            LoiTeams::ThongThuong(format!(
                                "Không ghi được `{}`: {e}",
                                v.dich.display()
                            ))
                        })?;
                        Some(b.len() as u64)
                    }
                }
            }
        }
    };
    match da_tai {
        None => qua(dai),
        Some(d) => {
            Ok(json!({ "duong_dan_may": v.dich.to_string_lossy(), "kich_thuoc": d, "dau": dau }))
        }
    }
}

/// Downloads to the paths the app names, 4 at a time. One that fails says why and stops no other;
/// `cho` is how many seconds Microsoft asked to wait, if it did.
async fn tai(gc: &GraphClient, n: &Nguon, viec: &[Viec], toi_da: u64) -> Kq<Value> {
    let lam = viec.iter().map(|v| tai_mot(gc, n, v, toi_da)).collect();
    let mut cho = 0;
    let mut ket_qua = Vec::new();
    for (v, kq) in viec.iter().zip(chay_song_song(lam, 4).await) {
        let mut r = match kq {
            Ok(r) => r,
            Err(e @ LoiTeams::CanDangNhapLai(_)) => return Err(e.msg()),
            Err(e) => {
                if let LoiTeams::QuaTai(giay) = e {
                    cho = cho.max(giay);
                }
                json!({ "loi": e.msg() })
            }
        };
        r["dich"] = json!(v.dich.to_string_lossy());
        ket_qua.push(r);
    }
    Ok(json!({ "lenh": "tai", "ket_qua": ket_qua, "cho": (cho > 0).then_some(cho) }))
}

/// What changed since the last look: the orders of the list since the mark `delta`, and the threads
/// of each channel of `kenh` since its time. Without `delta` (or when it ran out) the whole list is
/// read and the answer holds the orders in a state of `trang_thai` and those of `can`.
async fn doi(gc: &GraphClient, n: &Nguon, o: &Map<String, Value>) -> Kq<Value> {
    let link = Some(chu(o, "delta")).filter(|s| !s.is_empty());
    if link.is_some_and(|l| !gc.la_url_graph(l)) {
        return Err("`delta` không phải địa chỉ của Microsoft Graph".into());
    }
    let (trang_thai, can) = (ds_chu(o, "trang_thai"), ds_chu(o, "can"));
    let cot_tt = n.cot(Vai::TrangThai)?;
    let doc_don = async {
        match gc.hoi_delta_truong(n, link).await {
            Err(LoiTeams::DeltaHetHan) if link.is_some() => {
                gc.hoi_delta_truong(n, None).await.map(|r| (r, true))
            }
            r => r.map(|r| (r, link.is_none())),
        }
    };
    let khong = Map::new();
    let kenh = o.get("kenh").and_then(Value::as_object).unwrap_or(&khong);
    let doc_kenh = kenh.iter().map(|(id, moc)| async move {
        let noi = gc.noi_cua_kenh(n, id).await?;
        crate::chuyen_tin::chuoi_moi_cua_kenh(gc, &noi.nhom_id, id, id, moc.as_i64(), 20).await
    });
    // What opening an order needs is renewed here before it runs out; a failure only costs time.
    let (don, tung_kenh, _, _) = tokio::join!(
        doc_don,
        chay_song_song(doc_kenh.collect(), 4),
        gc.cot_tho(n, GIAY_LAM_MOI),
        gc.thanh_vien_kenh_trong(n, GIAY_LAM_MOI)
    );
    let ((trang, delta), day_du) = don.map_err(|e| e.msg())?;

    // One item can come twice in a round: the last one is the newest.
    let mut muc: Vec<(String, Value)> = Vec::new();
    let mut xoa: Vec<String> = Vec::new();
    for t in &trang {
        let mut v: Value = serde_json::from_str(t).unwrap_or_default();
        let Value::Array(ds) = v["value"].take() else {
            return Err("Danh sách trả lời không đọc được".into());
        };
        for it in ds {
            let Some(id) = it["id"].as_str().map(String::from) else {
                continue;
            };
            muc.retain(|(x, _)| day_du || *x != id);
            if it.get("deleted").is_some() || it.get("@removed").is_some() {
                xoa.push(id);
            } else {
                xoa.retain(|x| *x != id);
                muc.push((id, it));
            }
        }
    }
    let mut ra = Vec::new();
    for (id, it) in &muc {
        let Some(f) = it["fields"].as_object() else {
            continue;
        };
        let tt: Vec<&str> = match f.get(cot_tt) {
            // A column that takes several choices comes as `;#A;#B;#`.
            Some(Value::String(s)) => s.split(";#").filter(|x| !x.is_empty()).collect(),
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        if day_du && !can.contains(id) && !tt.iter().any(|t| trang_thai.iter().any(|x| x == t)) {
            continue;
        }
        let chuoi: Vec<Value> = chuoi_trong_muc(f)
            .iter()
            .map(|(_, h)| json!({ "id": h.conv_id, "kenh": h.channel_id }))
            .collect();
        ra.push(json!({ "id": id, "ma": f.get("Title"), "trang_thai": tt, "etag": it["eTag"], "chuoi": chuoi }));
    }
    if day_du {
        let co: std::collections::HashSet<&String> = muc.iter().map(|(id, _)| id).collect();
        xoa = can.iter().filter(|id| !co.contains(id)).cloned().collect();
    }

    let (mut chuoi_moi, mut moc_kenh, mut loi_kenh) = (Vec::new(), Map::new(), Map::new());
    let mut cho = 0;
    for ((id, moc), kq) in kenh.iter().zip(tung_kenh) {
        match kq {
            Ok((ds, moi)) => {
                chuoi_moi.extend(ds.iter().map(|th| json!({ "id": th["id"], "kenh": id })));
                moc_kenh.insert(id.clone(), json!(moi));
            }
            // The mark stays, so the next look asks from the same time.
            Err(e) => {
                if let LoiTeams::QuaTai(giay) = e {
                    cho = cho.max(giay);
                }
                moc_kenh.insert(id.clone(), moc.clone());
                loi_kenh.insert(id.clone(), json!(e.msg()));
            }
        }
    }
    Ok(json!({
        "lenh": "doi",
        "day_du": day_du,
        "delta": delta,
        "don": ra,
        "xoa": xoa,
        "chuoi_moi": chuoi_moi,
        "kenh": moc_kenh,
        "loi_kenh": loi_kenh,
        "cho": (cho > 0).then_some(cho),
    }))
}

pub fn chay(args: &[&str]) -> Kq<Value> {
    let (lenh, con) = args
        .split_first()
        .ok_or("usage: teams-plugin tab cua-so-don <lenh> [nguon [tai_khoan]]")?;
    const LENH: [&str; 14] = [
        "doc",
        "luu",
        "tep-ds",
        "tep-them",
        "tep-xoa",
        "tep-mo",
        "chat-doc",
        "chat-gui",
        "chat-cam-xuc",
        "chat-thanh-vien",
        "chat-tep-mo",
        "dang-dung",
        "doi",
        "tai",
    ];
    if !LENH.contains(lenh) {
        return Err(format!(
            "Lệnh `{lenh}` không có. Lệnh hiện có: {}",
            LENH.join(", ")
        ));
    }
    let stdin = doc_stdin()?;
    let o = stdin.as_object().cloned().unwrap_or_default();
    // Everything that needs no network is checked first, so a wrong request sends nothing.
    let don = if matches!(
        *lenh,
        "chat-thanh-vien" | "chat-tep-mo" | "dang-dung" | "doi" | "tai"
    ) {
        String::new()
    } else {
        can(&o, "don")?
    };
    let tep = if matches!(*lenh, "tep-them" | "chat-gui") {
        let ds = xem_tep(&ds_chu(&o, "tep"))?;
        match *lenh {
            "tep-them" if ds.is_empty() => {
                return Err("Thiếu tham số `tep`: đường dẫn các tệp".into());
            }
            "chat-gui" => {
                if ds.len() > TOI_DA_TEP_TIN {
                    return Err(format!("Mỗi tin gửi tối đa {TOI_DA_TEP_TIN} tệp."));
                }
                if let Some(t) = ds.iter().find(|t| t.2 > TOI_DA_BYTE) {
                    return Err(qua_lon(&t.1));
                }
            }
            _ => {}
        }
        ds
    } else {
        Vec::new()
    };
    let ten_tep = if matches!(*lenh, "tep-xoa") {
        can(&o, "ten")?
    } else {
        String::new()
    };

    let viec = if *lenh == "tai" {
        doc_viec(&o)?
    } else {
        Vec::new()
    };

    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    let tk = chon_tai_khoan_tab(&so_tk, "", con.get(1).copied());
    if *lenh == "dang-dung" {
        // Nobody signed in is an answer too: the app then removes what it kept.
        let tk = tk.ok();
        let cac_id: Vec<&String> = so_tk.tai_khoan.iter().map(|t| &t.id).collect();
        let cac_nguon: Vec<&String> = so_nguon.nguon.iter().map(|n| &n.ten).collect();
        return Ok(json!({
            "lenh": "dang-dung",
            "tai_khoan": tk.map(|t| &t.nhan),
            "tai_khoan_id": tk.map(|t| &t.id),
            "cac_id": cac_id,
            "nguon": cac_nguon,
        }));
    }
    let nguon = chon_nguon_tab(&so_nguon, chu(&o, "nguon"), con.first().copied())?;
    let tk = tk?;
    let (mut gc, rt) = mo_client(tk)?;
    // Only what reads for the window remembers; a write always reads again (B2).
    if matches!(*lenh, "doc" | "chat-doc" | "chat-thanh-vien" | "doi") {
        gc.bat_nho(&thu_muc);
    }
    let mut ra = rt.block_on(async {
        match *lenh {
            "doc" => doc(&gc, nguon, &don).await,
            "luu" => luu(&gc, nguon, &don, &o).await,
            "tep-ds" => tep_ds(&gc, nguon, &don).await,
            "tep-them" => tep_them(&gc, nguon, &don, &tep).await,
            "tep-xoa" => tep_xoa(&gc, nguon, &don, &ten_tep).await,
            "tep-mo" => tep_mo(&gc, nguon, &don, chu(&o, "duong_dan"), &thu_muc).await,
            "chat-doc" => chat_doc(&gc, nguon, &don, &o, &thu_muc).await,
            "chat-gui" => chat_gui(&gc, nguon, &don, &o).await,
            "chat-cam-xuc" => chat_cam_xuc(&gc, nguon, &don, &o).await,
            "chat-tep-mo" => chat_tep_mo(&gc, nguon, &o, &thu_muc).await,
            "doi" => doi(&gc, nguon, &o).await,
            "tai" => {
                let toi_da = o.get("toi_da").and_then(Value::as_u64).unwrap_or(u64::MAX);
                tai(&gc, nguon, &viec, toi_da).await
            }
            _ => chat_thanh_vien(&gc, nguon, &o).await,
        }
    })?;
    // Whose view this is: the app keeps a copy of it and shows it to this account only.
    ra["tai_khoan_id"] = json!(tk.id);
    Ok(ra)
}
