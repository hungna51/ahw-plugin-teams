//! Input block of `listen`: I-DV-00 to I-DV-12 from specs/plugin-teams-tests.md.

use crate::support;

use serde_json::{Value, json};
use support::nghe::{DELTA, Nghe, count, delta_rounds, don, giay, khoi_nguon, server, wait_until};
use support::{FakeServer, Rig, TOKEN_AI, route};

fn keys(n: &Nghe) -> Vec<String> {
    let job = n.of("job");
    job.iter()
        .map(|j| j["key"].as_str().unwrap().to_string())
        .collect()
}

/// Waits until the listener has asked delta `n` times in all.
fn rounds(sv: &FakeServer, n: usize) {
    wait_until(&format!("{n} delta rounds"), || count(sv, DELTA) >= n);
    // The answer of the last round is handled a moment after the request.
    std::thread::sleep(giay(3));
}

#[test]
fn i_dv_00_a_malformed_blocks_line_ends_the_listener_and_a_good_one_starts_delta() {
    let (rig, sv) = server(delta_rounds(vec![vec![]]));
    let mut sai = Nghe::start(&rig, &sv);
    sai.send(json!({ "blocks": { "id": "n1" } }));
    assert_eq!(sai.exit_code(), Some(1), "{}", sai.stderr());
    assert!(sai.stderr().contains("blocks"));
    assert_eq!(count(&sv, DELTA), 0);

    let mut dung = Nghe::start(&rig, &sv);
    dung.blocks(khoi_nguon());
    rounds(&sv, 1);
    assert!(dung.alive());
}

#[test]
fn i_dv_01_only_orders_that_match_every_role_make_a_job() {
    let doi = vec![don(1, "A", 1), don(2, "A", 2), don(3, "C", 1)];
    let (rig, sv) = server(delta_rounds(vec![vec![], doi]));
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    rounds(&sv, 3);
    assert_eq!(keys(&n), ["n1:1"], "{}", n.stderr());
    assert_eq!(n.of("job")[0]["block"], "n1");
}

#[test]
fn i_dv_02_a_block_switched_off_does_not_ask_and_an_empty_filter_is_a_config_error() {
    let (rig, sv) = server(delta_rounds(vec![vec![]]));
    let mut khoi = khoi_nguon();
    khoi[0]["config"]["tu_nhan"] = json!(false);
    let mut trong = khoi_nguon()[0].clone();
    trong["id"] = json!("n2");
    trong["config"]["trang_thai"] = json!("");
    trong["config"]["do_kho"] = json!(" ");
    khoi.as_array_mut().unwrap().push(trong);
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi);
    wait_until("the config error", || {
        n.stderr().contains("khối `n2`: lỗi cấu hình")
    });
    std::thread::sleep(giay(40));
    assert_eq!(count(&sv, DELTA), 0, "neither block asks delta");
    assert!(n.alive());
}

/// Order 1 matches, leaves the filter, matches again; `done` says whether its job has ended.
fn rematch(done: bool) -> Vec<String> {
    let luot = vec![
        vec![],
        vec![don(1, "A", 1)],
        vec![don(1, "C", 1)],
        vec![don(1, "B", 1)],
    ];
    let (rig, sv) = server(delta_rounds(luot));
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    wait_until("the first job", || !n.of("job").is_empty());
    n.send(json!({ "ack": "n1:1" }));
    if done {
        n.send(json!({ "done": "n1:1" }));
    }
    rounds(&sv, 5);
    keys(&n)
}

#[test]
fn i_dv_03a_an_order_whose_job_has_not_ended_makes_no_second_job() {
    assert_eq!(rematch(false), ["n1:1"]);
}

#[test]
fn i_dv_03b_after_done_the_order_makes_a_job_again() {
    assert_eq!(rematch(true), ["n1:1", "n1:1"]);
}

#[test]
fn i_dv_03c_a_change_outside_the_filter_makes_no_job() {
    let mut doi = don(1, "A", 1);
    doi["fields"]["HAN"] = json!("2026-12-25T00:00:00Z");
    let (rig, sv) = server(delta_rounds(vec![vec![], vec![don(1, "A", 1)], vec![doi]]));
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    wait_until("the first job", || !n.of("job").is_empty());
    n.send(json!({ "ack": "n1:1" }));
    n.send(json!({ "done": "n1:1" }));
    rounds(&sv, 4);
    assert_eq!(
        keys(&n),
        ["n1:1"],
        "still matching: no new job even after done"
    );
}

/// One job is printed; the listener stops (acknowledged or not) and starts again.
fn restart(ack: bool) -> Vec<String> {
    let (rig, sv) = server(delta_rounds(vec![vec![], vec![don(1, "A", 1)]]));
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    wait_until("the first job", || !n.of("job").is_empty());
    if ack {
        n.send(json!({ "ack": "n1:1" }));
        std::thread::sleep(giay(5));
    }
    assert!(n.stop());
    let mut lai = Nghe::start(&rig, &sv);
    let truoc = count(&sv, DELTA);
    lai.blocks(khoi_nguon());
    rounds(&sv, truoc + 2);
    keys(&lai)
}

