//! I-TG-* (`specs/g14v2-b6-tests.md`): the quick-filter tags of the Orders tab. Written before
//! the code. All names, hosts and ids are invented.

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
            f("TT", "Choice", json!({"Title": "Trạng thái", "Choices": ["Việc A", "Việc B", "Việc C", "Đã hoàn thành"]})),
            f("HAN", "DateTime", json!({"Title": "Hạn", "DisplayFormat": 0})),
            f("DK", "Choice", json!({"Title": "Độ khó", "Choices": ["1", "2"]})),
        ]}),
    )
}

/// Every render answers one row that carries a count of 7.
fn dem_7() -> Route {
    route(
        RENDER,
        "200 OK",
        json!({"Row": [{"ID": "1", "Title": "AB-1", "TT": "Việc A", "ID.COUNT": "7"}]}),
    )
}

fn start(mut rs: Vec<Route>) -> (FakeServer, support::Rig) {
    let mut all = vec![
        support::hanh_dong::token_ok(),
        route(CONTENTTYPES, "200 OK", json!({"value": []})),
        fields(),
        route(
            VIEWS,
            "200 OK",
            json!({"value": [{"Id": "v1", "Title": "Mặc định", "DefaultView": true, "Hidden": false,
                "ViewType": "HTML", "ViewQuery": "", "ViewFields": {"Items": ["LinkTitle", "TT", "HAN"]}}]}),
        ),
    ];
    all.append(&mut rs);
    let sv = FakeServer::start(all);
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);
    (sv, rig)
}

/// The default set of the setting; the six statuses are the invented ones above.
const BO: &str = "Một = Việc A; Hai = việc b; Còn lại = *";

fn run_raw(rig: &support::Rig, sv: &FakeServer, args: &[&str], stdin: &Value) -> Output {
    let mut child = rig
        .command()
        .args(args)
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_SETTING_TAG_MAC_DINH", BO)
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

fn tag(rig: &support::Rig, sv: &FakeServer, mut st: Value) -> Value {
    st["inputs"] = json!({"nguon": "N1"});
    run(rig, sv, &["tab", "tag"], &st)
}

fn ten(v: &Value) -> Vec<String> {
    v["tag"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["ten"].as_str().unwrap().to_string())
        .collect()
}

fn don(rig: &support::Rig, sv: &FakeServer, tv: Value) -> Value {
    run(
        rig,
        sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}, "truy_van": tv}),
    )
}

fn xml_render(sv: &FakeServer) -> Vec<String> {
    sv.requests()
        .into_iter()
        .filter(|r| r.starts_with(RENDER))
        .map(|yc| {
            let than: Value = serde_json::from_str(yc.split("\r\n\r\n").nth(1).unwrap()).unwrap();
            than["parameters"]["ViewXml"].as_str().unwrap().to_string()
        })
        .collect()
}

#[test]
fn i_tg_01_the_default_set_comes_from_the_setting_and_the_choices_of_the_status_column() {
    let (sv, rig) = start(vec![]);
    let v = tag(&rig, &sv, json!({"thao_tac": "ds"}));
    assert_eq!(ten(&v), ["Tất cả", "Quá hạn", "Một", "Hai", "Còn lại"]);
    let t = v["tag"].as_array().unwrap();
    assert_eq!(
        (t[0]["cot"].as_str(), t[0]["mac_dinh"].as_bool()),
        (Some(""), Some(true))
    );
    assert_eq!(
        (t[1]["cot"].as_str(), t[1]["tuong_doi"].as_str()),
        (Some("HAN"), Some("qua_han"))
    );
    // The setting's names are taken as the choices they spell.
    assert_eq!(t[2]["gia_tri"], json!(["Việc A"]));
    assert_eq!(t[3]["gia_tri"], json!(["Việc B"]));
    // The rest: choices no tag claims, and the empty status.
    assert_eq!(t[4]["gia_tri"], json!(["Việc C", "Đã hoàn thành", ""]));
    assert_eq!(v["bang_mau"].as_array().unwrap().len(), 16);
    assert!(
        t.iter()
            .skip(1)
            .all(|x| v["bang_mau"].as_array().unwrap().contains(&x["mau"]))
    );
    // No request for data: the set is built from the columns.
    assert!(xml_render(&sv).is_empty());
}

#[test]
fn i_tg_02_the_built_in_set_has_the_six_tags_without_a_setting() {
    let (sv, rig) = start(vec![]);
    let st = json!({"thao_tac": "ds", "inputs": {"nguon": "N1"}});
    let mut child = rig
        .command()
        .args(["tab", "tag"])
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(st.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        ten(&v),
        [
            "Tất cả",
            "Quá hạn",
            "Câu hỏi - Xác nhận",
            "Đang check",
            "Đang triển khai",
            "Chưa triển khai / Khác"
        ]
    );
}

