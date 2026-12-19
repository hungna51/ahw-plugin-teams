//! KD-01..KD-03, KD-18 (spec G15, mục 12): record, file, per (source, account). Fake data only.

use rusqlite::Connection;
use std::collections::BTreeMap;
use std::fs;
use teams_graph::kho::{self, BanGhi, Kho, PHIEN_BAN_BO_DAU};
use teams_graph::nguon::Vai;

fn vai() -> BTreeMap<Vai, String> {
    BTreeMap::from([
        (Vai::NguoiLam, "NL".to_string()),
        (Vai::NguoiCheck, "NC".to_string()),
        (Vai::ChuY, "CY".to_string()),
    ])
}

fn mo(dir: &tempfile::TempDir, list: &str, tk: &str, v: &BTreeMap<Vai, String>) -> Kho {
    Kho::mo(dir.path(), list, "N1", tk, v).unwrap()
}

fn don(id: i64, ma: &str) -> BanGhi {
    BanGhi::moi(
        id,
        ma,
        &["Nguyễn Tuấn Toàn"],
        &["Lê Đức Hưng"],
        "ghi chú",
        "2026-01-01T00:00:00Z",
    )
}

fn sqlite(dir: &tempfile::TempDir) -> Connection {
    Connection::open(dir.path().join("kho.sqlite")).unwrap()
}

#[test]
fn kd_01_ban_ghi_du_bon_truong_va_id() {
    let b = BanGhi::moi(
        7,
        " A-100 ",
        &["Nguyễn Văn A", "Trần Thị B"],
        &["Lê C"],
        "<p>Gấp&nbsp;lắm</p>",
        "t",
    );
    assert_eq!((b.id, b.ma.as_str()), (7, "A-100"));
    assert_eq!(b.nguoi_lam, "Nguyễn Văn A\nTrần Thị B");
    assert_eq!(b.nguoi_check, "Lê C");
    assert_eq!(b.chu_y, "Gấp lắm");
    assert_eq!(b.sua, "t");
    assert_eq!(b.tim, "a-100 nguyen van a tran thi b le c gap lam");
}

#[test]
fn kd_01_chu_y_cat_500_ky_tu() {
    let dai = "ề".repeat(800);
    let b = BanGhi::moi(1, "M", &[], &[], &dai, "t");
    assert_eq!(b.chu_y.chars().count(), 500);
    assert!(b.tim.ends_with(&"e".repeat(500)));
}

#[test]
fn kd_01_bo_dau_gom_dau_to_hop_va_d() {
    // "e" + U+0301 (NFD) and "đ" both fold.
    let b = BanGhi::moi(
        1,
        "ĐƠN",
        &["Ngu\u{0079}\u{0302}\u{0303}n"],
        &[],
        "e\u{0301}",
        "t",
    );
    assert!(b.tim.starts_with("don "));
    assert!(b.tim.ends_with(" e"));
    assert!(
        b.tim
            .chars()
            .all(|c| !('\u{0300}'..='\u{036F}').contains(&c))
    );
}

#[test]
fn kd_02_ghi_lo_nguyen_tu_loi_giua_chung_thi_khong_con_gi() {
    let dir = tempfile::tempdir().unwrap();
    let mut k = mo(&dir, "L1", "tk", &vai());
    sqlite(&dir)
        .execute_batch(
            "CREATE TRIGGER chan BEFORE INSERT ON kho_don WHEN NEW.id = 99
             BEGIN SELECT RAISE(ABORT, 'x'); END;",
        )
        .unwrap();
    let loi = k.ghi_lo(&[don(1, "A"), don(2, "B"), don(99, "C")]);
    assert!(loi.is_err());
    assert_eq!(k.trang_thai().unwrap().so_don, 0);
    assert!(k.lay(1).unwrap().is_none());
}

#[test]
fn kd_02_che_do_wal_va_phien_ban_giai_do() {
    let dir = tempfile::tempdir().unwrap();
    let _k = mo(&dir, "L1", "tk", &vai());
    let c = sqlite(&dir);
    let wal: String = c
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(wal, "wal");
    let v: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, kho::PHIEN_BAN_GIAN_DO);
}

