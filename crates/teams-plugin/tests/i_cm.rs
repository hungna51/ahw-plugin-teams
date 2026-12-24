//! `tool chuoi-moi`: the threads that moved since a mark, for the order store's daily scan.

use crate::support;

use serde_json::{Value, json};
use support::hanh_dong::{act, rig, token_ok};
use support::{Route, route};

const MOC: &str = "2026-12-24T01:00:00Z";
const TRUOC: &str = "2026-12-20T01:00:00Z";
const SAU: &str = "2026-12-24T02:00:00Z";

fn bai(id: &str, tieu_de: &str, luc: &str, tra_loi: &[&str]) -> Value {
    let tra_loi: Vec<Value> = tra_loi
        .iter()
        .map(|l| json!({"id": "r", "createdDateTime": l}))
        .collect();
    json!({"id": id, "subject": tieu_de, "createdDateTime": luc, "replies": tra_loi})
}

fn kenh(trang: Vec<Route>) -> Vec<Route> {
    let mut r = vec![
        token_ok(),
        route(
            "GET /v1.0/me/joinedTeams",
            "200 OK",
            json!({"value": [{"id": "g1", "displayName": "Nhóm Đơn"}]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels?",
            "200 OK",
            json!({"value": [{"id": "k1", "displayName": "General"}]}),
        ),
    ];
    r.extend(trang);
    r
}

fn trang(bai: Vec<Value>, tiep: Option<&str>) -> Value {
    let mut v = json!({ "value": bai });
    if let Some(t) = tiep {
        v["@odata.nextLink"] = json!(format!("{{URL}}/v1.0/{t}"));
    }
    v
}

const DAU: &str = "GET /v1.0/teams/g1/channels/k1/messages?";

#[test]
fn i_cm_01_an_old_post_with_a_reply_today_counts_and_reading_stops_at_the_mark() {
    let mut sua = bai("s3", "132003", TRUOC, &[]);
    sua["lastModifiedDateTime"] = json!(SAU);
    let mut cat = bai("s4", "132004", TRUOC, &[TRUOC]);
    cat[concat!("replies", "@odata.nextLink")] = json!("{URL}/v1.0/con");
    let (rig, sv) = rig(kenh(vec![
        route(
            DAU,
            "200 OK",
            trang(
                vec![
                    bai("s1", "132001", SAU, &[]),
                    bai("s2", "132002", TRUOC, &[TRUOC, SAU]),
                    bai("s0", "132000", TRUOC, &[TRUOC]),
                ],
                Some("trang-2"),
            ),
        ),
        route(
            "GET /v1.0/trang-2",
            "200 OK",
            trang(vec![sua, cat], Some("trang-3")),
        ),
        route(
            "GET /v1.0/trang-3",
            "200 OK",
            trang(vec![bai("s5", "132005", TRUOC, &[])], Some("trang-4")),
        ),
    ]));
    let kq = act(
        &rig,
        &sv,
        "tool",
        "chuoi-moi",
        &json!({"nguon": "N1", "kenh": ["Nhóm Đơn"], "tu": MOC}),
        true,
    );
    assert!(kq.ok, "{} {}", kq.value, kq.stderr);
    let ra: Vec<(&str, &str)> = kq.value["chuoi"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["goc"].as_str().unwrap(), c["don"].as_str().unwrap()))
        .collect();
    assert_eq!(
        ra,
        [
            ("s1", "132001"),
            ("s2", "132002"),
            ("s3", "132003"),
            ("s4", "132004")
        ],
        "s4: its replies did not all come along"
    );
    assert!(
        !sv.requests().iter().any(|r| r.contains("trang-4")),
        "page 3 had nothing new"
    );
}

#[test]
fn i_cm_02_an_answer_that_may_be_incomplete_is_an_error() {
    let doc = |trang: Vec<Route>, args: Value| {
        let (rig, sv) = rig(kenh(trang));
        let kq = act(&rig, &sv, "tool", "chuoi-moi", &args, true);
        assert!(!kq.ok, "{}", kq.value);
        format!("{} {}", kq.value, kq.stderr)
    };
    let du = |k: Value, tu: &str| json!({"nguon": "N1", "kenh": k, "tu": tu});
    let mot = || {
        vec![route(
            DAU,
            "200 OK",
            trang(vec![bai("s1", "132001", SAU, &[])], Some("trang-2")),
        )]
    };
    let mut hong = mot();
    hong.push(route(
        "GET /v1.0/trang-2",
        "403 Forbidden",
        json!({"error": {"code": "Forbidden", "message": "no"}}),
    ));
    assert!(doc(hong, du(json!(["Nhóm Đơn"]), MOC)).contains("403"));
    let la = vec![route(DAU, "200 OK", json!({"la": 1}))];
    assert!(doc(la, du(json!(["Nhóm Đơn"]), MOC)).contains("không đọc được"));
    assert!(doc(mot(), du(json!(["Không Có"]), MOC)).contains("Không Có"));
    assert!(doc(mot(), du(json!([]), MOC)).contains("đang trống"));
    assert!(doc(mot(), du(json!(["Nhóm Đơn"]), "hôm qua")).contains("ISO"));
}
