//! `tab auto`, rules that forward new messages: files, tags, original time, catching up, no
//! doubles, one failed message does not stop the others (spec `chuyen-tin-tep-va-tag`).

use crate::support;

use std::io::Write;
use std::process::Stdio;

use serde_json::{Value, json};
use support::hanh_dong::{COT, raw, token_ok};
use support::{FakeServer, Rig, Route, route};

const REPLIES: &str = "/v1.0/teams/g1/channels/k1/messages/c1/replies";
const RENDER: &str = "POST /sites/A/_api/web/lists(guid'l1')/RenderListDataAsStream";
const META: &str = r#"{"v1":[{"conversationId":"c1","channelId":"k1","teamId":"t"}]}"#;

fn ms(iso: &str) -> i64 {
    teams_graph::chat::moc_ms(iso).unwrap()
}

/// The header the forwarded message must carry: the time the message was written.
fn head(who: &str, iso: &str) -> String {
    let at = teams_graph::parse_graph::doc_ngay(iso).unwrap();
    format!("[Kênh Nguồn] {who} · {}", at.format("%d/%m %H:%M"))
}

fn msg(id: &str, at: &str, who: &str, html: &str, files: &[&str]) -> Value {
    let files: Vec<Value> = files
        .iter()
        .map(|f| {
            json!({"id": f, "contentType": "reference", "name": f,
            "contentUrl": format!("https://contoso.sharepoint.com/sites/S/{f}")})
        })
        .collect();
    json!({"id": id, "messageType": "message", "createdDateTime": at,
        "webUrl": format!("https://teams.example.com/l/message/{id}"),
        "from": {"user": {"id": "u9", "displayName": who}},
        "body": {"contentType": "html", "content": html}, "attachments": files})
}

/// A source thread about order 132482 whose only new messages are `replies`.
fn thread(replies: Vec<Value>) -> Value {
    let mut root = msg("s1", "2026-12-20T00:00:00Z", "Khách", "<p>PLZ</p>", &[]);
    root["subject"] = json!("132482");
    root["replies"] = json!(replies);
    root
}

fn page(threads: Vec<Value>) -> Route {
    route(
        "GET /v1.0/teams/g0/channels/k0/messages?",
        "200 OK",
        json!({"value": threads}),
    )
}

fn order(assignee: &str, checker: &str) -> Route {
    let checker_name = if checker == "15" {
        "Người Làm"
    } else {
        "Người Check"
    };
    route(
        "GET /v1.0/sites/s1/lists/l1/items/7",
        "200 OK",
        json!({"id": "7", "webUrl": "{URL}/sites/A/Lists/B/7", "fields": {"Title": "132482",
            "NLLookupId": assignee, "NC": [{"LookupId": checker.parse::<i64>().unwrap(), "LookupValue": checker_name}],
            "teamsConversationMetadata": META}}),
    )
}

