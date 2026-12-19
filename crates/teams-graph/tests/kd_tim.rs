//! KD-04..KD-08, KD-17, KD-18 (spec G15, mục 12): search, suggestions, people. Fake data only.

use std::collections::BTreeMap;
use teams_graph::kho::{BanGhi, Kho};
use teams_graph::nguon::Vai;

fn vai() -> BTreeMap<Vai, String> {
    BTreeMap::from([
        (Vai::NguoiLam, "NL".to_string()),
        (Vai::NguoiCheck, "NC".to_string()),
        (Vai::ChuY, "CY".to_string()),
    ])
}

fn kho_voi(lo: &[BanGhi]) -> (tempfile::TempDir, Kho) {
    let dir = tempfile::tempdir().unwrap();
    let mut k = Kho::mo(dir.path(), "L1", "N1", "tk", &vai()).unwrap();
    k.ghi_lo(lo).unwrap();
    (dir, k)
}

fn b(id: i64, ma: &str, lam: &[&str], check: &[&str], cy: &str) -> BanGhi {
    BanGhi::moi(id, ma, lam, check, cy, "t")
}

fn mau() -> Vec<BanGhi> {
    vec![
        b(1, "A-100", &["Nguyễn Tuấn Toàn"], &["Trần Văn B"], "gấp"),
        b(2, "A-200", &["Nguyễn A Hùng"], &["Lê Thị C"], "đợi khách"),
        b(
            3,
            "B-300",
            &["Lê Văn Hưng"],
            &["Nguyễn Tuấn Toàn"],
            "sơn trắng",
        ),
        b(4, "C-1", &["Phạm D"], &[], "mã A-100 làm lại"),
    ]
}

fn ids(k: &mut Kho, q: &str) -> Vec<i64> {
    k.tim(q, &[], 500).unwrap().ids
}

#[test]
fn kd_04_bo_dau_khop_mot_phan_khong_phan_biet_hoa_thuong() {
    let (_d, mut k) = kho_voi(&mau());
    assert_eq!(ids(&mut k, "nguyen tuan"), vec![3, 1]);
    assert_eq!(ids(&mut k, "HUNG NGUYEN"), vec![3, 2]);
    let mut hung = ids(&mut k, "hung");
    hung.sort();
    assert_eq!(hung, vec![2, 3], "Hùng and Hưng both fold to hung");
    assert_eq!(ids(&mut k, "tuấn"), vec![3, 1], "accented query folds too");
}

#[test]
fn kd_04_hang_khong_khop_hung() {
    let (_d, mut k) = kho_voi(&mau());
    assert!(ids(&mut k, "hang").is_empty());
}

#[test]
fn kd_05_moi_tu_phai_khop_khong_can_thu_tu_va_chuoi_rong_tra_rong() {
    let (_d, mut k) = kho_voi(&mau());
    assert_eq!(ids(&mut k, "toan tuan nguyen"), vec![3, 1]);
    assert!(ids(&mut k, "nguyen xyz").is_empty());
    for q in ["", "   "] {
        let r = k.tim(q, &[], 500).unwrap();
        assert_eq!((r.ids.len(), r.tong, r.bi_cat), (0, 0, false));
    }
}

#[test]
fn kd_05_ky_tu_like_khong_la_ky_tu_dai_dien() {
    let (_d, mut k) = kho_voi(&[
        b(1, "A-1", &[], &[], "100% xong"),
        b(2, "A_2", &[], &[], "x"),
    ]);
    assert_eq!(ids(&mut k, "%"), vec![1]);
    assert_eq!(ids(&mut k, "a_2"), vec![2]);
    assert!(ids(&mut k, "a_1").is_empty(), "_ must not match any char");
}

#[test]
fn kd_06_xep_hang_ma_roi_nguoi_roi_chu_y_cung_hang_ma_lon_truoc() {
    let lo = vec![
        b(1, "X-5", &[], &[], "dùng tem a"),
        b(2, "Y-1", &["Tem Nguyễn"], &[], ""),
        b(3, "tem-9", &[], &[], ""),
        b(4, "tem-10", &[], &[], ""),
        b(5, "Z-2", &["Ai Đó"], &[], "tem"),
        b(6, "W-7", &["Tem Hai"], &[], ""),
    ];
    let (_d, mut k) = kho_voi(&lo);
    // code prefix (10 before 9: larger code first), then people, then note
    assert_eq!(ids(&mut k, "tem"), vec![4, 3, 2, 6, 5, 1]);
}

