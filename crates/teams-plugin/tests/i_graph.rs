//! The per-account Graph client against the fake server (task P5; lib-level part of I-TK-11 and I-TK-12).

use crate::support;

use serde_json::json;
use support::{FakeServer, MemStore, Rig, Route, route};
use teams_graph::cau_hinh::CauHinh;
use teams_graph::graph_client::{GraphClient, SCOPE_CHAT_DOC, YeuCau};
use teams_graph::models::LoiTeams;
use teams_graph::tai_khoan::TaiKhoan;

fn token() -> Route {
    route(
        "POST /tenant/oauth2/v2.0/token",
        "200 OK",
        json!({"access_token": "ACC", "refresh_token": "R2", "expires_in": 3600, "scope": "ChannelMessage.Read.All Sites.ReadWrite.All Sites.Read.All User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All"}),
    )
}

fn client(sv: &FakeServer) -> GraphClient {
    let cau_hinh = CauHinh {
        tenant_id: "tenant".into(),
        client_id: "client".into(),
        cong_ty: "Cty".into(),
        goc_dang_nhap: sv.url.clone(),
        goc_graph: sv.url.clone(),
    };
    let tk = TaiKhoan {
        nhan: "AI".into(),
        id: "id-ai".into(),
        ten: "AI".into(),
        email: "ai@example.com".into(),
    };
    GraphClient::new(cau_hinh, Box::new(MemStore::with("id-ai", "R1")), tk).unwrap()
}

fn count(sv: &FakeServer, dau: &str) -> usize {
    sv.requests().iter().filter(|r| r.starts_with(dau)).count()
}

#[tokio::test]
async fn get_sends_the_bearer_and_reuses_the_access_token() {
    let sv = FakeServer::start(vec![
        token(),
        route("GET /v1.0/me", "200 OK", json!({"id": "id-ai"})),
    ]);
    let gc = client(&sv);
    assert!(
        gc.get_json(YeuCau::get("/me"))
            .await
            .unwrap()
            .contains("id-ai")
    );
    gc.get_json(YeuCau::get("/me")).await.unwrap();

    assert_eq!(
        count(&sv, "POST /tenant/oauth2/v2.0/token"),
        1,
        "second call reuses the access token"
    );
    let yc = sv.requests();
    let me = yc
        .iter()
        .find(|r| r.starts_with("GET /v1.0/me"))
        .unwrap()
        .to_ascii_lowercase();
    assert!(me.contains("authorization: bearer acc"));
    assert!(
        me.contains("user-agent: nonisv|cty|ahw-plugin-teams/"),
        "{me}"
    );
    assert!(yc[0].contains("refresh_token=R1"));
}

#[tokio::test]
async fn i_tk_12_refusal_keeps_microsofts_reason() {
    let sv = FakeServer::start(vec![
        token(),
        route(
            "GET /v1.0/teams/t/channels/c/messages",
            "403 Forbidden",
            json!({"error": {"code": "Forbidden", "message": "User is not a member of the channel"}}),
        ),
    ]);
    let loi = client(&sv)
        .get_json(YeuCau::get("/teams/t/channels/c/messages").scope(SCOPE_CHAT_DOC))
        .await
        .unwrap_err();
    assert!(
        loi.msg().contains("User is not a member of the channel"),
        "{loi}"
    );
    assert!(loi.msg().contains("403"));
}

#[tokio::test]
async fn rejected_refresh_token_names_the_account() {
    let sv = FakeServer::start(vec![route(
        "POST /tenant/oauth2/v2.0/token",
        "400 Bad Request",
        json!({"error": "invalid_grant"}),
    )]);
    let loi = client(&sv).get_json(YeuCau::get("/me")).await.unwrap_err();
    assert!(
        matches!(&loi, LoiTeams::CanDangNhapLai(nhan) if nhan == "AI"),
        "{loi:?}"
    );
    assert_eq!(loi.msg(), "Tài khoản `AI` cần đăng nhập lại");
    assert_eq!(count(&sv, "GET "), 0);
}

