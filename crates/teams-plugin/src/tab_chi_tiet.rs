//! Order detail screen (`tab chi-tiet`, P17, specs/plugin-teams.md GD2–GD6):
//! displays columns, editable role fields, local-cached thread images/cards/files,
//! compose reply, and attachment upload/download, all using the selected account.

use crate::form_don::{VaoForm, dung_form, mo_ta_du_phong};
use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use teams_graph::bieu_mau::{MoTaBieuMau, bieu_mau_cua_list, co_quyen_sua, quen_bieu_mau};
use teams_graph::cau_hinh::CauHinh;
use teams_graph::chat::ten_tep_khong_trung;
use teams_graph::ghi::ThanhVien;
use teams_graph::graph_client::GraphClient;
use teams_graph::models::{CotList, DonTeams, TepDinhKem, TinNhan};
use teams_graph::nguon::{Nguon, SoNguon, Vai};
use teams_graph::tai_khoan::{SoTaiKhoan, TaiKhoan, kho_token, thu_muc_du_lieu};

const MAX_ANH_BYTES: usize = 10 * 1024 * 1024;
const MAX_MAN_HINH_ANH: usize = 30 * 1024 * 1024;
const MAX_TIN_TRONG_CHUOI: usize = 500;
const DUOI_ANH: &[&str] = &["gif", "png", "jpg", "jpeg", "webp"];

fn duoi_anh_tu_bytes(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

fn co_ve_khong_phai_anh(bytes: &[u8]) -> bool {
    let head = bytes
        .iter()
        .copied()
        .skip_while(|b| b.is_ascii_whitespace())
        .take(16)
        .collect::<Vec<_>>();
    let s = String::from_utf8_lossy(&head).to_ascii_lowercase();
    s.starts_with("<!doctype") || s.starts_with("<html") || s.starts_with('{')
}

struct DuLieuChiTiet<'a> {
    so_tk: &'a SoTaiKhoan,
    nguon: &'a Nguon,
    tk: &'a TaiKhoan,
    don: &'a DonTeams,
    cots: &'a [CotList],
    tin: &'a [TinNhan],
    anh_cuc_bo: &'a [Vec<String>],
    chuoi_err: Option<&'a str>,
    tep: &'a Result<Vec<TepDinhKem>, String>,
    thanh_vien: &'a Result<Vec<ThanhVien>, String>,
    /// The format of the list as SharePoint shows an item; the error if it could not be read.
    mo_ta: &'a Result<MoTaBieuMau, String>,
    /// Whether the account may edit this item; the error if that could not be read.
    duoc_sua: &'a Result<bool, String>,
    /// The file `mo-tep` just opened: its name and where it is.
    da_mo: Option<&'a (String, PathBuf)>,
    don_id: String,
    thong_bao: Option<String>,
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())
}

pub(crate) fn thu_muc_tai(data_dir: &Path) -> PathBuf {
    if let Ok(s) = std::env::var("AHW_SETTING_THU_MUC_TAI") {
        let t = s.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    if let Some(up) = std::env::var_os("USERPROFILE").filter(|s| !s.is_empty()) {
        return PathBuf::from(up).join("Downloads");
    }
    data_dir.join("downloads")
}

fn ten_an_toan(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "item".into()
    } else {
        trimmed.to_string()
    }
}

fn duoi_anh_tu_url(url: &str) -> &'static str {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let ext = path.rsplit('.').next().unwrap_or("");
    DUOI_ANH
        .iter()
        .copied()
        .find(|&e| e == ext)
        .unwrap_or("png")
}

/// Where the pictures of an order's messages go when the app names no folder.
pub(crate) fn thu_muc_anh(data_dir: &Path, don_id: &str) -> PathBuf {
    data_dir.join("cache").join("anh").join(ten_an_toan(don_id))
}

/// The pictures of one message.
#[derive(Clone, Default)]
pub(crate) struct AnhTin {
    /// Paths of those on this computer.
    pub co: Vec<String>,
    /// `(url, path to save to)` of those not downloaded yet.
    pub thieu: Vec<(String, String)>,
}

