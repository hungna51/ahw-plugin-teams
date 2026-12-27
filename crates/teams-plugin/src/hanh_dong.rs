//! Actions, each usable as an AHW block and as an AHW tool with the same arguments and answer.
//!
//! Block: stdin `{"job", "inputs": {"in": args}, "config": {"nguon", "tai_khoan"}}`, stdout `{"outputs": {"out": answer}}`, error on stderr.
//! Tool called by AHW: stdin `{"job", "inputs": args}`, stdout `{"outputs": {"result"}}` or
//! `{"outputs": {"error"}}`, always with exit code 0 so that AHW reads the error.
//! Tool run by hand (a skill): stdin `args`, stdout `{"result": answer}` or `{"error": text}`.
//! A block reads its `config` from stdin first, then overlays the `in` port (`in` wins).

use crate::tab_bang_don::trang_thai_xong;
use serde_json::{Map, Value, json};
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;
use teams_graph::cau_hinh::CauHinh;
use teams_graph::chat::moc_ms;
use teams_graph::graph_client::GraphClient;
use teams_graph::loc::BoLoc;
use teams_graph::models::{DonTeams, TinNhan};
use teams_graph::nguon::{Nguon, SoNguon};
use teams_graph::parse_graph::bo_dau;
use teams_graph::tai_khoan::{SoTaiKhoan, TaiKhoan, kho_token, thu_muc_du_lieu};

#[derive(Clone, Copy, PartialEq)]
pub enum Che {
    Khoi,
    CongCu,
}

/// Orders returned by `liet-ke-don` when the caller sets no limit (spec: 100).
const TOI_DA: usize = 100;

pub fn chay(che: Che, ten: &str) -> ExitCode {
    let (kq, tu_ahw) = match doc_tham_so(che) {
        Ok((ts, tu_ahw)) => (thuc_hien(che, ten, &ts), tu_ahw),
        Err(loi) => (Err(loi), false),
    };
    match (kq, che) {
        (Ok(mut ra), Che::Khoi) => {
            // `tai-tep` also fills the block's file port with the folder it wrote.
            let mut outputs = Map::new();
            if let Some(thu_muc) = ra.as_object_mut().and_then(|o| o.remove("_cong_tep")) {
                outputs.insert("tep".into(), thu_muc);
            }
            outputs.insert("out".into(), ra);
            println!("{}", json!({ "outputs": outputs }));
            ExitCode::SUCCESS
        }
        (Ok(mut ra), Che::CongCu) => {
            if let Some(o) = ra.as_object_mut() {
                o.remove("_cong_tep");
            }
            let ra = json!({ "result": ra });
            println!("{}", if tu_ahw { json!({ "outputs": ra }) } else { ra });
            ExitCode::SUCCESS
        }
        (Err(loi), Che::Khoi) => {
            if let Some((khoa, ly_do)) = loi.strip_prefix(DO).and_then(|l| l.split_once('\n')) {
                println!("{}", json!({ "wait": khoa, "reason": ly_do }));
                return ExitCode::from(MA_DO);
            }
            eprintln!("{loi}");
            ExitCode::from(1)
        }
        (Err(loi), Che::CongCu) if tu_ahw => {
            println!("{}", json!({ "outputs": { "error": loi } }));
            ExitCode::SUCCESS
        }
        (Err(loi), Che::CongCu) => {
            println!("{}", json!({ "error": loi }));
            ExitCode::from(1)
        }
    }
}

/// The arguments, and whether AHW called the tool.
fn doc_tham_so(che: Che) -> Result<(Map<String, Value>, bool), String> {
    let mut vao = String::new();
    std::io::stdin()
        .read_to_string(&mut vao)
        .map_err(|e| e.to_string())?;
    let vao: Value = if vao.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&vao).map_err(|e| format!("stdin không phải JSON: {e}"))?
    };
    let doi_tuong = |v: &Value, ten: &str| match v {
        Value::Object(o) => Ok(o.clone()),
        Value::Null => Ok(Map::new()),
        _ => Err(format!("{ten} phải là một đối tượng JSON")),
    };
    if che == Che::CongCu {
        let tu_ahw = vao.get("job").is_some() && vao.get("inputs").is_some();
        let ts = if tu_ahw { &vao["inputs"] } else { &vao };
        return Ok((doi_tuong(ts, "Tham số công cụ")?, tu_ahw));
    }
    let mut ts = doi_tuong(&vao["config"], "Cấu hình khối (`config`)")?;
    ts.extend(doi_tuong(&vao["inputs"]["in"], "Cổng `in`")?);
    Ok((ts, false))
}

