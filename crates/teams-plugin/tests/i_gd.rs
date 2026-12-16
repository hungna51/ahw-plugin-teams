//! I-GD-06a from specs/plugin-teams-tests.md, at the library: the people of a channel, and
//! writing a person who is not on the site yet (task P9). The screen that uses it comes with P17.

mod support;

use serde_json::json;
use support::{FakeServer, MemStore, route};
use teams_graph::cau_hinh::CauHinh;
use teams_graph::ghi::tim_thanh_vien;
use teams_graph::graph_client::GraphClient;
use teams_graph::nguon::SoNguon;
use teams_graph::tai_khoan::TaiKhoan;

#[tokio::test]
async fn i_gd_06a_four_members_and_one_ensureuser_for_a_person_new_to_the_site() {
    let nguoi = |n: u32| json!({"displayName": format!("Người {n}"), "userId": format!("u{n}"), "email": format!("n{n}@example.com")});
    let sv = FakeServer::start(vec![
        route(
            "POST /tenant/oauth2/v2.0/token",
            "200 OK",
            json!({"access_token": "ACC", "refresh_token": "R2", "expires_in": 3600,
            "scope": "ChannelMember.Read.All https://127.0.0.1/AllSites.Manage https://127.0.0.1/AllSites.Write https://127.0.0.1/AllSites.Read"}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/members",
            "200 OK",
            json!({"value": (1..=4).map(nguoi).collect::<Vec<_>>()}),
        ),
        route(
            "POST /sites/A/_api/web/ensureuser",
            "200 OK",
            json!({"Id": 31}),
        )
        .contains("n3@example.com"),
    ]);
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);
    let n = SoNguon::doc(&rig.data())
        .unwrap()
        .tim("N1")
        .unwrap()
        .clone();
    let cau_hinh = CauHinh {
        tenant_id: "tenant".into(),
        client_id: "client".into(),
        cong_ty: String::new(),
        goc_dang_nhap: sv.url.clone(),
        goc_graph: sv.url.clone(),
    };
    let tk = TaiKhoan {
        nhan: "AI".into(),
        id: "id-ai".into(),
        ten: "AI".into(),
        email: "ai@example.com".into(),
    };
    let gc = GraphClient::new(cau_hinh, Box::new(MemStore::with("id-ai", "R1")), tk).unwrap();

    let ds = gc.thanh_vien_kenh(&n).await.unwrap();
    let ten: Vec<&str> = ds.iter().map(|t| t.ten.as_str()).collect();
    assert_eq!(
        ten,
        ["Người 1", "Người 2", "Người 3", "Người 4"],
        "exactly the four members"
    );

    // Person 3 has no row on the site: one `ensureuser` adds them and gives the id to write.
    let ba = tim_thanh_vien(&ds, "Người 3").unwrap();
    assert_eq!(gc.ma_nguoi(&n, &ba.email).await.unwrap(), "31");
    let goi: Vec<String> = sv
        .requests()
        .into_iter()
        .filter(|r| r.starts_with("POST /sites/A/_api/web/ensureuser"))
        .collect();
    assert_eq!(goi.len(), 1, "{goi:?}");
}