#[test]
fn i_tg_03_counts_are_one_aggregate_query_per_tag_over_the_view_only() {
    let (sv, rig) = start(vec![dem_7()]);
    let v = tag(&rig, &sv, json!({"thao_tac": "dem", "che_do_xem": "ALL"}));
    let d = v["dem"].as_object().unwrap();
    assert_eq!(d.len(), 5);
    assert!(d.values().all(|x| *x == json!(7)), "{d:?}");
    let xs = xml_render(&sv);
    assert_eq!(xs.len(), 5, "one query per tag");
    // Tất cả: the view alone, one row asked, the count aggregated.
    assert!(!xs[0].contains("<Where>") && xs[0].contains("<RowLimit Paged=\"TRUE\">1</RowLimit>"));
    assert!(xs[0].contains("Type=\"COUNT\"") && !xs[0].contains("GroupBy"));
    // Quá hạn: the same CAML as the Filters item.
    assert!(xs[1].contains("<Lt><FieldRef Name=\"HAN\"/>") && xs[1].contains("Đã hoàn thành"));
    assert!(
        xs[2].contains("<Eq><FieldRef Name=\"TT\"/><Value Type=\"Choice\">Việc A</Value></Eq>")
    );
    assert!(xs[4].contains("<IsNull><FieldRef Name=\"TT\"/></IsNull>"));
}

#[test]
fn i_tg_04_the_count_follows_the_saved_view_and_a_source_without_a_status_offers_no_tag_of_its_own()
{
    let (sv, rig) = start(vec![dem_7()]);
    let luu = json!({"inputs": {"nguon": "N1"}, "thao_tac": "luu", "ten": "Gấp",
        "truy_van": {"nhom": [{"cot": "TT"}], "sap_xep": null, "loc": {"DK": ["1"]}}});
    run(&rig, &sv, &["tab", "che-do-xem-luu"], &luu);
    let v = tag(&rig, &sv, json!({"thao_tac": "dem", "che_do_xem": "Gấp"}));
    let xs = xml_render(&sv);
    // The view's filter stays, its grouping does not (a count has no groups).
    assert!(
        xs.iter()
            .all(|x| x.contains("<Value Type=\"Choice\">1</Value>") && !x.contains("GroupBy")),
        "{xs:?}"
    );
    assert_eq!(v["dem"].as_object().unwrap().len(), 5);
    // Without the status role there is no Quá hạn (its CAML needs the status) and no status tag.
    let mut so = rig.json(rig.data().join("sources.json"));
    so["nguon"][0]["vai"]
        .as_object_mut()
        .unwrap()
        .remove("trang_thai");
    std::fs::write(rig.data().join("sources.json"), so.to_string()).unwrap();
    let v = tag(&rig, &sv, json!({"thao_tac": "ds"}));
    assert_eq!(ten(&v), ["Tất cả"]);
}

#[test]
fn i_tg_05_make_rename_hide_restore_and_order_are_kept_per_account() {
    let (sv, rig) = start(vec![]);
    let v = tag(
        &rig,
        &sv,
        json!({"thao_tac": "tao", "ten": "Dễ", "mau": "#2ECC71", "loc": {"DK": ["1"]}}),
    );
    assert_eq!(ten(&v).last().unwrap(), "Dễ");
    assert!(v["thong_bao"].as_str().unwrap().contains("Dễ"));
    let tep = rig.json(rig.data().join("tag.json"));
    assert_eq!(
        tep["danh_sach"]["l1"]["AI"]["tu_tao"][0]["gia_tri"],
        json!(["1"])
    );
    // Another account sees its own tags only.
    rig.dat_mac_dinh("Nguoi");
    assert!(!ten(&tag(&rig, &sv, json!({"thao_tac": "ds"}))).contains(&"Dễ".to_string()));
    rig.dat_mac_dinh("AI");
    let v = tag(
        &rig,
        &sv,
        json!({"thao_tac": "sua", "ten": "Một", "ten_moi": "Việc đầu", "mau": "#3498DB"}),
    );
    assert!(ten(&v).contains(&"Việc đầu".to_string()) && !ten(&v).contains(&"Một".to_string()));
    let v = tag(&rig, &sv, json!({"thao_tac": "an", "ten": "Quá hạn"}));
    assert_eq!(v["an"], json!(["Quá hạn"]));
    assert!(v["thong_bao"].as_str().unwrap().contains("ẩn"));
    let v = tag(&rig, &sv, json!({"thao_tac": "an", "ten": "Dễ"}));
    assert!(
        v["thong_bao"].as_str().unwrap().contains("xóa") && !ten(&v).contains(&"Dễ".to_string())
    );
    let v = tag(
        &rig,
        &sv,
        json!({"thao_tac": "thu-tu", "ten": ["Còn lại", "Tất cả", "Hai"]}),
    );
    assert_eq!(ten(&v), ["Tất cả", "Còn lại", "Hai", "Việc đầu"]);
    let v = tag(&rig, &sv, json!({"thao_tac": "khoi-phuc"}));
    assert!(ten(&v).contains(&"Quá hạn".to_string()) && ten(&v).contains(&"Một".to_string()));
}

