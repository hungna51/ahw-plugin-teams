//! G15 order store: a small SQLite copy of four fields per order (code, doer, checker, note)
//! for accent-folded search. SharePoint stays the source of truth; the file can be deleted any time.
//!
//! One file `kho.sqlite` serves every (source, account) pair, told apart by `khoa`: a short hash
//! of the list id and the account label (no names, no GUIDs). This slice holds the file, the
//! schema, the rebuild rules and the records; sync and search come later.

use crate::nguon::Vai;
use crate::parse_graph::{bo_dau, bo_html};
use rusqlite::{Connection, ErrorCode, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Schema version (`PRAGMA user_version` for the file, `kho_meta.phien_ban` for a key).
pub const PHIEN_BAN_GIAN_DO: i64 = 1;
/// Version of `bo_dau`. Bump it when the fold changes: `tim` is then recomputed.
pub const PHIEN_BAN_BO_DAU: i64 = 1;
/// The note keeps this many characters (spec G15, N4).
pub const CHU_Y_TOI_DA: usize = 500;
pub const TEN_TEP: &str = "kho.sqlite";
/// Separates several names inside one field.
const NGAN_TEN: char = '\n';
/// Roles whose column assignment decides the store; changing one rebuilds it.
const VAI_KHO: [Vai; 3] = [Vai::NguoiLam, Vai::NguoiCheck, Vai::ChuY];

const GIAN_DO: &str = "
CREATE TABLE IF NOT EXISTS kho_don (
    khoa TEXT NOT NULL, id INTEGER NOT NULL, ma TEXT NOT NULL, nguoi_lam TEXT NOT NULL,
    nguoi_check TEXT NOT NULL, chu_y TEXT NOT NULL, tim TEXT NOT NULL, sua TEXT NOT NULL,
    PRIMARY KEY (khoa, id)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS kho_meta (
    khoa TEXT PRIMARY KEY, nguon TEXT NOT NULL, tai_khoan TEXT NOT NULL, delta TEXT,
    cap_nhat TEXT, vai TEXT NOT NULL, phien_ban INTEGER NOT NULL,
    phien_ban_bo_dau INTEGER NOT NULL, trang_thai TEXT NOT NULL
);";

fn loi(e: rusqlite::Error) -> String {
    format!("Kho đơn trên máy gặp lỗi: {e}")
}

/// Short store key for a list and an account label.
pub fn khoa(list_id: &str, tai_khoan: &str) -> String {
    let mut h = Sha256::new();
    h.update(list_id.as_bytes());
    h.update([0]);
    h.update(tai_khoan.as_bytes());
    h.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The search string: the four fields joined, accent-folded, lowercase.
pub fn chuoi_tim(ma: &str, nguoi_lam: &str, nguoi_check: &str, chu_y: &str) -> String {
    bo_dau(&format!("{ma} {nguoi_lam} {nguoi_check} {chu_y}").replace(NGAN_TEN, " "))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanGhi {
    /// SharePoint item `ID`.
    pub id: i64,
    pub ma: String,
    /// Display names joined by newlines.
    pub nguoi_lam: String,
    pub nguoi_check: String,
    pub chu_y: String,
    /// `lastModifiedDateTime`.
    pub sua: String,
    pub tim: String,
}

impl BanGhi {
    pub fn moi(
        id: i64,
        ma: &str,
        nguoi_lam: &[&str],
        nguoi_check: &[&str],
        chu_y: &str,
        sua: &str,
    ) -> Self {
        let ghep = |ds: &[&str]| {
            ds.iter()
                .map(|t| t.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(&NGAN_TEN.to_string())
        };
        let (nguoi_lam, nguoi_check) = (ghep(nguoi_lam), ghep(nguoi_check));
        let chu_y: String = bo_html(chu_y).chars().take(CHU_Y_TOI_DA).collect();
        let ma = ma.trim().to_string();
        let tim = chuoi_tim(&ma, &nguoi_lam, &nguoi_check, &chu_y);
        Self {
            id,
            ma,
            nguoi_lam,
            nguoi_check,
            chu_y,
            sua: sua.to_string(),
            tim,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrangThai {
    pub so_don: i64,
    pub cap_nhat: Option<String>,
    pub dang_lap: bool,
    /// Size of the whole `kho.sqlite` file in bytes.
    pub kich_thuoc: u64,
}

pub struct Kho {
    conn: Connection,
    khoa: String,
    tep: PathBuf,
}

/// True when the data folder already has a store file.
pub fn co_tep(thu_muc: &Path) -> bool {
    thu_muc.join(TEN_TEP).is_file()
}

fn ket_noi(tep: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(tep)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get::<_, String>(0))?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    // Deleted names must not linger in free pages.
    conn.pragma_update(None, "secure_delete", "ON")?;
    let phien_ban: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if phien_ban != 0 && phien_ban != PHIEN_BAN_GIAN_DO {
        // Unknown schema: the store is only a copy, so rebuild it.
        conn.execute_batch("DROP TABLE IF EXISTS kho_don; DROP TABLE IF EXISTS kho_meta;")?;
    }
    conn.execute_batch(GIAN_DO)?;
    conn.pragma_update(None, "user_version", PHIEN_BAN_GIAN_DO)?;
    Ok(conn)
}

fn la_tep_hong(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    )
}

/// Opens the shared file. A corrupt one is renamed to `.hong` and a new one is made.
fn mo_ket_noi(thu_muc: &Path) -> Result<(Connection, PathBuf), String> {
    std::fs::create_dir_all(thu_muc).map_err(|_| "Không tạo được thư mục dữ liệu của kho đơn.")?;
    let tep = thu_muc.join(TEN_TEP);
    match ket_noi(&tep) {
        Ok(c) => Ok((c, tep)),
        Err(e) if la_tep_hong(&e) => {
            let hong = thu_muc.join(format!("{TEN_TEP}.hong"));
            let _ = std::fs::remove_file(&hong);
            for hau_to in ["-wal", "-shm"] {
                let _ = std::fs::remove_file(thu_muc.join(format!("{TEN_TEP}{hau_to}")));
            }
            std::fs::rename(&tep, &hong)
                .map_err(|_| "Kho đơn trên máy bị hỏng và không đổi tên được tệp.".to_string())?;
            Ok((ket_noi(&tep).map_err(loi)?, tep))
        }
        Err(e) => Err(loi(e)),
    }
}

/// Role to column for the roles the store depends on, as a stable string.
fn chuoi_vai(vai: &BTreeMap<Vai, String>) -> String {
    let cac: BTreeMap<&str, &str> = VAI_KHO
        .iter()
        .filter_map(|v| vai.get(v).map(|c| (v.ten(), c.as_str())))
        .collect();
    serde_json::to_string(&cac).unwrap_or_default()
}

impl Kho {
    /// Opens the store of one (source, account). Applies the rebuild rules (spec G15 điều 2.4):
    /// changed roles or schema version drop this key's rows; changed fold version recomputes `tim`.
    pub fn mo(
        thu_muc: &Path,
        list_id: &str,
        nguon: &str,
        tai_khoan: &str,
        vai: &BTreeMap<Vai, String>,
    ) -> Result<Self, String> {
        let (mut conn, tep) = mo_ket_noi(thu_muc)?;
        let khoa = khoa(list_id, tai_khoan);
        let vai = chuoi_vai(vai);
        let tx = conn.transaction().map_err(loi)?;
        let cu: Option<(String, i64, i64)> = tx
            .query_row(
                "SELECT vai, phien_ban, phien_ban_bo_dau FROM kho_meta WHERE khoa = ?1",
                [&khoa],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(loi)?;
        match cu {
            Some((v, pb, pbd)) if v == vai && pb == PHIEN_BAN_GIAN_DO => {
                if pbd != PHIEN_BAN_BO_DAU {
                    tinh_lai_tim(&tx, &khoa).map_err(loi)?;
                }
            }
            _ => {
                tx.execute("DELETE FROM kho_don WHERE khoa = ?1", [&khoa])
                    .map_err(loi)?;
                tx.execute(
                    "INSERT OR REPLACE INTO kho_meta VALUES (?1, ?2, ?3, NULL, NULL, ?4, ?5, ?6, 'dang_lap')",
                    params![khoa, nguon, tai_khoan, vai, PHIEN_BAN_GIAN_DO, PHIEN_BAN_BO_DAU],
                )
                .map_err(loi)?;
            }
        }
        tx.commit().map_err(loi)?;
        Ok(Self { conn, khoa, tep })
    }

    /// Writes a batch in one transaction: all of it or none. A repeated `id` replaces the old row.
    pub fn ghi_lo(&mut self, lo: &[BanGhi]) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(loi)?;
        {
            let mut cau = tx
                .prepare_cached(
                    "INSERT OR REPLACE INTO kho_don VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )
                .map_err(loi)?;
            for b in lo {
                cau.execute(params![
                    self.khoa,
                    b.id,
                    b.ma,
                    b.nguoi_lam,
                    b.nguoi_check,
                    b.chu_y,
                    b.tim,
                    b.sua
                ])
                .map_err(loi)?;
            }
        }
        tx.commit().map_err(loi)
    }

    pub fn lay(&self, id: i64) -> Result<Option<BanGhi>, String> {
        self.conn
            .query_row(
                "SELECT id, ma, nguoi_lam, nguoi_check, chu_y, sua, tim FROM kho_don WHERE khoa = ?1 AND id = ?2",
                params![self.khoa, id],
                |r| {
                    Ok(BanGhi {
                        id: r.get(0)?,
                        ma: r.get(1)?,
                        nguoi_lam: r.get(2)?,
                        nguoi_check: r.get(3)?,
                        chu_y: r.get(4)?,
                        sua: r.get(5)?,
                        tim: r.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(loi)
    }

    pub fn trang_thai(&self) -> Result<TrangThai, String> {
        let so_don = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM kho_don WHERE khoa = ?1",
                [&self.khoa],
                |r| r.get(0),
            )
            .map_err(loi)?;
        let (cap_nhat, tt): (Option<String>, String) = self
            .conn
            .query_row(
                "SELECT cap_nhat, trang_thai FROM kho_meta WHERE khoa = ?1",
                [&self.khoa],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(loi)?;
        Ok(TrangThai {
            so_don,
            cap_nhat,
            dang_lap: tt == "dang_lap",
            kich_thuoc: std::fs::metadata(&self.tep).map(|m| m.len()).unwrap_or(0),
        })
    }

    /// Deletes this store's rows and its meta; returns how many orders went.
    pub fn xoa(self) -> Result<i64, String> {
        xoa_cac(&self.conn, "khoa = ?1", &self.khoa)
    }
}

fn tinh_lai_tim(tx: &rusqlite::Transaction, khoa: &str) -> rusqlite::Result<()> {
    let hang: Vec<(i64, String, String, String, String)> = tx
        .prepare("SELECT id, ma, nguoi_lam, nguoi_check, chu_y FROM kho_don WHERE khoa = ?1")?
        .query_map([khoa], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    for (id, ma, nl, nc, cy) in hang {
        tx.execute(
            "UPDATE kho_don SET tim = ?1 WHERE khoa = ?2 AND id = ?3",
            params![chuoi_tim(&ma, &nl, &nc, &cy), khoa, id],
        )?;
    }
    tx.execute(
        "UPDATE kho_meta SET phien_ban_bo_dau = ?1 WHERE khoa = ?2",
        params![PHIEN_BAN_BO_DAU, khoa],
    )?;
    Ok(())
}

/// Deletes the stores matching `dieu_kien` on `kho_meta` (one bound text), orders first.
fn xoa_cac(conn: &Connection, dieu_kien: &str, gia_tri: &str) -> Result<i64, String> {
    let da_xoa = conn
        .execute(
            &format!(
                "DELETE FROM kho_don WHERE khoa IN (SELECT khoa FROM kho_meta WHERE {dieu_kien})"
            ),
            [gia_tri],
        )
        .map_err(loi)?;
    conn.execute(
        &format!("DELETE FROM kho_meta WHERE {dieu_kien}"),
        [gia_tri],
    )
    .map_err(loi)?;
    // Fold the WAL back so deleted names do not stay in the side file.
    let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    Ok(da_xoa as i64)
}

/// Deletes every store of one account label (sign-out, spec G15 điều 6). No file means nothing to do.
pub fn xoa_tai_khoan(thu_muc: &Path, nhan: &str) -> Result<i64, String> {
    if !co_tep(thu_muc) {
        return Ok(0);
    }
    let (conn, _) = mo_ket_noi(thu_muc)?;
    xoa_cac(&conn, "tai_khoan = ?1", nhan)
}