pub(crate) fn chu<'a>(ts: &'a Map<String, Value>, ten: &str) -> Option<&'a str> {
    ts.get(ten)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
}

/// A required text argument; an order id may also come as a number.
fn can(ts: &Map<String, Value>, ten: &str) -> Result<String, String> {
    match ts.get(ten) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.clone()),
        Some(Value::Number(n)) => Ok(n.to_string()),
        _ => Err(format!("Thiếu tham số `{ten}`")),
    }
}

fn chon_nguon<'a>(so: &'a SoNguon, ts: &Map<String, Value>) -> Result<&'a Nguon, String> {
    match (chu(ts, "nguon"), so.nguon.as_slice()) {
        (Some(ten), _) => so.tim(ten),
        (None, [mot]) => Ok(mot),
        (None, []) => {
            Err("Chưa khai nguồn nào. Thêm trong tab Thiết lập (Cài đặt › Plugin › Teams).".into())
        }
        (None, _) => Err("Thiếu tham số `nguon`: có nhiều hơn một nguồn".into()),
    }
}

/// The account named in the arguments, else the default for a block or for a tool (spec WF1, WF2).
fn chon_tai_khoan(so: &SoTaiKhoan, ts: &Map<String, Value>, che: Che) -> Result<TaiKhoan, String> {
    let (mac_dinh, cho) = match che {
        Che::Khoi => (&so.mac_dinh_workflow, "workflow"),
        Che::CongCu => (&so.mac_dinh_ai, "AI"),
    };
    let nhan = chu(ts, "tai_khoan")
        .or(mac_dinh.as_deref())
        .ok_or_else(|| format!("Chưa chọn tài khoản mặc định cho {cho}. Chọn trong tab Tài khoản (Cài đặt › Plugin › Teams), hoặc truyền `tai_khoan`."))?;
    so.tim(nhan).cloned()
}

