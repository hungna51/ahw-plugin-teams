//! G15 order store sync (spec G15 điều 4, 5, 6): full first read and incremental rounds over
//! `items/delta`, one SQLite transaction per page, resumable, one round per store at a time.
//!
//! The delta link column holds the last link we got: a next-page link while a read is under way,
//! the delta link once a round is done. So an interrupted round continues from the last page.

use crate::graph_client::{GraphClient, YeuCau};
use crate::kho::{BanGhi, Kho};
use crate::models::LoiTeams;
use crate::nguon::{Nguon, Vai};
use rusqlite::Connection;
use serde_json::Value;
use std::path::Path;
use std::time::{Duration, Instant};

/// Default time budget of one round (spec G15 điều 5.4).
pub const TOI_DA_GIAY: u64 = 30;
/// Rows per Graph page, so one page is one batch of a few thousand rows.
const TRANG: u32 = 2000;
/// A 410 in one round more often than this is a server fault, not an old link.
const LAN_410_TOI_DA: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KetQua {
    pub so_don: i64,
    pub cap_nhat: Option<String>,
    /// Time ran out: call again to continue.
    pub con_nua: bool,
    /// The store has not finished its first full read (or the live one is still the old copy).
    pub dang_lap: bool,
    /// Offline or SharePoint down: the answer is the store as it was.
    pub cu: bool,
    /// Another round holds the store: this call did nothing.
    pub dang_chay_khac: bool,
}

/// Non-blocking per-store lock: an open `BEGIN IMMEDIATE` on a small lock file. The loser gets
/// `None` at once; the lock goes with the process, so a crash leaves nothing stuck.
fn lay_khoa(thu_muc: &Path, khoa: &str) -> Result<Option<Connection>, String> {
    let c = Connection::open(thu_muc.join(format!("kho-{khoa}.lock")))
        .map_err(|e| format!("Kho đơn trên máy gặp lỗi: {e}"))?;
    c.busy_timeout(Duration::ZERO).ok();
    Ok(c.execute_batch("BEGIN IMMEDIATE").is_ok().then_some(c))
}

enum Loai {
    DangNhap,
    KhongThay,
    Mang,
}

fn phan_loai(e: &LoiTeams) -> Loai {
    match e {
        LoiTeams::CanDangNhapLai(_) => Loai::DangNhap,
        LoiTeams::ThongThuong(m) if m.starts_with("Graph 401") || m.starts_with("Graph 403") => {
            Loai::DangNhap
        }
        LoiTeams::ThongThuong(m) if m.starts_with("Graph 404") => Loai::KhongThay,
        // Connection failure, 429, 5xx: keep the store and say it is old.
        _ => Loai::Mang,
    }
}

fn cot_chon(n: &Nguon) -> String {
    let mut cot = vec!["Title".to_string()];
    for v in [Vai::NguoiLam, Vai::NguoiCheck, Vai::ChuY] {
        if let Some(c) = n.vai.get(&v) {
            cot.push(c.clone());
            // A person column comes back as `<name>LookupId`; only a select of that name returns it.
            if v != Vai::ChuY {
                cot.push(format!("{c}LookupId"));
            }
        }
    }
    cot.dedup();
    cot.join(",")
}

/// Rows and removed ids of one delta page. People names come from `gc` (the user list).
async fn doc_trang(
    gc: &GraphClient,
    n: &Nguon,
    trang: &str,
) -> Result<(Vec<BanGhi>, Vec<i64>), LoiTeams> {
    let v: Value = serde_json::from_str(trang).unwrap_or_default();
    let cac = v["value"].as_array().map(Vec::as_slice).unwrap_or_default();
    let id_cua = |it: &Value| it["id"].as_str().and_then(|s| s.parse::<i64>().ok());
    let (da_xoa, con): (Vec<&Value>, Vec<&Value>) = cac
        .iter()
        .partition(|it| it.get("@removed").is_some() || it.get("deleted").is_some());
    let xoa = da_xoa.into_iter().filter_map(id_cua).collect();
    if con.is_empty() {
        return Ok((Vec::new(), xoa));
    }
    let chu_y = n.vai.get(&Vai::ChuY);
    // shortcut: columns and people are read again for every page; cache them per round if a
    // list ever has more than a few dozen pages.
    let ds = gc.doc_dong(n, vec![trang.to_string()]).await?;
    let ten = |s: &str| -> Vec<String> {
        s.split(", ")
            .map(str::to_string)
            .filter(|t| !t.is_empty())
            .collect()
    };
    let mut lo = Vec::new();
    for d in ds.don {
        let Ok(id) = d.id.parse::<i64>() else {
            continue;
        };
        let it = con.iter().find(|it| id_cua(it) == Some(id));
        let sua = it
            .and_then(|it| it["lastModifiedDateTime"].as_str())
            .unwrap_or("");
        let ghi_chu = it
            .zip(chu_y)
            .and_then(|(it, c)| it["fields"][c.as_str()].as_str())
            .unwrap_or("");
        let (nl, nc) = (ten(&d.trien_khai), ten(&d.check));
        let (nl, nc): (Vec<&str>, Vec<&str>) = (
            nl.iter().map(String::as_str).collect(),
            nc.iter().map(String::as_str).collect(),
        );
        lo.push(BanGhi::moi(id, &d.title, &nl, &nc, ghi_chu, sua));
    }
    Ok((lo, xoa))
}

