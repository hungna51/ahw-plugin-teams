//! I-SN-* (`specs/g14v2-b6-tests.md`): `tab sua-nhieu` writes one set of fields to many orders.
//! Written before the code. All names, hosts and ids are invented.

use crate::support;

use serde_json::{Value, json};
use std::io::Write;
use std::process::{Output, Stdio};
use support::{FakeServer, Route, route};

const BATCH: &str = "POST /v1.0/$batch";
const COT_GRAPH: &str = r#"{"value":[
  {"name":"Title","displayName":"Mã đơn","text":{}},
  {"name":"TT","displayName":"Trạng thái","choice":{"choices":["X","Y"]}},
  {"name":"DK","displayName":"Độ khó","number":{}},
  {"name":"GHI","displayName":"Ghi chú","text":{"allowMultipleLines":true}},
  {"name":"NHAN","displayName":"Nhãn","choice":{"choices":["a","b","c"],"allowMultiple":true}},
  {"name":"BB","displayName":"Bắt buộc","required":true,"text":{}}
]}"#;

/// What the account may do with order `id`: every right, or none.
fn quyen(id: &str, du: bool) -> Route {
    Route {
        khop: Box::leak(
            format!("GET /sites/A/_api/web/lists(guid'l1')/items({id})/effectiveBasePermissions")
                .into_boxed_str(),
        ),
        ..route(
            "",
            "200 OK",
            json!({"High": 2147483647, "Low": if du { 4_294_967_295u64 } else { 0 }}),
        )
    }
}

fn tat_ca_quyen() -> Route {
    route(
        "GET /sites/A/_api/web/lists(guid'l1')/items(",
        "200 OK",
        json!({"High": 2147483647, "Low": 4_294_967_295u64}),
    )
}

fn ok(n: usize) -> Route {
    let r: Vec<Value> = (1..=n)
        .map(|i| json!({"id": i.to_string(), "status": 200, "body": {}}))
        .collect();
    route(BATCH, "200 OK", json!({"responses": r}))
}

fn start(mut rs: Vec<Route>) -> (FakeServer, support::Rig) {
    let mut all = vec![
        support::hanh_dong::token_ok(),
        support::hanh_dong::raw("GET /v1.0/sites/s1/lists/l1/columns", COT_GRAPH),
    ];
    all.append(&mut rs);
    let sv = FakeServer::start(all);
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);
    (sv, rig)
}