#[test]
fn i_dv_04a_an_acknowledged_job_is_not_printed_again_after_a_restart() {
    assert!(restart(true).is_empty());
}

#[test]
fn i_dv_04b_a_job_without_ack_is_printed_again_after_a_restart() {
    assert_eq!(restart(false), ["n1:1"]);
}

#[test]
fn i_dv_04c_an_order_that_matched_while_the_listener_was_off_makes_a_job() {
    let (rig, sv) = server(delta_rounds(vec![vec![], vec![don(4, "B", 1)]]));
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    rounds(&sv, 1);
    assert!(n.stop());
    // The order changes now, while nothing listens; the next round reports it.
    let mut lai = Nghe::start(&rig, &sv);
    lai.blocks(khoi_nguon());
    wait_until("the job of order 4", || keys(&lai) == ["n1:4"]);
}

#[test]
fn i_dv_05_the_job_carries_the_source_the_order_its_columns_and_its_files() {
    let mut co_tep = don(7, "A", 1);
    co_tep["fields"]["Attachments"] = json!(true);
    let mut routes = delta_rounds(vec![vec![], vec![co_tep]]);
    routes.push(route(
        "GET /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles",
        "200 OK",
        json!({"value": [
            {"FileName": "a.pdf", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/a.pdf"},
            {"FileName": "b.dxf", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/b.dxf"},
        ]}),
    ));
    let (rig, sv) = server(routes);
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    wait_until("the job", || !n.of("job").is_empty());
    let d = n.of("job")[0]["outputs"]["don"].clone();
    assert_eq!(
        (&d["nguon"], &d["ma"], &d["id"]),
        (&json!("N1"), &json!("AB-7"), &json!("7"))
    );
    let cot = d["cot"].as_object().expect("every column");
    assert_eq!(
        (&cot["Mã đơn"], &cot["Trạng thái"], &cot["Độ khó"]),
        (&json!("AB-7"), &json!("A"), &json!("1"))
    );
    assert_eq!(cot.len(), 3, "every column that holds a value: {cot:?}");
    assert_eq!(d["tep"], json!(["a.pdf", "b.dxf"]));
}

#[test]
fn i_dv_06_the_cycle_is_kept_between_15_and_300_seconds() {
    let (rig, sv) = server(delta_rounds(vec![vec![]]));
    let mut khoi = khoi_nguon();
    khoi[0]["config"]["chu_ky_giay"] = json!(10);
    let mut cham = khoi_nguon()[0].clone();
    cham["id"] = json!("n2");
    cham["config"]["chu_ky_giay"] = json!(900);
    khoi.as_array_mut().unwrap().push(cham);
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi);
    wait_until("both cycles", || n.stderr().contains("khối `n2`"));
    let loi = n.stderr();
    assert!(loi.contains("khối `n1`: hỏi đơn mới mỗi 15 giây"), "{loi}");
    assert!(loi.contains("khối `n2`: hỏi đơn mới mỗi 300 giây"), "{loi}");
    // And it is the cycle used: block n1 asks again after 15 "seconds", not after 10.
    rounds(&sv, 2);
    let truoc = count(&sv, DELTA);
    std::thread::sleep(giay(10));
    assert!(count(&sv, DELTA) <= truoc + 1);
}

#[test]
fn i_dv_07a_orders_that_match_at_the_first_run_make_no_job() {
    let san = vec![don(1, "A", 1), don(2, "B", 1), don(3, "A", 1)];
    let (rig, sv) = server(delta_rounds(vec![san]));
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    rounds(&sv, 3);
    assert!(keys(&n).is_empty(), "{:?}", n.lines());
}

#[test]
fn i_dv_07b_a_changed_filter_starts_over_and_later_matches_make_jobs() {
    // Each whole-list read is served once, in order: the first run, then the run after the change.
    let link = |t: &str| format!("{{URL}}/v1.0/sites/s1/lists/l1/items/delta?token={t}");
    let trang = |don: Vec<Value>, t: &str| json!({"value": don, "@odata.deltaLink": link(t)});
    let routes = vec![
        route(
            "GET /v1.0/sites/s1/lists/l1/items/delta?token=a1",
            "200 OK",
            trang(vec![], "a1"),
        ),
        route(
            "GET /v1.0/sites/s1/lists/l1/items/delta?token=b1",
            "200 OK",
            trang(vec![don(9, "C", 2)], "b2"),
        )
        .once(),
        route(
            "GET /v1.0/sites/s1/lists/l1/items/delta?token=b",
            "200 OK",
            trang(vec![], "b2"),
        ),
        route(DELTA, "200 OK", trang(vec![don(1, "A", 1)], "a1")).once(),
        route(
            DELTA,
            "200 OK",
            trang(vec![don(5, "C", 2), don(6, "C", 2)], "b1"),
        ),
    ];
    let (rig, sv) = server(routes);
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    rounds(&sv, 2);
    let mut moi = khoi_nguon();
    moi[0]["config"]["trang_thai"] = json!("C");
    moi[0]["config"]["do_kho"] = json!("2");
    n.send(json!({ "blocks": moi }));
    wait_until("the job of the order that matched later", || {
        !keys(&n).is_empty()
    });
    assert_eq!(
        keys(&n),
        ["n1:9"],
        "orders 5 and 6 matched when the filter changed: no job"
    );
}

#[test]
fn i_dv_11a_a_429_is_waited_out_for_exactly_its_retry_after() {
    let mut routes = vec![
        route(DELTA, "429 Too Many Requests", json!({}))
            .header("Retry-After", "3")
            .once(),
    ];
    routes.extend(delta_rounds(vec![vec![]]));
    let (rig, sv) = server(routes);
    // A slower clock, so three "seconds" can be measured.
    let mut n = Nghe::start_at(&rig, &sv.url, &sv.url, 100);
    n.blocks(khoi_nguon());
    wait_until("the throttled round", || count(&sv, DELTA) == 1);
    let tat_ca = sv.requests().len();
    std::thread::sleep(std::time::Duration::from_millis(250));
    assert_eq!(
        sv.requests().len(),
        tat_ca,
        "no request at all for three seconds"
    );
    wait_until("the next round", || count(&sv, DELTA) >= 2);
    assert!(n.alive(), "{}", n.stderr());
}

#[test]
fn i_dv_11b_a_dead_connection_is_tried_again_with_growing_gaps() {
    let (rig, sv) = server(vec![]);
    // A port nothing listens on.
    let chet = {
        let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", s.local_addr().unwrap())
    };
    let mut n = Nghe::start_at(&rig, &sv.url, &chet, 20);
    n.blocks(khoi_nguon());
    wait_until("three failed tries", || {
        n.stderr().contains("thử lại sau 20 giây")
    });
    let loi = n.stderr();
    let cho = |s: &str| {
        loi.find(&format!("thử lại sau {s} giây"))
            .unwrap_or_else(|| panic!("{loi}"))
    };
    assert!(cho("5") < cho("10") && cho("10") < cho("20"), "{loi}");
    assert!(n.alive());
}

#[test]
fn i_dv_11c_a_410_reads_the_whole_list_again_without_jobs_for_old_matches() {
    let link = |t: &str| format!("{{URL}}/v1.0/sites/s1/lists/l1/items/delta?token={t}");
    let trang = |don: Vec<Value>, t: &str| json!({"value": don, "@odata.deltaLink": link(t)});
    let routes = vec![
        route(
            "GET /v1.0/sites/s1/lists/l1/items/delta?token=a1",
            "410 Gone",
            json!({"error": {"code": "resyncRequired"}}),
        ),
        route(
            "GET /v1.0/sites/s1/lists/l1/items/delta?token=a2",
            "200 OK",
            trang(vec![], "a2"),
        ),
        route(DELTA, "200 OK", trang(vec![don(1, "A", 1)], "a1")).once(),
        route(
            DELTA,
            "200 OK",
            trang(vec![don(1, "A", 1), don(2, "B", 1)], "a2"),
        ),
    ];
    let (rig, sv) = server(routes);
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    wait_until("the job of the order that is new", || !keys(&n).is_empty());
    rounds(&sv, 5);
    assert_eq!(keys(&n), ["n1:2"], "order 1 matched before the rescan");
    assert!(n.alive());
}

#[test]
fn i_dv_12_a_refused_token_pauses_the_block_until_the_account_signs_in_again() {
    let tu_choi = route(
        "POST /tenant/oauth2/v2.0/token",
        "400 Bad Request",
        json!({"error": "invalid_grant"}),
    )
    .contains(TOKEN_AI);
    // The refusing route goes before the rig's own token route.
    let (rig, sv) = (Rig::new(), {
        let mut routes = vec![tu_choi];
        routes.extend(support::nghe::nen());
        routes.extend(delta_rounds(vec![vec![]]));
        FakeServer::start(routes)
    });
    rig.seed_sources(&sv.url);
    let mut n = Nghe::start(&rig, &sv);
    n.blocks(khoi_nguon());
    wait_until("the pause", || n.stderr().contains("khối `n1` tạm dừng"));
    assert!(
        n.stderr().contains("Tài khoản `AI` cần đăng nhập lại"),
        "{}",
        n.stderr()
    );
    assert_eq!(count(&sv, DELTA), 0);
    assert!(n.alive());

    // Signing in again stores a new refresh token.
    std::fs::write(
        rig.tokens(),
        json!({"id-ai": "SECRET-TOKEN-MOI", "id-nguoi": support::TOKEN_NGUOI}).to_string(),
    )
    .unwrap();
    wait_until("delta after the sign-in", || count(&sv, DELTA) >= 1);
    // The line comes after the reply, the request is counted before it.
    wait_until("the sign-in line", || {
        n.stderr().contains("đã đăng nhập lại")
    });
}