/// Everything but the source messages. Routes put before these win.
fn base() -> Vec<Route> {
    let person = |id: &str, name: &str| json!({"id": id, "fields": {"Title": name}});
    vec![
        token_ok(),
        route(
            "GET /v1.0/me/joinedTeams",
            "200 OK",
            json!({"value": [{"id": "g0", "displayName": "Nhóm Nguồn"}, {"id": "g1", "displayName": "Nhóm Đích"}]}),
        ),
        route(
            "GET /v1.0/teams/g0/channels?",
            "200 OK",
            json!({"value": [{"id": "k0", "displayName": "Kênh Nguồn"}]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels?",
            "200 OK",
            json!({"value": [{"id": "k1", "displayName": "Kênh Đích"}]}),
        ),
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
            person("15", "Người Làm"),
        ),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/16",
            "200 OK",
            person("16", "Người Check"),
        ),
        route(
            RENDER,
            "200 OK",
            json!({"Row": [{"ID": "7", "Title": "132482"}]}),
        ),
        order("15", "16"),
        route(
            "GET /v1.0/teams/g1/channels/k1/members",
            "200 OK",
            json!({"value": [{"displayName": "Người Làm", "userId": "u-lam", "email": "l@example.com"},
                {"displayName": "Người Check", "userId": "u-check", "email": "c@example.com"}]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "200 OK",
            json!({"value": []}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1",
            "200 OK",
            msg("c1", "2026-12-20T00:00:00Z", "Ai Đó", "<p>đơn</p>", &[]),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages?",
            "200 OK",
            json!({"value": []}),
        ),
        route(
            "POST /v1.0/teams/g1/channels/k1/messages",
            "201 Created",
            json!({"id": "moi"}),
        ),
        route("GET /v1.0/shares/", "200 OK", json!("noi dung tep")),
        route(
            "GET /v1.0/teams/g1/channels/k1/filesFolder",
            "200 OK",
            json!({"id": "folder1", "parentReference": {"driveId": "d1"}}),
        ),
        route(
            "PUT /v1.0/drives/d1/items/folder1:/",
            "201 Created",
            json!({"name": "132482.pdf", "webUrl": "https://contoso.sharepoint.com/sites/D/132482.pdf",
                "eTag": "\"{00000000-0000-4000-8000-0123456789AB},1\""}),
        ),
    ]
}

fn setup(mut first: Vec<Route>) -> (Rig, FakeServer) {
    first.extend(base());
    let rig = Rig::new();
    let sv = FakeServer::start(first);
    rig.seed_sources(&sv.url);
    write_rule(&rig, json!({}));
    (rig, sv)
}

/// The rule as saved on this machine; `over` changes its state.
fn write_rule(rig: &Rig, over: Value) {
    let mut m = json!({
        "quy_tac": {"ten": "Chuyển", "chu_ky_phut": 2, "khi": {"loai": "tin_moi", "kenh_nguon": "Kênh Nguồn"},
            "dieu_kien": [{"cot": "noi_dung", "op": "khac", "gia_tri": "PLZ"}],
            "lam": [{"loai": "chuyen_tiep_tin", "kenh_dich": "Kênh Đích"}]},
        "bat": true, "da_xu_ly": ["tin:1"], "moc": ms("2026-12-23T00:00:00Z"),
    });
    for (k, v) in over.as_object().unwrap() {
        m[k] = v.clone();
    }
    std::fs::write(
        rig.data().join("auto-rules.json"),
        json!({"danh_sach": {"l1": [m]}}).to_string(),
    )
    .unwrap();
}

fn state(rig: &Rig) -> Value {
    rig.json(rig.data().join("auto-rules.json"))["danh_sach"]["l1"][0].clone()
}

fn done(rig: &Rig, id: &str) -> bool {
    state(rig)["da_xu_ly"]
        .as_array()
        .unwrap()
        .contains(&json!(format!("tin:{id}")))
}

fn call(rig: &Rig, sv: &FakeServer, stdin: Value) -> (bool, Value) {
    let mut child = rig
        .command()
        .args(["tab", "auto"])
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(stdin.to_string().as_bytes()).unwrap();
    drop(pipe);
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!err.contains("SECRET-TOKEN"), "{err}");
    let v = serde_json::from_slice(&out.stdout).unwrap_or(json!(err));
    (out.status.success(), v)
}

fn run(rig: &Rig, sv: &FakeServer) -> Value {
    let (ok, v) = call(rig, sv, json!({"thao_tac": "chay", "ten": "Chuyển"}));
    assert!(ok, "{v}");
    v
}

/// Bodies of the messages posted in the destination channel.
fn posts(sv: &FakeServer) -> Vec<(String, Value)> {
    sv.requests()
        .iter()
        .filter(|r| r.starts_with("POST /v1.0/teams/"))
        .map(|r| {
            let line = r.lines().next().unwrap();
            let path = line.split(' ').nth(1).unwrap().to_owned();
            let body = r.split_once("\r\n\r\n").unwrap().1;
            (path, serde_json::from_str(body).unwrap())
        })
        .collect()
}

fn html(body: &Value) -> &str {
    body["body"]["content"].as_str().unwrap()
}

fn summary(rig: &Rig) -> String {
    state(rig)["lan_cuoi"]["tom_tat"]
        .as_str()
        .unwrap()
        .to_owned()
}

const AT: &str = "2026-12-23T23:48:58Z";

#[test]
fn i_ct_01_a_message_goes_with_its_file_the_tags_and_its_own_time() {
    let (rig, sv) = setup(vec![page(vec![thread(vec![msg(
        "r1",
        AT,
        "Khách",
        "<p>成約が届きました。</p>",
        &["132482.pdf"],
    )])])]);
    run(&rig, &sv);
    let sent = posts(&sv);
    assert_eq!(sent.len(), 1, "{sent:?}");
    let (path, body) = &sent[0];
    assert_eq!(path, REPLIES);
    assert!(html(body).contains(&head("Khách", AT)), "{body}");
    assert!(html(body).contains("成約が届きました。"));
    let ids: Vec<&str> = body["mentions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["mentioned"]["user"]["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 2, "{ids:?}");
    assert!(ids.contains(&"u-lam") && ids.contains(&"u-check"));
    let file = &body["attachments"][0];
    assert_eq!(file["contentType"], "reference");
    assert_eq!(file["name"], "132482.pdf");
    assert!(html(body).contains(&format!(
        "<attachment id=\"{}\">",
        file["id"].as_str().unwrap()
    )));
    assert!(done(&rig, "r1"));
    assert!(
        summary(&rig).starts_with("1 tin, 1 tệp"),
        "{}",
        summary(&rig)
    );
}

#[test]
fn i_ct_02_a_message_with_only_a_file_is_forwarded_and_a_system_one_is_not() {
    let mut system = msg("r2", AT, "Khách", "<systemEventMessage/>", &[]);
    system["messageType"] = json!("systemEventMessage");
    let (rig, sv) = setup(vec![page(vec![thread(vec![
        msg(
            "r1",
            AT,
            "Khách",
            "<attachment id=\"x\"></attachment>",
            &["a.pdf"],
        ),
        system,
    ])])]);
    run(&rig, &sv);
    let sent = posts(&sv);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].1["attachments"].as_array().unwrap().len(), 1);
    // The placeholder of the source's attachment must not travel: Graph refuses an unknown id.
    assert!(!html(&sent[0].1).contains("\"x\""));
}

