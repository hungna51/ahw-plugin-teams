//! Wait-for-reply block of `listen`: I-CP-01 to I-CP-07, and I-WF-03, from specs/plugin-teams-tests.md.

use crate::support;

use serde_json::{Value, json};
use support::hanh_dong::{META, act};
use support::nghe::{Nghe, count, giay, server, wait_until};
use support::{FakeServer, Rig, Route, TOKEN_AI, route};

const REPLIES: &str = "GET /v1.0/teams/g1/channels/k1/messages/c1/replies";
/// The mark the jobs wait from.
const MOC: &str = "2026-12-15T05:00:00Z";

/// Order `id` with the thread `chuoi`, or without one.
fn don(id: u32, chuoi: Option<&str>) -> Route {
    let mut f = json!({"Title": format!("AB-{id}"), "TT": "X", "DK": 1});
    if let Some(c) = chuoi {
        f["teamsConversationMetadata_x"] = json!(META.replace("c1", c));
    }
    let khop: &'static str =
        Box::leak(format!("GET /v1.0/sites/s1/lists/l1/items/{id}?").into_boxed_str());
    route(
        khop,
        "200 OK",
        json!({"id": id.to_string(), "eTag": "e", "webUrl": "", "fields": f}),
    )
}

/// A reply at `gio` o'clock on 15 December, sent by `ai`, tagging the accounts in `tag`.
fn tin(id: &str, gio: u32, ai: &str, tag: &[&str]) -> Value {
    let mentions: Vec<Value> = tag
        .iter()
        .map(|t| json!({"id": 0, "mentioned": {"user": {"id": t}}}))
        .collect();
    json!({"id": id, "messageType": "message", "createdDateTime": format!("2026-12-15T{gio:02}:00:00Z"),
        "from": {"user": {"id": ai, "displayName": format!("Người {ai}")}},
        "body": {"contentType": "html", "content": format!("<p>tin {id}</p>")}, "mentions": mentions})
}

fn khoi_cho() -> Value {
    json!([{ "id": "c1", "kind": "teams_cho_phan_hoi", "config": { "tai_khoan": "AI", "chu_ky_giay": 30 } }])
}

fn wait(khoa: &str, don: u32) -> Value {
    json!({ "wait": { "key": khoa, "block": "c1", "job": khoa, "inputs": { "in": { "nguon": "N1", "id": don.to_string(), "moc": MOC } } } })
}

/// A listener with one job parked on order 7, whose thread holds `tra_loi`.
fn parked(tra_loi: Vec<Value>) -> (Rig, FakeServer, Nghe) {
    let (rig, sv) = server(vec![
        don(7, Some("c1")),
        route(REPLIES, "200 OK", json!({"value": tra_loi})),
    ]);
    let mut n = Nghe::start(&rig, &sv);
    n.send(json!({ "blocks": khoi_cho() }));
    n.send(wait("k1", 7));
    n.send(json!({ "ready": true }));
    (rig, sv, n)
}

/// Lets the listener read the thread twice more, then says whether it resumed anything.
fn resumed_after_two_cycles(sv: &FakeServer, n: &Nghe) -> bool {
    let truoc = count(sv, REPLIES);
    wait_until("two more looks at the thread", || {
        count(sv, REPLIES) >= truoc + 2
    });
    std::thread::sleep(giay(3));
    !n.of("resume").is_empty()
}

#[test]
fn i_cp_01_a_message_that_tags_the_account_resumes_the_job() {
    let (_rig, _sv, n) = parked(vec![tin("m1", 6, "id-nguoi", &["id-ai"])]);
    wait_until("resume", || !n.of("resume").is_empty());
    assert_eq!(n.of("resume")[0]["key"], "k1");
}

#[test]
fn i_cp_02a_a_message_without_the_tag_or_with_another_accounts_tag_does_not_resume() {
    let (_rig, sv, n) = parked(vec![
        tin("m1", 6, "id-nguoi", &[]),
        tin("m2", 7, "id-khac", &["id-nguoi"]),
    ]);
    assert!(!resumed_after_two_cycles(&sv, &n), "{:?}", n.lines());
}