fn thuc_hien(che: Che, ten: &str, ts: &Map<String, Value>) -> Result<Value, String> {
    const CO: [&str; 12] = [
        "liet-ke-don",
        "liet-ke-kenh",
        "doc-don",
        "liet-ke-tep",
        "tai-tep",
        "doc-chuoi",
        "chuoi-moi",
        "quet-kenh",
        "tai-lien-ket",
        "sua-don",
        "dinh-tep",
        "gui-tin",
    ];
    const GHI: [&str; 3] = ["sua-don", "dinh-tep", "gui-tin"];
    if !CO.contains(&ten) {
        return Err(format!(
            "Không có hành động `{ten}`. Hành động hiện có: {}",
            CO.join(", ")
        ));
    }
    // Everything that needs no network is checked first, so a wrong name sends nothing.
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let nguon = chon_nguon(&so_nguon, ts)?;
    // A tool that writes must say which account it writes as, so the confirm card shows it (spec WF6).
    if che == Che::CongCu && GHI.contains(&ten) && chu(ts, "tai_khoan").is_none() {
        return Err("Công cụ ghi bắt buộc truyền `tai_khoan` (nhãn tài khoản sẽ đứng tên)".into());
    }
    let tai_khoan = chon_tai_khoan(&SoTaiKhoan::doc(&thu_muc)?, ts, che)?;
    let loc: BoLoc = match ts.get("loc") {
        Some(v) if !v.is_null() => {
            serde_json::from_value(v.clone()).map_err(|e| format!("`loc` không hợp lệ: {e}"))?
        }
        _ => BoLoc::default(),
    };
    nguon.kiem_bo_loc(&loc)?;
    let cot: Vec<String> = match ts.get("cot") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone())
            .map_err(|e| format!("`cot` phải là danh sách chữ: {e}"))?,
        _ => Vec::new(),
    };
    let don = if [
        "liet-ke-don",
        "liet-ke-kenh",
        "chuoi-moi",
        "quet-kenh",
        "tai-lien-ket",
    ]
    .contains(&ten)
    {
        String::new()
    } else {
        can(ts, "don")?
    };

    let gc =
        GraphClient::new(CauHinh::tu_moi_truong()?, kho_token(), tai_khoan).map_err(|e| e.msg())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        match ten {
            "liet-ke-don" => {
                let toi_da = ts
                    .get("toi_da")
                    .and_then(Value::as_u64)
                    .map_or(TOI_DA, |n| n as usize);
                let khop: Vec<DonTeams> = gc
                    .tai_danh_sach(nguon)
                    .await?
                    .don
                    .into_iter()
                    .filter(|d| loc.khop(d))
                    .collect();
                let tong = khop.len();
                let xong = trang_thai_xong();
                let cac_nguon: Vec<&str> = so_nguon.nguon.iter().map(|n| n.ten.as_str()).collect();
                let don: Vec<Value> = khop
                    .iter()
                    .take(toi_da)
                    .map(|d| {
                        let mut v = don_json(nguon, d, false);
                        v["xong"] = json!(la_xong(&d.trang_thai, &xong));
                        if !cot.is_empty() {
                            v["cot"] = cot_theo_ten(d, &cot);
                        }
                        v
                    })
                    .collect();
                Ok(json!({
                    "don": don,
                    "tong": tong,
                    "con_nua": tong > toi_da,
                    "cac_nguon": cac_nguon,
                }))
            }
            // For the order store's daily scan; not declared as an AI tool.
            "chuoi-moi" => {
                let tu = can(ts, "tu")?;
                let tu = moc_ms(&tu)
                    .ok_or_else(|| format!("`tu` không phải thời điểm ISO có múi giờ: {tu}"))?;
                let kenh: Vec<String> = serde_json::from_value(ts.get("kenh").cloned().unwrap_or_default())
                    .map_err(|_| "`kenh` phải là danh sách tên kênh")?;
                if kenh.is_empty() {
                    return Err("`kenh` đang trống".into());
                }
                Ok(json!({ "chuoi": crate::chuyen_tin::chuoi_moi(&gc, &kenh, tu).await? }))
            }
            // Files and pictures of messages `quet-kenh` brought. Not declared as an AI tool.
            "tai-lien-ket" => {
                let viec: Vec<(String, std::path::PathBuf)> = serde_json::from_value(ts["viec"].clone())
                    .map_err(|_| "`viec` phải là danh sách [địa chỉ, tệp lưu]")?;
                Ok(json!({ "loi": crate::chuyen_tin::tai_lien_ket(&gc, viec).await }))
            }
            // The whole past of a channel, for orders whose list keeps no link to their thread. Not declared as an AI tool.
            "quet-kenh" => {
                let trang = ts["trang"].as_u64().unwrap_or(20) as usize;
                let tep = can(ts, "tep")?;
                let tiep = ts["tiep"].as_str().filter(|x| !x.is_empty());
                crate::chuyen_tin::quet_kenh(&gc, &can(ts, "kenh")?, tiep, trang, std::path::Path::new(&tep)).await
            }
            "doc-don" => Ok(don_json(nguon, &gc.tai_mot_don(nguon, &don).await?.1, true)),
            "liet-ke-tep" => {
                let mut tep = Vec::new();
                for t in gc.tep_cua_don(nguon, &don).await? {
                    let (kich_thuoc, ngay) = gc.thong_tin_tep(nguon, &t).await?;
                    tep.push(json!({ "ten": t.ten, "kich_thuoc": kich_thuoc, "ngay": ngay }));
                }
                Ok(json!({ "tep": tep }))
            }
            "tai-tep" => {
                let co = gc.tep_cua_don(nguon, &don).await?;
                let chon: Vec<_> = match chu(ts, "ten") {
                    None => co.iter().collect(),
                    Some(ten_tep) => {
                        let ten_co: Vec<&str> = co.iter().map(|t| t.ten.as_str()).collect();
                        let t = co.iter().find(|t| t.ten == ten_tep).ok_or_else(|| {
                            format!(
                                "Đơn không có tệp `{ten_tep}`. Tệp hiện có: {}",
                                ten_co.join(", ")
                            )
                        })?;
                        vec![t]
                    }
                };
                // A block writes into its job workspace; a tool has none, so it uses the plugin data folder.
                let (goc, hien) = match che {
                    Che::Khoi => (Path::new("tep").to_path_buf(), "tep".to_string()),
                    Che::CongCu => {
                        let d = thu_muc.join("tai").join(&nguon.ten).join(&don);
                        (d.clone(), d.to_string_lossy().replace('\\', "/"))
                    }
                };
                std::fs::create_dir_all(&goc).map_err(|e| e.to_string())?;
                let mut da_luu = Vec::new();
                for t in chon {
                    // Only the file name: a name from the server must not leave the folder.
                    let ten_tep = Path::new(&t.ten)
                        .file_name()
                        .ok_or_else(|| format!("Tên tệp không hợp lệ: {}", t.ten))?;
                    std::fs::write(goc.join(ten_tep), gc.tai_tep(nguon, t).await?)
                        .map_err(|e| e.to_string())?;
                    da_luu.push(format!("{hien}/{}", ten_tep.to_string_lossy()));
                }
                Ok(json!({ "tep": da_luu, "_cong_tep": "tep" }))
            }
            "liet-ke-kenh" => {
                let ds = gc.kenh_cua_nhom(&nguon.nhom_id).await?;
                let kenh: Vec<Value> = ds
                    .iter()
                    .map(|(id, ten)| json!({ "id": id, "ten": ten, "la_kenh_nguon": *id == nguon.kenh_id }))
                    .collect();
                Ok(json!({ "kenh": kenh }))
            }
            "sua-don" => crate::ghi::sua_don(&gc, nguon, &don, ts).await,
            "dinh-tep" => crate::ghi::dinh_tep(&gc, nguon, &don, ts).await,
            "gui-tin" => crate::ghi::gui_tin(&gc, nguon, &don, ts).await,
            _ => {
                let d = gc.tai_mot_don(nguon, &don).await?.1;
                match gc.tai_chuoi(nguon, &d).await {
                    Ok(ds) => Ok(json!({ "tin": ds.iter().map(tin_json).collect::<Vec<Value>>() })),
                    // The thread is named on the order but Graph cannot return it: the message or
                    // channel is gone, or the account is not in that channel. Say so, do not fail the job.
                    Err(e) if e.msg().starts_with("Graph 404") => Ok(json!({
                        "tin": [],
                        "canh_bao": "Không đọc được chuỗi tin nhắn của đơn (Graph 404: tin hoặc kênh không còn, hoặc tài khoản đang dùng không thuộc kênh). Coi như chưa có tin; không phải lỗi của đơn."
                    })),
                    Err(e) => Err(e),
                }
            }
        }
    })
    .map_err(|e: teams_graph::models::LoiTeams| match e {
        // A block asks AHW to park the job until the account signs in again (spec WF3).
        teams_graph::models::LoiTeams::CanDangNhapLai(_) if che == Che::Khoi => {
            format!("{DO}auth:{}\n{}", gc.tai_khoan().id, e.msg())
        }
        e => {
            let m = e.msg();
            // `don` is the id of the item on Lists, not the order code; a code gives itemNotFound,
            // or from SharePoint E_INVALIDARG.
            let gone = m.contains("itemNotFound") || m.contains("-2147024809");
            if gone && ten != "liet-ke-don" {
                return format!(
                    "Không có đơn có id `{don}` trên Lists. `don` là id của mục (cột `id` của liet-ke-don), không phải mã đơn; tìm id bằng liet-ke-don rồi gọi lại. ({m})"
                );
            }
            m
        }
    })
}

