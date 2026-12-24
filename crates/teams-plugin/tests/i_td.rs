//! I-TD-* (`specs/g14v2-b1-tests.md`): the Orders tab as data. Group, sort and filter go to
//! SharePoint as CAML; the plugin sends column definitions, rows, group rows and a cursor.
//! Written before the code. All names, hosts and ids are invented.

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
    run_raw_env(rig, sv, args, stdin, &[])
}

fn run_raw_env(
    rig: &support::Rig,
    sv: &FakeServer,
    args: &[&str],
    stdin: &Value,
    env: &[(&str, &str)],
) -> Output {
    let mut child = rig
        .command()
        .envs(env.iter().copied())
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

fn render(rows: Vec<Value>) -> Route {
    route(RENDER, "200 OK", json!({"Row": rows}))
}

fn r(id: &str, tt: &str) -> Value {
    json!({"ID": id, "Title": format!("AB-{id}"), "TT": tt, "HAN": "2099-01-05T00:00:00Z"})
}

fn dong(v: &Value) -> &Vec<Value> {
    v["dong"].as_array().unwrap()
}

#[test]
fn i_td_01_the_first_page_has_the_column_definitions_read_from_sharepoint() {
    let (sv, rig) = start(vec![render(vec![r("1", "A")])]);
    let v = don(&rig, &sv, json!({}));
    assert_eq!(v["view"], "bang_don");
    // AHW keeps a copy of the screen per account.
    assert!(v["tai_khoan_id"].as_str().is_some_and(|t| !t.is_empty()));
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
fn i_td_02_all_is_everything_newest_first_with_no_group_rows() {
    let render = route(
        RENDER,
        "200 OK",
        json!({"Row": [r("2", "A"), r("1", "B")], "LastRow": [{"ID": "x", "ID.COUNT": "2"}]}),
    );
    let (sv, rig) = start(vec![render]);
    let v = don(&rig, &sv, json!({"che_do_xem": "ALL"}));
    let x = xml_cuoi(&sv);
    assert!(!x.contains("<Where>") && !x.contains("<GroupBy"), "{x}");
    assert!(x.contains("<OrderBy><FieldRef Name=\"Created\" Ascending=\"FALSE\"/></OrderBy>"));
    assert!(x.contains("<RowLimit Paged=\"TRUE\">100</RowLimit>"));
    assert_eq!(v["che_do_xem"], "ALL");
    assert!(v.get("nhom").is_none());
    assert!(
        dong(&v)
            .iter()
            .all(|d| d.get("group").is_none() && d.get("nhom").is_none())
    );
    assert_eq!(dong(&v).len(), 2);
    assert_eq!(dong(&v)[0]["id"], "2");
    assert_eq!(v["tong"], 2);
    assert_eq!(v["has_more"], false);
    assert_eq!(v["columns"], json!(["Mã đơn", "Trạng thái", "Hạn"]));
    assert_eq!(v["cot_hien"], json!(["LinkTitle", "TT", "HAN"]));
}

#[test]
fn i_td_03_a_next_page_gives_a_cursor_and_the_cursor_reads_the_next_page() {
    let first = route(
        RENDER,
        "200 OK",
        json!({"Row": [r("2", "A")], "NextHref": "?Paged=TRUE&p_ID=2&PageFirstRow=2"}),
    )
    .once();
    let (sv, rig) = start(vec![first, render(vec![r("1", "A")])]);
    let v = don(&rig, &sv, json!({"lo": 1}));
    assert_eq!(v["has_more"], true);
    assert!(v["tong"].is_null(), "unknown until SharePoint says");
    assert!(xml_cuoi(&sv).contains("<RowLimit Paged=\"TRUE\">1</RowLimit>"));
    let con_tro = v["con_tro"].as_str().unwrap().to_string();
    let v2 = don(&rig, &sv, json!({"lo": 1, "con_tro": con_tro}));
    let yc = sv
        .requests()
        .into_iter()
        .rev()
        .find(|x| x.starts_with(RENDER))
        .unwrap();
    assert!(
        yc.contains("RenderListDataAsStream?Paged=TRUE&p_ID=2&PageFirstRow=2"),
        "{yc}"
    );
    assert_eq!(dong(&v2)[0]["id"], "1");
    assert_eq!(v2["has_more"], false);
    assert!(v2["con_tro"].is_null());
    assert!(
        v2.get("cot").is_none(),
        "definitions are read once per tab open"
    );
}

#[test]
fn i_td_04_a_cursor_that_is_not_ours_is_refused() {
    let (sv, rig) = start(vec![render(vec![])]);
    for c in ["x", r#"{"h":"/_api/web","g":[]}"#, r#"{"h":"?a b","g":[]}"#] {
        let e = loi(
            &rig,
            &sv,
            &["tab", "don"],
            &json!({"truy_van": {"con_tro": c}, "inputs": {"nguon": "N1"}}),
        );
        assert!(e.contains("con_tro"), "{e}");
    }
    assert!(!sv.requests().iter().any(|r| r.starts_with(RENDER)));
}

fn nhom_dong(tt: &str, dem: &str, id: &str) -> Value {
    let mut v = r(id, tt);
    v["TT.groupdisp"] = json!(tt);
    v["TT.COUNT.group"] = json!(dem);
    v
}

#[test]
fn i_td_05_grouping_sends_group_by_and_group_rows_only_when_grouped() {
    let (sv, rig) = start(vec![render(vec![
        nhom_dong("A", "7", "1"),
        r("2", "A"),
        nhom_dong("B", "1", "3"),
    ])]);
    let v = don(&rig, &sv, json!({"nhom": [{"cot": "TT"}]}));
    let x = xml_cuoi(&sv);
    assert!(x.contains("<GroupBy Collapse=\"FALSE\"><FieldRef Name=\"TT\"/></GroupBy>"));
    assert_eq!(v["nhom"], json!([{"cot": "TT", "cap": 1}]));
    let d = dong(&v);
    assert_eq!(d.len(), 5);
    assert_eq!(
        d[0],
        json!({"group": {"label": "A", "count": 7, "level": 1}})
    );
    assert_eq!(d[1]["id"], "1");
    assert_eq!(d[1]["nhom"], json!(["A"]));
    assert_eq!(d[4]["nhom"], json!(["B"]));
    assert_eq!(v["ap_dung"]["nhom"], json!([{"cot": "TT"}]));
}

#[test]
fn i_td_06_a_multi_value_column_lists_the_order_in_each_of_its_groups_keyed_by_group_and_id() {
    // One query per value: order 1 has both values, order 2 only L1, nobody is empty.
    let n = |id: &str, dem: &str| {
        let mut x = r(id, "A");
        x["ID.COUNT"] = json!(dem);
        x
    };
    let (sv, rig) = start(vec![
        render(vec![n("1", "2"), n("2", "2")]).contains(">L1</Value>"),
        render(vec![n("1", "1")]).contains(">L2</Value>"),
        render(vec![]).contains("IsNull"),
        render(vec![n("1", "2")]),
    ]);
    let v = don(&rig, &sv, json!({"nhom": [{"cot": "LOAI"}]}));
    let d = dong(&v);
    let ids: Vec<(&Value, &Value)> = d
        .iter()
        .filter(|x| x.get("id").is_some())
        .map(|x| (&x["nhom"][0], &x["id"]))
        .collect();
    assert_eq!(
        ids,
        [
            (&json!("L1"), &json!("1")),
            (&json!("L1"), &json!("2")),
            (&json!("L2"), &json!("1"))
        ]
    );
    let g: Vec<&Value> = d.iter().filter_map(|x| x.get("group")).collect();
    assert_eq!(
        g,
        [
            &json!({"label": "L1", "count": 2, "level": 1}),
            &json!({"label": "L2", "count": 1, "level": 1})
        ]
    );
    assert_eq!(v["tong"], 2);
    assert_eq!(v["has_more"], false);
    assert!(!xml_cuoi(&sv).contains("GroupBy"));
}

#[test]
fn i_td_07_two_group_levels_and_no_third() {
    let mut a = nhom_dong("A", "3", "1");
    a["HAN.groupdisp"] = json!("05/01/2099");
    a["HAN.COUNT.group2"] = json!("2");
    let (sv, rig) = start(vec![render(vec![a, r("2", "A")])]);
    let v = don(&rig, &sv, json!({"nhom": [{"cot": "TT"}, {"cot": "HAN"}]}));
    let d = dong(&v);
    assert_eq!(d[0]["group"]["level"], 1);
    assert_eq!(
        d[1]["group"],
        json!({"label": "05/01/2099", "count": 2, "level": 2})
    );
    assert_eq!(d[2]["nhom"], json!(["A", "05/01/2099"]));
    let e = loi(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"truy_van": {"nhom": [{"cot":"TT"},{"cot":"HAN"},{"cot":"NL"}]}, "inputs": {"nguon": "N1"}}),
    );
    assert!(e.contains("tối đa 2"), "{e}");
}

