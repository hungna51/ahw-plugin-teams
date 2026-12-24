//! G14 B2, BG-60 to BG-77: the Orders tab sends rich cells, row colours and group rows.
//! The table is `docs/specs/G14-bang-giau-cho-tab-plugin/tests.md` of the AHW repo. All names,
//! hosts and ids here are invented; dates are in 2000 and 2099 so the day the test runs does
//! not matter.

use crate::support;

use serde_json::{Value, json};
use std::io::Write;
use std::process::Stdio;
use support::{FakeServer, Route, route};

const VIEWS: &str = "GET /sites/A/_api/web/lists(guid'l1')/views";
const FIELDS: &str = "GET /sites/A/_api/web/lists(guid'l1')/fields";
const CONTENTTYPES: &str = "GET /sites/A/_api/web/lists(guid'l1')/contenttypes";
const RENDER: &str = "POST /sites/A/_api/web/lists(guid'l1')/RenderListDataAsStream";

fn lop(ten: &str) -> String {
    format!("sp-css-backgroundColor-Bg{ten}")
}

/// `cond ? a : b`, SharePoint's way.
fn ba_ngoi(dk: Value, a: Value, b: Value) -> Value {
    json!({"operator": ":", "operands": [dk, a, b]})
}

fn bang(cot: &str, v: &str) -> Value {
    json!({"operator": "==", "operands": [format!("[${cot}]"), v]})
}

/// The `CustomFormatter` of a view that colours rows: X gold, Y blue, a past due date pink.
fn dinh_dang_dong() -> String {
    let qua_han = json!({"operator": "<", "operands": ["[$HAN]", "@now"]});
    let bt = ba_ngoi(
        bang("TT", "X"),
        json!(lop("Gold")),
        ba_ngoi(
            bang("TT", "Y"),
            json!(lop("Blue")),
            ba_ngoi(qua_han, json!(lop("Pink")), json!("")),
        ),
    );
    json!({"additionalRowClass": bt}).to_string()
}

fn view(id: &str, title: &str, default: bool, query: &str, cols: &[&str], fmt: &str) -> Value {
    json!({"Id": id, "Title": title, "DefaultView": default, "Hidden": false, "ViewType": "HTML",
        "ViewQuery": query, "RowLimit": 30, "ViewFields": {"Items": cols}, "CustomFormatter": fmt})
}

fn dinh_dang_mau(cot: &str, cap: &[(&str, &str)]) -> String {
    let mut chuoi = json!("");
    for (gia_tri, mau) in cap.iter().rev() {
        chuoi = ba_ngoi(bang(cot, gia_tri), json!(format!("{} x", lop(mau))), chuoi);
    }
    json!({"elmType": "div", "attributes": {"class": chuoi}}).to_string()
}

fn fields() -> Route {
    let f = |n: &str, t: &str, k: &str, fmt: Option<String>| {
        let mut o = json!({"InternalName": n, "Title": t, "TypeAsString": k, "Hidden": false,
            "ReadOnlyField": false, "Required": false, "RichText": false});
        if let Some(fmt) = fmt {
            o["CustomFormatter"] = json!(fmt);
        }
        o
    };
    route(
        FIELDS,
        "200 OK",
        json!({"value": [
            f("Title", "Mã đơn", "Text", None),
            f("TT", "Trạng thái", "Choice", Some(dinh_dang_mau("TT", &[("X", "Green"), ("Y", "Red")]))),
            f("HAN", "Hạn", "DateTime", None),
            f("NL", "Người làm", "User", Some(json!({"style": {"background-color": "#a1b2c3"}}).to_string())),
            f("NG", "Người khác", "UserMulti", None),
            f("KQ", "Nhãn", "MultiChoice", None),
            f("SL", "Số tấm", "Number", None)
        ]}),
    )
}

fn views(list: Vec<Value>) -> Route {
    route(VIEWS, "200 OK", json!({ "value": list }))
}

fn rows(list: Vec<Value>) -> Route {
    route(RENDER, "200 OK", json!({"Row": list}))
}

fn loai_nd() -> Route {
    route(CONTENTTYPES, "200 OK", json!({"value": []}))
}

fn start(rs: Vec<Route>) -> (FakeServer, support::Rig) {
    let mut all = vec![support::hanh_dong::token_ok(), loai_nd()];
    all.extend(rs);
    let sv = FakeServer::start(all);
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);
    (sv, rig)
}