#[test]
fn i_tg_06_a_bad_change_is_refused_and_the_file_stays() {
    let (sv, rig) = start(vec![]);
    tag(
        &rig,
        &sv,
        json!({"thao_tac": "tao", "ten": "Dễ", "mau": "#2ECC71", "loc": {"DK": ["1"]}}),
    );
    let truoc = std::fs::read_to_string(rig.data().join("tag.json")).unwrap();
    for (st, tu) in [
        (
            json!({"thao_tac": "tao", "ten": "X", "mau": "#123456", "loc": {"DK": ["2"]}}),
            "16 màu",
        ),
        (
            json!({"thao_tac": "tao", "ten": "X", "mau": "#2ECC71", "loc": {}}),
            "trống",
        ),
        (
            json!({"thao_tac": "tao", "ten": "X", "mau": "#2ECC71", "loc": {"DK": ["2"], "TT": ["Việc A"]}}),
            "nhiều cột",
        ),
        (
            json!({"thao_tac": "tao", "ten": "tất cả", "mau": "#2ECC71", "loc": {"DK": ["2"]}}),
            "Đã có",
        ),
        (json!({"thao_tac": "an", "ten": "Tất cả"}), "Tất cả"),
        (
            json!({"thao_tac": "sua", "ten": "Tất cả", "ten_moi": "Y"}),
            "Tất cả",
        ),
        (
            json!({"thao_tac": "sua", "ten": "Không có", "ten_moi": "Y"}),
            "Không có tag",
        ),
        (json!({"thao_tac": "lạ"}), "không có"),
    ] {
        let mut st = st;
        st["inputs"] = json!({"nguon": "N1"});
        let e = loi(&rig, &sv, &["tab", "tag"], &st);
        assert!(e.contains(tu), "{st}: {e}");
    }
    assert_eq!(
        std::fs::read_to_string(rig.data().join("tag.json")).unwrap(),
        truoc
    );
}

#[test]
fn i_tg_07_a_corrupt_file_is_named_and_never_written_over() {
    let (sv, rig) = start(vec![]);
    std::fs::write(rig.data().join("tag.json"), "{hỏng").unwrap();
    let v = tag(&rig, &sv, json!({"thao_tac": "ds"}));
    assert_eq!(ten(&v)[0], "Tất cả");
    assert!(v["ghi_chu"][0].as_str().unwrap().contains("tag.json"));
    let e = loi(
        &rig,
        &sv,
        &["tab", "tag"],
        &json!({"inputs": {"nguon": "N1"}, "thao_tac": "tao", "ten": "X", "mau": "#2ECC71", "loc": {"DK": ["1"]}}),
    );
    assert!(e.contains("tag.json"));
    assert_eq!(
        std::fs::read_to_string(rig.data().join("tag.json")).unwrap(),
        "{hỏng"
    );
}

#[test]
fn i_tg_08_a_tag_in_a_query_is_one_more_filter_anded_with_the_view_and_ored_across_tags() {
    let (sv, rig) = start(vec![dem_7()]);
    don(
        &rig,
        &sv,
        json!({"loc": {"DK": ["1"]}, "tag": ["Một", "hai"]}),
    );
    let x = xml_render(&sv).pop().unwrap();
    assert!(x.contains("<Value Type=\"Choice\">1</Value>"), "{x}");
    assert!(x.contains("<Or><Eq><FieldRef Name=\"TT\"/><Value Type=\"Choice\">Việc A</Value></Eq><Eq><FieldRef Name=\"TT\"/><Value Type=\"Choice\">Việc B</Value></Eq></Or>"), "{x}");
    assert!(x.contains("<Where><And>"), "{x}");
    // Tất cả, an empty list and null ask for nothing.
    for t in [json!(["Tất cả"]), json!([]), json!(null)] {
        don(&rig, &sv, json!({ "tag": t }));
        assert!(!xml_render(&sv).pop().unwrap().contains("<Where>"));
    }
    // Quá hạn is the overdue item.
    don(&rig, &sv, json!({"tag": ["Quá hạn"]}));
    assert!(
        xml_render(&sv)
            .pop()
            .unwrap()
            .contains("<Lt><FieldRef Name=\"HAN\"/>")
    );
}

