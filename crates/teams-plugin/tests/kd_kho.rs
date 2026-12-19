//! KD-16 and the commands `kho trang-thai`, `kho xoa`; the `chu_y` role (spec G15 điều 10, 11).

mod support;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::process::Stdio;
use support::{FakeServer, Rig, TOKEN_AI, route};
use teams_graph::kho::{BanGhi, Kho};
use teams_graph::nguon::Vai;

fn chay(rig: &Rig, args: &[&str]) -> (bool, Value, String) {
    chay_vao(rig, args, &json!({}))
}

fn chay_vao(rig: &Rig, args: &[&str], vao: &Value) -> (bool, Value, String) {
    chay_url(rig, args, vao, "http://127.0.0.1:1")
}

fn chay_url(rig: &Rig, args: &[&str], vao: &Value, url: &str) -> (bool, Value, String) {
    let mut con = rig
        .command()
        .args(args)
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", url)
        .env("AHW_TEAMS_GRAPH_URL", url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    con.stdin
        .take()
        .unwrap()
        .write_all(vao.to_string().as_bytes())
        .unwrap();
    let ra = con.wait_with_output().unwrap();
    let out = serde_json::from_slice(&ra.stdout).unwrap_or(Value::Null);
    (
        ra.status.success(),
        out,
        String::from_utf8_lossy(&ra.stderr).into_owned(),
    )
}

/// Same role map as `seed_sources` gives source `N1`, as far as the store cares.
fn vai_n1() -> BTreeMap<Vai, String> {
    BTreeMap::from([
        (Vai::NguoiLam, "NL".to_string()),
        (Vai::NguoiCheck, "NC".to_string()),
    ])
}

fn dung_kho(rig: &Rig, tai_khoan: &str, so_don: i64) {
    let mut k = Kho::mo(&rig.data(), "l1", "N1", tai_khoan, &vai_n1()).unwrap();
    let lo: Vec<BanGhi> = (1..=so_don)
        .map(|i| BanGhi::moi(i, &format!("Z-{i}"), &["Nguyễn Văn A"], &[], "", "t"))
        .collect();
    k.ghi_lo(&lo).unwrap();
}

fn rig() -> Rig {
    let rig = Rig::new();
    rig.seed_sources("http://127.0.0.1:1");
    rig
}

#[test]
fn kd_cmd_trang_thai_chua_co_kho_thi_bang_khong_va_khong_tao_tep() {
    let rig = rig();
    let (ok, out, _) = chay(&rig, &["kho", "trang-thai", "N1", "AI"]);
    assert!(ok);
    assert_eq!(
        out,
        json!({"so_don": 0, "cap_nhat": null, "dang_lap": false, "kich_thuoc": 0})
    );
    assert!(!rig.data().join("kho.sqlite").exists());
}

#[test]
fn kd_cmd_trang_thai_va_xoa() {
    let rig = rig();
    dung_kho(&rig, "AI", 3);
    dung_kho(&rig, "Nguoi", 2);
    let (ok, out, _) = chay(&rig, &["kho", "trang-thai", "N1", "AI"]);
    assert!(ok);
    assert_eq!(
        (out["so_don"].as_i64(), out["dang_lap"].as_bool()),
        (Some(3), Some(true))
    );
    assert!(out["kich_thuoc"].as_u64().unwrap() > 0);
    let (ok, out, _) = chay(&rig, &["kho", "xoa", "N1", "AI"]);
    assert!(ok);
    assert_eq!(out, json!({"da_xoa": 3}));
    let (_, out, _) = chay(&rig, &["kho", "trang-thai", "N1", "AI"]);
    assert_eq!(out["so_don"], 0);
    let (_, out, _) = chay(&rig, &["kho", "trang-thai", "N1", "Nguoi"]);
    assert_eq!(out["so_don"], 2, "the other account keeps its store");
}

#[test]
fn kd_cmd_mac_dinh_la_tai_khoan_workflow() {
    let rig = rig();
    dung_kho(&rig, "AI", 1);
    let (ok, out, _) = chay(&rig, &["kho", "trang-thai"]);
    assert!(ok);
    assert_eq!(out["so_don"], 1);
}

#[test]
fn kd_cmd_loi_tieng_viet_khong_lo_token_hay_duong_dan() {
    let rig = rig();
    for args in [
        vec!["kho", "trang-thai", "N1", "KhongCo"],
        vec!["kho", "trang-thai", "KhongCo"],
        vec!["kho", "bay-ba"],
        vec!["kho"],
    ] {
        let (ok, _, loi) = chay(&rig, &args);
        assert!(!ok, "{args:?}");
        assert!(!loi.is_empty() && !loi.contains(TOKEN_AI), "{loi}");
        assert!(!loi.contains(rig.dir.path().to_str().unwrap()), "{loi}");
    }
    let (_, _, loi) = chay(&rig, &["kho", "trang-thai", "N1", "KhongCo"]);
    assert!(loi.contains("Không có tài khoản"), "{loi}");
}

#[test]
fn kd_16_dang_xuat_xoa_kho_cua_tai_khoan_do() {
    let rig = rig();
    dung_kho(&rig, "AI", 2);
    dung_kho(&rig, "Nguoi", 2);
    let (ok, _, loi) = chay(&rig, &["tab", "tai-khoan", "dang-xuat", "Nguoi"]);
    assert!(ok, "{loi}");
    let (_, out, _) = chay(&rig, &["kho", "trang-thai", "N1", "AI"]);
    assert_eq!(out["so_don"], 2);
    let con_lai: Kho = Kho::mo(&rig.data(), "l1", "N1", "Nguoi", &vai_n1()).unwrap();
    assert_eq!(con_lai.trang_thai().unwrap().so_don, 0);
}

#[test]
fn kd_16_dang_xuat_tat_ca_xoa_moi_kho() {
    let rig = rig();
    dung_kho(&rig, "AI", 2);
    dung_kho(&rig, "Nguoi", 2);
    let (ok, _, loi) = chay(&rig, &["tab", "tai-khoan", "dang-xuat-tat-ca"]);
    assert!(ok, "{loi}");
    for tk in ["AI", "Nguoi"] {
        let k = Kho::mo(&rig.data(), "l1", "N1", tk, &vai_n1()).unwrap();
        assert_eq!(k.trang_thai().unwrap().so_don, 0);
    }
}

#[test]
fn kd_vai_chu_y_co_trong_tat_ca_va_trong_giao_dien_thiet_lap() {
    assert_eq!(Vai::TAT_CA.len(), 6);
    assert_eq!(Vai::ChuY.ten(), "chu_y");
    assert_eq!(Vai::ChuY.to_string(), "chú ý");
    assert_eq!("chu_y".parse::<Vai>(), Ok(Vai::ChuY));
    // The setup tab assigns it like any role and keeps it in sources.json.
    let rig = rig();
    let sv = FakeServer::start(vec![
        route(
            "GET /v1.0/sites/s1/lists/l1/columns",
            "200 OK",
            json!({"value": [{"name": "CY", "displayName": "Chú ý", "text": {}}]}),
        ),
        route(
            "POST /tenant/oauth2/v2.0/token",
            "200 OK",
            json!({"access_token": "ACC", "refresh_token": "R", "expires_in": 3600, "scope": "User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All Sites.Read.All"}),
        ),
    ]);
    let vao = json!({"inputs": {"nguon": "N1", "chu_y": "CY"}});
    let (ok, _, loi) = chay_url(&rig, &["tab", "thiet-lap", "gan-vai"], &vao, &sv.url);
    assert!(ok, "{loi}");
    assert_eq!(
        rig.json(rig.data().join("sources.json"))["nguon"][0]["vai"]["chu_y"],
        "CY"
    );
}