#[tokio::test]
async fn precondition_failed_is_the_order_changed_error() {
    let sv = FakeServer::start(vec![
        token(),
        route(
            "PATCH /v1.0/sites/s/lists/l/items/7/fields",
            "412 Precondition Failed",
            json!({}),
        ),
    ]);
    let yc = YeuCau::patch("/sites/s/lists/l/items/7/fields", r#"{"TT":"B"}"#).if_match("e1");
    let loi = client(&sv).gui(yc).await.unwrap_err();
    assert!(matches!(loi, LoiTeams::DonDaDoi(_)));
    let patch = sv
        .requests()
        .into_iter()
        .find(|r| r.starts_with("PATCH "))
        .unwrap();
    assert!(patch.to_ascii_lowercase().contains("if-match: \"e1\""));
    assert!(patch.ends_with(r#"{"TT":"B"}"#));
}

#[tokio::test]
async fn throttling_reports_how_long_to_wait() {
    let sv = FakeServer::start(vec![
        token(),
        route("GET /v1.0/me", "429 Too Many Requests", json!({})).header("Retry-After", "7"),
    ]);
    let loi = client(&sv).get_json(YeuCau::get("/me")).await.unwrap_err();
    assert!(matches!(loi, LoiTeams::QuaTai(7)), "{loi:?}");
    assert_eq!(count(&sv, "GET /v1.0/me"), 1, "no retry of its own");
}

#[tokio::test]
async fn stale_access_token_is_refreshed_once() {
    let sv = FakeServer::start(vec![
        token(),
        route("GET /v1.0/me", "200 OK", json!({})).once(),
        route(
            "GET /v1.0/me",
            "401 Unauthorized",
            json!({"error": {"code": "InvalidAuthenticationToken", "message": "expired"}}),
        )
        .once(),
        route("GET /v1.0/me", "200 OK", json!({"id": "again"})),
    ]);
    let gc = client(&sv);
    gc.get_json(YeuCau::get("/me")).await.unwrap();
    assert!(
        gc.get_json(YeuCau::get("/me"))
            .await
            .unwrap()
            .contains("again")
    );
    assert_eq!(count(&sv, "POST /tenant/oauth2/v2.0/token"), 2);
    assert_eq!(count(&sv, "GET /v1.0/me"), 3);
}

#[tokio::test]
async fn missing_scope_is_reported() {
    let sv = FakeServer::start(vec![token()]);
    let loi = client(&sv)
        .get_json(YeuCau::get("/x").scope("offline_access ChannelMember.Read.All"))
        .await
        .unwrap_err();
    assert!(loi.msg().contains("ChannelMember.Read.All"), "{loi}");
    assert_eq!(count(&sv, "GET "), 0);
}

#[tokio::test]
async fn pages_follow_next_link_up_to_the_limit() {
    let sv = FakeServer::start(vec![
        token(),
        route(
            "GET /v1.0/items?page=2",
            "200 OK",
            json!({"value": [{"id": "2"}]}),
        ),
        route(
            "GET /v1.0/items",
            "200 OK",
            json!({"value": [{"id": "1"}], "@odata.nextLink": "{URL}/v1.0/items?page=2"}),
        ),
    ]);
    let gc = client(&sv);
    let trang = gc.get_trang(YeuCau::get("/items"), 10).await.unwrap();
    assert_eq!(trang.len(), 2);
    assert!(trang[1].contains(r#""id":"2""#));
    assert_eq!(
        gc.get_trang(YeuCau::get("/items"), 1).await.unwrap().len(),
        1,
        "stops at the page limit"
    );
}

#[test]
fn i_tk_11_missing_client_id_points_at_the_settings() {
    let rig = Rig::new();
    let sv = FakeServer::start(vec![]);
    let out = rig
        .command()
        .args(["login", "--label", "Moi"])
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_NO_BROWSER", "1")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let loi = String::from_utf8_lossy(&out.stderr);
    assert!(
        loi.contains("client_id") && loi.contains("cài đặt"),
        "{loi}"
    );
    assert!(sv.requests().is_empty());
}

fn nguon(nhom: &str, kenh: &str) -> teams_graph::nguon::Nguon {
    teams_graph::nguon::Nguon {
        ten: "N".into(),
        nhom_id: nhom.into(),
        kenh_id: kenh.into(),
        site_id: "s".into(),
        list_id: "l".into(),
        list_url: "u".into(),
        vai: Default::default(),
    }
}

#[tokio::test]
async fn a_thread_channel_is_read_under_the_team_that_owns_it() {
    let sv = FakeServer::start(vec![
        token(),
        route(
            "GET /v1.0/me/joinedTeams",
            "200 OK",
            json!({"value": [{"id": "t1", "displayName": "A"}, {"id": "t2", "displayName": "B"}]}),
        ),
        route(
            "GET /v1.0/teams/t0/channels",
            "200 OK",
            json!({"value": [{"id": "k0", "displayName": "K0"}]}),
        ),
        route(
            "GET /v1.0/teams/t1/channels",
            "200 OK",
            json!({"value": [{"id": "k1", "displayName": "K1"}]}),
        ),
        route(
            "GET /v1.0/teams/t2/channels",
            "200 OK",
            json!({"value": [{"id": "k2", "displayName": "K2"}]}),
        ),
    ]);
    let (gc, n) = (client(&sv), nguon("t0", "k0"));
    assert_eq!(gc.nhom_cua_kenh(&n, "k0").await.unwrap(), "t0");
    assert_eq!(count(&sv, "GET "), 0, "the source channel needs no lookup");
    assert_eq!(gc.nhom_cua_kenh(&n, "k2").await.unwrap(), "t2");
    assert_eq!(gc.nhom_cua_kenh(&n, "lạ").await.unwrap(), "t0");
}