#[test]
fn i_tg_09_tags_of_two_columns_unknown_names_and_a_non_list_are_refused_before_any_query() {
    let (sv, rig) = start(vec![dem_7()]);
    for (tv, tu) in [
        (json!({"tag": ["Một", "Quá hạn"]}), "cùng một cột"),
        (json!({"tag": ["Không có"]}), "Không có tag"),
        (json!({"tag": "Một"}), "danh sách"),
        (json!({"tag": [1]}), "danh sách"),
    ] {
        let e = loi(
            &rig,
            &sv,
            &["tab", "don"],
            &json!({"inputs": {"nguon": "N1"}, "truy_van": tv}),
        );
        assert!(e.contains(tu), "{tv}: {e}");
    }
    assert!(xml_render(&sv).is_empty());
}

#[test]
fn i_tg_10_a_made_tag_filters_a_query_and_a_hidden_default_cannot_be_chosen() {
    let (sv, rig) = start(vec![dem_7()]);
    tag(
        &rig,
        &sv,
        json!({"thao_tac": "tao", "ten": "Dễ", "mau": "#2ECC71", "loc": {"DK": ["1"]}}),
    );
    tag(&rig, &sv, json!({"thao_tac": "an", "ten": "Hai"}));
    don(&rig, &sv, json!({"tag": ["Dễ"]}));
    assert!(
        xml_render(&sv)
            .pop()
            .unwrap()
            .contains("<Value Type=\"Choice\">1</Value>")
    );
    let e = loi(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}, "truy_van": {"tag": ["Hai"]}}),
    );
    assert!(e.contains("Không có tag"));
}

#[test]
fn i_tg_11_a_cursor_belongs_to_the_tag_it_came_from() {
    let rows: Vec<Value> = (1..=3)
        .map(|i| json!({"ID": i.to_string(), "Title": "x", "TT": "Việc A"}))
        .collect();
    let (sv, rig) = start(vec![route(
        RENDER,
        "200 OK",
        json!({"Row": rows, "NextHref": "?Paged=TRUE&p_ID=3"}),
    )]);
    let p = don(&rig, &sv, json!({"tag": ["Một"], "lo": 3}));
    let ct = p["con_tro"].as_str().unwrap().to_string();
    let e = loi(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}, "truy_van": {"tag": ["Hai"], "lo": 3, "con_tro": ct}}),
    );
    assert!(e.contains("con_tro"), "{e}");
    don(&rig, &sv, json!({"tag": ["Một"], "lo": 3, "con_tro": ct}));
}

#[test]
fn i_tg_12_a_corrupt_tag_file_is_named_when_a_tag_is_not_found() {
    let (sv, rig) = start(vec![dem_7()]);
    std::fs::write(rig.data().join("tag.json"), "{hỏng").unwrap();
    let e = loi(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}, "truy_van": {"tag": ["Dễ"]}}),
    );
    assert!(e.contains("Không có tag") && e.contains("tag.json"), "{e}");
}

#[test]
fn i_tg_13_a_count_sharepoint_did_not_send_is_null_and_no_rows_is_zero() {
    let (sv, rig) = start(vec![route(
        RENDER,
        "200 OK",
        json!({"Row": [{"ID": "1", "Title": "x"}]}),
    )]);
    let v = tag(&rig, &sv, json!({"thao_tac": "dem"}));
    assert!(v["dem"]["Một"].is_null(), "{v}");
    assert!(v["ghi_chu"][0].as_str().unwrap().contains("số đếm"));
    let (sv, rig) = start(vec![route(RENDER, "200 OK", json!({"Row": []}))]);
    let v = tag(&rig, &sv, json!({"thao_tac": "dem"}));
    assert_eq!(v["dem"]["Một"], json!(0));
}

#[test]
fn i_tg_14_hiding_takes_the_tag_the_name_finds_not_the_exact_spelling() {
    let (sv, rig) = start(vec![]);
    let v = tag(&rig, &sv, json!({"thao_tac": "an", "ten": "quá HẠN"}));
    assert!(v["thong_bao"].as_str().unwrap().contains("ẩn"), "{v}");
    assert_eq!(v["an"], json!(["Quá hạn"]));
}

#[test]
fn i_tg_13_one_cause_for_every_count_is_said_once() {
    let hong = json!({"error": {"code": "-1", "message": {"value": "danh sách bận"}}});
    let (sv, rig) = start(vec![route(RENDER, "400 Bad Request", hong)]);
    let v = tag(&rig, &sv, json!({"thao_tac": "dem", "che_do_xem": "ALL"}));
    assert!(v["dem"].as_object().unwrap().values().all(Value::is_null));
    let g = v["ghi_chu"].as_array().unwrap();
    assert_eq!(g.len(), 1, "{g:?}");
    assert!(
        g[0].as_str()
            .unwrap()
            .starts_with("Không đếm được các tag: ")
    );
}
