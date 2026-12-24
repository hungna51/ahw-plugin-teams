//! KD-16 and the commands `kho trang-thai`, `kho xoa`; the `chu_y` role (spec G15 điều 10, 11).

use crate::support;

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
    assert_eq!(
        teams_graph::kho::xoa_tai_khoan(&rig.data(), "Nguoi").unwrap(),
        0
    );
}

#[test]
fn kd_16_dang_xuat_tat_ca_xoa_moi_kho() {
    let rig = rig();
    dung_kho(&rig, "AI", 2);
    dung_kho(&rig, "Nguoi", 2);
    let (ok, _, loi) = chay(&rig, &["tab", "tai-khoan", "dang-xuat-tat-ca"]);
    assert!(ok, "{loi}");
    for tk in ["AI", "Nguoi"] {
        assert_eq!(teams_graph::kho::xoa_tai_khoan(&rig.data(), tk).unwrap(), 0);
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

fn dung_tim(rig: &Rig, lo: &[BanGhi]) {
    let mut k = Kho::mo(&rig.data(), "l1", "N1", "AI", &vai_n1()).unwrap();
    k.ghi_lo(lo).unwrap();
}

fn mau() -> Vec<BanGhi> {
    vec![
        BanGhi::moi(1, "A-100", &["Nguyễn Văn A"], &["Lê C"], "gấp", "t"),
        BanGhi::moi(2, "A-200", &["Trần Hùng"], &[], "", "t"),
    ]
}

#[test]
fn kd_cmd_tim_ket_qua_va_co() {
    let rig = rig();
    dung_tim(&rig, &mau());
    let (ok, out, _) = chay_vao(
        &rig,
        &["kho", "tim", "N1", "AI"],
        &json!({"chuoi": "nguyen van"}),
    );
    assert!(ok);
    assert_eq!(out["ids"], json!([1]));
    assert_eq!(out["tong"], 1);
    assert_eq!(out["bi_cat"], false);
    assert_eq!(out["cu"], true, "never updated");
    assert_eq!(
        (out["dang_lap"].as_bool(), out["tam"].as_bool()),
        (Some(true), Some(false))
    );
    // same input under `inputs` (AHW button form) and with `nguoi` and `gioi_han`
    let vao = json!({"inputs": {"chuoi": "a-", "nguoi": ["Trần Hùng"], "gioi_han": 5}});
    let (_, out, _) = chay_vao(&rig, &["kho", "tim", "N1", "AI"], &vao);
    assert_eq!(out["ids"], json!([2]));
    let (_, out, _) = chay_vao(
        &rig,
        &["kho", "tim", "N1", "AI"],
        &json!({"chuoi": "", "gioi_han": 1}),
    );
    assert_eq!(
        (out["ids"].clone(), out["tong"].clone()),
        (json!([]), json!(0))
    );
}

#[test]
fn kd_cmd_tim_chua_co_kho_thi_rong_dang_lap_va_khong_tao_tep() {
    let rig = rig();
    for lenh in ["tim", "goi-y", "nguoi"] {
        let (ok, out, _) = chay_vao(&rig, &["kho", lenh, "N1", "AI"], &json!({"chuoi": "a"}));
        assert!(ok, "{lenh}");
        assert!(out.to_string().contains("[]"), "{out}");
    }
    assert!(!rig.data().join("kho.sqlite").exists());
}

#[test]
fn kd_cmd_goi_y_va_nguoi() {
    let rig = rig();
    dung_tim(&rig, &mau());
    let (ok, out, _) = chay_vao(
        &rig,
        &["kho", "goi-y", "N1", "AI"],
        &json!({"chuoi": "nguyen", "toi_da": 6}),
    );
    assert!(ok);
    assert_eq!(
        out["goi_y"],
        json!([{"loai": "nguoi_lam", "gia_tri": "Nguyễn Văn A", "so_don": 1}])
    );
    assert_eq!(out["dang_lap"], true);
    let (_, out, _) = chay_vao(
        &rig,
        &["kho", "nguoi", "N1", "AI"],
        &json!({"chuoi": "hung"}),
    );
    assert_eq!(out["nguoi"], json!([{"ten": "Trần Hùng", "so_don": 1}]));
}

/// KD-17: whole command (process start, open, search) over 30,000 rows under 200 ms.
#[test]
#[ignore]
fn kd_17_30k_ban_ghi_ca_lenh_duoi_200ms() {
    let rig = rig();
    let lo: Vec<BanGhi> = (0..30_000)
        .map(|i| {
            BanGhi::moi(
                i,
                &format!("D-{i}"),
                &[&format!("Nguyễn Văn {}", i % 50)],
                &[&format!("Lê Thị {}", i % 30)],
                &format!("khung nhôm số {i} sơn trắng"),
                "t",
            )
        })
        .collect();
    for c in lo.chunks(5000) {
        dung_tim(&rig, c);
    }
    // warm the file cache once, then time a fresh process
    let q = json!({"chuoi": "nguyen van 7 son"});
    chay_vao(&rig, &["kho", "tim", "N1", "AI"], &q);
    let t = std::time::Instant::now();
    let (ok, out, _) = chay_vao(&rig, &["kho", "tim", "N1", "AI"], &q);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    println!("kho tim (30000 don, tong {}): {ms:.0} ms", out["tong"]);
    assert!(ok);
    assert!(ms < 200.0, "{ms} ms");
}