fn run(rig: &support::Rig, sv: &FakeServer, args: &[&str], stdin: &Value) -> Value {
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
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn don_as(rig: &support::Rig, sv: &FakeServer, che_do: &str, tai_khoan: &str) -> Value {
    rig.dat_mac_dinh(tai_khoan);
    run(
        rig,
        sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1", "che_do_xem": che_do}}),
    )
}

fn don(rig: &support::Rig, sv: &FakeServer, che_do: &str) -> Value {
    don_as(rig, sv, che_do, "Nguoi")
}

fn table(screen: &Value) -> &Vec<Value> {
    screen["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "table")
        .expect("table")["rows"]
        .as_array()
        .unwrap()
}

fn one_view(cols: &[&str], query: &str, fmt: &str) -> Route {
    views(vec![view("v1", "V", true, query, cols, fmt)])
}

fn r(id: u32, tt: &str, han: &str) -> Value {
    json!({"ID": id.to_string(), "Title": format!("AB-{id}"), "TT": tt, "HAN": han})
}

#[test]
fn bg_60_a_choice_becomes_a_pill_with_its_colour_or_none() {
    let (sv, rig) = start(vec![
        one_view(&["Title", "TT"], "", ""),
        fields(),
        rows(vec![r(1, "X", ""), r(2, "Z", "")]),
    ]);
    let rows = table(&don(&rig, &sv, "V")).clone();
    assert_eq!(
        rows[0]["cells"][1],
        json!({"pills": [{"label": "X", "color": "#8AD28A"}]})
    );
    assert_eq!(rows[1]["cells"][1], json!({"pills": [{"label": "Z"}]}));
    assert_eq!(rows[0]["cells"][0], "AB-1", "text columns stay text");
}

#[test]
fn bg_61_a_multi_choice_keeps_its_values_in_order() {
    let mut row = r(1, "X", "");
    row["KQ"] = json!(["c", "a", "b"]);
    let (sv, rig) = start(vec![
        one_view(&["Title", "KQ"], "", ""),
        fields(),
        rows(vec![row]),
    ]);
    let c = table(&don(&rig, &sv, "V"))[0]["cells"][1].clone();
    let labels: Vec<&str> = c["pills"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["c", "a", "b"]);
}

#[test]
fn bg_62_people_become_cards_with_their_colour_and_no_email() {
    let mut row = r(1, "X", "");
    row["NL"] = json!([{"title": "Nguyễn A", "email": "a@example.com"}]);
    row["NG"] = json!([{"title": "Bình", "email": "b@example.com"}, {"title": "Chi", "email": "c@example.com"}]);
    let (sv, rig) = start(vec![
        one_view(&["Title", "NL", "NG"], "", ""),
        fields(),
        rows(vec![row]),
    ]);
    let out = don(&rig, &sv, "V");
    let c = &table(&out)[0]["cells"];
    assert_eq!(
        c[1],
        json!({"people": [{"name": "Nguyễn A", "color": "#a1b2c3"}]})
    );
    assert_eq!(c[2], json!({"people": [{"name": "Bình"}, {"name": "Chi"}]}));
    assert!(!out.to_string().contains("example.com"), "{out}");
}

#[test]
fn bg_63_the_views_are_asked_for_their_custom_formatter() {
    let (sv, rig) = start(vec![
        one_view(&["Title"], "", ""),
        fields(),
        rows(vec![r(1, "X", "")]),
    ]);
    don(&rig, &sv, "V");
    let ask = sv
        .requests()
        .into_iter()
        .find(|q| q.starts_with(VIEWS))
        .unwrap();
    assert!(
        ask.lines().next().unwrap().contains("CustomFormatter"),
        "{ask}"
    );
}

#[test]
fn bg_64_each_order_gets_the_colour_its_expression_gives() {
    let (sv, rig) = start(vec![
        one_view(&["Title", "TT", "HAN"], "", &dinh_dang_dong()),
        fields(),
        rows(vec![
            r(1, "X", "2099-01-01T00:00:00Z"),
            r(2, "Y", "2099-01-01T00:00:00Z"),
            r(3, "Z", "2000-01-01T00:00:00Z"),
            r(4, "Z", "2099-01-01T00:00:00Z"),
        ]),
    ]);
    let rows = table(&don(&rig, &sv, "V")).clone();
    let colour = |i: usize| rows[i].get("color").map(|c| c.as_str().unwrap().to_owned());
    assert_eq!(colour(0).as_deref(), Some("#F2C94C"));
    assert_eq!(colour(1).as_deref(), Some("#7FB2F0"));
    assert_eq!(colour(2).as_deref(), Some("#F5A9D0"));
    assert_eq!(colour(3), None);
}

#[test]
fn bg_65_an_expression_that_cannot_be_computed_gives_no_colour_and_no_error() {
    let fmt = json!({"additionalRowClass": {"operator": "+", "operands": [1, 2]}}).to_string();
    let (sv, rig) = start(vec![
        one_view(&["Title", "TT"], "", &fmt),
        fields(),
        rows(vec![r(1, "X", ""), r(2, "Y", "")]),
    ]);
    let out = don(&rig, &sv, "V");
    let rows = table(&out);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|x| x.get("color").is_none()), "{out}");
    assert!(!out.to_string().to_lowercase().contains("lỗi"), "{out}");
}

