//! I-CX-* from specs/tab-don-che-do-xem-tests.md: the Orders tab shows an order list by one
//! of the list's views, and the user makes views of their own. Written before the code: all red.
//!
//! The SharePoint answers below are the shapes the plan assumes (G2); task T0 confirms them.

use crate::support;

use serde_json::{Value, json};
use std::io::Write;
use std::process::{Output, Stdio};
use support::{FakeServer, Route, route};

const VIEWS: &str = "GET /sites/A/_api/web/lists(guid'l1')/views";
const FIELDS: &str = "GET /sites/A/_api/web/lists(guid'l1')/fields";
const RENDER: &str = "POST /sites/A/_api/web/lists(guid'l1')/RenderListDataAsStream";

fn view(id: &str, title: &str, default: bool, query: &str, fields: &[&str]) -> Value {
    json!({"Id": id, "Title": title, "DefaultView": default, "Hidden": false, "ViewType": "HTML",
        "ViewQuery": query, "RowLimit": 30, "ViewFields": {"Items": fields}})
}

fn fields() -> Route {
    let f = |n: &str, t: &str, k: &str| json!({"InternalName": n, "Title": t, "TypeAsString": k, "Hidden": false});
    route(
        FIELDS,
        "200 OK",
        json!({"value": [
            f("Title", "Mã đơn", "Text"), f("TT", "Trạng thái", "Choice"), f("HAN", "Hạn", "DateTime"),
            f("NL", "Người làm", "User"), f("SL", "Số tấm", "Number")
        ]}),
    )
}

fn views(list: Vec<Value>) -> Route {
    route(VIEWS, "200 OK", json!({ "value": list }))
}

fn rows(list: Vec<Value>) -> Route {
    route(RENDER, "200 OK", json!({"Row": list}))
}

fn row(id: u32, title: &str, tt: &str) -> Value {
    json!({"ID": id.to_string(), "Title": title, "TT": tt})
}

fn base_views() -> Vec<Value> {
    vec![
        view("v-all", "Tất cả các mục", false, "", &["Title", "TT"]),
        view(
            "v-tien",
            "Tiến độ",
            true,
            "<OrderBy><FieldRef Name=\"HAN\" Ascending=\"FALSE\"/></OrderBy>",
            &["TT", "Title", "HAN"],
        ),
    ]
}

fn start(rs: Vec<Route>) -> (FakeServer, support::Rig) {
    let mut all = vec![support::hanh_dong::token_ok()];
    all.extend(rs);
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

fn don(rig: &support::Rig, sv: &FakeServer, che_do: &str) -> Value {
    rig.dat_mac_dinh("Nguoi");
    run(
        rig,
        sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1", "che_do_xem": che_do}}),
    )
}

fn table(screen: &Value) -> &Value {
    screen["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "table")
        .expect("table")
}

fn loc_action(screen: &Value) -> &Value {
    screen["sections"][0]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["label"] == "Lọc")
        .unwrap()
}

fn cells(r: &Value) -> Vec<String> {
    r["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| match c {
            Value::String(s) => s.clone(),
            // G14: a cell may be `{text}`, `{pills}` or `{people}`; its words are read in order.
            _ => c["text"].as_str().map_or_else(
                || {
                    let items = c["pills"].as_array().or(c["people"].as_array());
                    items
                        .map(|a| {
                            fn w(p: &Value) -> Option<&str> {
                                p["label"].as_str().or(p["name"].as_str())
                            }
                            a.iter().filter_map(w).collect::<Vec<_>>().join(", ")
                        })
                        .unwrap_or_default()
                },
                str::to_owned,
            ),
        })
        .collect()
}

fn tao(ten: &str, extra: Value) -> Value {
    let mut i = json!({"thao_tac": "tao", "ten": ten, "cot": "Mã đơn\nTrạng thái", "sap_xep": "", "loc": "", "nhom1": "", "nhom2": ""});
    i.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    json!({"inputs": i})
}

fn views_json(rig: &support::Rig) -> String {
    std::fs::read_to_string(rig.data().join("views.json")).unwrap_or_default()
}

