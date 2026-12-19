//! I-TD-* (`specs/g14v2-b1-tests.md`): the Orders tab as data: column definitions, the built-in
//! and saved views. (Rows, CAML and the cursor are I-TD-02..08 and 11 of the next change.)
//! Written before the code. All names, hosts and ids are invented.

mod support;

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
            f("TT", "Choice", json!({"Title": "Trạng thái", "Choices": ["A", "B", "Đã hoàn thành"]})),
            f("LOAI", "MultiChoice", json!({"Title": "Loại", "Choices": ["L1", "L2"]})),
            f("HAN", "DateTime", json!({"Title": "Hạn", "DisplayFormat": 0})),
            f("NL", "User", json!({"Title": "Người làm"})),
            f("NC", "UserMulti", json!({"Title": "Người check", "AllowMultipleValues": true})),
            f("SL", "Number", json!({"Title": "Số tấm"})),
            f("CY", "Note", json!({"Title": "Chú ý"})),
        ]}),
    )
}

fn base() -> Vec<Route> {
    vec![
        support::hanh_dong::token_ok(),
        route(CONTENTTYPES, "200 OK", json!({"value": []})),
        fields(),
        route(
            VIEWS,
            "200 OK",
            json!({"value": [{"Id": "v1", "Title": "Mặc định", "DefaultView": true, "Hidden": false,
                "ViewType": "HTML", "ViewQuery": "", "ViewFields": {"Items": ["LinkTitle", "TT", "HAN"]}}]}),
        ),
    ]
}

fn start(mut rs: Vec<Route>) -> (FakeServer, support::Rig) {
    let mut all = base();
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
    let out = child.wait_with_output().unwrap();
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains("SECRET-TOKEN")
            && !String::from_utf8_lossy(&out.stderr).contains("SECRET-TOKEN"),
        "token leaked"
    );
    out
}

fn run(rig: &support::Rig, sv: &FakeServer, args: &[&str], stdin: &Value) -> Value {
    let out = run_raw(rig, sv, args, stdin);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn loi(rig: &support::Rig, sv: &FakeServer, args: &[&str], stdin: &Value) -> String {
    let out = run_raw(rig, sv, args, stdin);
    assert!(!out.status.success(), "should fail");
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn don(rig: &support::Rig, sv: &FakeServer, tv: Value) -> Value {
    run(
        rig,
        sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}, "truy_van": tv}),
    )
}