#[test]
fn kd_06_tran_500_tong_va_bi_cat() {
    let lo: Vec<BanGhi> = (1..=620)
        .map(|i| b(i, &format!("M-{i}"), &[], &[], ""))
        .collect();
    let (_d, mut k) = kho_voi(&lo);
    let r = k.tim("m-", &[], 500).unwrap();
    assert_eq!((r.ids.len(), r.tong, r.bi_cat), (500, 620, true));
    assert_eq!(r.ids[0], 620, "larger code first");
    let r = k.tim("m-", &[], 9999).unwrap();
    assert_eq!(r.ids.len(), 500, "never above 500");
    let r = k.tim("m-", &[], 10).unwrap();
    assert_eq!((r.ids.len(), r.tong, r.bi_cat), (10, 620, true));
    let r = k.tim("m-61", &[], 500).unwrap();
    assert_eq!((r.tong, r.bi_cat), (11, false));
}

#[test]
fn kd_07_tim_theo_nguoi_hai_cot_va_ghep_voi_chuoi() {
    let (_d, mut k) = kho_voi(&mau());
    let t = |k: &mut Kho, q: &str, n: &[&str]| {
        let n: Vec<String> = n.iter().map(|s| s.to_string()).collect();
        k.tim(q, &n, 500).unwrap().ids
    };
    assert_eq!(t(&mut k, "", &["Nguyễn Tuấn Toàn"]), vec![3, 1]);
    assert_eq!(t(&mut k, "b-", &["Nguyễn Tuấn Toàn"]), vec![3]);
    assert!(
        t(&mut k, "", &["Nguyễn Tuấn"]).is_empty(),
        "exact name only"
    );
    assert_eq!(t(&mut k, "", &["Trần Văn B"]), vec![1]);
    assert_eq!(t(&mut k, "", &["Nguyễn Tuấn Toàn", "Lê Văn Hưng"]), vec![3]);
}

fn gy(k: &mut Kho, q: &str, n: usize) -> Vec<(String, String, i64)> {
    k.goi_y(q, n)
        .unwrap()
        .into_iter()
        .map(|g| (g.loai.to_string(), g.gia_tri, g.so_don))
        .collect()
}

#[test]
fn kd_08_goi_y_bon_truong_gia_tri_goc_co_dau_va_so_don() {
    let (_d, mut k) = kho_voi(&mau());
    let r = gy(&mut k, "tuan", 6);
    assert_eq!(
        r,
        vec![
            ("nguoi_lam".into(), "Nguyễn Tuấn Toàn".into(), 1),
            ("nguoi_check".into(), "Nguyễn Tuấn Toàn".into(), 1)
        ]
    );
    let r = gy(&mut k, "a-100", 6);
    assert_eq!(r[0], ("ma".into(), "A-100".into(), 1));
    assert_eq!(r[1].0, "chu_y");
    assert!(gy(&mut k, "", 6).is_empty());
}

#[test]
fn kd_08_goi_y_toi_da_xep_tu_dau_roi_so_don_roi_chu() {
    let mut lo = Vec::new();
    for i in 1..=9 {
        lo.push(b(i, &format!("K-{i}"), &["Bình An"], &[], ""));
    }
    lo.push(b(10, "Q-1", &["An Khang"], &[], ""));
    lo.push(b(11, "Q-2", &["An Bình"], &["An Bình"], ""));
    lo.push(b(12, "Q-3", &["Lan Anh"], &[], ""));
    for i in 20..30 {
        lo.push(b(i, "Z-1", &[], &[], "xin chào"));
    }
    let (_d, mut k) = kho_voi(&lo);
    let r = gy(&mut k, "an", 6);
    // prefix first (ties by text, then field), then the rest by `so_don`.
    let ten: Vec<&str> = r.iter().map(|x| x.1.as_str()).collect();
    assert_eq!(
        ten,
        vec!["An Bình", "An Bình", "An Khang", "Bình An", "Lan Anh"]
    );
    assert_eq!(r[3].2, 9);
    assert_eq!(gy(&mut k, "an", 2).len(), 2);
}

#[test]
fn kd_08_goi_y_chu_y_chi_tra_cum_quanh_cho_khop() {
    let dai = format!("{} khung nhôm {}", "a".repeat(100), "b".repeat(100));
    let (_d, mut k) = kho_voi(&[b(1, "M1", &[], &[], &dai)]);
    let r = gy(&mut k, "khung nhom", 6);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].0, "chu_y");
    assert!(r[0].1.contains("khung nhôm"), "keeps accents: {}", r[0].1);
    assert!(r[0].1.chars().count() <= 40, "{}", r[0].1);
}

#[test]
fn kd_08_dang_lap_cua_kho_moi() {
    let (_d, mut k) = kho_voi(&mau());
    assert!(k.trang_thai().unwrap().dang_lap);
}

#[test]
fn kd_07_nguoi_khong_trung_so_don_va_khop_bo_dau() {
    let (_d, mut k) = kho_voi(&mau());
    let all = k.nguoi("", 100).unwrap();
    assert_eq!(all[0], ("Nguyễn Tuấn Toàn".to_string(), 2));
    assert_eq!(all.len(), 6, "{all:?}");
    assert_eq!(k.nguoi("hung", 100).unwrap().len(), 2);
    assert_eq!(k.nguoi("", 3).unwrap().len(), 3);
}