fn run_raw(rig: &support::Rig, sv: &FakeServer, st: &Value) -> Output {
    let mut st = st.clone();
    st["inputs"] = json!({"nguon": "N1"});
    let mut child = rig
        .command()
        .args(["tab", "sua-nhieu"])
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
        .write_all(st.to_string().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn run(rig: &support::Rig, sv: &FakeServer, st: Value) -> Value {
    let out = run_raw(rig, sv, &st);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn loi(rig: &support::Rig, sv: &FakeServer, st: Value) -> String {
    let out = run_raw(rig, sv, &st);
    assert!(!out.status.success(), "should fail");
    String::from_utf8_lossy(&out.stderr).to_string()
}

/// The JSON bodies of the `$batch` requests, in order.
fn lo(sv: &FakeServer) -> Vec<Value> {
    sv.requests()
        .into_iter()
        .filter(|r| r.starts_with(BATCH))
        .map(|r| serde_json::from_str(r.split("\r\n\r\n").nth(1).unwrap()).unwrap())
        .collect()
}

fn ids(v: &Value, k: &str) -> Vec<String> {
    v[k].as_array()
        .unwrap()
        .iter()
        .map(|x| {
            x.as_str()
                .unwrap_or(x["id"].as_str().unwrap_or(""))
                .to_string()
        })
        .collect()
}

#[test]
fn i_sn_01_only_the_touched_fields_are_written_and_an_order_without_the_right_is_skipped_and_named()
{
    let (sv, rig) = start(vec![quyen("8", false), tat_ca_quyen(), ok(2)]);
    let v = run(&rig, &sv, json!({"ids": ["7", 8, "9"], "o": {"TT": "Y"}}));
    assert_eq!(ids(&v, "da_sua"), ["7", "9"]);
    assert_eq!(v["loi"][0]["id"], "8");
    assert!(v["loi"][0]["ly_do"].as_str().unwrap().contains("quyền"));
    let b = lo(&sv);
    assert_eq!(b.len(), 1);
    let r = b[0]["requests"].as_array().unwrap();
    assert_eq!(r.len(), 2, "the order without the right is not sent");
    assert_eq!(r[0]["method"], "PATCH");
    assert_eq!(r[0]["url"], "/sites/s1/lists/l1/items/7/fields");
    assert_eq!(r[1]["url"], "/sites/s1/lists/l1/items/9/fields");
    assert_eq!(r[0]["body"], json!({"TT": "Y"}));
    // Not one single-order PATCH: the batch is the only write.
    assert!(!sv.requests().iter().any(|q| q.starts_with("PATCH")));
}

#[test]
fn i_sn_02_a_multi_choice_takes_the_whole_new_set_and_null_clears() {
    let (sv, rig) = start(vec![tat_ca_quyen(), ok(1)]);
    run(
        &rig,
        &sv,
        json!({"ids": ["7"], "o": {"NHAN": ["a", "c"], "GHI": null, "DK": null}}),
    );
    let body = &lo(&sv)[0]["requests"][0]["body"];
    assert_eq!(body["NHAN"], json!(["a", "c"]));
    assert_eq!(body["NHAN@odata.type"], "Collection(Edm.String)");
    assert!(body["GHI"].is_null() && body.as_object().unwrap().contains_key("GHI"));
    assert!(body["DK"].is_null() && body.as_object().unwrap().contains_key("DK"));
    assert!(
        !body.as_object().unwrap().contains_key("TT"),
        "an untouched field is not sent"
    );
    // An empty set empties the column.
    run(&rig, &sv, json!({"ids": ["7"], "o": {"NHAN": []}}));
    assert_eq!(lo(&sv)[1]["requests"][0]["body"]["NHAN"], json!([]));
}

#[test]
fn i_sn_03_orders_go_in_batches_of_20_and_each_answer_is_read() {
    let (sv, rig) = start(vec![tat_ca_quyen(), ok(20)]);
    let tat: Vec<String> = (1..=45).map(|i| i.to_string()).collect();
    let v = run(&rig, &sv, json!({"ids": tat, "o": {"TT": "X"}}));
    let b = lo(&sv);
    let dai: Vec<usize> = b
        .iter()
        .map(|x| x["requests"].as_array().unwrap().len())
        .collect();
    assert_eq!(dai, [20, 20, 5]);
    assert_eq!(v["da_sua"].as_array().unwrap().len(), 45);
    assert!(v["loi"].as_array().unwrap().is_empty());
}

#[test]
fn i_sn_04_a_refused_write_is_reported_with_its_reason_and_the_others_stand() {
    let (sv, rig) = start(vec![
        tat_ca_quyen(),
        route(
            BATCH,
            "200 OK",
            json!({"responses": [
                {"id": "1", "status": 200, "body": {}},
                {"id": "2", "status": 403, "body": {"error": {"message": "Access denied"}}},
            ]}),
        ),
    ]);
    let v = run(&rig, &sv, json!({"ids": ["7", "8"], "o": {"TT": "X"}}));
    assert_eq!(ids(&v, "da_sua"), ["7"]);
    assert_eq!(v["loi"][0]["id"], "8");
    let l = v["loi"][0]["ly_do"].as_str().unwrap();
    assert!(l.contains("403") && l.contains("Access denied"), "{l}");
}

#[test]
fn i_sn_05_a_bad_request_writes_nothing() {
    let (sv, rig) = start(vec![tat_ca_quyen(), ok(1)]);
    let tat: Vec<String> = (1..=501).map(|i| i.to_string()).collect();
    for (st, tu) in [
        (json!({"ids": [], "o": {"TT": "X"}}), "ids"),
        (json!({"o": {"TT": "X"}}), "ids"),
        (json!({"ids": tat, "o": {"TT": "X"}}), "ids"),
        (json!({"ids": ["a1"], "o": {"TT": "X"}}), "không hợp lệ"),
        (json!({"ids": ["7"], "o": {}}), "`o`"),
        (json!({"ids": ["7"]}), "`o`"),
        (json!({"ids": ["7"], "o": {"ZZ": "X"}}), "ZZ"),
        (
            json!({"ids": ["7"], "o": {"TT": "Q"}}),
            "không có trong danh sách",
        ),
        (json!({"ids": ["7"], "o": {"TT": "X", "DK": "abc"}}), "số"),
    ] {
        let e = loi(&rig, &sv, st.clone());
        assert!(e.contains(tu), "{st}: {e}");
    }
    assert!(lo(&sv).is_empty());
    assert!(
        !sv.requests()
            .iter()
            .any(|q| q.contains("effectiveBasePermissions")),
        "no right was read either"
    );
}

#[test]
fn i_sn_06_a_right_that_cannot_be_read_skips_the_order_with_a_reason() {
    let (sv, rig) = start(vec![
        route(
            "GET /sites/A/_api/web/lists(guid'l1')/items(8)/effectiveBasePermissions",
            "500 Internal Server Error",
            json!({}),
        ),
        tat_ca_quyen(),
        ok(1),
    ]);
    let v = run(&rig, &sv, json!({"ids": ["8", "9"], "o": {"TT": "X"}}));
    assert_eq!(ids(&v, "da_sua"), ["9"]);
    assert!(v["loi"][0]["ly_do"].as_str().unwrap().contains("quyền"));
}

#[test]
fn i_sn_07_the_batch_is_all_or_nothing_for_the_call_and_every_order_of_a_lost_batch_is_reported() {
    let (sv, rig) = start(vec![
        tat_ca_quyen(),
        route(
            BATCH,
            "401 Unauthorized",
            json!({"error": {"message": "no"}}),
        ),
    ]);
    let v = run(&rig, &sv, json!({"ids": ["7", "8"], "o": {"TT": "X"}}));
    assert!(v["da_sua"].as_array().unwrap().is_empty());
    assert_eq!(v["loi"].as_array().unwrap().len(), 2);
}

#[test]
fn i_sn_08_a_required_column_cannot_be_emptied() {
    let (sv, rig) = start(vec![tat_ca_quyen(), ok(1)]);
    for v in [json!(null), json!("  ")] {
        let e = loi(&rig, &sv, json!({"ids": ["7"], "o": {"BB": v}}));
        assert!(e.contains("bắt buộc"), "{e}");
    }
    assert!(lo(&sv).is_empty());
    run(&rig, &sv, json!({"ids": ["7"], "o": {"BB": "có"}}));
    assert_eq!(lo(&sv)[0]["requests"][0]["body"], json!({"BB": "có"}));
}

#[test]
fn i_sn_09_a_throttled_order_is_tried_once_more_after_the_wait() {
    let (sv, rig) = start(vec![
        tat_ca_quyen(),
        route(
            BATCH,
            "200 OK",
            json!({"responses": [
                {"id": "1", "status": 200, "body": {}},
                {"id": "2", "status": 429, "headers": {"Retry-After": "0"}, "body": {}},
            ]}),
        )
        .once(),
        ok(1),
    ]);
    let v = run(&rig, &sv, json!({"ids": ["7", "8"], "o": {"TT": "X"}}));
    assert_eq!(ids(&v, "da_sua"), ["7", "8"]);
    let b = lo(&sv);
    assert_eq!(b.len(), 2);
    assert_eq!(b[1]["requests"].as_array().unwrap().len(), 1);
    assert_eq!(
        b[1]["requests"][0]["url"],
        "/sites/s1/lists/l1/items/8/fields"
    );
}

#[test]
fn i_sn_10_repeated_ids_count_once_and_the_cap_is_on_the_list_as_sent() {
    let (sv, rig) = start(vec![tat_ca_quyen(), ok(1)]);
    let v = run(&rig, &sv, json!({"ids": ["7", 7, "7"], "o": {"TT": "X"}}));
    assert_eq!(ids(&v, "da_sua"), ["7"]);
    let tat: Vec<&str> = vec!["1"; 501];
    let e = loi(&rig, &sv, json!({"ids": tat, "o": {"TT": "X"}}));
    assert!(e.contains("ids"), "{e}");
}