#[test]
fn i_ct_03_what_another_program_already_forwarded_is_not_posted_again() {
    let there = msg(
        "d1",
        "2026-12-23T23:49:39Z",
        "Người Khác",
        &format!(
            "<p><b>{}</b></p><p>Người Làm</p><p>xin chào</p>",
            head("Khách", AT)
        ),
        &["132482 1.pdf"],
    );
    let (rig, sv) = setup(vec![
        page(vec![thread(vec![msg(
            "r1",
            AT,
            "Khách",
            "<p>xin chào</p>",
            &["132482.pdf"],
        )])]),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "200 OK",
            json!({"value": [there]}),
        ),
    ]);
    run(&rig, &sv);
    assert!(posts(&sv).is_empty());
    assert!(done(&rig, "r1"));
    assert!(summary(&rig).starts_with("0 tin"), "{}", summary(&rig));
}

#[test]
fn i_ct_04_two_equal_messages_need_two_copies() {
    let there = msg(
        "d1",
        AT,
        "Người Khác",
        &format!("<p><b>{}</b></p><p>xem giúp</p>", head("Khách", AT)),
        &[],
    );
    let (rig, sv) = setup(vec![
        page(vec![thread(vec![
            msg("r1", AT, "Khách", "<p>xem giúp</p>", &[]),
            msg(
                "r2",
                "2026-12-23T23:48:59Z",
                "Khách",
                "<p>xem giúp</p>",
                &[],
            ),
        ])]),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "200 OK",
            json!({"value": [there]}),
        ),
    ]);
    run(&rig, &sv);
    assert_eq!(posts(&sv).len(), 1);
}

#[test]
fn i_ct_05_one_person_in_both_columns_is_tagged_once_and_an_unknown_order_tags_nobody() {
    let one = || page(vec![thread(vec![msg("r1", AT, "Khách", "<p>a</p>", &[])])]);
    let (rig, sv) = setup(vec![one(), order("15", "15")]);
    run(&rig, &sv);
    assert_eq!(posts(&sv)[0].1["mentions"].as_array().unwrap().len(), 1);

    let (rig, sv) = setup(vec![one(), route(RENDER, "200 OK", json!({"Row": []}))]);
    run(&rig, &sv);
    let sent = posts(&sv);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].1["mentions"].is_null());
    assert!(summary(&rig).contains("132482"), "{}", summary(&rig));
}