/// Writes a picture to `dich`, with the extension its bytes call for. Bytes that are no picture
/// are refused.
pub(crate) fn ghi_anh(dich: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    if bytes.is_empty() || co_ve_khong_phai_anh(bytes) {
        return Err("Teams không trả về ảnh".into());
    }
    if bytes.len() > MAX_ANH_BYTES {
        return Err("Ảnh lớn hơn 10 MB".into());
    }
    let file = match duoi_anh_tu_bytes(bytes) {
        Some(ext) => dich.with_extension(ext),
        None => dich.to_path_buf(),
    };
    teams_graph::nho_tam::ghi_nguyen(&file, bytes)
        .map_err(|e| format!("Không ghi được `{}`: {e}", file.display()))?;
    Ok(file)
}

/// The pictures of the messages, kept in `thu_muc`. With `tai` the missing ones are downloaded;
/// else they are only named.
pub(crate) async fn tai_anh_cuc_bo(
    gc: &GraphClient,
    nguon: &Nguon,
    thu_muc: &Path,
    tin: &[TinNhan],
    tai: bool,
) -> Vec<AnhTin> {
    let mut tong_bytes = 0usize;
    let mut kq = vec![AnhTin::default(); tin.len()];
    let start = tin.len().saturating_sub(MAX_TIN_TRONG_CHUOI);

    for mi in (start..tin.len()).rev() {
        let t = &tin[mi];
        let msg_key = if t.id.is_empty() {
            mi.to_string()
        } else {
            ten_an_toan(&t.id)
        };
        let mut ds = AnhTin::default();
        for (ai, url) in t.anh.iter().enumerate() {
            if tong_bytes >= MAX_MAN_HINH_ANH {
                break;
            }
            let default_ext = duoi_anh_tu_url(url);
            let cached = DUOI_ANH
                .iter()
                .map(|ext| thu_muc.join(format!("{msg_key}_{ai}.{ext}")))
                .find(|p| p.is_file());
            if let Some(file) = cached
                && let Ok(meta) = std::fs::metadata(&file)
            {
                let len = meta.len() as usize;
                if len > 0 && len <= MAX_ANH_BYTES && tong_bytes + len <= MAX_MAN_HINH_ANH {
                    tong_bytes += len;
                    ds.co.push(file.to_string_lossy().into_owned());
                    continue;
                }
            }
            let dich = thu_muc.join(format!("{msg_key}_{ai}.{default_ext}"));
            if !tai {
                ds.thieu
                    .push((url.clone(), dich.to_string_lossy().into_owned()));
                continue;
            }
            let Ok(bytes) = gc.tai_bytes_url(nguon, url).await else {
                continue;
            };
            if tong_bytes + bytes.len() > MAX_MAN_HINH_ANH && bytes.len() <= MAX_ANH_BYTES {
                break;
            }
            if let Ok(file) = ghi_anh(&dich, &bytes) {
                tong_bytes += bytes.len();
                ds.co.push(file.to_string_lossy().into_owned());
            }
        }
        kq[mi] = ds;
    }
    kq
}

fn gia_tri_ban_dau(don: &DonTeams, vai: Vai) -> String {
    match vai {
        Vai::TrangThai => don.trang_thai.clone(),
        Vai::Han => don
            .han
            .map(|h| h.format("%Y-%m-%d").to_string())
            .unwrap_or_default(),
        Vai::NguoiLam => don.trien_khai.clone(),
        Vai::NguoiCheck => don.check.clone(),
        Vai::DoKho => don.do_kho.clone(),
        // The note is only searched (G15); the edit form does not list this role.
        Vai::ChuY => String::new(),
    }
}

fn tach_nhieu(s: &str) -> Vec<&str> {
    s.split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .collect()
}

fn giong_ban_dau(cu: &str, moi: &str, multi: bool) -> bool {
    if moi.trim() == cu.trim() {
        return true;
    }
    if multi {
        return tach_nhieu(cu) == tach_nhieu(moi);
    }
    false
}