/// Marks an error text that asks AHW to park the job: `DO<key>\n<reason>`.
const DO: &str = "\u{0}do:";
/// The exit code by which a block of a listening plugin asks to wait.
const MA_DO: u8 = 75;

/// Whether one of the statuses of a cell ("A, B") means done.
fn la_xong(o: &str, xong: &[String]) -> bool {
    o.split(',')
        .any(|x| xong.iter().any(|n| bo_dau(n) == bo_dau(x)))
}

/// The columns whose title begins with one of `dau`, by their full title.
fn cot_theo_ten(d: &DonTeams, dau: &[String]) -> Value {
    d.tat_ca
        .iter()
        .filter(|(k, _)| dau.iter().any(|x| k.trim_start().starts_with(x.as_str())))
        .map(|(k, gt)| (k.clone(), json!(gt)))
        .collect::<Map<_, _>>()
        .into()
}

/// An order as the answer shows it. `day_du` adds every column by its display name.
pub(crate) fn don_json(nguon: &Nguon, d: &DonTeams, day_du: bool) -> Value {
    let mut v = json!({
        "nguon": nguon.ten,
        "id": d.id,
        "ma": d.title,
        "trang_thai": d.trang_thai,
        "han": d.han.map(|h| h.to_rfc3339()),
        "nguoi_lam": d.trien_khai,
        "nguoi_check": d.check,
        "do_kho": d.do_kho,
        "co_tep": d.co_tep,
        "url": d.web_url,
    });
    if day_du {
        v["cot"] = Value::Object(
            d.tat_ca
                .iter()
                .map(|(k, gt)| (k.clone(), json!(gt)))
                .collect(),
        );
    }
    v
}

pub(crate) fn tin_json(t: &TinNhan) -> Value {
    let tep: Vec<Value> = t
        .tep
        .iter()
        .map(|x| json!({ "ten": x.ten, "url": x.duong_dan }))
        .collect();
    json!({
        "id": t.id,
        "nguoi": t.nguoi,
        "luc": t.luc.map(|l| l.format("%Y-%m-%dT%H:%M:%S").to_string()),
        "noi_dung": t.chu,
        "anh": t.anh,
        "tep": tep,
        "the": t.the,
    })
}