fn luu(rig: &support::Rig, sv: &FakeServer, st: Value) -> Result<Value, String> {
    let mut st = st;
    st["inputs"] = json!({"nguon": "N1"});
    let out = run_raw(rig, sv, &["tab", "che-do-xem-luu"], &st);
    if out.status.success() {
        Ok(serde_json::from_slice(&out.stdout).unwrap())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}

/// The `ViewXml` of the last render request.
fn render(rows: Vec<Value>) -> Route {
    route(RENDER, "200 OK", json!({"Row": rows}))
}

fn r(id: &str, tt: &str) -> Value {
    json!({"ID": id, "Title": format!("AB-{id}"), "TT": tt, "HAN": "2099-01-05T00:00:00Z"})
}

#[test]
fn i_td_01_the_first_page_has_the_column_definitions_read_from_sharepoint() {
    let (sv, rig) = start(vec![render(vec![r("1", "A")])]);
    let v = don(&rig, &sv, json!({}));
    assert_eq!(v["view"], "bang_don");
    let cot = |n: &str| {
        v["cot"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["ten"] == n)
            .unwrap()
            .clone()
    };
    assert_eq!(cot("TT")["kieu"], "choice");
    assert_eq!(cot("TT")["nhieu"], false);
    let tt = cot("TT");
    let lc: Vec<&str> = tt["lua_chon"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["gia_tri"].as_str().unwrap())
        .collect();
    assert_eq!(lc, ["A", "B", "Đã hoàn thành"]);
    assert!(cot("TT")["lua_chon"][0]["mau"].is_string());
    assert_eq!(
        (cot("LOAI")["kieu"].clone(), cot("LOAI")["nhieu"].clone()),
        (json!("multichoice"), json!(true))
    );
    assert_eq!(
        (cot("NL")["kieu"].clone(), cot("NL")["nhieu"].clone()),
        (json!("person"), json!(false))
    );
    assert_eq!(
        (cot("NC")["kieu"].clone(), cot("NC")["nhieu"].clone()),
        (json!("person"), json!(true))
    );
    assert_eq!(cot("HAN")["kieu"], "date");
    assert_eq!(cot("SL")["kieu"], "number");
    assert_eq!(cot("CY")["kieu"], "multiline");
    assert_eq!(cot("Title")["ten_hien"], "Mã đơn");
    assert!(cot("Title").get("lua_chon").is_none());
}

#[test]
fn i_td_09_bad_columns_and_values_are_refused_before_anything_is_asked() {
    let (sv, rig) = start(vec![render(vec![])]);
    let cases = [
        (json!({"loc": {"XX": ["a"]}}), "không có cột `XX`"),
        (
            json!({"loc": {"TT": {"tuong_doi": "qua_han"}}}),
            "chỉ dùng cho cột ngày",
        ),
        (json!({"loc": {"TT": ["@Me"]}}), "chỉ dùng cho cột người"),
        (json!({"loc": {"HAN": ["31/12/2099"]}}), "không phải ngày"),
        (json!({"sap_xep": {"cot": "XX"}}), "không có cột `XX`"),
        (
            json!({"nhom": [{"cot": "TT"}, {"cot": "HAN"}, {"cot": "NL"}]}),
            "tối đa 2",
        ),
    ];
    for (tv, mong) in cases {
        let e = loi(
            &rig,
            &sv,
            &["tab", "don"],
            &json!({"truy_van": tv, "inputs": {"nguon": "N1"}}),
        );
        assert!(e.contains(mong), "{tv}: {e}");
    }
    assert!(!sv.requests().iter().any(|r| r.starts_with(RENDER)));
}

#[test]
fn i_td_10_the_built_in_views_are_all_and_tien_do_and_tien_do_groups_by_the_deadline_role() {
    let (sv, rig) = start(vec![]);
    let v = don(&rig, &sv, json!({"che_do_xem": "Tiến độ"}));
    let ds = v["ds_che_do_xem"].as_array().unwrap();
    let ten: Vec<&str> = ds.iter().map(|x| x["ten"].as_str().unwrap()).collect();
    assert_eq!(ten, ["ALL", "Tiến độ"]);
    assert!(ds.iter().all(|x| x["co_san"] == true));
    // The role of the deadline in the invented source is the column `HAN`.
    assert_eq!(v["ap_dung"]["nhom"], json!([{"cot": "HAN"}]));
    assert_eq!(ds[0]["ba"]["nhom"], json!([]));
    assert_eq!(ds[1]["ba"]["nhom"], json!([{"cot": "HAN"}]));
    assert_eq!(ds[1]["ba"]["sap_xep"], Value::Null);
}

#[test]
fn i_td_12_a_saved_view_keeps_the_triple_and_can_be_renamed_and_deleted() {
    let (sv, rig) = start(vec![render(vec![r("1", "A")])]);
    let tv = json!({"nhom": [{"cot": "TT"}], "sap_xep": {"cot": "HAN", "giam": true}, "loc": {"TT": ["A"]}});
    let ds = luu(
        &rig,
        &sv,
        json!({"thao_tac": "luu", "ten": "Việc gấp", "truy_van": tv}),
    )
    .unwrap();
    assert_eq!(ds["ds_che_do_xem"][2]["ten"], "Việc gấp");
    assert_eq!(ds["ds_che_do_xem"][2]["co_san"], false);
    assert_eq!(ds["ds_che_do_xem"][2]["ba"]["loc"], json!({"TT": ["A"]}));
    // Choosing it applies the triple again; a key sent with the query wins over the saved one.
    let v = don(&rig, &sv, json!({"che_do_xem": "Việc gấp"}));
    assert_eq!(v["ap_dung"]["loc"], json!({"TT": ["A"]}));
    assert_eq!(v["ap_dung"]["nhom"], json!([{"cot": "TT"}]));
    assert_eq!(v["che_do_xem"], "Việc gấp");
    let v = don(
        &rig,
        &sv,
        json!({"che_do_xem": "Việc gấp", "nhom": [], "loc": {}}),
    );
    assert_eq!(v["ap_dung"]["nhom"], json!([]));
    assert_eq!(v["ap_dung"]["loc"], json!({}));
    // The write is on this machine only.
    assert!(
        sv.requests().iter().all(|r| !r.starts_with("PATCH")
            && !r.starts_with("MERGE")
            && !r.starts_with("DELETE"))
    );

    let ds = luu(
        &rig,
        &sv,
        json!({"thao_tac": "doi_ten", "ten": "Việc gấp", "ten_moi": "Gấp"}),
    )
    .unwrap();
    assert_eq!(ds["ds_che_do_xem"][2]["ten"], "Gấp");
    let ds = luu(&rig, &sv, json!({"thao_tac": "xoa", "ten": "Gấp"})).unwrap();
    assert_eq!(ds["ds_che_do_xem"].as_array().unwrap().len(), 2);
    let v = don(&rig, &sv, json!({"che_do_xem": "Gấp"}));
    assert!(
        v["ghi_chu"][0]
            .as_str()
            .unwrap()
            .contains("Không còn chế độ xem `Gấp`")
    );
    assert_eq!(v["che_do_xem"], "ALL");
}

#[test]
fn i_td_13_names_are_checked_and_a_bad_save_changes_nothing() {
    let (sv, rig) = start(vec![]);
    let tv = json!({"nhom": [{"cot": "TT"}]});
    luu(
        &rig,
        &sv,
        json!({"thao_tac": "luu", "ten": "Một", "truy_van": tv}),
    )
    .unwrap();
    let truoc = std::fs::read_to_string(rig.data().join("che-do-xem.json")).unwrap();
    let dai = "x".repeat(81);
    for (ten, mong) in [
        ("", "tên"),
        ("mot", "trùng"),
        ("all", "trùng"),
        ("Tiến độ", "trùng"),
        (dai.as_str(), "80"),
    ] {
        let e = luu(
            &rig,
            &sv,
            json!({"thao_tac": "luu", "ten": ten, "truy_van": tv}),
        )
        .unwrap_err();
        assert!(e.to_lowercase().contains(mong), "{ten}: {e}");
    }
    let e = luu(
        &rig,
        &sv,
        json!({"thao_tac": "luu", "ten": "Hai", "truy_van": {"nhom": [{"cot": "XX"}]}}),
    )
    .unwrap_err();
    assert!(e.contains("không có cột `XX`"));
    for t in ["doi_ten", "xoa"] {
        let e = luu(
            &rig,
            &sv,
            json!({"thao_tac": t, "ten": "ALL", "ten_moi": "Z"}),
        )
        .unwrap_err();
        assert!(e.contains("có sẵn"), "{e}");
    }
    assert_eq!(
        std::fs::read_to_string(rig.data().join("che-do-xem.json")).unwrap(),
        truoc
    );
}

#[test]
fn i_td_14_a_corrupt_saved_file_is_reported_and_left_alone() {
    let (sv, rig) = start(vec![render(vec![r("1", "A")])]);
    std::fs::write(rig.data().join("che-do-xem.json"), "{ not json").unwrap();
    let v = don(&rig, &sv, json!({}));
    assert!(
        v["ghi_chu"][0]
            .as_str()
            .unwrap()
            .contains("che-do-xem.json")
    );
    let e = luu(
        &rig,
        &sv,
        json!({"thao_tac": "luu", "ten": "X", "truy_van": {}}),
    )
    .unwrap_err();
    assert!(e.contains("che-do-xem.json"));
    assert_eq!(
        std::fs::read_to_string(rig.data().join("che-do-xem.json")).unwrap(),
        "{ not json"
    );
}

#[test]
fn i_td_15_the_tab_uses_the_default_account_and_ignores_a_tai_khoan_input() {
    let (sv, rig) = start(vec![render(vec![r("1", "A")])]);
    let tep = rig.data().join("accounts.json");
    let mut so = rig.json(tep.clone());
    so["mac_dinh_workflow"] = json!("Nguoi");
    std::fs::write(&tep, so.to_string()).unwrap();
    run(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1", "tai_khoan": "AI"}, "truy_van": {}}),
    );
    // Both accounts refresh a token at the fake server; the one asked is the default account.
    let yc = sv.requests().join("\n");
    assert!(
        yc.contains("SECRET-TOKEN-NGUOI-91bc") && !yc.contains("SECRET-TOKEN-AI-7f3a"),
        "{yc}"
    );
    // Neither the new nor the old screen offers an account to choose.
    let cu = run(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}}),
    );
    assert!(!cu.to_string().contains("tai_khoan\""), "{cu}");
}
