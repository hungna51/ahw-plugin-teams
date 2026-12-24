//! `tab nhan-viec`: the read-only feed AHW takes orders from. Tags of the AI account with the
//! sender's id, orders whose assignee became the AI account and who set it. Never writes.

use crate::support;

use std::io::Write;
use std::process::Stdio;

use serde_json::{Value, json};
use support::hanh_dong::{COT, raw, token_ok};
use support::{FakeServer, Rig, Route, route};

const AI_TAG: &str = r#"<at id="0">Tài khoản AI</at>"#;

fn ms(iso: &str) -> i64 {
    teams_graph::chat::moc_ms(iso).unwrap()
}

fn tin(id: &str, at: &str, from: &str, text: &str, mentions: &[&str]) -> Value {
    let mentions: Vec<Value> = mentions
        .iter()
        .enumerate()
        .map(|(i, uid)| json!({"id": i, "mentionText": "x", "mentioned": {"user": {"id": uid}}}))
        .collect();
    json!({"id": id, "messageType": "message", "createdDateTime": at,
        "from": {"user": {"id": from, "displayName": "Người Gửi"}},
        "body": {"contentType": "html", "content": format!("<p>{text}</p>")},
        "mentions": mentions, "attachments": []})
}

fn item(assignee: &str, modified: &str) -> Value {
    json!({"id": "7", "createdDateTime": "2026-01-01T00:00:00Z", "lastModifiedDateTime": modified,
        "fields": {"Title": "AB-7", "NLLookupId": assignee,
            "teamsConversationMetadata": r#"{"v1":[{"conversationId":"c1","channelId":"k1","teamId":"t"}]}"#}})
}

fn version(id: &str, at: &str, by: &str, assignee: &str) -> Value {
    json!({"id": id, "lastModifiedDateTime": at,
        "lastModifiedBy": {"user": {"id": by, "displayName": "Người Giao"}},
        "fields": {"Title": "AB-7", "NLLookupId": assignee}})
}

fn routes(versions: Vec<Value>, threads: Vec<Value>) -> Vec<Route> {
    let person = |id: &str, name: &str| json!({"id": id, "fields": {"Title": name}});
    vec![
        token_ok(),
        raw("GET /v1.0/sites/s1/lists/l1/columns", COT),
        route(
            "GET /v1.0/sites/s1/lists?",
            "200 OK",
            json!({"value": [
            {"id": "l1", "webUrl": "{URL}/sites/A/Lists/B"},
            {"id": "uil", "webUrl": "{URL}/sites/A/_catalogs/users"}]}),
        ),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/15",
            "200 OK",
            person("15", "Tài khoản AI"),
        ),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/16",
            "200 OK",
            person("16", "Người Khác"),
        ),
        route(
            "GET /v1.0/sites/s1/lists/l1/items/delta",
            "200 OK",
            json!({
            "value": [item("15", "2026-12-20T02:00:00Z")],
            "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=2"}),
        ),
        route(
            "GET /v1.0/sites/s1/lists/l1/items/7/versions",
            "200 OK",
            json!({"value": versions}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages",
            "200 OK",
            json!({"value": threads}),
        ),
    ]
}

fn setup(routes: Vec<Route>) -> (Rig, FakeServer) {
    let rig = Rig::new();
    let sv = FakeServer::start(routes);
    let vai = json!({"trang_thai": "TT", "nguoi_lam": "NL", "nguoi_check": "NC", "do_kho": "DK"});
    let sources = json!({"nguon": [{"ten": "N1", "nhom_id": "g1", "kenh_id": "k1",
        "site_id": "s1", "list_id": "l1", "list_url": format!("{}/sites/A/Lists/B", sv.url),
        "vai": vai}]});
    std::fs::write(rig.data().join("sources.json"), sources.to_string()).unwrap();
    (rig, sv)
}

fn run(rig: &Rig, sv: &FakeServer, args: &[&str], stdin: Value) -> Value {
    let mut c = rig.command();
    c.args(["tab", "nhan-viec"])
        .args(args)
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!text.contains("SECRET-TOKEN"), "{text}");
    assert!(out.status.success(), "{text}");
    // Read only: the one POST is the token.
    for request in sv.requests() {
        assert!(
            request.starts_with("GET ") || request.starts_with("POST /tenant/oauth2"),
            "{request}"
        );
    }
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn i_nv_01_the_accounts_come_without_the_network() {
    let (rig, sv) = setup(vec![]);
    rig.dat_mac_dinh("Nguoi");
    let got = run(&rig, &sv, &["tai-khoan"], json!({}));
    assert_eq!(got["ai"], json!({"id": "id-ai", "ten": "Tài khoản AI"}));
    assert_eq!(got["chu"], json!({"id": "id-nguoi", "ten": "Nguyễn Văn A"}));
    assert!(sv.requests().is_empty());
}

#[test]
fn i_nv_02_only_new_tags_of_the_ai_account_by_others_with_the_sender_id() {
    let mut root = tin("c1", "2026-12-20T01:00:00Z", "u1", "đơn mới", &[]);
    let mut wanted = tin(
        "m1",
        "2026-12-20T03:00:00Z",
        "u2",
        &format!("{AI_TAG} /lamdon"),
        &["id-ai"],
    );
    wanted["replyToId"] = json!("c1");
    wanted["attachments"] = json!([{"contentType": "reference", "name": "a.dxf",
        "contentUrl": "https://example.com/a.dxf"}]);
    let old = tin("m0", "2026-12-19T00:00:00Z", "u2", AI_TAG, &["id-ai"]);
    let own = tin("m2", "2026-12-20T03:00:00Z", "id-ai", AI_TAG, &["id-ai"]);
    let other = tin("m3", "2026-12-20T03:00:00Z", "u2", "không tag", &["u9"]);
    root["replies"] = json!([wanted, old, own, other]);
    let (rig, sv) = setup(routes(vec![], vec![root]));
    let got = run(
        &rig,
        &sv,
        &[],
        json!({"tu_ms": ms("2026-12-20T00:00:00Z"), "moc": null}),
    );
    let tin = got["tin"].as_array().unwrap();
    assert_eq!(tin.len(), 1, "{got}");
    let t = &tin[0];
    assert_eq!(t["id"], "m1");
    assert_eq!(
        (&t["nguoi_id"], &t["nguoi"]),
        (&json!("u2"), &json!("Người Gửi"))
    );
    assert_eq!(
        (&t["nguon"], &t["don"], &t["ma"]),
        (&json!("N1"), &json!("7"), &json!("AB-7"))
    );
    assert_eq!(t["noi_dung"], "/lamdon");
    assert_eq!(t["luc_ms"], ms("2026-12-20T03:00:00Z"));
    assert_eq!(
        t["tep"],
        json!([{"ten": "a.dxf", "url": "https://example.com/a.dxf"}])
    );
    assert_eq!(got["loi"], json!([]));
    assert!(got["moc"].is_object());
}

#[test]
fn i_nv_03_an_assignment_names_who_set_it() {
    let versions = vec![
        version("3.0", "2026-12-20T02:00:00Z", "u3", "15"),
        version("2.0", "2026-12-20T01:00:00Z", "u2", "15"),
        version("1.0", "2026-12-01T00:00:00Z", "u1", "16"),
    ];
    let (rig, sv) = setup(routes(versions, vec![]));
    let got = run(
        &rig,
        &sv,
        &[],
        json!({"tu_ms": ms("2026-12-20T00:00:00Z"), "moc": null}),
    );
    assert_eq!(
        got["giao"],
        json!([{"nguon": "N1", "don": "7", "ma": "AB-7", "boi_id": "u2", "boi": "Người Giao",
            "luc_ms": ms("2026-12-20T01:00:00Z")}]),
        "{got}"
    );
}

#[test]
fn i_nv_04_without_the_history_who_set_it_is_not_known() {
    // Versioning off: only the last change, which need not be the assignment.
    let versions = vec![version("9.0", "2026-12-20T02:00:00Z", "u3", "15")];
    let (rig, sv) = setup(routes(versions, vec![]));
    let got = run(
        &rig,
        &sv,
        &[],
        json!({"tu_ms": ms("2026-12-20T00:00:00Z"), "moc": null}),
    );
    assert_eq!(got["giao"][0]["boi_id"], "", "{got}");
}

#[test]
fn i_nv_05_the_next_read_goes_on_from_the_cursor_and_a_failed_part_is_named() {
    let (rig, sv) = setup(routes(vec![], vec![]));
    let tu = ms("2026-12-21T00:00:00Z");
    let first = run(&rig, &sv, &[], json!({"tu_ms": tu, "moc": null}));
    let second = run(&rig, &sv, &[], json!({"tu_ms": tu, "moc": first["moc"]}));
    assert!(
        sv.requests().iter().any(|r| r.contains("delta?token=2")),
        "{second}"
    );
    // A cursor that does not point at Graph is never fetched with the token.
    let mut bad = first["moc"].clone();
    bad["N1"]["link"] = json!("https://example.com/steal");
    let third = run(&rig, &sv, &[], json!({"tu_ms": tu, "moc": bad}));
    assert_eq!(third["loi"], json!([]), "{third}");

    let (rig, sv) = setup(vec![token_ok()]);
    let got = run(&rig, &sv, &[], json!({"tu_ms": tu, "moc": null}));
    assert!(!got["loi"].as_array().unwrap().is_empty(), "{got}");
}

#[test]
fn i_nv_06_a_history_without_the_columns_still_reports_the_assignment() {
    let versions = vec![json!({"id": "1.0", "lastModifiedDateTime": "2026-12-20T02:00:00Z"})];
    let (rig, sv) = setup(routes(versions, vec![]));
    let got = run(
        &rig,
        &sv,
        &[],
        json!({"tu_ms": ms("2026-12-20T00:00:00Z"), "moc": null}),
    );
    assert_eq!(got["giao"][0]["boi_id"], "", "{got}");
    assert_eq!(got["giao"][0]["don"], "7", "{got}");
}