#[test]
fn i_cp_02b_the_accounts_own_message_does_not_resume() {
    let (_rig, sv, n) = parked(vec![tin("m1", 6, "id-ai", &["id-ai"])]);
    assert!(!resumed_after_two_cycles(&sv, &n), "{:?}", n.lines());
}

#[test]
fn i_cp_03_the_output_holds_every_message_after_the_mark_and_the_new_mark() {
    let mut co_tep = tin("m4", 8, "id-nguoi", &["id-ai"]);
    co_tep["attachments"] = json!([{"id": "f1", "contentType": "reference", "contentUrl": "https://contoso.sharepoint.com/bv.dxf", "name": "bv.dxf"}]);
    let tra_loi = vec![
        tin("m1", 4, "id-nguoi", &["id-ai"]),
        tin("m2", 6, "id-nguoi", &[]),
        tin("m3", 7, "id-khac", &[]),
        co_tep,
    ];
    let (_rig, _sv, n) = parked(tra_loi);
    wait_until("resume", || !n.of("resume").is_empty());
    let ra = n.of("resume")[0]["outputs"]["out"].clone();
    let tin = ra["tin"].as_array().unwrap();
    let id: Vec<&str> = tin.iter().map(|t| t["id"].as_str().unwrap()).collect();
    assert_eq!(
        id,
        ["m2", "m3", "m4"],
        "none from before the mark, oldest first"
    );
    assert_eq!(tin[0]["nguoi"], "Người id-nguoi");
    // Shown in the local time zone, so only the day is fixed here.
    assert!(
        tin[0]["luc"].as_str().unwrap().starts_with("2026-12-1"),
        "{}",
        tin[0]
    );
    assert!(tin[0]["noi_dung"].as_str().unwrap().contains("tin m2"));
    assert_eq!(tin[2]["tep"][0]["ten"], "bv.dxf");
    assert_eq!(
        ra["moc"], "2026-12-15T08:00:00Z",
        "the time of the newest message"
    );
}

#[test]
fn i_cp_04a_only_the_threads_of_parked_jobs_are_read() {
    let tra_loi = |c: &'static str| route(c, "200 OK", json!({"value": []}));
    let mut routes = vec![don(7, Some("c1")), don(8, Some("c2"))];
    routes.extend((1..=5).map(|i| don(20 + i, Some("khac"))));
    routes.push(tra_loi(REPLIES));
    routes.push(tra_loi(
        "GET /v1.0/teams/g1/channels/k1/messages/c2/replies",
    ));
    let (rig, sv) = server(routes);
    let mut n = Nghe::start(&rig, &sv);
    n.send(json!({ "blocks": khoi_cho() }));
    n.send(wait("k1", 7));
    n.send(wait("k2", 8));
    n.send(json!({ "ready": true }));
    wait_until("two cycles", || {
        count(&sv, "GET /v1.0/teams/g1/channels/k1/messages/c2/replies") >= 2
    });
    let doc: Vec<String> = sv
        .requests()
        .into_iter()
        .filter(|r| r.contains("/replies"))
        .collect();
    assert!(
        doc.iter()
            .all(|r| r.contains("/messages/c1/") || r.contains("/messages/c2/")),
        "{doc:?}"
    );
    assert!(count(&sv, REPLIES) >= 2);
    assert!(n.alive());
}

#[test]
fn i_cp_04b_the_cycle_is_kept_between_30_and_600_seconds() {
    let (rig, sv) = server(vec![]);
    let mut khoi = khoi_cho();
    khoi[0]["config"]["chu_ky_giay"] = json!(5);
    let mut cham = khoi_cho()[0].clone();
    cham["id"] = json!("c2");
    cham["config"]["chu_ky_giay"] = json!(5000);
    khoi.as_array_mut().unwrap().push(cham);
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi);
    wait_until("both cycles", || n.stderr().contains("khối `c2`"));
    let loi = n.stderr();
    assert!(loi.contains("khối `c1`: đọc chuỗi mỗi 30 giây"), "{loi}");
    assert!(loi.contains("khối `c2`: đọc chuỗi mỗi 600 giây"), "{loi}");
}