fn last_render(sv: &FakeServer) -> String {
    sv.requests()
        .into_iter()
        .rev()
        .find(|r| r.starts_with(RENDER))
        .expect("no RenderListDataAsStream request")
}

#[test]
fn i_cx_01_view_choice_lists_table_views_only_and_defaults_to_the_default_view() {
    let mut vs = base_views();
    let mut an = view("v-an", "Ẩn", false, "", &["Title"]);
    an["Hidden"] = json!(true);
    let mut lich = view("v-lich", "Lịch", false, "", &["Title"]);
    lich["ViewType"] = json!("CALENDAR");
    vs.extend([an, lich]);
    let (sv, rig) = start(vec![views(vs), fields(), rows(vec![row(1, "AB-1", "X")])]);
    rig.dat_mac_dinh("Nguoi");
    let out = run(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}}),
    );
    let input = loc_action(&out)["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "che_do_xem")
        .expect("che_do_xem input")
        .clone();
    assert_eq!(input["choices"], json!(["Tất cả các mục", "Tiến độ"]));
    assert_eq!(input["default"], "Tiến độ");
    assert!(last_render(&sv).contains("v-tien"));
}

#[test]
fn i_cx_02_columns_order_and_clickable_rows_follow_the_view() {
    let (sv, rig) = start(vec![
        views(base_views()),
        fields(),
        rows(vec![row(7, "AB-7", "X"), row(3, "AB-3", "Y")]),
    ]);
    let out = don(&rig, &sv, "Tiến độ");
    let t = table(&out);
    assert_eq!(t["columns"], json!(["Trạng thái", "Mã đơn", "Hạn"]));
    let r = t["rows"].as_array().unwrap();
    assert_eq!(
        r.iter()
            .map(|x| x["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["7", "3"],
        "server order kept"
    );
    assert_eq!(cells(&r[0])[..2], ["X", "AB-7"]);
    let cmd = t["row_action"]["command"].to_string();
    assert!(cmd.contains("chi-tiet") && cmd.contains("Nguoi"), "{cmd}");
    assert!(
        last_render(&sv).contains("v-tien"),
        "the view's own id goes to SharePoint"
    );
}

#[test]
fn i_cx_03_groups_have_header_rows_with_counts_and_an_empty_group() {
    let q = "<GroupBy Collapse=\"TRUE\"><FieldRef Name=\"TT\"/></GroupBy>";
    let vs = vec![view("v-nhom", "Theo trạng thái", true, q, &["Title", "TT"])];
    let rs = vec![
        row(1, "A", "X"),
        row(2, "B", "X"),
        row(3, "C", "Y"),
        row(4, "D", ""),
    ];
    let (sv, rig) = start(vec![views(vs), fields(), rows(rs)]);
    let out = don(&rig, &sv, "Theo trạng thái");
    let r = table(&out)["rows"].as_array().unwrap();
    // G14: a group is a `group` row with a label, a count and a level, not a line of text.
    let (heads, orders): (Vec<_>, Vec<_>) = r.iter().partition(|x| x.get("group").is_some());
    let h: Vec<(String, u64)> = heads
        .iter()
        .map(|x| {
            let g = &x["group"];
            (
                g["label"].as_str().unwrap().to_owned(),
                g["count"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(h.len(), 3, "{h:?}");
    assert!(h[0].0.contains('X') && h[0].1 == 2, "{h:?}");
    assert!(h[1].0.contains('Y') && h[1].1 == 1, "{h:?}");
    assert!(h[2].0.contains("(Trống)") && h[2].1 == 1, "{h:?}");
    assert_eq!(orders.len(), 4);
    assert!(
        r[0].get("group").is_some() && r[1]["id"] == "1",
        "header precedes its orders"
    );
}

#[test]
fn i_cx_04_cells_show_names_text_and_dates() {
    let vs = vec![view("v1", "V", true, "", &["Title", "NL", "TT", "HAN"])];
    let r = json!({"ID": "5", "Title": "AB-5", "TT": "Đang làm",
        "NL": [{"title": "Nguyễn Văn A", "email": "a@example.com"}, {"title": "Trần Thị B"}],
        "HAN": "2026-12-20T00:00:00Z"});
    let (sv, rig) = start(vec![views(vs), fields(), rows(vec![r])]);
    let out = don(&rig, &sv, "V");
    let c = cells(&table(&out)["rows"][0]);
    assert_eq!(c[0], "AB-5");
    assert!(
        c[1].contains("Nguyễn Văn A")
            && c[1].contains("Trần Thị B")
            && !c[1].contains("example.com"),
        "{c:?}"
    );
    assert_eq!(c[2], "Đang làm");
    assert!(c[3].starts_with("2026-12-20"), "{c:?}");
}

#[test]
fn i_cx_05_more_than_500_orders_cut_at_500_with_a_notice() {
    let many: Vec<Value> = (1..=600).map(|n| row(n, &format!("AB-{n}"), "X")).collect();
    let (sv, rig) = start(vec![views(base_views()), fields(), rows(many)]);
    let out = don(&rig, &sv, "Tất cả các mục");
    assert_eq!(table(&out)["rows"].as_array().unwrap().len(), 500);
    assert!(out["sections"][0]["text"].as_str().unwrap().contains("500"));
}

#[test]
fn i_cx_06_unreadable_views_fall_back_to_the_old_table_with_microsoft_reason() {
    let (sv, rig) = start(vec![
        route(
            VIEWS,
            "403 Forbidden",
            json!({"error": {"message": {"value": "Access denied for views"}}}),
        ),
        support::hanh_dong::raw(
            "GET /v1.0/sites/s1/lists/l1/columns",
            support::hanh_dong::COT,
        ),
        route(
            "GET /v1.0/sites/s1/lists/l1/items",
            "200 OK",
            json!({"value": [support::hanh_dong::item(1)]}),
        ),
        route(
            "GET /v1.0/sites/s1/lists?",
            "200 OK",
            json!({"value": [{"id": "l1", "webUrl": "{URL}/sites/A/Lists/B"}]}),
        ),
    ]);
    rig.dat_mac_dinh("Nguoi");
    let out = run(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1"}}),
    );
    assert_eq!(table(&out)["rows"].as_array().unwrap().len(), 1);
    assert!(out.to_string().contains("Access denied for views"), "{out}");
    let names: Vec<&str> = loc_action(&out)["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["name"].as_str())
        .collect();
    assert!(
        names.contains(&"trang_thai"),
        "role filters are back in the fallback: {names:?}"
    );
}

#[test]
fn i_cx_07_with_a_view_the_role_filters_are_hidden_but_search_stays() {
    let (sv, rig) = start(vec![
        views(base_views()),
        fields(),
        rows(vec![row(1, "AB-1", "X"), row(2, "CD-2", "X")]),
    ]);
    rig.dat_mac_dinh("Nguoi");
    let out = run(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1", "che_do_xem": "Tiến độ", "tim": "AB"}}),
    );
    let names: Vec<&str> = loc_action(&out)["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["name"].as_str())
        .collect();
    for n in ["trang_thai", "nguoi_lam", "nguoi_check", "do_kho"] {
        assert!(!names.contains(&n), "{n} must be hidden: {names:?}");
    }
    assert!(names.contains(&"tim") && names.contains(&"che_do_xem"));
    assert_eq!(
        table(&out)["rows"].as_array().unwrap().len(),
        1,
        "search narrows the view's rows"
    );
}

#[test]
fn i_cx_08_a_view_deleted_meanwhile_reports_and_uses_the_default() {
    let (sv, rig) = start(vec![
        views(base_views()),
        fields(),
        rows(vec![row(1, "AB-1", "X")]),
    ]);
    let out = don(&rig, &sv, "Đã bị xóa");
    assert!(
        out["sections"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Đã bị xóa")
    );
    assert!(last_render(&sv).contains("v-tien"));
}

#[test]
fn i_cx_09_a_view_made_in_the_app_is_saved_on_the_machine_and_sent_as_viewxml() {
    let (sv, rig) = start(vec![
        views(base_views()),
        fields(),
        rows(vec![row(1, "AB-1", "X")]),
    ]);
    let args = ["tab", "che-do-xem", "N1", "Nguoi"];
    run(
        &rig,
        &sv,
        &args,
        &tao(
            "Đơn gấp",
            json!({
        "cot": "Mã đơn\nTrạng thái\nHạn", "sap_xep": "Hạn giảm",
        "loc": "Trạng thái | = | Đang làm\nNgười làm | của tôi\nHạn | từ..đến | 2026-12-01..2026-12-31\nMã đơn | chứa | AB",
        "nhom1": "Trạng thái"}),
        ),
    );
    assert!(views_json(&rig).contains("Đơn gấp"));
    assert!(
        !sv.requests()
            .iter()
            .any(|r| r.contains("/views") && !r.starts_with("GET")),
        "nothing written to SharePoint"
    );

    let out = don(&rig, &sv, "Đơn gấp");
    assert_eq!(
        table(&out)["columns"],
        json!(["Mã đơn", "Trạng thái", "Hạn"])
    );
    let body = last_render(&sv);
    for needle in [
        "ViewXml",
        "Eq",
        "Đang làm",
        "UserID",
        "Geq",
        "2026-12-01",
        "Leq",
        "2026-12-31",
        "Contains",
        "AB",
        "GroupBy",
        "OrderBy",
        "Ascending",
    ] {
        assert!(body.contains(needle), "{needle} missing in {body}");
    }
    assert!(
        body.find("GroupBy").unwrap() < body.find("OrderBy").unwrap()
            || body.contains("FieldRef Name=\\\"TT\\\"")
    );
    let sel = loc_action(&out)["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "che_do_xem")
        .unwrap()
        .clone();
    assert!(sel["choices"].to_string().contains("Đơn gấp"));
}

#[test]
fn i_cx_10_empty_or_duplicate_names_and_bad_limits_are_refused_and_nothing_is_saved() {
    let (sv, rig) = start(vec![views(base_views()), fields()]);
    let args = ["tab", "che-do-xem", "N1", "Nguoi"];
    run(&rig, &sv, &args, &tao("A", json!({})));
    let before = views_json(&rig);
    let cases: Vec<(Value, &str)> = vec![
        (tao("", json!({})), "tên"),
        (tao("a", json!({})), "trùng"),
        (tao("Tiến độ", json!({})), "trùng"),
        (tao(&"x".repeat(81), json!({})), "80"),
        (
            tao(
                "B",
                json!({"cot": (1..=31).map(|n| format!("Mã đơn{n}")).collect::<Vec<_>>().join("\n")}),
            ),
            "30",
        ),
    ];
    for (inp, loi) in cases {
        let out = run_raw(&rig, &sv, &args, &inp);
        assert!(!out.status.success(), "{inp}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(loi),
            "{loi}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert_eq!(views_json(&rig), before);
}

#[test]
fn i_cx_11_a_bad_filter_line_names_the_line_and_nothing_is_saved() {
    let (sv, rig) = start(vec![views(base_views()), fields()]);
    let args = ["tab", "che-do-xem", "N1", "Nguoi"];
    let bad: Vec<(&str, &str)> = vec![
        ("Trạng thái | = | X\nCột lạ | = | 1", "dòng 2"),
        ("Trạng thái | gần giống | X", "dòng 1"),
        ("Hạn | từ..đến | 2026-13-40..2026-12-31", "dòng 1"),
        ("Số tấm | chứa | 3", "dòng 1"),
        ("Hạn | chứa | 2026", "dòng 1"),
        ("Trạng thái | của tôi", "dòng 1"),
    ];
    for (loc, dong) in bad {
        let out = run_raw(&rig, &sv, &args, &tao("Lỗi", json!({"loc": loc})));
        assert!(!out.status.success(), "{loc}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(dong),
            "{loc}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert!(!views_json(&rig).contains("Lỗi"));
}

#[test]
fn i_cx_12_app_views_edit_and_delete_but_sharepoint_views_stay_read_only() {
    let (sv, rig) = start(vec![views(base_views()), fields()]);
    let args = ["tab", "che-do-xem", "N1", "Nguoi"];
    run(&rig, &sv, &args, &tao("Của tôi", json!({})));
    run(
        &rig,
        &sv,
        &args,
        &json!({"inputs": {"thao_tac": "sua", "ten_cu": "Của tôi", "ten": "Của tôi 2", "cot": "Mã đơn", "sap_xep": "", "loc": "", "nhom1": "", "nhom2": ""}}),
    );
    let v = views_json(&rig);
    assert!(v.contains("Của tôi 2") && !v.contains("\"Của tôi\""), "{v}");
    run(
        &rig,
        &sv,
        &args,
        &json!({"inputs": {"thao_tac": "xoa", "ten_cu": "Của tôi 2"}}),
    );
    assert!(!views_json(&rig).contains("Của tôi 2"));
    for thao_tac in ["sua", "xoa"] {
        let out = run_raw(
            &rig,
            &sv,
            &args,
            &json!({"inputs": {"thao_tac": thao_tac, "ten_cu": "Tiến độ", "ten": "Khác", "cot": "Mã đơn"}}),
        );
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("chỉ đọc"));
    }
    assert!(
        !sv.requests()
            .iter()
            .any(|r| r.starts_with("PATCH") || r.starts_with("DELETE") || r.starts_with("MERGE"))
    );
}

#[test]
fn i_cx_13_cloning_a_sharepoint_view_copies_columns_sort_and_group_but_not_the_filter() {
    let q = "<Where><Eq><FieldRef Name=\"TT\"/><Value Type=\"Text\">X</Value></Eq></Where><GroupBy Collapse=\"TRUE\"><FieldRef Name=\"TT\"/></GroupBy><OrderBy><FieldRef Name=\"HAN\" Ascending=\"FALSE\"/></OrderBy>";
    let vs = vec![view("v1", "Gốc", true, q, &["Title", "TT", "HAN"])];
    let (sv, rig) = start(vec![views(vs), fields()]);
    let out = run(
        &rig,
        &sv,
        &["tab", "che-do-xem", "N1", "Nguoi"],
        &json!({"inputs": {"thao_tac": "nhan-ban", "ten_cu": "Gốc", "ten": "Bản sao"}}),
    );
    assert!(
        out.to_string().contains("bộ lọc"),
        "tells the filter was not copied: {out}"
    );
    let v = views_json(&rig);
    assert!(
        v.contains("Bản sao") && v.contains("TT") && v.contains("HAN") && !v.contains("Đang làm"),
        "{v}"
    );
    let again = run_raw(
        &rig,
        &sv,
        &["tab", "che-do-xem", "N1", "Nguoi"],
        &json!({"inputs": {"thao_tac": "nhan-ban", "ten_cu": "Gốc", "ten": "Bản sao"}}),
    );
    assert!(!again.status.success(), "duplicate name refused");
}

#[test]
fn i_cx_14_a_column_gone_from_the_list_is_named_and_the_view_still_opens() {
    let (sv, rig) = start(vec![
        views(base_views()),
        fields(),
        rows(vec![row(1, "AB-1", "X")]),
    ]);
    let args = ["tab", "che-do-xem", "N1", "Nguoi"];
    run(
        &rig,
        &sv,
        &args,
        &tao("Cũ", json!({"cot": "Mã đơn\nTrạng thái"})),
    );
    let hong = views_json(&rig).replace("\"TT\"", "\"BI_XOA\"");
    std::fs::write(rig.data().join("views.json"), hong).unwrap();
    let out = don(&rig, &sv, "Cũ");
    assert_eq!(table(&out)["columns"], json!(["Mã đơn"]));
    assert!(
        out["sections"][0]["text"]
            .as_str()
            .unwrap()
            .contains("BI_XOA")
    );
}

#[test]
fn i_cx_15_a_corrupt_views_file_is_reported_and_left_alone() {
    let (sv, rig) = start(vec![
        views(base_views()),
        fields(),
        rows(vec![row(1, "AB-1", "X")]),
    ]);
    std::fs::write(rig.data().join("views.json"), "{hỏng").unwrap();
    let out = don(&rig, &sv, "Tiến độ");
    assert!(
        out["sections"][0]["text"]
            .as_str()
            .unwrap()
            .contains("views.json")
    );
    assert_eq!(views_json(&rig), "{hỏng");
}