#[test]
fn kd_02_tep_hong_doi_ten_hong_va_dung_moi() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("kho.sqlite"),
        b"khong phai sqlite, bytes rac ".repeat(50),
    )
    .unwrap();
    let mut k = mo(&dir, "L1", "tk", &vai());
    assert!(dir.path().join("kho.sqlite.hong").is_file());
    k.ghi_lo(&[don(1, "A")]).unwrap();
    assert_eq!(k.trang_thai().unwrap().so_don, 1);
}

#[test]
fn kd_02_giai_do_la_dung_lai() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut k = mo(&dir, "L1", "tk", &vai());
        k.ghi_lo(&[don(1, "A")]).unwrap();
    }
    sqlite(&dir)
        .pragma_update(None, "user_version", 999)
        .unwrap();
    let mut k = mo(&dir, "L1", "tk", &vai());
    assert_eq!(k.trang_thai().unwrap().so_don, 0);
    let v: i64 = sqlite(&dir)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, kho::PHIEN_BAN_GIAN_DO);
}

#[test]
fn kd_02_doi_phien_ban_bo_dau_chi_tinh_lai_tim() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut k = mo(&dir, "L1", "tk", &vai());
        k.ghi_lo(&[don(1, "A-1")]).unwrap();
    }
    let c = sqlite(&dir);
    c.execute("UPDATE kho_don SET tim = 'cu'", []).unwrap();
    c.execute("UPDATE kho_meta SET phien_ban_bo_dau = 0", [])
        .unwrap();
    drop(c);
    let mut k = mo(&dir, "L1", "tk", &vai());
    let b = k.lay(1).unwrap().unwrap();
    assert_eq!(b.tim, "a-1 nguyen tuan toan le duc hung ghi chu");
    assert_eq!(b.ma, "A-1");
    let v: i64 = sqlite(&dir)
        .query_row("SELECT phien_ban_bo_dau FROM kho_meta", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, PHIEN_BAN_BO_DAU);
}

#[test]
fn kd_02_tep_khong_chua_token_email_guid() {
    let dir = tempfile::tempdir().unwrap();
    let guid = &["3f2b8c1e", "aaaa", "bbbb", "cccc", "0123456789ab"].join("-");
    {
        let mut k = mo(&dir, guid, "tk", &vai());
        k.ghi_lo(&[don(1, "A")]).unwrap();
    }
    for e in fs::read_dir(dir.path()).unwrap() {
        let noi_dung = String::from_utf8_lossy(&fs::read(e.unwrap().path()).unwrap()).into_owned();
        assert!(!noi_dung.contains(guid));
        assert!(!noi_dung.contains("@example"));
        assert!(!noi_dung.to_lowercase().contains("token"));
    }
    assert_eq!(kho::khoa(guid, "tk").len(), 16);
}

#[test]
fn kd_03_hai_tai_khoan_khong_dung_chung_kho() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = mo(&dir, "L1", "A", &vai());
    let mut b = mo(&dir, "L1", "B", &vai());
    a.ghi_lo(&[don(1, "A-1"), don(2, "A-2")]).unwrap();
    assert_eq!(a.trang_thai().unwrap().so_don, 2);
    assert_eq!(b.trang_thai().unwrap().so_don, 0);
    assert!(b.lay(1).unwrap().is_none());
    // Another list under the same account is a third store.
    assert_eq!(mo(&dir, "L2", "A", &vai()).trang_thai().unwrap().so_don, 0);
}

#[test]
fn kd_03_doi_gan_cot_thi_dung_lai_nhung_doi_vai_khac_thi_khong() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut k = mo(&dir, "L1", "A", &vai());
        k.ghi_lo(&[don(1, "A-1")]).unwrap();
    }
    let mut khac = vai();
    khac.insert(Vai::TrangThai, "TT".into());
    assert_eq!(mo(&dir, "L1", "A", &khac).trang_thai().unwrap().so_don, 1);
    khac.insert(Vai::ChuY, "CY2".into());
    assert_eq!(mo(&dir, "L1", "A", &khac).trang_thai().unwrap().so_don, 0);
}

