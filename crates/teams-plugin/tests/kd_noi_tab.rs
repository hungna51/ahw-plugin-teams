//! KD-15, KD-19, KD-20 and the search entry of the Orders tab (G15 điều 4, 5.2, 8; N7):
//! `truy_van.ids`, `truy_van.tim`, the temporary `Contains` search and the background sync.
//! Written before the code. All names, hosts and ids are invented.

use crate::support;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Output, Stdio};
use std::time::{Duration, Instant};
use support::{FakeServer, Rig, Route, route};
use teams_graph::kho::{BanGhi, Kho};
use teams_graph::nguon::Vai;

const FIELDS: &str = "GET /sites/A/_api/web/lists(guid'l1')/fields";
const VIEWS: &str = "GET /sites/A/_api/web/lists(guid'l1')/views";
const CONTENTTYPES: &str = "GET /sites/A/_api/web/lists(guid'l1')/contenttypes";
const RENDER: &str = "POST /sites/A/_api/web/lists(guid'l1')/RenderListDataAsStream";
const DELTA: &str = "GET /v1.0/sites/s1/lists/l1/items/delta";

fn fields() -> Route {
    let f = |n: &str, t: &str, t2: &str| json!({"InternalName": n, "Title": t2, "TypeAsString": t, "Hidden": false});
    route(
        FIELDS,
        "200 OK",
        json!({"value": [
            f("Title", "Text", "Mã đơn"), f("TT", "Choice", "Trạng thái"),
            f("NL", "User", "Người làm"), f("NC", "UserMulti", "Người check"),
            f("CY", "Note", "Chú ý"),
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
                "ViewType": "HTML", "ViewQuery": "", "ViewFields": {"Items": ["LinkTitle", "TT"]}}]}),
        ),
    ]
}

fn start(mut rs: Vec<Route>) -> (FakeServer, Rig) {
    let mut all = std::mem::take(&mut rs);
    all.extend(base());
    let sv = FakeServer::start(all);
    let rig = Rig::new();
    rig.seed_sources(&sv.url);
    // The source also has the note role.
    let tep = rig.data().join("sources.json");
    let mut so = rig.json(tep.clone());
    for n in so["nguon"].as_array_mut().unwrap() {
        n["vai"]["chu_y"] = json!("CY");
    }
    std::fs::write(tep, so.to_string()).unwrap();
    (sv, rig)
}

/// The three roles of the store, as the first source of the rig has them.
fn vai_cua(rig: &Rig) -> BTreeMap<Vai, String> {
    let so = rig.json(rig.data().join("sources.json"));
    let v = &so["nguon"][0]["vai"];
    [
        (Vai::NguoiLam, "nguoi_lam"),
        (Vai::NguoiCheck, "nguoi_check"),
        (Vai::ChuY, "chu_y"),
    ]
    .into_iter()
    .filter_map(|(vai, k)| v[k].as_str().map(|c| (vai, c.to_string())))
    .collect()
}

/// A store for `N1`/`AI` with orders 1..=3; ready and updated at `cap_nhat`, or still being built.
fn dung_kho(rig: &Rig, cap_nhat: Option<&str>) {
    let src = rig.json(rig.data().join("sources.json"));
    let url = src["nguon"][0]["list_url"]
        .as_str()
        .unwrap()
        .trim_end_matches("/sites/A/Lists/B");
    let delta = format!("{url}/v1.0/sites/s1/lists/l1/items/delta?token=d0");
    let mut k = Kho::mo(&rig.data(), "l1", "N1", "AI", &vai_cua(rig)).unwrap();
    let lo = vec![
        BanGhi::moi(1, "Z-100", &["Nguyễn Văn A"], &[], "gấp", "t"),
        BanGhi::moi(2, "Z-200", &["Trần Hùng"], &[], "", "t"),
        BanGhi::moi(3, "Q-300", &["Nguyễn Văn A"], &[], "", "t"),
    ];
    let khoa = k.khoa().to_string();
    k.luu_lo(&khoa, &lo, &[], Some(&delta), cap_nhat).unwrap();
}