#[test]
fn i_cp_05_a_parked_job_waits_on_and_cancel_ends_the_reading() {
    let (_rig, sv, mut n) = parked(vec![]);
    wait_until("three cycles without a message", || {
        count(&sv, REPLIES) >= 3
    });
    assert!(n.of("resume").is_empty() && n.alive(), "{}", n.stderr());
    n.send(json!({ "cancel": "k1" }));
    std::thread::sleep(giay(40));
    let sau = count(&sv, REPLIES);
    std::thread::sleep(giay(80));
    assert_eq!(
        count(&sv, REPLIES),
        sau,
        "no request for the thread after cancel"
    );
}

#[test]
fn i_cp_06_a_tag_that_came_while_the_listener_was_off_resumes_at_the_next_start() {
    let routes = vec![
        don(7, Some("c1")),
        route(REPLIES, "200 OK", json!({"value": []})).once(),
        route(
            REPLIES,
            "200 OK",
            json!({"value": [tin("m1", 6, "id-nguoi", &["id-ai"])]}),
        ),
    ];
    let (rig, sv) = server(routes);
    let mut n = Nghe::start(&rig, &sv);
    n.send(json!({ "blocks": khoi_cho() }));
    n.send(wait("k1", 7));
    n.send(json!({ "ready": true }));
    wait_until("one look at the thread", || count(&sv, REPLIES) >= 1);
    assert!(n.of("resume").is_empty());
    assert!(n.stop());

    // AHW sends the parked job again at the start; the mark is the one stored before.
    let mut lai = Nghe::start(&rig, &sv);
    lai.send(json!({ "blocks": khoi_cho() }));
    lai.send(json!({ "wait": { "key": "k1", "block": "c1", "job": "k1", "inputs": { "in": { "nguon": "N1", "id": "7" } } } }));
    lai.send(json!({ "ready": true }));
    wait_until("resume", || !lai.of("resume").is_empty());
    assert_eq!(lai.of("resume")[0]["key"], "k1");
    assert_eq!(
        count(&sv, "GET /v1.0/sites/s1/lists/l1/items/7?"),
        1,
        "the order is not read again"
    );
}

#[test]
fn i_cp_07_an_order_without_a_thread_fails_at_once() {
    let (rig, sv) = server(vec![don(8, None)]);
    let mut n = Nghe::start(&rig, &sv);
    n.send(json!({ "blocks": khoi_cho() }));
    n.send(wait("k8", 8));
    n.send(json!({ "ready": true }));
    wait_until("the error", || !n.of("resume").is_empty());
    let r = n.of("resume")[0].clone();
    assert_eq!(r["key"], "k8");
    assert!(
        r["error"].as_str().unwrap().contains("chưa có chuỗi"),
        "{r}"
    );
    std::thread::sleep(giay(80));
    assert_eq!(
        sv.requests()
            .iter()
            .filter(|r| r.contains("/replies"))
            .count(),
        0,
        "not parked"
    );
}

#[test]
fn i_wf_03_a_block_parks_for_a_sign_in_and_the_listener_resumes_it() {
    let tu_choi = route(
        "POST /tenant/oauth2/v2.0/token",
        "400 Bad Request",
        json!({"error": "invalid_grant"}),
    )
    .contains(TOKEN_AI);
    let (rig, sv) = (Rig::new(), {
        let mut routes = vec![tu_choi];
        routes.extend(support::nghe::nen());
        FakeServer::start(routes)
    });
    rig.seed_sources(&sv.url);

    // The block: exit code 75 and the key to park under, not an error.
    let stdin = json!({"job": "j1", "inputs": {"in": {"nguon": "N1", "don": "7"}}});
    let mut c = rig.command();
    c.args(["block", "doc-don"])
        .current_dir(rig.workspace())
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = c.spawn().unwrap();
    std::io::Write::write_all(
        &mut child.stdin.take().unwrap(),
        stdin.to_string().as_bytes(),
    )
    .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(75),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let xin: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(xin["wait"], "auth:id-ai");
    assert_eq!(xin["reason"], "Tài khoản `AI` cần đăng nhập lại");

    // A tool has no job to park: it still answers with an error.
    let cong_cu = act(
        &rig,
        &sv,
        "tool",
        "doc-don",
        &json!({"nguon": "N1", "don": "7"}),
        true,
    );
    assert!(
        !cong_cu.ok
            && cong_cu
                .value
                .as_str()
                .unwrap()
                .contains("cần đăng nhập lại")
    );

    // The listener: told of the parked job, it resumes it once the account has signed in again.
    let mut n = Nghe::start(&rig, &sv);
    n.send(json!({ "blocks": [] }));
    n.send(json!({ "wait": { "key": "auth:id-ai", "block": "b1", "job": "j1", "inputs": {} } }));
    n.send(json!({ "ready": true }));
    std::thread::sleep(giay(15));
    assert!(n.of("resume").is_empty(), "not before the sign-in");
    std::fs::write(
        rig.tokens(),
        json!({"id-ai": "SECRET-TOKEN-MOI"}).to_string(),
    )
    .unwrap();
    wait_until("resume", || !n.of("resume").is_empty());
    assert_eq!(n.of("resume")[0]["key"], "auth:id-ai");
}

