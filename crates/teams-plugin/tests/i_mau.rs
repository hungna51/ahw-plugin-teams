//! Integration tests for row colour rules per view (spec `mau-dong-theo-che-do-xem`).
//! All names, hosts and ids are invented.

use crate::support;

use serde_json::{Value, json};
use std::io::Write;
use std::process::{Output, Stdio};
use support::{FakeServer, Route, route};

const VIEWS: &str = "GET /sites/A/_api/web/lists(guid'l1')/views";
const FIELDS: &str = "GET /sites/A/_api/web/lists(guid'l1')/fields";
const CONTENTTYPES: &str = "GET /sites/A/_api/web/lists(guid'l1')/contenttypes";
const RENDER: &str = "POST /sites/A/_api/web/lists(guid'l1')/RenderListDataAsStream";

fn fields() -> Route {
    let f = |n: &str, t: &str, extra: Value| {
        let mut v = json!({"InternalName": n, "Title": n.to_lowercase(), "TypeAsString": t, "Hidden": false});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    route(
        FIELDS,
        "200 OK",
        json!({"value": [
            f("Title", "Text", json!({"Title": "Mã đơn"})),
            f("TT", "Choice", json!({"Title": "Trạng thái", "Choices": ["A", "B", "Đang triển khai"]})),
            f("LOAI", "MultiChoice", json!({"Title": "Loại", "Choices": ["L1", "L2"]})),
            f("HAN", "DateTime", json!({"Title": "Hạn", "DisplayFormat": 0})),
            f("NL", "User", json!({"Title": "Người làm"})),
            f("SL", "Number", json!({"Title": "Số tấm"})),
            f("CY", "Note", json!({"Title": "Chú ý"})),
        ]}),
    )
}

fn views_with_sp_color() -> Route {
    let bt = json!({
        "operator": ":",
        "operands": [
            {"operator": "==", "operands": ["[$TT]", "A"]},
            "sp-css-backgroundColor-BgGold",
            ""
        ]
    });
    let fmt = json!({ "additionalRowClass": bt }).to_string();
    route(
        VIEWS,
        "200 OK",
        json!({"value": [{
            "Id": "v1",
            "Title": "Mặc định",
            "DefaultView": true,
            "Hidden": false,
            "ViewType": "HTML",
            "ViewQuery": "",
            "ViewFields": {"Items": ["LinkTitle", "TT", "HAN"]},
            "CustomFormatter": fmt,
        }]}),
    )
}

fn start(mut rs: Vec<Route>) -> (FakeServer, support::Rig) {
    let mut all = vec![
        support::hanh_dong::token_ok(),
        route(CONTENTTYPES, "200 OK", json!({"value": []})),
        fields(),
        views_with_sp_color(),
    ];
    all.append(&mut rs);
    let sv = FakeServer::start(all);
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);
    (sv, rig)
}