#[test]
fn i_td_08_sort_and_filter_go_to_sharepoint_as_caml() {
    let (sv, rig) = start(vec![render(vec![])]);
    don(
        &rig,
        &sv,
        json!({"sap_xep": {"cot": "SL", "giam": true},
            "loc": {"TT": ["A", "B"], "NL": ["@Me"], "HAN": {"tuong_doi": "qua_han"}, "LOAI": []}}),
    );
    let x = xml_cuoi(&sv);
    assert!(x.contains("<OrderBy><FieldRef Name=\"SL\" Ascending=\"FALSE\"/><FieldRef Name=\"Created\" Ascending=\"FALSE\"/></OrderBy>"), "{x}");
    assert!(
        x.contains("<Value Type=\"Choice\">A</Value>")
            && x.contains("<Value Type=\"Choice\">B</Value>")
    );
    assert!(x.contains("<UserID/>"));
    assert!(x.contains("<Lt><FieldRef Name=\"HAN\"/>") && x.contains("<Today/>"));
    assert!(
        !x.contains("Name=\"LOAI\""),
        "an empty list does not filter"
    );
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
        (json!({"lo": 501}), "`lo`"),
        (json!({"ids": [0]}), "`ids`"),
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
fn i_td_10_only_all_is_built_in_and_marked_default_by_default() {
    let (sv, rig) = start(vec![render(vec![r("1", "A")])]);
    let v = don(&rig, &sv, json!({}));
    let ds = v["ds_che_do_xem"].as_array().unwrap();
    let ten: Vec<&str> = ds.iter().map(|x| x["ten"].as_str().unwrap()).collect();
    assert_eq!(ten, ["ALL"]);
    assert_eq!(ds[0]["co_san"], true);
    assert_eq!(ds[0]["mac_dinh"], true);
    assert_eq!(ds[0]["ba"]["nhom"], json!([]));
    assert_eq!(v["che_do_xem"], "ALL");
}

#[test]
fn i_td_11_old_tien_do_falls_back_to_default_view_with_note() {
    let (sv, rig) = start(vec![render(vec![nhom_dong("A", "1", "1")])]);
    let tv = json!({"nhom": [{"cot": "HAN"}]});
    luu(
        &rig,
        &sv,
        json!({"thao_tac": "luu", "ten": "Việc gấp", "truy_van": tv}),
    )
    .unwrap();
    luu(
        &rig,
        &sv,
        json!({"thao_tac": "mac_dinh", "ten": "Việc gấp"}),
    )
    .unwrap();
    let v = don(&rig, &sv, json!({"che_do_xem": "Tiến độ"}));
    assert_eq!(v["che_do_xem"], "Việc gấp");
    assert!(
        v["ghi_chu"][0]
            .as_str()
            .unwrap()
            .contains("Không còn chế độ xem `Tiến độ`"),
        "{}",
        v["ghi_chu"]
    );
    assert!(
        xml_cuoi(&sv).contains("<GroupBy Collapse=\"FALSE\"><FieldRef Name=\"HAN\"/></GroupBy>")
    );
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
    assert_eq!(ds["ds_che_do_xem"][1]["ten"], "Việc gấp");
    assert_eq!(ds["ds_che_do_xem"][1]["co_san"], false);
    assert_eq!(ds["ds_che_do_xem"][1]["mac_dinh"], false);
    assert_eq!(ds["ds_che_do_xem"][1]["ba"]["loc"], json!({"TT": ["A"]}));
    // Choosing it applies the triple again; a key sent with the query wins over the saved one.
    let v = don(&rig, &sv, json!({"che_do_xem": "Việc gấp"}));
    let x = xml_cuoi(&sv);
    assert!(
        x.contains("<GroupBy") && x.contains("Value Type=\"Choice\">A<"),
        "{x}"
    );
    assert_eq!(v["che_do_xem"], "Việc gấp");
    don(
        &rig,
        &sv,
        json!({"che_do_xem": "Việc gấp", "nhom": [], "loc": {}}),
    );
    assert!(!xml_cuoi(&sv).contains("<GroupBy"));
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
    assert_eq!(ds["ds_che_do_xem"][1]["ten"], "Gấp");
    let ds = luu(&rig, &sv, json!({"thao_tac": "xoa", "ten": "Gấp"})).unwrap();
    assert_eq!(ds["ds_che_do_xem"].as_array().unwrap().len(), 1);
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
    // `Tiến độ` is now a valid saved view name (spec 1.2).
    luu(
        &rig,
        &sv,
        json!({"thao_tac": "luu", "ten": "Tiến độ", "truy_van": tv}),
    )
    .unwrap();
}

#[test]
fn i_td_16_default_view_lifecycle_and_overwrite() {
    let (sv, rig) = start(vec![render(vec![nhom_dong("A", "1", "1")])]);
    let tv1 = json!({"nhom": [{"cot": "TT"}], "sap_xep": null, "loc": {}});
    let tv2 = json!({"nhom": [{"cot": "HAN"}], "sap_xep": null, "loc": {"TT": ["A"]}});

    let ds = luu(
        &rig,
        &sv,
        json!({"thao_tac": "luu", "ten": "Của tôi", "truy_van": tv1}),
    )
    .unwrap();
    assert_eq!(
        ds["ds_che_do_xem"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| x["mac_dinh"] == true)
            .count(),
        1
    );

    let ds = luu(&rig, &sv, json!({"thao_tac": "mac_dinh", "ten": "Của tôi"})).unwrap();
    assert_eq!(ds["ds_che_do_xem"][0]["mac_dinh"], false);
    assert_eq!(ds["ds_che_do_xem"][1]["mac_dinh"], true);

    // Omitted `che_do_xem` opens the default view.
    let v = don(&rig, &sv, json!({}));
    assert_eq!(v["che_do_xem"], "Của tôi");
    assert_eq!(v["nhom"], json!([{"cot": "TT", "cap": 1}]));

    // Overwrite keeps name and default flag.
    let ds = luu(
        &rig,
        &sv,
        json!({"thao_tac": "ghi_de", "ten": "Của tôi", "truy_van": tv2}),
    )
    .unwrap();
    assert_eq!(ds["ds_che_do_xem"][1]["ten"], "Của tôi");
    assert_eq!(ds["ds_che_do_xem"][1]["mac_dinh"], true);
    assert_eq!(
        ds["ds_che_do_xem"][1]["ba"]["nhom"],
        json!([{"cot": "HAN"}])
    );

    // Renaming the default keeps it default.
    let ds = luu(
        &rig,
        &sv,
        json!({"thao_tac": "doi_ten", "ten": "Của tôi", "ten_moi": "Đổi tên"}),
    )
    .unwrap();
    assert_eq!(ds["ds_che_do_xem"][1]["ten"], "Đổi tên");
    assert_eq!(ds["ds_che_do_xem"][1]["mac_dinh"], true);

    // Clearing default resets to ALL.
    let ds = luu(&rig, &sv, json!({"thao_tac": "bo_mac_dinh"})).unwrap();
    assert_eq!(ds["ds_che_do_xem"][0]["mac_dinh"], true);
    assert_eq!(ds["ds_che_do_xem"][1]["mac_dinh"], false);

    // Setting default again, then deleting it resets to ALL.
    luu(&rig, &sv, json!({"thao_tac": "mac_dinh", "ten": "Đổi tên"})).unwrap();
    let ds = luu(&rig, &sv, json!({"thao_tac": "xoa", "ten": "Đổi tên"})).unwrap();
    assert_eq!(ds["ds_che_do_xem"][0]["mac_dinh"], true);

    // Missing default name edited outside the app falls back to ALL with a note.
    let tep = rig.data().join("che-do-xem.json");
    let mut so = rig.json(tep.clone());
    let list_id = so["danh_sach"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    so["mac_dinh"] = json!({ list_id: "Bóng ma" });
    std::fs::write(&tep, so.to_string()).unwrap();
    let v = don(&rig, &sv, json!({}));
    assert_eq!(v["che_do_xem"], "ALL");
    assert!(
        v["ghi_chu"][0].as_str().unwrap().contains("Bóng ma"),
        "{}",
        v["ghi_chu"]
    );
}

#[test]
fn i_td_17_default_and_overwrite_errors_and_corrupt_file() {
    let (sv, rig) = start(vec![]);
    let e = luu(
        &rig,
        &sv,
        json!({"thao_tac": "mac_dinh", "ten": "Không có"}),
    )
    .unwrap_err();
    assert!(e.contains("Không có"), "{e}");

    for (ten, tv) in [
        ("ALL", json!({})),
        ("Không có", json!({})),
        ("Một", json!({"nhom": [{"cot": "XX"}]})),
    ] {
        let e = luu(
            &rig,
            &sv,
            json!({"thao_tac": "ghi_de", "ten": ten, "truy_van": tv}),
        )
        .unwrap_err();
        assert!(!e.is_empty(), "{ten}");
    }

    // Corrupt file must not be overwritten by any new write op.
    std::fs::write(rig.data().join("che-do-xem.json"), "{ not json").unwrap();
    for op in [
        json!({"thao_tac": "mac_dinh", "ten": "ALL"}),
        json!({"thao_tac": "bo_mac_dinh"}),
        json!({"thao_tac": "ghi_de", "ten": "X", "truy_van": {}}),
    ] {
        let e = luu(&rig, &sv, op).unwrap_err();
        assert!(e.contains("che-do-xem.json"), "{e}");
    }
    assert_eq!(
        std::fs::read_to_string(rig.data().join("che-do-xem.json")).unwrap(),
        "{ not json"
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

#[test]
fn i_td_16_overdue_needs_the_status_role_and_the_done_statuses_are_a_setting() {
    let (sv, rig) = start(vec![render(vec![])]);
    let qua_han =
        json!({"inputs": {"nguon": "N1"}, "truy_van": {"loc": {"HAN": {"tuong_doi": "qua_han"}}}});
    run_raw_env(
        &rig,
        &sv,
        &["tab", "don"],
        &qua_han,
        &[("AHW_SETTING_TRANG_THAI_XONG", "Xong; Hủy")],
    );
    let x = xml_cuoi(&sv);
    assert!(
        x.contains(">Xong</Value>") && x.contains(">Hủy</Value>"),
        "{x}"
    );
    assert!(!x.contains("Đã nhập giá"));
    // The default list when the setting is empty.
    run(&rig, &sv, &["tab", "don"], &qua_han);
    assert!(xml_cuoi(&sv).contains("Đã nhập giá"));
    // A source without the status role cannot ask for overdue, and the message names the role.
    let tep = rig.data().join("sources.json");
    let mut so = rig.json(tep.clone());
    so["nguon"][0]["vai"]
        .as_object_mut()
        .unwrap()
        .remove("trang_thai");
    std::fs::write(&tep, so.to_string()).unwrap();
    let e = loi(&rig, &sv, &["tab", "don"], &qua_han);
    assert!(e.contains("Quá hạn") && e.contains("trạng thái"), "{e}");
}

#[test]
fn i_td_17_a_cursor_belongs_to_the_query_it_came_from() {
    let first = route(
        RENDER,
        "200 OK",
        json!({"Row": [r("2", "A")], "NextHref": "?Paged=TRUE&p_ID=2&PageFirstRow=2"}),
    )
    .once();
    let (sv, rig) = start(vec![first, render(vec![r("1", "A")])]);
    let v = don(&rig, &sv, json!({"lo": 1}));
    let con_tro = v["con_tro"].as_str().unwrap().to_string();
    // Another page size is the same query; another filter is not.
    don(&rig, &sv, json!({"lo": 5, "con_tro": con_tro}));
    let n = sv
        .requests()
        .iter()
        .filter(|x| x.starts_with(RENDER))
        .count();
    let e = loi(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}, "truy_van": {"loc": {"TT": ["B"]}, "con_tro": con_tro}}),
    );
    assert!(e.contains("`con_tro` không hợp lệ"), "{e}");
    assert_eq!(
        sv.requests()
            .iter()
            .filter(|x| x.starts_with(RENDER))
            .count(),
        n
    );
}

#[test]
fn i_td_18_empty_tag_and_ids_are_accepted_and_a_filled_or_wrong_one_is_not() {
    let (sv, rig) = start(vec![render(vec![r("1", "A")])]);
    don(&rig, &sv, json!({"tag": [], "ids": null}));
    // `ids` is read since B5 (KD-15): a wrong one is refused with its own message.
    let e = loi(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}, "truy_van": {"ids": "1"}}),
    );
    assert!(e.contains("`ids`"), "{e}");
    // `tag` is read since B6: a wrong type is refused naming `tag`.
    let e = loi(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}, "truy_van": {"tag": 1}}),
    );
    assert!(e.contains("`tag`"), "{e}");
}

#[test]
fn i_td_20_the_sources_are_listed_and_a_column_gives_its_distinct_values() {
    let (sv, rig) = start(vec![
        render(vec![
            json!({"ID": "1", "NL": "An", "NL.COUNT.group": "3"}),
            json!({"ID": "2", "NL": "", "NL.COUNT.group": "1"}),
        ])
        .contains("GroupLimit"),
        render(vec![]),
    ]);
    let v = don(&rig, &sv, json!({}));
    assert_eq!(v["nguon_ds"][0]["ten"], "N1");
    assert_eq!(v["nguon_ds"][0]["ten_hien"], "N1");
    let v = don(&rig, &sv, json!({"gia_tri_cot": "NL"}));
    assert_eq!(v["view"], "gia_tri_cot");
    assert_eq!(
        v["gia_tri"],
        json!([{"gia_tri": "An", "so_don": 3}, {"gia_tri": "", "so_don": 1}])
    );
    assert!(xml_cuoi(&sv).contains("<GroupBy Collapse=\"TRUE\" GroupLimit=\"200\">"));
}