fn lua_chon_nguoi(tv: &[ThanhVien], mac_dinh_nhan: &str) -> Vec<Value> {
    let mut ds = vec![json!({ "value": "", "label": mac_dinh_nhan })];
    for t in tv {
        ds.push(json!(t.ten));
    }
    ds
}

fn tao_o_sua(
    nguon: &Nguon,
    cots: &[CotList],
    don: &DonTeams,
    thanh_vien: &Result<Vec<ThanhVien>, String>,
) -> Vec<Value> {
    let mut inputs = Vec::new();

    for vai in [
        Vai::TrangThai,
        Vai::Han,
        Vai::NguoiLam,
        Vai::NguoiCheck,
        Vai::DoKho,
    ] {
        let Ok(cot_ten) = nguon.cot(vai) else {
            continue;
        };
        let ten_o = vai.ten();
        let nhan_vai = vai.to_string();
        let cot = cots.iter().find(|c| c.ten == cot_ten);
        let mac_dinh = gia_tri_ban_dau(don, vai);

        let mut o = match vai {
            Vai::Han => json!({
                "name": ten_o,
                "label": nhan_vai,
                "kind": "date",
                "default": mac_dinh,
            }),
            Vai::NguoiLam | Vai::NguoiCheck => match thanh_vien {
                Ok(tv) => {
                    let mut choices = lua_chon_nguoi(tv, "(Giữ nguyên)");
                    let da_chon = if tv.iter().any(|t| t.ten == mac_dinh) {
                        mac_dinh.as_str()
                    } else {
                        if !mac_dinh.is_empty() && !mac_dinh.contains(',') {
                            choices.push(json!(mac_dinh));
                        }
                        ""
                    };
                    json!({
                        "name": ten_o,
                        "label": nhan_vai,
                        "kind": "choice",
                        "choices": choices,
                        "default": da_chon,
                    })
                }
                Err(_) => json!({
                    "name": ten_o,
                    "label": nhan_vai,
                    "kind": "text",
                    "default": mac_dinh,
                }),
            },
            _ => {
                if let Some(c) = cot.filter(|c| !c.lua_chon.is_empty() && !c.chon_nhieu) {
                    let mut choices: Vec<Value> = c.lua_chon.iter().map(|s| json!(s)).collect();
                    if !mac_dinh.is_empty() && !c.lua_chon.iter().any(|s| s == &mac_dinh) {
                        choices.push(json!(mac_dinh));
                    }
                    json!({
                        "name": ten_o,
                        "label": nhan_vai,
                        "kind": "choice",
                        "choices": choices,
                        "default": mac_dinh,
                    })
                } else {
                    json!({
                        "name": ten_o,
                        "label": nhan_vai,
                        "kind": "text",
                        "default": mac_dinh,
                    })
                }
            }
        };
        if let Some(obj) = o.as_object_mut()
            && let Some(c) = cot
            && !c.tieu_de.is_empty()
        {
            obj.insert("label".into(), json!(c.tieu_de));
        }
        inputs.push(o);
    }
    inputs
}