#[test]
fn bg_66_an_empty_null_or_broken_formatter_gives_no_colour() {
    for fmt in ["", "null", "{", "[]", "{\"additionalRowClass\": null}"] {
        let (sv, rig) = start(vec![
            one_view(&["Title", "TT"], "", fmt),
            fields(),
            rows(vec![r(1, "X", "")]),
        ]);
        let out = don(&rig, &sv, "V");
        assert!(table(&out)[0].get("color").is_none(), "{fmt:?}: {out}");
        assert_eq!(table(&out).len(), 1);
    }
}

#[test]
fn bg_67_a_column_the_view_does_not_show_is_read_from_the_order() {
    let fmt = json!({"additionalRowClass": ba_ngoi(
        json!({"operator": ">", "operands": ["[$SL]", 3]}), json!(lop("Gold")), json!(""))})
    .to_string();
    let mut row = r(1, "X", "");
    row["SL"] = json!(5);
    let (sv, rig) = start(vec![
        one_view(&["Title"], "", &fmt),
        fields(),
        rows(vec![row]),
    ]);
    assert_eq!(table(&don(&rig, &sv, "V"))[0]["color"], "#F2C94C");
}

fn nhom_row(id: u32, tt: &str, han: &str, dem: &str, hien: &str) -> Value {
    let mut x = r(id, tt, han);
    if !dem.is_empty() {
        x["TT.COUNT.group"] = json!(dem);
        x["TT.groupdisp"] = json!(hien);
    }
    x
}

#[test]
fn bg_68_a_group_is_a_group_row_without_arrow_or_dashes() {
    let q = "<GroupBy Collapse=\"TRUE\"><FieldRef Name=\"TT\"/></GroupBy>";
    let (sv, rig) = start(vec![
        one_view(&["Title", "TT"], q, ""),
        fields(),
        rows(vec![
            nhom_row(1, "X", "", "7", "X"),
            nhom_row(2, "X", "", "", ""),
            nhom_row(3, "Y", "", "", ""),
        ]),
    ]);
    let rows = table(&don(&rig, &sv, "V")).clone();
    assert_eq!(
        rows[0],
        json!({"group": {"label": "X", "count": 7, "level": 1}})
    );
    assert_eq!(rows[1]["id"], "1");
    assert_eq!(
        rows[3],
        json!({"group": {"label": "Y", "count": 1, "level": 1}})
    );
    assert!(!json!(rows).to_string().contains('▼'));
}

#[test]
fn bg_69_an_empty_group_is_named_and_two_levels_give_levels_1_and_2() {
    let q = "<GroupBy Collapse=\"TRUE\"><FieldRef Name=\"TT\"/><FieldRef Name=\"HAN\"/></GroupBy>";
    let (sv, rig) = start(vec![
        one_view(&["Title", "TT", "HAN"], q, ""),
        fields(),
        rows(vec![
            r(1, "X", "2099-01-01T00:00:00Z"),
            r(2, "", "2099-01-01T00:00:00Z"),
        ]),
    ]);
    let rows = table(&don(&rig, &sv, "V")).clone();
    let groups: Vec<(&str, u64)> = rows
        .iter()
        .filter_map(|x| x.get("group"))
        .map(|g| (g["label"].as_str().unwrap(), g["level"].as_u64().unwrap()))
        .collect();
    assert_eq!(groups.iter().map(|g| g.1).collect::<Vec<_>>(), [1, 2, 1, 2]);
    assert!(groups.iter().any(|g| g.0 == "(Trống)"), "{groups:?}");
    for g in rows.iter().filter(|x| x.get("group").is_some()) {
        assert!(g.get("id").is_none() && g.get("cells").is_none(), "{g}");
    }
}

#[test]
fn bg_70_orders_and_groups_together_stop_at_500() {
    let q = "<GroupBy Collapse=\"TRUE\"><FieldRef Name=\"TT\"/></GroupBy>";
    let list: Vec<Value> = (0..600)
        .map(|i| r(i, ["A", "B", "C"][(i / 200) as usize], ""))
        .collect();
    let (sv, rig) = start(vec![
        one_view(&["Title", "TT"], q, ""),
        fields(),
        rows(list),
    ]);
    let out = don(&rig, &sv, "V");
    assert_eq!(table(&out).len(), 500, "groups count too");
    assert!(out.to_string().contains("500"), "the notice stays");
}