fn chay_tho(rig: &Rig, sv: &FakeServer, tv: &Value, nen: bool) -> Output {
    let mut c = rig.command();
    if nen {
        c.env_remove("AHW_TEAMS_KHONG_NEN");
    }
    let mut con = c
        .args(["tab", "don"])
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let vao = json!({"inputs": {"nguon": "N1"}, "truy_van": tv});
    con.stdin
        .take()
        .unwrap()
        .write_all(vao.to_string().as_bytes())
        .unwrap();
    con.wait_with_output().unwrap()
}

fn don(rig: &Rig, sv: &FakeServer, tv: Value) -> Value {
    let o = chay_tho(rig, sv, &tv, false);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

fn loi(rig: &Rig, sv: &FakeServer, tv: Value) -> String {
    let o = chay_tho(rig, sv, &tv, false);
    assert!(!o.status.success());
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn xmls(sv: &FakeServer) -> Vec<String> {
    sv.requests()
        .into_iter()
        .filter(|r| r.starts_with(RENDER))
        .map(|yc| {
            let than: Value = serde_json::from_str(yc.split("\r\n\r\n").nth(1).unwrap()).unwrap();
            than["parameters"]["ViewXml"].as_str().unwrap().to_string()
        })
        .collect()
}

fn render(rows: &[&str]) -> Route {
    let rows: Vec<Value> = rows
        .iter()
        .map(|i| json!({"ID": i, "Title": format!("AB-{i}"), "TT": "A"}))
        .collect();
    route(RENDER, "200 OK", json!({"Row": rows}))
}

fn ids_dong(v: &Value) -> Vec<String> {
    v["dong"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_str().unwrap().to_string())
        .collect()
}

const FUTURE: &str = "2099-01-01T00:00:00Z";

#[test]
fn kd_15_ids_make_id_in_and_keep_group_sort_and_filter() {
    let (sv, rig) = start(vec![render(&["1", "3"])]);
    don(
        &rig,
        &sv,
        json!({"ids": [3, 1], "sap_xep": {"cot": "Title", "giam": true},
               "loc": {"TT": ["A"]}, "nhom": [{"cot": "TT"}]}),
    );
    let x = &xmls(&sv)[0];
    assert!(
        x.contains(r#"<In><FieldRef Name="ID"/><Values><Value Type="Counter">3</Value><Value Type="Counter">1</Value></Values></In>"#),
        "{x}"
    );
    assert!(x.contains("<And>") && x.contains("<GroupBy"), "{x}");
    assert!(
        x.contains(r#"<FieldRef Name="Title" Ascending="FALSE"/>"#),
        "{x}"
    );
}

#[test]
fn kd_15_more_than_500_ids_are_refused_and_nothing_is_sent() {
    let (sv, rig) = start(vec![render(&[])]);
    let nhieu: Vec<i64> = (1..=501).collect();
    let e = loi(&rig, &sv, json!({"ids": nhieu}));
    assert!(e.contains("500"), "{e}");
    assert!(xmls(&sv).is_empty());
    let e = loi(&rig, &sv, json!({"ids": ["x"]}));
    assert!(e.contains("ids"), "{e}");
}

#[test]
fn kd_15_no_ids_runs_as_before() {
    let (sv, rig) = start(vec![render(&["1"])]);
    for tv in [json!({}), json!({"ids": []}), json!({"ids": null})] {
        don(&rig, &sv, tv);
    }
    assert!(xmls(&sv).iter().all(|x| !x.contains("<In>")));
}

#[test]
fn kd_15_without_a_sort_the_rows_come_in_the_rank_of_the_ids_and_page_by_offset() {
    let (sv, rig) = start(vec![render(&["1", "2", "3"])]);
    let v = don(&rig, &sv, json!({"ids": [3, 1, 2], "lo": 2}));
    assert_eq!(ids_dong(&v), ["3", "1"]);
    assert_eq!(
        (v["has_more"].clone(), v["tong"].clone()),
        (json!(true), json!(3))
    );
    let v2 = don(
        &rig,
        &sv,
        json!({"ids": [3, 1, 2], "lo": 2, "con_tro": v["con_tro"]}),
    );
    assert_eq!(ids_dong(&v2), ["2"]);
    assert_eq!(v2["has_more"], false);
    // a sort turns the ranking off: the order is SharePoint's
    let v3 = don(
        &rig,
        &sv,
        json!({"ids": [3, 1, 2], "sap_xep": {"cot": "Title", "giam": false}}),
    );
    assert_eq!(ids_dong(&v3), ["1", "2", "3"]);
}

#[test]
fn kd_15_ids_and_tim_do_not_go_together() {
    let (sv, rig) = start(vec![render(&[])]);
    let e = loi(&rig, &sv, json!({"ids": [1], "tim": {"chuoi": "a"}}));
    assert!(e.contains("không đi cùng"), "{e}");
}

#[test]
fn kd_tim_with_a_ready_store_asks_for_the_ids_it_found() {
    let (sv, rig) = start(vec![render(&["1", "3"])]);
    dung_kho(&rig, Some(FUTURE));
    let v = don(&rig, &sv, json!({"tim": {"chuoi": "nguyen van"}}));
    let t = &v["tim"];
    assert_eq!(
        (
            t["tong"].clone(),
            t["bi_cat"].clone(),
            t["tam"].clone(),
            t["dang_lap"].clone()
        ),
        (json!(2), json!(false), json!(false), json!(false))
    );
    assert_eq!(t["cu"], false);
    assert_eq!(t["ids"].as_array().unwrap().len(), 2);
    let x = &xmls(&sv)[0];
    assert!(x.contains("<In>") && !x.contains("Contains"), "{x}");
    assert_eq!(ids_dong(&v).len(), 2);
    // `@` names: only that person
    let v = don(
        &rig,
        &sv,
        json!({"tim": {"chuoi": "", "nguoi": ["Trần Hùng"]}}),
    );
    assert_eq!(v["tim"]["tong"], 1);
}

#[test]
fn kd_tim_with_nothing_found_sends_no_query() {
    let (sv, rig) = start(vec![render(&["1"])]);
    dung_kho(&rig, Some(FUTURE));
    let v = don(&rig, &sv, json!({"tim": {"chuoi": "khong-co-gi"}}));
    assert_eq!(v["dong"], json!([]));
    assert_eq!(
        (v["tong"].clone(), v["tim"]["tong"].clone()),
        (json!(0), json!(0))
    );
    assert!(xmls(&sv).is_empty());
}

#[test]
fn kd_tim_blank_is_the_normal_list() {
    let (sv, rig) = start(vec![render(&["1"])]);
    dung_kho(&rig, Some(FUTURE));
    let v = don(&rig, &sv, json!({"tim": {"chuoi": "  "}}));
    assert!(v.get("tim").is_none());
    assert_eq!(ids_dong(&v), ["1"]);
}

/// KD-19: while the store is being built (or missing) the search is `Contains` on the code and
/// the note, answers `tam: true`, and finds nothing by name.
#[test]
fn kd_19_temporary_search_while_the_store_is_being_built() {
    for dung in [false, true] {
        let (sv, rig) = start(vec![render(&["1"])]);
        if dung {
            dung_kho(&rig, None);
        }
        let v = don(&rig, &sv, json!({"tim": {"chuoi": "ab 12"}}));
        assert_eq!(v["tim"]["tam"], true);
        assert_eq!(v["tim"]["dang_lap"], true);
        assert_eq!(v["tim"]["tong"], 1);
        let x = xmls(&sv).pop().unwrap();
        assert!(
            x.contains(
                r#"<Contains><FieldRef Name="Title"/><Value Type="Text">ab</Value></Contains>"#
            ) && x.contains(r#"<FieldRef Name="CY"/><Value Type="Note">12</Value>"#)
                && !x.contains("<In>"),
            "{x}"
        );
        // a name alone cannot be searched yet
        let n = don(
            &rig,
            &sv,
            json!({"tim": {"chuoi": "", "nguoi": ["Trần Hùng"]}}),
        );
        assert_eq!(
            (n["tim"]["tam"].clone(), n["dong"].clone()),
            (json!(true), json!([]))
        );
    }
}

/// N7: SharePoint refuses `Contains` on the note: the search falls back to the code and the
/// refusal is recorded, so it is asked once.
#[test]
fn n7_a_refused_note_filter_falls_back_to_the_code_and_is_remembered() {
    let (sv, rig) = start(vec![
        route(
            RENDER,
            "400 Bad Request",
            json!({"error": {"message": "no"}}),
        )
        .contains("CY"),
        render(&["1"]),
    ]);
    let v = don(&rig, &sv, json!({"tim": {"chuoi": "ab"}}));
    assert_eq!(v["tim"]["tam"], true);
    assert_eq!(ids_dong(&v), ["1"]);
    assert!(!xmls(&sv).pop().unwrap().contains("CY"));
    let antes = xmls(&sv).len();
    don(&rig, &sv, json!({"tim": {"chuoi": "ab"}}));
    // only the real query this time: no new probe
    assert_eq!(xmls(&sv).len(), antes + 1);
    let ghi = std::fs::read_to_string(rig.data().join("kho-tim-tam.json")).unwrap();
    assert!(ghi.contains("false") && !ghi.contains("l1"), "{ghi}");
}

fn don_delta(id: i64, ma: &str) -> Value {
    json!({"id": id.to_string(), "lastModifiedDateTime": "2026-01-01T00:00:00Z",
        "fields": {"Title": ma, "NLLookupId": "15", "CY": ""}})
}

fn mang_delta() -> Vec<Route> {
    vec![
        route(
            DELTA,
            "200 OK",
            json!({"value": [don_delta(1, "Z-1"), don_delta(2, "Z-2")],
                   "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=d1"}),
        ),
        support::hanh_dong::raw(
            "GET /v1.0/sites/s1/lists/l1/columns",
            r#"{"value":[{"name":"Title","displayName":"Mã đơn","text":{}},
              {"name":"NL","displayName":"NL","personOrGroup":{}},
              {"name":"NC","displayName":"NC","personOrGroup":{"allowMultipleSelection":true}},
              {"name":"CY","displayName":"CY","text":{"allowMultipleLines":true}}]}"#,
        ),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/15",
            "200 OK",
            json!({"id": "15", "fields": {"Title": "Nguyễn Văn A"}}),
        ),
        route(
            "GET /v1.0/sites/s1/lists?",
            "200 OK",
            json!({"value": [{"id": "l1", "webUrl": "{URL}/sites/A/Lists/B"}, {"id": "uil", "webUrl": "{URL}/sites/A/_catalogs/users"}]}),
        ),
    ]
}

fn cho_kho(rig: &Rig, dung: impl Fn(&mut Kho) -> bool) -> bool {
    let han = Instant::now() + Duration::from_secs(20);
    while Instant::now() < han {
        if teams_graph::kho::co_tep(&rig.data()) {
            let mut k = Kho::mo(&rig.data(), "l1", "N1", "AI", &vai_cua(rig)).unwrap();
            if dung(&mut k) {
                return true;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    false
}

/// KD-20: the first open of the tab starts the build in a detached child and returns at once.
#[test]
fn kd_20_first_open_builds_the_store_in_the_background() {
    let mut rs = mang_delta();
    rs.push(render(&["1"]));
    let (sv, rig) = start(rs);
    assert!(!teams_graph::kho::co_tep(&rig.data()));
    let o = chay_tho(&rig, &sv, &json!({}), true);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(
        cho_kho(&rig, |k| {
            let t = k.trang_thai().unwrap();
            !t.dang_lap && t.so_don == 2
        }),
        "the store was not built"
    );
}

/// An old store is brought up to date by a `tim` (5 minutes), without making the answer wait.
#[test]
fn kd_05_search_on_an_old_store_starts_an_incremental_round() {
    let mut rs = mang_delta();
    rs.push(render(&["1"]));
    let (sv, rig) = start(rs);
    dung_kho(&rig, Some("2000-01-01T00:00:00Z"));
    let o = chay_tho(&rig, &sv, &json!({"tim": {"chuoi": "z"}}), true);
    assert!(o.status.success());
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["tim"]["cu"], true);
    assert!(
        cho_kho(&rig, |k| k.trang_thai().unwrap().cap_nhat.as_deref()
            != Some("2000-01-01T00:00:00Z")),
        "no round ran"
    );
}

fn so_delta(sv: &FakeServer) -> usize {
    sv.requests()
        .iter()
        .filter(|r| r.starts_with(DELTA))
        .count()
}

fn cho_delta(sv: &FakeServer, al_menos: usize) -> bool {
    let han = Instant::now() + Duration::from_secs(20);
    while Instant::now() < han {
        if so_delta(sv) >= al_menos {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// `mo_tab: true` asks for a round even when the store is fresh; without it a fresh store is left.
#[test]
fn kd_05_mo_tab_starts_a_round_on_a_fresh_store() {
    let mut rs = mang_delta();
    rs.push(render(&["1"]));
    let (sv, rig) = start(rs);
    dung_kho(&rig, Some(FUTURE));
    assert!(chay_tho(&rig, &sv, &json!({}), true).status.success());
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(so_delta(&sv), 0, "a fresh store needs no round");
    assert!(
        chay_tho(&rig, &sv, &json!({"mo_tab": true}), true)
            .status
            .success()
    );
    assert!(cho_delta(&sv, 1), "mo_tab started no round");
}

/// Every first-page request wants a child; within 30 s only one goes out.
#[test]
fn kd_20_a_second_child_within_30_seconds_is_not_started() {
    let mut rs = mang_delta();
    rs.push(render(&["1"]));
    let (sv, rig) = start(rs);
    assert!(chay_tho(&rig, &sv, &json!({}), true).status.success());
    assert!(
        cho_kho(&rig, |k| !k.trang_thai().unwrap().dang_lap),
        "the store was not built"
    );
    let antes = so_delta(&sv);
    for _ in 0..2 {
        assert!(
            chay_tho(&rig, &sv, &json!({"mo_tab": true}), true)
                .status
                .success()
        );
    }
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(so_delta(&sv), antes, "a child was started again");
}

/// A write by the plugin starts a round (no throttle), once the store exists.
#[test]
fn kd_05_a_write_starts_a_round() {
    use support::hanh_dong::{act_block, rig, routes, token_ok};
    // The delta route first, then the read fixture of the write actions.
    let mut rs: Vec<Route> = mang_delta().into_iter().take(1).collect();
    rs.push(route(
        "PATCH /v1.0/sites/s1/lists/l1/items/",
        "200 OK",
        json!({}),
    ));
    rs.extend(routes(token_ok()));
    let (rig, sv) = rig(rs);
    dung_kho(&rig, Some(FUTURE));
    let args = json!({"nguon": "N1", "don": "7", "sua": {"do_kho": 3}});
    let kq = act_block(
        &rig,
        &sv,
        "sua-don",
        &args,
        None,
        &[("AHW_TEAMS_KHONG_NEN", "")],
    );
    assert!(kq.ok, "{} {}", kq.value, kq.stderr);
    assert!(cho_delta(&sv, 1), "the write started no round");
}

fn chay_kho(rig: &Rig, sv: &FakeServer, args: &[&str], vao: &Value) -> (bool, Value, String) {
    let mut con = rig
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
    con.stdin
        .take()
        .unwrap()
        .write_all(vao.to_string().as_bytes())
        .unwrap();
    let o = con.wait_with_output().unwrap();
    (
        o.status.success(),
        serde_json::from_slice(&o.stdout).unwrap_or(Value::Null),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

#[test]
fn tab_tim_goi_y_and_tim_nguoi_answer_with_a_view() {
    let (sv, rig) = start(vec![]);
    dung_kho(&rig, Some(FUTURE));
    let (ok, v, e) = chay_kho(
        &rig,
        &sv,
        &["tab", "tim-goi-y", "N1"],
        &json!({"chuoi": "nguyen"}),
    );
    assert!(ok, "{e}");
    assert_eq!(v["view"], "tim_goi_y");
    assert_eq!(v["goi_y"][0]["gia_tri"], "Nguyễn Văn A");
    assert_eq!(v["dang_lap"], false);
    let (ok, v, e) = chay_kho(
        &rig,
        &sv,
        &["tab", "tim-nguoi", "N1"],
        &json!({"chuoi": "tran"}),
    );
    assert!(ok, "{e}");
    assert_eq!(v["view"], "tim_nguoi");
    assert_eq!(v["nguoi"][0]["ten"], "Trần Hùng");
    assert!(
        xmls(&sv).is_empty() && sv.requests().is_empty(),
        "no request to SharePoint"
    );
}

/// A search with a group or a sort keeps the `ID In` and leaves the order to SharePoint.
#[test]
fn kd_tim_with_group_or_sort_on_a_ready_store() {
    let (sv, rig) = start(vec![render(&["1", "3"])]);
    dung_kho(&rig, Some(FUTURE));
    let v = don(
        &rig,
        &sv,
        json!({"tim": {"chuoi": "nguyen"}, "nhom": [{"cot": "TT"}]}),
    );
    assert_eq!(v["tim"]["tong"], 2);
    let v = don(
        &rig,
        &sv,
        json!({"tim": {"chuoi": "nguyen"}, "sap_xep": {"cot": "Title", "giam": false}}),
    );
    assert_eq!(ids_dong(&v), ["1", "3"]);
    let x = xmls(&sv);
    assert!(
        x[0].contains("<In>") && x[0].contains("<GroupBy"),
        "{}",
        x[0]
    );
    assert!(x[1].contains("<In>") && x[1].contains(r#"<FieldRef Name="Title" Ascending="TRUE"/>"#));
}

#[test]
fn kd_15_a_broken_rank_cursor_is_refused() {
    let (sv, rig) = start(vec![render(&["1", "2"])]);
    let v = don(&rig, &sv, json!({"ids": [2, 1], "lo": 1}));
    let mut c: Value = serde_json::from_str(v["con_tro"].as_str().unwrap()).unwrap();
    c["h"] = json!("?rank=zz");
    let e = loi(
        &rig,
        &sv,
        json!({"ids": [2, 1], "lo": 1, "con_tro": c.to_string()}),
    );
    assert!(e.contains("con_tro"), "{e}");
}

/// The child prints nothing: its last error is kept and shown by `tim` and `kho trang-thai`.
#[test]
fn kd_12_the_last_sync_error_is_kept_and_shown() {
    let (sv, rig) = start(vec![
        route(DELTA, "403 Forbidden", json!({"error": {"message": "no"}})),
        render(&["1", "3"]),
    ]);
    dung_kho(&rig, Some("2000-01-01T00:00:00Z"));
    // Source and account on stdin, as the child gets them.
    let (ok, _, e) = chay_kho(
        &rig,
        &sv,
        &["kho", "dong-bo"],
        &json!({"nguon": "N1", "tai_khoan": "AI"}),
    );
    assert!(!ok && !e.is_empty());
    let (_, tt, _) = chay_kho(&rig, &sv, &["kho", "trang-thai", "N1", "AI"], &json!({}));
    assert!(
        tt["loi_cuoi"]["loi"]
            .as_str()
            .unwrap()
            .contains("đăng nhập"),
        "{tt}"
    );
    assert!(tt["loi_cuoi"]["luc"].is_string());
    let v = don(&rig, &sv, json!({"tim": {"chuoi": "nguyen"}}));
    assert!(v["tim"]["loi_dong_bo"]["loi"].is_string(), "{v}");
}

#[test]
fn kd_b6_a_tag_still_filters_with_ids_and_with_tim() {
    let (sv, rig) = start(vec![render(&["1", "3"])]);
    don(&rig, &sv, json!({"ids": [3, 1], "tag": ["Đang check"]}));
    let x = &xmls(&sv)[0];
    assert!(
        x.contains(r#"<Value Type="Choice">Đang check</Value>"#),
        "{x}"
    );
    assert!(x.contains("<In>") && x.contains("<And>"), "{x}");
    dung_kho(&rig, Some(FUTURE));
    don(
        &rig,
        &sv,
        json!({"tim": {"chuoi": "nguyen van"}, "tag": ["Đang check"]}),
    );
    let x = xmls(&sv).pop().unwrap();
    assert!(
        x.contains(r#"<Value Type="Choice">Đang check</Value>"#) && x.contains("<In>"),
        "{x}"
    );
}