fn ket_qua(kho: &mut Kho, con_nua: bool, cu: bool, dang_chay_khac: bool) -> Result<KetQua, String> {
    let tt = kho.trang_thai()?;
    Ok(KetQua {
        so_don: tt.so_don,
        cap_nhat: tt.cap_nhat,
        con_nua,
        dang_lap: tt.dang_lap,
        cu,
        dang_chay_khac,
    })
}

/// Runs one sync round of a (source, account) store for at most `toi_da`. Offline keeps the
/// store (`cu`); sign-in and not-found errors come back as `Err` and never touch the store.
pub async fn dong_bo(
    gc: &GraphClient,
    thu_muc: &Path,
    n: &Nguon,
    tai_khoan: &str,
    toi_da: Duration,
) -> Result<KetQua, String> {
    let han = Instant::now() + toi_da;
    let mut kho = Kho::mo(thu_muc, &n.list_id, &n.ten, tai_khoan, &n.vai)?;
    let Some(_khoa) = lay_khoa(thu_muc, kho.khoa())? else {
        return ket_qua(&mut kho, false, false, true);
    };
    let real = kho.khoa().to_string();
    let (mut link, tt) = kho.meta_khoa(&real)?.unwrap_or((None, "dang_lap".into()));
    let san_sang = tt == "san_sang";
    let mut dich = real;
    if san_sang {
        let bong = format!("{dich}#");
        if let Some((l, _)) = kho.meta_khoa(&bong)? {
            (dich, link) = (bong, l);
        } else if link.is_none() {
            dich = kho.mo_bong()?;
        }
    }
    let dau = format!(
        "/sites/{}/lists/{}/items/delta?$expand=fields($select={})&$top={TRANG}",
        n.site_id,
        n.list_id,
        cot_chon(n)
    );
    let mut lan_410 = 0;
    loop {
        if Instant::now() >= han {
            return ket_qua(&mut kho, true, false, false);
        }
        let url = link.clone().unwrap_or_else(|| dau.clone());
        let trang = match gc.get_json(YeuCau::get(&url)).await {
            Ok(t) => t,
            Err(LoiTeams::DeltaHetHan) if lan_410 < LAN_410_TOI_DA => {
                lan_410 += 1;
                link = None;
                // Live copy stays searchable: read again into the shadow generation.
                if san_sang {
                    dich = kho.mo_bong()?;
                } else {
                    kho.lam_lai()?;
                }
                continue;
            }
            Err(e) => match phan_loai(&e) {
                Loai::Mang => return ket_qua(&mut kho, false, true, false),
                Loai::DangNhap => return Err("Cần đăng nhập lại.".to_string()),
                Loai::KhongThay => {
                    return Err(format!(
                        "Không thấy danh sách của nguồn `{}` (có thể đã bị xóa hoặc mất quyền). Kho trên máy được giữ nguyên.",
                        n.ten
                    ));
                }
            },
        };
        let (sau, delta) = crate::delta::lien_ket(&trang);
        let (lo, xoa) = match doc_trang(gc, n, &trang).await {
            Ok(r) => r,
            Err(e) => match phan_loai(&e) {
                Loai::Mang => return ket_qua(&mut kho, false, true, false),
                Loai::DangNhap => return Err("Cần đăng nhập lại.".to_string()),
                Loai::KhongThay => return Err(e.msg()),
            },
        };
        let xong = sau.is_none();
        let luu = sau.clone().or(delta);
        let luc = chrono::Utc::now().to_rfc3339();
        kho.luu_lo(
            &dich,
            &lo,
            &xoa,
            luu.as_deref(),
            xong.then_some(luc.as_str()),
        )?;
        if xong {
            return ket_qua(&mut kho, false, false, false);
        }
        link = sau;
    }
}