fn run_raw(rig: &support::Rig, sv: &FakeServer, args: &[&str], stdin: &Value) -> Output {
    let mut child = rig
        .command()
        .args(args)
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.to_string().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn luu(rig: &support::Rig, sv: &FakeServer, mut stdin: Value) -> Result<Value, String> {
    stdin["inputs"] = json!({"nguon": "N1"});
    let out = run_raw(rig, sv, &["tab", "che-do-xem-luu"], &stdin);
    if out.status.success() {
        Ok(serde_json::from_slice(&out.stdout).unwrap())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn don(rig: &support::Rig, sv: &FakeServer, tv: Value) -> Value {
    let out = run_raw(
        rig,
        sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}, "truy_van": tv}),
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn xml_cuoi(sv: &FakeServer) -> String {
    let yc = sv
        .requests()
        .into_iter()
        .rev()
        .find(|r| r.starts_with(RENDER))
        .expect("render");
    let than: Value = serde_json::from_str(yc.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    than["parameters"]["ViewXml"].as_str().unwrap().to_string()
}

#[test]
fn i_mau_01_rules_replace_sharepoint_color_and_load_hidden_column() {
    let rows = json!({"Row": [
        {"ID": "1", "LinkTitle": "D1", "TT": "A", "HAN": "20/12/2026", "CY": "Gấp lắm"},
        {"ID": "2", "LinkTitle": "D2", "TT": "A", "HAN": "20/12/2026", "CY": "Bình thường"},
    ]});
    let (sv, rig) = start(vec![route(RENDER, "200 OK", rows)]);

    // Without rules, SharePoint formatter colours TT == 'A'.
    let v0 = don(&rig, &sv, json!({}));
    assert!(v0["dong"][0].get("color").is_some());
    assert!(v0["dong"][1].get("color").is_some());

    // Save rules on ALL including hidden column CY.
    let ds = luu(
        &rig,
        &sv,
        json!({
            "thao_tac": "mau_ghi",
            "ten": "ALL",
            "mau": [
                {"cot": "CY", "dieu_kien": "chua", "gia_tri": "gap", "mau": "#f4b6b6"}
            ]
        }),
    )
    .unwrap();
    assert_eq!(ds["ds_che_do_xem"][0]["mau"][0]["mau"], "#F4B6B6");

    let v1 = don(&rig, &sv, json!({}));
    // Hidden column CY was requested in ViewFields, but NOT shown in cot_hien.
    assert!(xml_cuoi(&sv).contains("<FieldRef Name=\"CY\"/>"));
    assert!(!v1["cot_hien"].as_array().unwrap().contains(&json!("CY")));
    // First row matches rule; second row does NOT match and ignores SharePoint formatter.
    assert_eq!(v1["dong"][0]["color"], "#F4B6B6");
    assert!(v1["dong"][1].get("color").is_none());
}

#[test]
fn i_mau_02_save_copies_rules_rename_keeps_delete_drops_and_missing_col_flagged() {
    let (sv, rig) = start(vec![route(
        RENDER,
        "200 OK",
        json!({"Row": [{"ID": "1", "LinkTitle": "D1", "TT": "B"}]}),
    )]);
    let rules = json!([{"cot": "TT", "dieu_kien": "bang", "gia_tri": "B", "mau": "#B6D8F4"}]);

    // Save new view carrying rules (spec 4.5a).
    let ds = luu(
        &rig,
        &sv,
        json!({
            "thao_tac": "luu",
            "ten": "Gấp",
            "truy_van": {"nhom": [], "sap_xep": null, "loc": {}},
            "mau": rules,
        }),
    )
    .unwrap();
    assert_eq!(ds["ds_che_do_xem"][1]["mau"].as_array().unwrap().len(), 1);

    // Rename keeps rules.
    let ds = luu(
        &rig,
        &sv,
        json!({"thao_tac": "doi_ten", "ten": "Gấp", "ten_moi": "Siêu gấp"}),
    )
    .unwrap();
    assert_eq!(ds["ds_che_do_xem"][1]["ten"], "Siêu gấp");
    assert_eq!(ds["ds_che_do_xem"][1]["mau"][0]["mau"], "#B6D8F4");

    // Inject a missing column rule directly into the file -> skipped when colouring and flagged `khong_con: true`.
    let tep = rig.data().join("che-do-xem.json");
    let mut so: Value = serde_json::from_str(&std::fs::read_to_string(&tep).unwrap()).unwrap();
    let list_id = so["danh_sach"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    so["danh_sach"][&list_id][0]["mau"]
        .as_array_mut()
        .unwrap()
        .insert(
            0,
            json!({"cot": "DA_XOA", "dieu_kien": "bang", "gia_tri": "x", "mau": "#000000"}),
        );
    std::fs::write(&tep, so.to_string()).unwrap();

    let v = don(&rig, &sv, json!({"che_do_xem": "Siêu gấp"}));
    assert_eq!(v["dong"][0]["color"], "#B6D8F4");
    assert_eq!(v["ds_che_do_xem"][1]["mau"][0]["khong_con"], true);

    // Delete drops rules.
    let ds = luu(&rig, &sv, json!({"thao_tac": "xoa", "ten": "Siêu gấp"})).unwrap();
    assert_eq!(ds["ds_che_do_xem"].as_array().unwrap().len(), 1);
}

#[test]
fn i_mau_03_invalid_rules_and_corrupt_file_change_nothing() {
    let (sv, rig) = start(vec![]);
    let bad_hex = json!([{"cot": "TT", "dieu_kien": "bang", "gia_tri": "A", "mau": "not-hex"}]);
    assert!(
        luu(
            &rig,
            &sv,
            json!({"thao_tac": "mau_ghi", "ten": "ALL", "mau": bad_hex}),
        )
        .is_err()
    );
    let wrong_kind = json!([{"cot": "HAN", "dieu_kien": "bang", "gia_tri": "A", "mau": "#112233"}]);
    assert!(
        luu(
            &rig,
            &sv,
            json!({"thao_tac": "mau_ghi", "ten": "ALL", "mau": wrong_kind}),
        )
        .is_err()
    );
    assert!(!rig.data().join("che-do-xem.json").exists());

    std::fs::write(rig.data().join("che-do-xem.json"), "{ broken").unwrap();
    let ok = json!([{"cot": "TT", "dieu_kien": "bang", "gia_tri": "A", "mau": "#112233"}]);
    let e = luu(
        &rig,
        &sv,
        json!({"thao_tac": "mau_ghi", "ten": "ALL", "mau": ok}),
    )
    .unwrap_err();
    assert!(e.contains("che-do-xem.json"), "{e}");
    assert_eq!(
        std::fs::read_to_string(rig.data().join("che-do-xem.json")).unwrap(),
        "{ broken"
    );
}