fn dung_thread_json(tin: &[TinNhan], anh_cuc_bo: &[Vec<String>]) -> (Vec<Value>, Option<String>) {
    let tong = tin.len();
    let (hien, ghi_chu) = if tong > MAX_TIN_TRONG_CHUOI {
        let start = tong - MAX_TIN_TRONG_CHUOI;
        (
            &tin[start..],
            Some(format!(
                "Chuỗi có {tong} tin, đang hiện {MAX_TIN_TRONG_CHUOI} tin mới nhất."
            )),
        )
    } else {
        (tin, None)
    };
    let anh_offset = tong.saturating_sub(MAX_TIN_TRONG_CHUOI);

    let msgs: Vec<Value> = hien
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let mut parts = Vec::new();
            for the in &t.the {
                if !the.trim().is_empty() {
                    parts.push(format!("[Thẻ] {the}"));
                }
            }
            if !t.chu.trim().is_empty() {
                parts.push(t.chu.clone());
            }
            let text = parts.join("\n");
            let time = t
                .luc
                .map(|l| l.format("%Y-%m-%d %H:%M").to_string())
                .unwrap_or_default();
            let imgs = anh_cuc_bo.get(anh_offset + i).cloned().unwrap_or_default();
            let files: Vec<Value> = t.tep.iter().map(|f| json!({ "name": f.ten })).collect();
            let mut o = json!({
                "author": t.nguoi,
                "time": time,
                "text": text,
            });
            if !imgs.is_empty() {
                o["images"] = json!(imgs);
            }
            if !files.is_empty() {
                o["files"] = json!(files);
            }
            o
        })
        .collect();
    (msgs, ghi_chu)
}

async fn tim_tep(
    gc: &GraphClient,
    nguon: &Nguon,
    don_id: &str,
    duong_dan: &str,
) -> Result<TepDinhKem, String> {
    gc.tep_cua_don(nguon, don_id)
        .await
        .map_err(|e| e.msg())?
        .into_iter()
        .find(|t| t.duong_dan == duong_dan)
        .ok_or_else(|| format!("Không tìm thấy tệp `{duong_dan}` trên đơn."))
}

fn ten_tep_cua(tep: &TepDinhKem) -> Result<&str, String> {
    Path::new(&tep.ten)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("Tên tệp không hợp lệ: {}", tep.ten))
}

/// Downloads an attachment into the download folder: its name, where it is, and whether it was
/// downloaded now. With `dung_lai`, a file of that name and size that is already there stays.
async fn tai_ve(
    gc: &GraphClient,
    nguon: &Nguon,
    tep: &TepDinhKem,
    data_dir: &Path,
    dung_lai: bool,
) -> Result<(String, PathBuf, bool), String> {
    let dich_dir = thu_muc_tai(data_dir);
    if dung_lai {
        let co = dich_dir.join(ten_tep_cua(tep)?);
        if let Ok(m) = std::fs::metadata(&co)
            && m.is_file()
            && let Ok((dai, _)) = gc.thong_tin_tep(nguon, tep).await
            && dai == m.len()
        {
            return Ok((ten_tep_cua(tep)?.to_string(), co, false));
        }
    }
    let bytes = gc.tai_tep(nguon, tep).await.map_err(|e| e.msg())?;
    std::fs::create_dir_all(&dich_dir)
        .map_err(|e| format!("Không tạo được thư mục tải `{}`: {e}", dich_dir.display()))?;
    let ten_tep = ten_tep_cua(tep)?;
    let da_co: Vec<String> = std::fs::read_dir(&dich_dir)
        .map_err(|e| format!("Không đọc được thư mục tải `{}`: {e}", dich_dir.display()))?
        .filter_map(|e| e.ok()?.file_name().to_str().map(String::from))
        .collect();
    let ten_luu = ten_tep_khong_trung(ten_tep, &da_co);
    let dich = dich_dir.join(&ten_luu);
    std::fs::write(&dich, &bytes)
        .map_err(|e| format!("Không ghi được `{}`: {e}", dich.display()))?;
    Ok((ten_luu, dich, true))
}

/// `mo-tep`: the attachment is in the download folder, downloaded only if it is not there yet.
pub(crate) async fn mo_tep(
    gc: &GraphClient,
    nguon: &Nguon,
    don_id: &str,
    file: &str,
    data_dir: &Path,
) -> Result<(String, String, PathBuf), String> {
    if file.is_empty() {
        return Err("Thiếu tệp cần mở (`file`).".into());
    }
    let tep = tim_tep(gc, nguon, don_id, file).await?;
    let (ten, dich, moi) = tai_ve(gc, nguon, &tep, data_dir, true).await?;
    let tb = if moi {
        format!("Đã tải `{ten}` vào `{}`.", dich.display())
    } else {
        format!("Tệp `{ten}` đã có ở `{}`, không tải lại.", dich.display())
    };
    Ok((tb, ten, dich))
}