#[test]
fn bg_71_me_is_the_email_of_the_account_chosen_at_the_tab() {
    let fmt = json!({"additionalRowClass": ba_ngoi(
        json!({"operator": "==", "operands": ["[$NL.email]", "@me"]}), json!(lop("Gold")), json!(""))})
    .to_string();
    let mut row = r(1, "X", "");
    row["NL"] = json!([{"title": "Nguyễn A", "email": "a@example.com"}]);
    let (sv, rig) = start(vec![
        one_view(&["Title", "NL"], "", &fmt),
        fields(),
        rows(vec![row]),
    ]);
    assert_eq!(
        table(&don_as(&rig, &sv, "V", "Nguoi"))[0]["color"],
        "#F2C94C"
    );
    assert!(
        table(&don_as(&rig, &sv, "V", "AI"))[0]
            .get("color")
            .is_none()
    );
}

fn tao_xem() -> Value {
    json!({"inputs": {"thao_tac": "tao", "ten": "Của tôi", "cot": "Mã đơn\nTrạng thái", "sap_xep": "",
        "loc": "", "nhom1": "", "nhom2": ""}})
}

#[test]
fn bg_72_a_view_made_in_the_app_uses_the_default_views_row_colours() {
    let vs = vec![
        view(
            "v1",
            "Mặc định",
            true,
            "",
            &["Title", "TT"],
            &dinh_dang_dong(),
        ),
        view("v2", "Khác", false, "", &["Title", "TT"], ""),
    ];
    let (sv, rig) = start(vec![views(vs), fields(), rows(vec![r(1, "X", "")])]);
    run(&rig, &sv, &["tab", "che-do-xem", "N1", "Nguoi"], &tao_xem());
    assert_eq!(table(&don(&rig, &sv, "Của tôi"))[0]["color"], "#F2C94C");

    let vs = vec![view("v1", "Mặc định", true, "", &["Title", "TT"], "")];
    let (sv, rig) = start(vec![views(vs), fields(), rows(vec![r(1, "X", "")])]);
    run(&rig, &sv, &["tab", "che-do-xem", "N1", "Nguoi"], &tao_xem());
    assert!(table(&don(&rig, &sv, "Của tôi"))[0].get("color").is_none());
}

#[test]
fn bg_73_a_sharepoint_view_with_its_own_formatter_does_not_borrow_the_defaults() {
    let own = json!({"additionalRowClass": lop("Pink")}).to_string();
    let vs = vec![
        view(
            "v1",
            "Mặc định",
            true,
            "",
            &["Title", "TT"],
            &dinh_dang_dong(),
        ),
        view("v2", "Riêng", false, "", &["Title", "TT"], &own),
    ];
    let (sv, rig) = start(vec![views(vs), fields(), rows(vec![r(1, "X", "")])]);
    assert_eq!(table(&don(&rig, &sv, "Riêng"))[0]["color"], "#F5A9D0");
}

#[test]
fn bg_74_text_number_and_date_columns_stay_plain_strings() {
    let mut row = r(1, "X", "2099-01-01T00:00:00Z");
    row["SL"] = json!(5);
    let (sv, rig) = start(vec![
        one_view(&["Title", "HAN", "SL"], "", ""),
        fields(),
        rows(vec![row]),
    ]);
    let c = table(&don(&rig, &sv, "V"))[0]["cells"].clone();
    assert_eq!(c[0], "AB-1");
    assert!(c[1].as_str().unwrap().starts_with("2099-01-01"), "{c}");
    assert_eq!(c[2], "5");
}

#[test]
fn bg_75_without_a_readable_view_the_old_plain_table_is_drawn() {
    let (sv, rig) = start(vec![
        route(
            VIEWS,
            "403 Forbidden",
            json!({"error": {"message": {"value": "no"}}}),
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

    let out = run(
        &rig,
        &sv,
        &["tab", "don"],
        &json!({"inputs": {"nguon": "N1", "tai_khoan": "Nguoi"}}),
    );
    assert_eq!(table(&out).len(), 1);
    let s = out.to_string();
    assert!(
        !s.contains("\"pills\"") && !s.contains("\"group\"") && !s.contains("\"color\""),
        "{s}"
    );
}

#[test]
fn bg_77_an_order_row_keeps_its_id_and_the_open_command() {
    let q = "<GroupBy Collapse=\"TRUE\"><FieldRef Name=\"TT\"/></GroupBy>";
    let (sv, rig) = start(vec![
        one_view(&["Title", "TT"], q, ""),
        fields(),
        rows(vec![r(7, "X", "")]),
    ]);
    let out = don(&rig, &sv, "V");
    let t = out["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "table")
        .unwrap();
    assert_eq!(table(&out)[1]["id"], "7");
    assert!(t["row_action"]["command"].to_string().contains("chi-tiet"));
}
