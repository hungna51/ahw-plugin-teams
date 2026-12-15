//! Sources and column roles (task P6; library part of I-WF-07 and I-GD-08).

use teams_graph::loc::BoLoc;
use teams_graph::nguon::{Nguon, SoNguon, Vai};

fn nguon(ten: &str, vai: &[(Vai, &str)]) -> Nguon {
    Nguon {
        ten: ten.into(),
        nhom_id: "g1".into(),
        kenh_id: "k1".into(),
        site_id: "s1".into(),
        list_id: "l1".into(),
        list_url: "https://contoso.sharepoint.com/sites/A/Lists/B".into(),
        vai: vai.iter().map(|(v, c)| (*v, c.to_string())).collect(),
    }
}

fn so() -> SoNguon {
    let du = [
        (Vai::TrangThai, "TT"),
        (Vai::Han, "HAN"),
        (Vai::NguoiLam, "NL"),
        (Vai::NguoiCheck, "NC"),
        (Vai::DoKho, "DK"),
    ];
    let mut so = SoNguon::default();
    so.them(nguon("N1", &du)).unwrap();
    so.them(nguon("N2", &du[..4])).unwrap();
    so
}

#[test]
fn sources_file_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        SoNguon::doc(dir.path()).unwrap(),
        SoNguon::default(),
        "no file yet: no sources"
    );
    so().ghi(dir.path()).unwrap();
    assert_eq!(SoNguon::doc(dir.path()).unwrap(), so());
    let tep = std::fs::read_to_string(dir.path().join("sources.json")).unwrap();
    assert!(
        tep.contains(r#""do_kho": "DK""#),
        "roles are stored by name: {tep}"
    );
}

#[test]
fn i_wf_07_unknown_source_lists_the_sources() {
    let loi = so().tim("Khong").unwrap_err();
    assert!(
        loi.contains("`Khong`") && loi.contains("N1") && loi.contains("N2"),
        "{loi}"
    );
    assert!(
        SoNguon::default()
            .tim("N1")
            .unwrap_err()
            .contains("tab Thiết lập")
    );
}

#[test]
fn i_wf_07_missing_role_names_source_and_role() {
    let so = so();
    assert_eq!(so.tim("N1").unwrap().cot(Vai::DoKho).unwrap(), "DK");
    let loi = so.tim("N2").unwrap().cot(Vai::DoKho).unwrap_err();
    assert!(loi.contains("`N2`") && loi.contains("độ khó"), "{loi}");
}

#[test]
fn filter_on_an_unassigned_role_is_refused() {
    let so = so();
    let loc = BoLoc {
        trang_thai: vec!["A".into()],
        do_kho: vec!["1".into()],
        ..Default::default()
    };
    assert!(so.tim("N1").unwrap().kiem_bo_loc(&loc).is_ok());
    let loi = so.tim("N2").unwrap().kiem_bo_loc(&loc).unwrap_err();
    assert!(loi.contains("`N2`") && loi.contains("độ khó"), "{loi}");
    assert!(
        so.tim("N2")
            .unwrap()
            .kiem_bo_loc(&BoLoc {
                trang_thai: vec!["A".into()],
                ..Default::default()
            })
            .is_ok()
    );
}

#[test]
fn roles_become_the_columns_the_parser_reads() {
    let chinh = so().tim("N2").unwrap().cot_chinh();
    assert_eq!(chinh.trang_thai.as_deref(), Some("TT"));
    assert_eq!(chinh.han.as_deref(), Some("HAN"));
    assert_eq!(chinh.trien_khai.as_deref(), Some("NL"));
    assert_eq!(chinh.check.as_deref(), Some("NC"));
    assert_eq!(chinh.do_kho, None);
}

#[test]
fn i_gd_08_add_rename_remove() {
    let mut so = so();
    assert!(
        so.them(nguon("N1", &[])).unwrap_err().contains("`N1`"),
        "a name in use is refused"
    );
    assert!(so.them(nguon("  ", &[])).is_err(), "a name is required");

    so.doi_ten("N2", "Kênh B").unwrap();
    assert!(so.tim("N2").is_err());
    assert_eq!(so.tim("Kênh B").unwrap().list_id, "l1");
    assert!(so.doi_ten("Kênh B", "N1").unwrap_err().contains("`N1`"));
    assert!(so.doi_ten("Khong", "X").is_err());

    so.gan_vai("Kênh B", Vai::DoKho, Some("DK2")).unwrap();
    assert_eq!(so.tim("Kênh B").unwrap().cot(Vai::DoKho).unwrap(), "DK2");
    so.gan_vai("Kênh B", Vai::DoKho, None).unwrap();
    assert!(so.tim("Kênh B").unwrap().cot(Vai::DoKho).is_err());

    so.xoa("N1").unwrap();
    assert!(so.xoa("N1").is_err());
    assert_eq!(so.nguon.len(), 1);
}

#[test]
fn role_names() {
    assert_eq!("nguoi_check".parse::<Vai>(), Ok(Vai::NguoiCheck));
    assert!(
        "phu_trach"
            .parse::<Vai>()
            .unwrap_err()
            .contains("trang_thai"),
        "the error lists the valid names"
    );
}