#[test]
fn i_ct_06_a_failed_message_waits_and_the_others_go() {
    let (rig, sv) = setup(vec![
        page(vec![thread(vec![
            msg("r1", AT, "Khách", "<p>tin hỏng</p>", &[]),
            msg("r2", "2026-12-23T23:50:00Z", "Khách", "<p>tin tốt</p>", &[]),
        ])]),
        route(
            "POST /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "400 Bad Request",
            json!({"error": {"code": "BadRequest", "message": "không nhận"}}),
        )
        .contains("tin hỏng")
        .once(),
    ]);
    run(&rig, &sv);
    assert!(!done(&rig, "r1") && done(&rig, "r2"));
    let s = state(&rig);
    assert_eq!(
        s["lan_cuoi"]["ok"], true,
        "one message does not pause the rule"
    );
    assert!(summary(&rig).contains("1 tin lỗi"), "{}", summary(&rig));
    assert!(summary(&rig).contains("không nhận"), "{}", summary(&rig));
    assert!(
        s["moc"].as_i64().unwrap() < ms(AT),
        "the next run reads it again"
    );

    let before = posts(&sv).len();
    run(&rig, &sv);
    let sent = posts(&sv);
    assert_eq!(sent.len(), before + 1);
    assert!(html(&sent[before].1).contains("tin hỏng"));
    assert!(done(&rig, "r1"));
    assert!(state(&rig)["moc"].as_i64().unwrap() > ms(AT));
}

#[test]
fn i_ct_07_a_file_that_never_copies_is_named_on_the_third_run() {
    let (rig, sv) = setup(vec![
        page(vec![thread(vec![msg(
            "r1",
            AT,
            "Khách",
            "<p>gửi bản vẽ</p>",
            &["hong.pdf"],
        )])]),
        route(
            "GET /v1.0/shares/",
            "404 Not Found",
            json!({"error": {"code": "itemNotFound", "message": "mất tệp"}}),
        ),
    ]);
    run(&rig, &sv);
    run(&rig, &sv);
    assert!(posts(&sv).is_empty());
    run(&rig, &sv);
    let sent = posts(&sv);
    assert_eq!(sent.len(), 1);
    let h = html(&sent[0].1);
    assert!(h.contains("Chưa kèm được tệp: hong.pdf"), "{h}");
    assert!(h.contains("https://teams.example.com/l/message/r1"), "{h}");
    assert_eq!(sent[0].1["mentions"].as_array().unwrap().len(), 2);
    assert!(done(&rig, "r1"));
}

#[test]
fn i_ct_08_after_a_stop_every_page_since_the_mark_is_read_oldest_first() {
    let mut older = thread(vec![msg(
        "r1",
        "2026-12-23T01:00:00Z",
        "Khách",
        "<p>cũ</p>",
        &[],
    )]);
    older["id"] = json!("s0");
    let mut first = json!({"value": [thread(vec![msg("r2", AT, "Khách", "<p>mới</p>", &[])])]});
    first["@odata.nextLink"] = json!("{URL}/v1.0/trang-2");
    let (rig, sv) = setup(vec![
        route("GET /v1.0/teams/g0/channels/k0/messages?", "200 OK", first),
        route("GET /v1.0/trang-2", "200 OK", json!({"value": [older]})),
    ]);
    run(&rig, &sv);
    let sent = posts(&sv);
    assert_eq!(sent.len(), 2);
    assert!(html(&sent[0].1).contains("cũ") && html(&sent[1].1).contains("mới"));
}

#[test]
fn i_ct_09_the_due_run_covers_enabled_rules_and_keeps_their_interval() {
    let go = || page(vec![thread(vec![msg("r1", AT, "Khách", "<p>a</p>", &[])])]);
    let due = json!({"thao_tac": "chay_den_han"});
    let (rig, sv) = setup(vec![go()]);
    let (ok, v) = call(&rig, &sv, due.clone());
    assert!(ok, "{v}");
    assert_eq!(posts(&sv).len(), 1);
    let asked = sv.requests().len();
    call(&rig, &sv, due.clone());
    assert_eq!(sv.requests().len(), asked, "2 minutes have not passed");

    let (rig, sv) = setup(vec![go()]);
    write_rule(&rig, json!({"bat": false}));
    assert!(call(&rig, &sv, due).0);
    assert!(sv.requests().is_empty(), "a rule that is off asks nothing");
}