async fn thuc_hien_hanh_dong(
    rt_gc: &GraphClient,
    nguon: &Nguon,
    don_id: &str,
    hanh_dong: Option<&str>,
    inputs: &Map<String, Value>,
    data_dir: &Path,
) -> Result<Option<String>, String> {
    match hanh_dong {
        None => Ok(None),
        Some("doi-tk") => Ok(Some(format!(
            "Đang dùng tài khoản `{}`.",
            rt_gc.tai_khoan().nhan
        ))),
        Some("sua") => {
            let (cots, don) = rt_gc
                .tai_mot_don(nguon, don_id)
                .await
                .map_err(|e| e.msg())?;
            let mut sua = Map::new();
            for vai in [
                Vai::TrangThai,
                Vai::Han,
                Vai::NguoiLam,
                Vai::NguoiCheck,
                Vai::DoKho,
            ] {
                let val = o_chu(inputs, vai.ten());
                if val.is_empty() {
                    continue;
                }
                let cot = nguon
                    .cot(vai)
                    .ok()
                    .and_then(|t| cots.iter().find(|c| c.ten == t));
                let is_num = cot.is_some_and(|c| c.loai == "number");
                let is_multi = cot.is_some_and(|c| c.chon_nhieu);
                let mac_dinh = gia_tri_ban_dau(&don, vai);
                if giong_ban_dau(&mac_dinh, val, is_multi) {
                    continue;
                }
                let json_val = if is_num {
                    val.parse::<f64>()
                        .map(Value::from)
                        .unwrap_or_else(|_| json!(val))
                } else if is_multi {
                    let ds: Vec<Value> = val
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| json!(s))
                        .collect();
                    Value::Array(ds)
                } else {
                    json!(val)
                };
                sua.insert(vai.ten().into(), json_val);
            }
            if sua.is_empty() {
                return Err("Không có giá trị mới nào để sửa.".into());
            }
            let mut ts = Map::new();
            ts.insert("sua".into(), Value::Object(sua));
            crate::ghi::sua_don(rt_gc, nguon, don_id, &ts)
                .await
                .map_err(|e| e.msg())?;
            Ok(Some(format!(
                "Đã sửa đơn bởi tài khoản `{}`.",
                rt_gc.tai_khoan().nhan
            )))
        }
        Some("gui-tin") => {
            let noi_dung = o_chu(inputs, "noi_dung");
            if noi_dung.is_empty() {
                return Err("Thiếu nội dung tin nhắn.".into());
            }
            let mut ts = Map::new();
            ts.insert("noi_dung".into(), json!(noi_dung));
            let tag = o_chu(inputs, "tag");
            if !tag.is_empty() {
                ts.insert("tag".into(), json!(tag));
            }
            let tep = o_chu(inputs, "tep");
            if !tep.is_empty() {
                ts.insert("tep".into(), json!(tep));
            }
            crate::ghi::gui_tin(rt_gc, nguon, don_id, &ts)
                .await
                .map_err(|e| e.msg())?;
            Ok(Some(format!(
                "Đã gửi tin bằng tài khoản `{}`.",
                rt_gc.tai_khoan().nhan
            )))
        }
        Some("tai-tep") => {
            let chon = o_chu(inputs, "tep");
            if chon.is_empty() {
                return Err("Hãy chọn tệp cần tải.".into());
            }
            let tep = tim_tep(rt_gc, nguon, don_id, chon).await?;
            let (ten_luu, dich, _) = tai_ve(rt_gc, nguon, &tep, data_dir, false).await?;
            Ok(Some(format!(
                "Đã tải `{ten_luu}` vào `{}`.",
                dich.display()
            )))
        }
        Some("luu") => {
            let mut ts = Map::new();
            ts.insert("cot".into(), Value::Object(inputs.clone()));
            crate::ghi::luu_cot(rt_gc, nguon, don_id, &ts)
                .await
                .map_err(|e| e.msg())?;
            Ok(Some(format!(
                "Đã lưu đơn bởi tài khoản `{}`.",
                rt_gc.tai_khoan().nhan
            )))
        }
        Some("lam-moi") => {
            // The refresh button always reads the format of the list again (G13 N4).
            quen_bieu_mau(&nguon.list_id);
            Ok(None)
        }
        Some("dinh-tep") => {
            let path = o_chu(inputs, "tep");
            if path.is_empty() {
                return Err("Hãy chọn tệp cần đính.".into());
            }
            let mut ts = Map::new();
            ts.insert("tep".into(), json!(path));
            let res = crate::ghi::dinh_tep(rt_gc, nguon, don_id, &ts)
                .await
                .map_err(|e| e.msg())?;
            Ok(Some(format!("Đã đính tệp lên đơn: {}.", res["tep"])))
        }
        Some(khac) => Err(format!("Lệnh tab chi-tiet không hợp lệ: `{khac}`")),
    }
}