fn parked_with(config: Value, tra_loi: Vec<Value>) -> (Rig, FakeServer, Nghe) {
    let (rig, sv) = server(vec![
        don(7, Some("c1")),
        route(REPLIES, "200 OK", json!({"value": tra_loi})),
    ]);
    let mut n = Nghe::start(&rig, &sv);
    n.send(json!({ "blocks": [{ "id": "c1", "kind": "teams_cho_phan_hoi", "config": config }] }));
    n.send(wait("k1", 7));
    n.send(json!({ "ready": true }));
    (rig, sv, n)
}

#[test]
fn i_cp_08_tagging_the_second_account_resumes_and_notifies() {
    let cfg = json!({ "tai_khoan": "AI", "tai_khoan_2": "Nguoi", "chu_ky_giay": 30 });
    let (_rig, _sv, n) = parked_with(cfg, vec![tin("m1", 6, "id-khac", &["id-nguoi"])]);
    wait_until("resume and notify", || {
        !n.of("resume").is_empty() && !n.of("notify").is_empty()
    });
    assert_eq!(n.of("resume")[0]["key"], "k1");
    let tb = &n.of("notify")[0];
    assert_eq!(tb["block"], "c1");
    assert_eq!(tb["key"], "k1");
    let msg = tb["message"].as_str().unwrap();
    assert!(msg.contains("AB-7") && msg.contains("tag"), "{msg}");
}

#[test]
fn i_cp_09_self_message_from_either_watched_account_is_ignored() {
    let cfg = json!({
        "tai_khoan": "AI",
        "tai_khoan_2": "Nguoi",
        "bao_tin_moi": true,
        "chu_ky_giay": 30
    });
    let (_rig, sv, n) = parked_with(
        cfg,
        vec![
            tin("m1", 6, "id-ai", &["id-nguoi"]),
            tin("m2", 7, "id-nguoi", &["id-ai"]),
        ],
    );
    assert!(!resumed_after_two_cycles(&sv, &n), "{:?}", n.lines());
    assert!(n.of("notify").is_empty(), "{:?}", n.lines());
}

#[test]
fn i_cp_10_bao_tin_moi_notifies_without_resuming_and_deduplicates() {
    let cfg = json!({
        "tai_khoan": "AI",
        "tai_khoan_2": "Nguoi",
        "bao_tin_moi": true,
        "chu_ky_giay": 30
    });
    let (_rig, sv, n) = parked_with(cfg, vec![tin("m1", 6, "id-khac", &[])]);
    wait_until("notify", || !n.of("notify").is_empty());
    assert!(!resumed_after_two_cycles(&sv, &n), "{:?}", n.lines());
    let tbs = n.of("notify");
    assert_eq!(tbs.len(), 1, "{tbs:?}");
    let msg = tbs[0]["message"].as_str().unwrap();
    assert!(msg.contains("AB-7") && msg.contains("tin m1"), "{msg}");
}

#[test]
fn i_cp_11_untagged_message_stays_silent_when_bao_tin_moi_is_off() {
    let cfg = json!({
        "tai_khoan": "AI",
        "tai_khoan_2": "Nguoi",
        "bao_tin_moi": false,
        "chu_ky_giay": 30
    });
    let (_rig, sv, n) = parked_with(cfg, vec![tin("m1", 6, "id-khac", &[])]);
    assert!(!resumed_after_two_cycles(&sv, &n), "{:?}", n.lines());
    assert!(n.of("notify").is_empty(), "{:?}", n.lines());
}