#[test]
fn i_ct_10_an_image_goes_inside_the_message() {
    let url = "https://graph.microsoft.com/v1.0/teams/g0/channels/k0/messages/r1/hostedContents/h1/$value";
    let (rig, sv) = setup(vec![
        page(vec![thread(vec![msg(
            "r1",
            AT,
            "Khách",
            &format!("<p><img src=\"{url}\" alt=\"x\"></p>"),
            &[],
        )])]),
        route(
            "GET /v1.0/teams/g0/channels/k0/messages/r1/hostedContents/h1/$value",
            "200 OK",
            json!("anh"),
        ),
    ]);
    run(&rig, &sv);
    let sent = posts(&sv);
    assert_eq!(sent.len(), 1);
    let body = &sent[0].1;
    assert_eq!(
        body["hostedContents"][0]["@microsoft.graph.temporaryId"],
        "1"
    );
    assert!(html(body).contains("../hostedContents/1/$value"), "{body}");
    assert!(!html(body).contains("graph.microsoft.com"));
}

#[test]
fn i_ct_11_a_new_thread_opens_with_the_card_the_tags_and_the_file() {
    let bare = json!({"id": "7", "webUrl": "{URL}/sites/A/Lists/B/7",
        "fields": {"Title": "132482", "NLLookupId": "15"}});
    let (rig, sv) = setup(vec![
        page(vec![thread(vec![
            msg("r1", AT, "Khách", "<p>một</p>", &["132482.pdf"]),
            msg("r2", "2026-12-23T23:50:00Z", "Khách", "<p>hai</p>", &[]),
        ])]),
        route("GET /v1.0/sites/s1/lists/l1/items/7", "200 OK", bare),
    ]);
    run(&rig, &sv);
    let sent = posts(&sv);
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[0].0, "/v1.0/teams/g1/channels/k1/messages");
    let root = &sent[0].1;
    assert_eq!(root["subject"], "132482");
    assert_eq!(root["mentions"].as_array().unwrap().len(), 1);
    let kinds: Vec<&str> = root["attachments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["contentType"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["application/vnd.microsoft.card.adaptive", "reference"]
    );
    assert_eq!(sent[1].0, "/v1.0/teams/g1/channels/k1/messages/moi/replies");
}

#[test]
fn i_ct_12_a_dry_run_and_a_run_under_way_write_nothing() {
    let (rig, sv) = setup(vec![page(vec![thread(vec![msg(
        "r1",
        AT,
        "Khách",
        "<p>a</p>",
        &[],
    )])])]);
    let was = state(&rig);
    let (ok, v) = call(&rig, &sv, json!({"thao_tac": "chay_thu", "ten": "Chuyển"}));
    assert!(ok, "{v}");
    assert_eq!(v["du_kien"].as_array().unwrap().len(), 1);
    assert_eq!(state(&rig), was);

    let lock = std::fs::File::create(rig.data().join("auto-chay.lock")).unwrap();
    lock.lock().unwrap();
    assert!(call(&rig, &sv, json!({"thao_tac": "chay_den_han"})).0);
    assert!(call(&rig, &sv, json!({"thao_tac": "chay", "ten": "Chuyển"})).0);
    assert!(posts(&sv).is_empty());
    assert_eq!(state(&rig), was);
}

#[test]
fn i_ct_13_a_rule_saved_by_the_old_version_starts_from_its_last_message() {
    let (rig, sv) = setup(vec![page(vec![thread(vec![
        msg("r0", "2026-12-22T00:00:00Z", "Khách", "<p>đã qua</p>", &[]),
        msg("r1", AT, "Khách", "<p>mới</p>", &[]),
    ])])]);
    let last = format!("tin:{}", ms("2026-12-23T00:00:00Z"));
    write_rule(&rig, json!({"moc": null, "da_xu_ly": [last]}));
    run(&rig, &sv);
    let sent = posts(&sv);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(html(&sent[0].1).contains("mới"));
}