fn dung_man_hinh(dl: &DuLieuChiTiet<'_>) -> Value {
    let ds_tk: Vec<String> = dl.so_tk.tai_khoan.iter().map(|t| t.nhan.clone()).collect();
    let nguon_ten = dl.nguon.ten.as_str();
    let tk_nhan = dl.tk.nhan.as_str();
    let don_id = dl.don_id.as_str();

    let mut dau_chu = format!(
        "Đơn `{}` (#{}) · Nguồn: `{nguon_ten}` · Tài khoản: `{tk_nhan}`",
        dl.don.title, dl.don.id
    );
    if let Some(tb) = &dl.thong_bao {
        dau_chu.push('\n');
        dau_chu.push_str(tb);
    }
    if let Err(err_tv) = dl.thanh_vien {
        dau_chu.push_str(&format!("\nLỗi đọc thành viên kênh: {err_tv}"));
    }
    if let Err(err_tep) = dl.tep {
        dau_chu.push_str(&format!("\nLỗi đọc tệp đính kèm: {err_tep}"));
    }
    match dl.duoc_sua {
        Ok(false) => dau_chu.push_str(&format!(
            "\nChỉ xem: tài khoản `{tk_nhan}` không có quyền sửa đơn này."
        )),
        Err(e) => dau_chu.push_str(&format!(
            "\nChỉ xem: Không đọc được quyền sửa của đơn ({e})."
        )),
        Ok(true) => {}
    }
    let du_phong;
    let mo_ta = match dl.mo_ta {
        Ok(m) => m,
        Err(e) => {
            dau_chu.push_str(&format!(
                "\nKhông đọc được định dạng biểu mẫu của danh sách ({e}); các cột hiện theo thứ tự mặc định."
            ));
            du_phong = mo_ta_du_phong(dl.cots);
            &du_phong
        }
    };
    let form = dung_form(&VaoForm {
        nguon: dl.nguon,
        tai_khoan: tk_nhan,
        don: dl.don,
        cots: dl.cots,
        mo_ta,
        tep: dl.tep.as_deref().ok(),
        thanh_vien: dl.thanh_vien,
        duoc_sua: *dl.duoc_sua.as_ref().unwrap_or(&false),
    });

    let o_sua = tao_o_sua(dl.nguon, dl.cots, dl.don, dl.thanh_vien);
    let (thread_msgs, cat_chu) = dung_thread_json(dl.tin, dl.anh_cuc_bo);

    let mut thread_title = "Chuỗi tin nhắn".to_string();
    if let Some(note) = dl.chuoi_err.or(cat_chu.as_deref()) {
        thread_title = format!("Chuỗi tin nhắn ({note})");
    }

    let tag_input = match dl.thanh_vien {
        Ok(tv) => json!({
            "name": "tag",
            "label": "Tag người",
            "kind": "choice",
            "choices": lua_chon_nguoi(tv, "(Không tag)"),
            "default": ""
        }),
        Err(e) => json!({
            "name": "tag",
            "label": format!("Tag (lỗi đọc thành viên: {e})"),
            "kind": "text",
            "default": ""
        }),
    };

    let mut file_actions = vec![json!({
        "label": "Đính tệp",
        "command": ["teams-plugin.exe", "tab", "chi-tiet", nguon_ten, tk_nhan, "dinh-tep", don_id],
        "timeout_s": 120,
        "inputs": [
            { "name": "tep", "label": "Tệp cần đính", "kind": "file", "required": true }
        ]
    })];
    let tep_ds: &[TepDinhKem] = dl.tep.as_deref().unwrap_or(&[]);
    if !tep_ds.is_empty() {
        let mut dem: HashMap<&str, usize> = HashMap::new();
        for t in tep_ds {
            *dem.entry(t.ten.as_str()).or_insert(0) += 1;
        }
        let choices: Vec<Value> = tep_ds
            .iter()
            .map(|t| {
                let label = if dem.get(t.ten.as_str()).copied().unwrap_or(0) > 1 {
                    format!("{} ({})", t.ten, t.duong_dan)
                } else {
                    t.ten.clone()
                };
                json!({ "value": t.duong_dan, "label": label })
            })
            .collect();
        file_actions.insert(
            0,
            json!({
                "label": "Tải tệp",
                "command": ["teams-plugin.exe", "tab", "chi-tiet", nguon_ten, tk_nhan, "tai-tep", don_id],
                "timeout_s": 120,
                "inputs": [
                    { "name": "tep", "label": "Chọn tệp", "kind": "choice", "choices": choices, "default": tep_ds[0].duong_dan }
                ]
            }),
        );
    }
    let file_rows: Vec<Value> = tep_ds.iter().map(|t| json!([t.ten, t.duong_dan])).collect();

    // The account, refresh and edit buttons sit at the end of the screen; "Sửa đơn" stays as the
    // fallback way to edit (G13 item 24, option a).
    let mut actions = vec![
        json!({
            "label": "Đổi tài khoản",
            "command": ["teams-plugin.exe", "tab", "chi-tiet", nguon_ten, tk_nhan, "doi-tk", don_id],
            "timeout_s": 60,
            "inputs": [
                { "name": "tai_khoan", "label": "Tài khoản", "kind": "choice", "choices": ds_tk, "default": tk_nhan }
            ]
        }),
        json!({
            "label": "Làm mới",
            "command": ["teams-plugin.exe", "tab", "chi-tiet", nguon_ten, tk_nhan, "lam-moi", don_id],
            "timeout_s": 60
        }),
    ];
    if !o_sua.is_empty() {
        actions.push(json!({
            "label": "Sửa đơn",
            "command": ["teams-plugin.exe", "tab", "chi-tiet", nguon_ten, tk_nhan, "sua", don_id],
            "timeout_s": 60,
            "inputs": o_sua
        }));
    }
    actions.push(json!({
        "label": "Quay lại danh sách đơn",
        "command": ["teams-plugin.exe", "tab", "don", nguon_ten, tk_nhan],
        "timeout_s": 60
    }));

    let mut sections = vec![
        form,
        json!({ "title": "Tài khoản và thông báo", "view": "text", "text": dau_chu }),
    ];
    // A path the app opens in the Files pane (G8 item 40).
    if let Some((ten, dich)) = dl.da_mo.filter(|(_, d)| d.is_absolute()) {
        sections.push(json!({
            "title": "Tệp vừa mở",
            "view": "thread",
            "messages": [{ "text": ten, "files": [{ "name": ten, "path": dich }] }]
        }));
    }
    sections.push(json!({
        "title": "Tệp đính kèm",
        "view": "table",
        "columns": ["Tên tệp", "Đường dẫn trên site"],
        "rows": file_rows,
        "actions": file_actions
    }));
    sections.push(json!({
        "title": thread_title,
        "view": "thread",
        "messages": thread_msgs,
        "actions": [
            {
                "label": "Gửi tin",
                "command": ["teams-plugin.exe", "tab", "chi-tiet", nguon_ten, tk_nhan, "gui-tin", don_id],
                "timeout_s": 120,
                "inputs": [
                    { "name": "noi_dung", "label": "Nội dung", "kind": "multiline", "required": true },
                    tag_input,
                    { "name": "tep", "label": "Tệp kèm", "kind": "file" }
                ]
            }
        ]
    }));
    json!({ "view": "sections", "sections": sections, "actions": actions })
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let row_id = stdin
        .get("row")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (arg_nguon, arg_tk, hanh_dong, don_id): (&str, &str, Option<&str>, &str) = match args {
        [n, tk] => (*n, *tk, None, row_id.ok_or("Thiếu mã dòng đơn (`row`).")?),
        [n, tk, id] => (*n, *tk, None, *id),
        [n, tk, act, id] => (*n, *tk, Some(*act), *id),
        _ => {
            return Err(
                "usage: teams-plugin tab chi-tiet <nguon> <tai_khoan> [hanh_dong] [don_id]".into(),
            );
        }
    };

    let data_dir = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&data_dir)?;
    let so_tk = SoTaiKhoan::doc(&data_dir)?;
    let nguon = chon_nguon_tab(&so_nguon, "", Some(arg_nguon))?;
    let tk_input = if hanh_dong == Some("doi-tk") {
        o_chu(&inputs, "tai_khoan")
    } else {
        ""
    };
    let tk = chon_tai_khoan_tab(&so_tk, tk_input, Some(arg_tk))?;

    let gc = GraphClient::new(CauHinh::tu_moi_truong()?, kho_token(), tk.clone())
        .map_err(|e| e.msg())?;
    let rt = runtime()?;

    let mut da_mo = None;
    let thong_bao = if hanh_dong == Some("mo-tep") {
        let file = stdin.get("file").and_then(Value::as_str).unwrap_or("");
        let (tb, ten, dich) = rt.block_on(mo_tep(&gc, nguon, don_id, file, &data_dir))?;
        da_mo = Some((ten, dich));
        Some(tb)
    } else {
        rt.block_on(thuc_hien_hanh_dong(
            &gc, nguon, don_id, hanh_dong, &inputs, &data_dir,
        ))?
    };

    let (cots, don) = rt
        .block_on(gc.tai_mot_don(nguon, don_id))
        .map_err(|e| e.msg())?;
    let tep = rt
        .block_on(gc.tep_cua_don(nguon, don_id))
        .map_err(|e| e.msg());
    let thanh_vien = rt.block_on(gc.thanh_vien_kenh(nguon)).map_err(|e| e.msg());
    let mo_ta = rt
        .block_on(bieu_mau_cua_list(&gc, nguon))
        .map_err(|e| e.msg());
    let duoc_sua = rt
        .block_on(co_quyen_sua(&gc, nguon, don_id))
        .map_err(|e| e.msg());
    let (tin, anh_cuc_bo, chuoi_err) = match rt.block_on(gc.tai_chuoi(nguon, &don)) {
        Ok(ds) => {
            let noi = thu_muc_anh(&data_dir, don_id);
            let anh = rt.block_on(tai_anh_cuc_bo(&gc, nguon, &noi, &ds, true));
            (ds, anh.into_iter().map(|a| a.co).collect(), None)
        }
        Err(e) => (Vec::new(), Vec::new(), Some(e.msg())),
    };

    Ok(dung_man_hinh(&DuLieuChiTiet {
        so_tk: &so_tk,
        nguon,
        tk,
        don: &don,
        cots: &cots,
        tin: &tin,
        anh_cuc_bo: &anh_cuc_bo,
        chuoi_err: chuoi_err.as_deref(),
        tep: &tep,
        thanh_vien: &thanh_vien,
        mo_ta: &mo_ta,
        duoc_sua: &duoc_sua,
        da_mo: da_mo.as_ref(),
        don_id: don_id.to_string(),
        thong_bao,
    }))
}