#[test]
fn kd_18_khong_panic_voi_du_lieu_la() {
    let (_d, mut k) = kho_voi(&[
        b(1, "", &[""], &[""], ""),
        b(1, "dup", &["  "], &[], "\\ % _ \\\\ '' x"),
        b(
            2,
            "e\u{0301}",
            &["Ngu\u{0079}\u{0302}n"],
            &[],
            "🙂 日本語 İ",
        ),
    ]);
    for q in ["%", "_", "\\", "\\\\", "'", "日本", "İ", "e\u{0301}", "🙂"] {
        let _ = k.tim(q, &[], 500).unwrap();
        let _ = k.goi_y(q, 6).unwrap();
        let _ = k.nguoi(q, 10).unwrap();
    }
    assert_eq!(k.tim("e", &[], 500).unwrap().ids, vec![2]);
}

/// KD-17: `cargo test -- --ignored --nocapture` (heavy; numbers go in the PR).
#[test]
#[ignore]
fn kd_17_100k_ban_ghi_truy_van_duoi_20ms() {
    let dir = tempfile::tempdir().unwrap();
    let mut k = Kho::mo(dir.path(), "L1", "N1", "tk", &vai()).unwrap();
    let ho = ["Nguyễn", "Trần", "Lê", "Phạm", "Hoàng", "Vũ"];
    let ten = [
        "Văn A", "Thị B", "Tuấn C", "Hùng D", "Hưng E", "Đức F", "Linh G",
    ];
    for dau in (0..100_000).step_by(5000) {
        let lo: Vec<BanGhi> = (dau..dau + 5000)
            .map(|i: i64| {
                let n1 = format!("{} {}", ho[i as usize % 6], ten[i as usize % 7]);
                let n2 = format!("{} {}", ho[(i as usize / 7) % 6], ten[(i as usize / 3) % 7]);
                let cy = format!("khung nhôm số {i} sơn trắng");
                b(i, &format!("D-{i}"), &[&n1], &[&n2], &cy)
            })
            .collect();
        k.ghi_lo(&lo).unwrap();
    }
    let mut cham = vec![];
    for q in ["nguyen tuan", "d-9999", "son trang nhom", "hung le"] {
        for lan in ["lan 1", "lan 2"] {
            let t = std::time::Instant::now();
            let r = k.tim(q, &[], 500).unwrap();
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            println!("tim {q:?} ({lan}): tong {} trong {ms:.1} ms", r.tong);
            if ms >= 20.0 {
                cham.push(format!("{q} ({lan}): {ms:.1} ms"));
            }
        }
    }
    assert!(cham.is_empty(), "over 20 ms: {cham:?}");
}

#[test]
fn kd_07_ten_nguoi_khong_hop_le_bi_bo() {
    let (_d, mut k) = kho_voi(&mau());
    let t = |k: &mut Kho, q: &str, n: &[&str]| {
        let n: Vec<String> = n.iter().map(|s| s.to_string()).collect();
        k.tim(q, &n, 500).unwrap()
    };
    assert!(t(&mut k, "", &["  ", "", "a\nb"]).ids.is_empty());
    assert_eq!(t(&mut k, "", &["  Trần Văn B  "]).ids, vec![1], "trimmed");
    assert_eq!(
        t(&mut k, "b-", &[" "]).ids,
        vec![3],
        "blank names are dropped"
    );
}

#[test]
fn kd_08_so_don_goi_y_dem_ca_kho_khong_chi_mau() {
    // 3500 orders hold the same checker: a 3000-row sample would count at most 3000.
    let lo: Vec<BanGhi> = (1..=3500)
        .map(|i| b(i, &format!("K-{i}"), &[], &["Đức Mẫu"], ""))
        .collect();
    let (_d, mut k) = kho_voi(&lo);
    let r = k.goi_y("duc mau", 6).unwrap();
    assert_eq!((r.len(), r[0].so_don), (1, 3500));
}

#[test]
fn kd_08_chu_y_dang_to_hop_van_tra_cum_co_dau() {
    // Decomposed accents ("o" + U+0302) and a trailing space inside the window.
    let cy = format!(
        "{} khung nho\u{0302}m   {}",
        "a ".repeat(30),
        "b ".repeat(30)
    );
    let (_d, mut k) = kho_voi(&[b(1, "M1", &[], &[], &cy)]);
    let r = gy(&mut k, "nhom", 6);
    assert_eq!(r.len(), 1);
    assert!(r[0].1.contains("nho\u{0302}m"), "{:?}", r[0].1);
    assert!(r[0].1.chars().count() <= 40);
    assert_eq!(r[0].1, r[0].1.trim());
}