#[test]
fn kd_16_xoa_va_xoa_tai_khoan() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = mo(&dir, "L1", "A", &vai());
    a.ghi_lo(&[don(1, "A-1"), don(2, "A-2")]).unwrap();
    let mut b = mo(&dir, "L1", "B", &vai());
    b.ghi_lo(&[don(1, "B-1")]).unwrap();
    assert_eq!(a.xoa().unwrap(), 2);
    assert_eq!(mo(&dir, "L1", "B", &vai()).trang_thai().unwrap().so_don, 1);
    let mut a2 = mo(&dir, "L2", "B", &vai());
    a2.ghi_lo(&[don(5, "B-5")]).unwrap();
    assert_eq!(kho::xoa_tai_khoan(dir.path(), "B").unwrap(), 2);
    assert_eq!(mo(&dir, "L1", "B", &vai()).trang_thai().unwrap().so_don, 0);
    // No file: nothing to do, no file made.
    let trong = tempfile::tempdir().unwrap();
    assert_eq!(kho::xoa_tai_khoan(trong.path(), "B").unwrap(), 0);
    assert!(!kho::co_tep(trong.path()));
}

#[test]
fn kd_18_khong_panic_voi_du_lieu_la() {
    let dir = tempfile::tempdir().unwrap();
    let mut k = mo(&dir, "L1", "tk", &vai());
    let la = BanGhi::moi(
        0,
        "",
        &["", "  "],
        &[],
        "\u{0}\u{FFFD}💥\r\n'; DROP TABLE kho_don;--",
        "",
    );
    let trung = [don(1, "A"), don(1, "B"), la];
    k.ghi_lo(&trung).unwrap();
    assert_eq!(k.trang_thai().unwrap().so_don, 2);
    assert_eq!(k.lay(1).unwrap().unwrap().ma, "B");
    assert_eq!(k.lay(0).unwrap().unwrap().nguoi_lam, "");
    k.ghi_lo(&[]).unwrap();
}

#[test]
fn kd_doc_khong_bi_chan_khi_co_giao_dich_ghi_dang_mo() {
    let dir = tempfile::tempdir().unwrap();
    mo(&dir, "L1", "tk", &vai());
    let ghi = sqlite(&dir);
    ghi.execute_batch("BEGIN IMMEDIATE").unwrap();
    let bat_dau = std::time::Instant::now();
    let mut k = mo(&dir, "L1", "tk", &vai());
    assert_eq!(k.trang_thai().unwrap().so_don, 0);
    assert!(bat_dau.elapsed() < std::time::Duration::from_secs(2));
    ghi.execute_batch("COMMIT").unwrap();
}

#[test]
fn kd_kho_mo_coi_bi_don_khi_tai_khoan_khong_con() {
    let dir = tempfile::tempdir().unwrap();
    for tk in ["A", "B"] {
        mo(&dir, "L1", tk, &vai()).ghi_lo(&[don(1, "X")]).unwrap();
    }
    let so = serde_json::json!({"tai_khoan": [{"nhan": "A", "id": "i", "ten": "t", "email": "e"}]});
    fs::write(dir.path().join("accounts.json"), so.to_string()).unwrap();
    let mut a = mo(&dir, "L1", "A", &vai());
    assert_eq!(a.trang_thai().unwrap().so_don, 1);
    let con: i64 = sqlite(&dir)
        .query_row(
            "SELECT COUNT(*) FROM kho_meta WHERE tai_khoan = 'B'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(con, 0);
    let don_b: i64 = sqlite(&dir)
        .query_row(
            "SELECT COUNT(*) FROM kho_don WHERE khoa = ?1",
            [kho::khoa("L1", "B")],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(don_b, 0);
}

#[test]
fn kd_trang_giua_tep_hong_thi_doi_ten_hong_va_dung_moi() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut k = mo(&dir, "L1", "tk", &vai());
        k.ghi_lo(&(1..200).map(|i| don(i, "A")).collect::<Vec<_>>())
            .unwrap();
    }
    let tep = dir.path().join("kho.sqlite");
    let mut b = fs::read(&tep).unwrap();
    assert!(b.len() > 8192);
    for x in &mut b[4096..] {
        *x = 0xAB;
    }
    fs::write(&tep, b).unwrap();
    let mut k = mo(&dir, "L1", "tk", &vai());
    assert!(dir.path().join("kho.sqlite.hong").is_file());
    k.ghi_lo(&[don(1, "A")]).unwrap();
    assert_eq!(k.trang_thai().unwrap().so_don, 1);
}
