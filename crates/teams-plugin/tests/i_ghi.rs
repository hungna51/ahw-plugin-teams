//! Write actions I-HD-06..10 and I-WF-05, 06, 08 from specs/plugin-teams-tests.md.

use crate::support;

use serde_json::{Value, json};
use support::hanh_dong::{act, both_fail, rig, routes, token_ok};
use support::{FakeServer, Route, route};

/// Routes of the write side, ahead of the read fixture.
fn ghi(them: Vec<Route>) -> Vec<Route> {
    let thanh_vien = json!({"value": [
        {"displayName": "Nguyễn Văn A", "userId": "aad-a", "email": "a@example.com"},
        {"displayName": "Trần Thị B", "userId": "aad-b", "email": "b@example.com"},
    ]});
    let mut r = them;
    r.extend([
        route("GET /v1.0/teams/g1/channels/k1/members", "200 OK", thanh_vien),
        route("POST /sites/A/_api/web/ensureuser", "200 OK", json!({"Id": 15})).contains("a@example.com"),
        route("POST /sites/A/_api/web/ensureuser", "200 OK", json!({"Id": 16})).contains("b@example.com"),
        route("PATCH /v1.0/sites/s1/lists/l1/items/", "200 OK", json!({})),
        route("POST /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/add", "200 OK", json!({"FileName": "moi.txt", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/moi.txt"})),
        route("GET /v1.0/teams/g1/channels/k1/filesFolder", "200 OK", json!({"id": "folder1", "parentReference": {"driveId": "d1"}})),
        route("PUT /v1.0/drives/d1/items/folder1:/", "201 Created", json!({"name": "bv.dxf", "webUrl": "https://contoso.sharepoint.com/x/bv.dxf", "eTag": "\"{00000000-0000-0000-0000-00000000000A},1\""})),
        route("POST /v1.0/teams/g1/channels/k1/messages/c1/replies", "201 Created", json!({"id": "r1"})),
        route("POST /v1.0/teams/g1/channels/k1/messages", "201 Created", json!({"id": "c9"})),
        route("GET /v1.0/teams/g1?", "200 OK", json!({"internalId": "internal-1"})),
    ]);
    r.extend(routes(token_ok()));
    // The token route must stay first.
    let i = r
        .iter()
        .position(|x| x.khop.starts_with("POST /tenant"))
        .unwrap();
    let token = r.remove(i);
    r.insert(0, token);
    r
}

fn body(yc: &str) -> Value {
    serde_json::from_str(yc.split("\r\n\r\n").nth(1).unwrap_or("")).unwrap_or(Value::Null)
}

fn requests(sv: &FakeServer, dau: &str) -> Vec<String> {
    sv.requests()
        .into_iter()
        .filter(|r| r.starts_with(dau))
        .collect()
}

/// Runs a write action as a block and as a tool (the tool names its account); both must succeed.
fn ghi_ca_hai(rig: &support::Rig, sv: &FakeServer, hanh_dong: &str, args: Value) -> [Value; 2] {
    ["block", "tool"].map(|m| {
        let mut a = args.clone();
        if m == "tool" {
            a["tai_khoan"] = json!("AI");
        }
        let kq = act(rig, sv, m, hanh_dong, &a, true);
        assert!(kq.ok, "{m} {hanh_dong} failed: {} {}", kq.value, kq.stderr);
        kq.value
    })
}

#[test]
fn i_hd_06_edit_each_role() {
    let (rig, sv) = rig(ghi(vec![]));
    let sua = json!({"trang_thai": "Y", "han": "2026-12-25", "nguoi_lam": "Trần Thị B", "nguoi_check": ["a@example.com", "Trần Thị B"], "do_kho": 3});
    ghi_ca_hai(
        &rig,
        &sv,
        "sua-don",
        json!({"nguon": "N1", "don": "7", "sua": sua}),
    );

    let patch = requests(&sv, "PATCH /v1.0/sites/s1/lists/l1/items/7/fields");
    assert_eq!(patch.len(), 2, "one PATCH per run");
    assert!(patch[0].to_ascii_lowercase().contains("if-match: \"e7\""));
    let b = body(&patch[0]);
    assert_eq!(b["TT"], "Y");
    assert_eq!(b["DK"], 3.0);
    assert!(b["HAN"].as_str().unwrap().ends_with('Z'), "{b}");
    assert_eq!(b["NLLookupId"], "16");
    assert_eq!(b["NCLookupId"], json!(["15", "16"]));
    assert_eq!(
        b.as_object().unwrap().len(),
        6,
        "only the edited roles (plus the multi-person type marker): {b}"
    );

    let sai = both_fail(
        &rig,
        &sv,
        "sua-don",
        json!({"nguon": "N1", "don": "7", "tai_khoan": "AI", "sua": {"trang_thai": "Khong-co"}}),
    );
    assert!(
        sai.contains("Khong-co") || sai.contains("lựa chọn"),
        "{sai}"
    );
    let la = both_fail(
        &rig,
        &sv,
        "sua-don",
        json!({"nguon": "N1", "don": "7", "tai_khoan": "AI", "sua": {"nguoi_lam": "Người Lạ"}}),
    );
    assert!(la.contains("Người Lạ"), "{la}");
    assert_eq!(
        requests(&sv, "PATCH ").len(),
        2,
        "a refused edit sends no PATCH"
    );
}

#[test]
fn i_hd_07_attach_a_file_to_the_order() {
    let (rig, sv) = rig(ghi(vec![]));
    std::fs::write(rig.workspace().join("moi.txt"), "NOI-DUNG-TEP").unwrap();
    let kq = act(
        &rig,
        &sv,
        "block",
        "dinh-tep",
        &json!({"nguon": "N1", "don": "7", "tep": "moi.txt"}),
        true,
    );
    assert!(kq.ok, "{}", kq.stderr);
    assert_eq!(kq.value["tep"], json!(["moi.txt"]));

    let post = requests(
        &sv,
        "POST /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/add(FileName='moi.txt')",
    );
    assert_eq!(post.len(), 1);
    assert!(post[0].ends_with("NOI-DUNG-TEP"));

    let khong = both_fail(
        &rig,
        &sv,
        "dinh-tep",
        json!({"nguon": "N1", "don": "7", "tai_khoan": "AI", "tep": "khong-co.txt"}),
    );
    assert!(khong.contains("khong-co.txt"), "{khong}");
}

#[test]
fn i_hd_07_attached_name_does_not_clash() {
    let (rig, sv) = rig(ghi(vec![]));
    std::fs::write(rig.workspace().join("a.pdf"), "X").unwrap();
    let kq = act(
        &rig,
        &sv,
        "block",
        "dinh-tep",
        &json!({"nguon": "N1", "don": "7", "tep": "a.pdf"}),
        true,
    );
    assert!(kq.ok, "{}", kq.stderr);
    assert_eq!(requests(&sv, "POST /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/add(FileName='a%20%282%29.pdf')").len(), 1, "{:?}", requests(&sv, "POST /sites"));
}

#[test]
fn i_hd_08_reply_with_a_tag_and_a_file() {
    let (rig, sv) = rig(ghi(vec![]));
    std::fs::write(rig.workspace().join("bv.dxf"), "DXF").unwrap();
    let args = json!({"nguon": "N1", "don": "7", "noi_dung": "đã xong, nhờ check", "tag": ["Trần Thị B"], "tep": ["bv.dxf"]});
    let kq = act(&rig, &sv, "block", "gui-tin", &args, true);
    assert!(kq.ok, "{}", kq.stderr);
    assert_eq!(kq.value["tao_chuoi_moi"], false);

    let tra_loi = requests(&sv, "POST /v1.0/teams/g1/channels/k1/messages/c1/replies");
    assert_eq!(tra_loi.len(), 1);
    let b = body(&tra_loi[0]);
    let html = b["body"]["content"].as_str().unwrap();
    assert!(
        html.contains("<at id=\"0\">Trần Thị B</at>") && html.contains("đã xong, nhờ check"),
        "{html}"
    );
    assert_eq!(b["mentions"][0]["mentioned"]["user"]["id"], "aad-b");
    assert_eq!(
        b["attachments"][0]["contentUrl"],
        "https://contoso.sharepoint.com/x/bv.dxf"
    );
    assert_eq!(b["attachments"][0]["contentType"], "reference");
    let put = requests(&sv, "PUT /v1.0/drives/d1/items/folder1:/");
    assert!(put.len() == 1 && put[0].ends_with("DXF") && put[0].contains("bv.dxf"));

    let la = both_fail(
        &rig,
        &sv,
        "gui-tin",
        json!({"nguon": "N1", "don": "7", "tai_khoan": "AI", "noi_dung": "x", "tag": ["Người Lạ"]}),
    );
    assert!(
        la.contains("Người Lạ") && la.contains("Trần Thị B"),
        "the error lists the members: {la}"
    );
    assert_eq!(
        requests(&sv, "POST /v1.0/teams").len(),
        1,
        "nothing is sent when a tag is unknown"
    );
}

#[test]
fn i_hd_09_first_message_starts_the_thread_and_records_it() {
    let (rig, sv) = rig(ghi(vec![]));
    let kq = act(
        &rig,
        &sv,
        "block",
        "gui-tin",
        &json!({"nguon": "N1", "don": "8", "noi_dung": "bắt đầu làm"}),
        true,
    );
    assert!(kq.ok, "{}", kq.stderr);
    assert_eq!(
        (&kq.value["tao_chuoi_moi"], &kq.value["chuoi"]),
        (&json!(true), &json!("c9"))
    );

    let moi = requests(&sv, "POST /v1.0/teams/g1/channels/k1/messages ");
    assert_eq!(moi.len(), 1);
    assert!(
        body(&moi[0])["body"]["content"]
            .as_str()
            .unwrap()
            .contains("bắt đầu làm")
    );
    assert!(
        requests(&sv, "POST /v1.0/teams/g1/channels/k1/messages/").is_empty(),
        "not a reply"
    );

    let patch = requests(&sv, "PATCH /v1.0/sites/s1/lists/l1/items/8/fields");
    assert_eq!(patch.len(), 1, "the thread id is written back to the order");
    let b = body(&patch[0]);
    let meta: Value =
        serde_json::from_str(b["teamsConversationMetadata"].as_str().unwrap()).unwrap();
    assert_eq!(
        meta["v1"][0],
        json!({"conversationId": "c9", "channelId": "k1", "teamId": "internal-1"})
    );
}

#[test]
fn i_hd_10_levels_in_the_manifest() {
    let toml: toml::Table = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugin/plugin.toml"
    ))
    .unwrap()
    .parse()
    .unwrap();
    let muc = |m: &str| -> Vec<String> {
        let mut ds: Vec<String> = toml["tool"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["level"].as_str() == Some(m))
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        ds.sort();
        ds
    };
    assert_eq!(
        muc("read"),
        [
            "teams_doc_chuoi",
            "teams_doc_don",
            "teams_liet_ke_don",
            "teams_liet_ke_kenh",
            "teams_liet_ke_tep",
            "teams_tai_tep"
        ]
    );
    assert_eq!(
        muc("irreversible"),
        ["teams_dinh_tep", "teams_gui_tin", "teams_sua_don"]
    );
    assert_eq!(toml["tool"].as_array().unwrap().len(), 9);
    // G25: the word a skill must have for the assistant to call it unasked.
    let gui: Vec<_> = (toml["tool"].as_array().unwrap().iter())
        .filter_map(|t| Some((t["name"].as_str()?, t.get("send")?.as_str()?)))
        .collect();
    assert_eq!(
        gui,
        [
            ("teams_sua_don", "sua-don"),
            ("teams_dinh_tep", "gui-tin"),
            ("teams_gui_tin", "gui-tin")
        ]
    );
}

#[test]
fn i_wf_05_write_answers_name_the_account_used() {
    let (rig, sv) = rig(ghi(vec![]));
    std::fs::write(rig.workspace().join("moi.txt"), "X").unwrap();
    for (hanh_dong, args) in [
        (
            "sua-don",
            json!({"nguon": "N1", "don": "7", "sua": {"do_kho": 2}}),
        ),
        (
            "dinh-tep",
            json!({"nguon": "N1", "don": "7", "tep": "moi.txt"}),
        ),
        (
            "gui-tin",
            json!({"nguon": "N1", "don": "7", "noi_dung": "x"}),
        ),
    ] {
        let kq = act(&rig, &sv, "block", hanh_dong, &args, true);
        assert!(kq.ok, "{hanh_dong}: {}", kq.stderr);
        assert_eq!(kq.value["tai_khoan"], "AI", "{hanh_dong} default account");
        let mut cua_nguoi = args.clone();
        cua_nguoi["tai_khoan"] = json!("Nguoi");
        assert_eq!(
            act(&rig, &sv, "block", hanh_dong, &cua_nguoi, true).value["tai_khoan"],
            "Nguoi",
            "{hanh_dong}"
        );
    }
}

#[test]
fn i_wf_06_write_tools_require_the_account_label() {
    let toml: toml::Table = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugin/plugin.toml"
    ))
    .unwrap()
    .parse()
    .unwrap();
    for t in toml["tool"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["level"].as_str() == Some("irreversible"))
    {
        let can: Vec<&str> = t["input_schema"]["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert!(
            can.contains(&"tai_khoan"),
            "{} must require tai_khoan",
            t["name"]
        );
    }
    let (rig, sv) = rig(ghi(vec![]));
    for (hanh_dong, args) in [
        (
            "sua-don",
            json!({"nguon": "N1", "don": "7", "sua": {"do_kho": 2}}),
        ),
        (
            "dinh-tep",
            json!({"nguon": "N1", "don": "7", "tep": "moi.txt"}),
        ),
        (
            "gui-tin",
            json!({"nguon": "N1", "don": "7", "noi_dung": "x"}),
        ),
    ] {
        let kq = act(&rig, &sv, "tool", hanh_dong, &args, true);
        assert!(!kq.ok, "{hanh_dong} without tai_khoan must fail");
        assert!(
            kq.value.as_str().unwrap().contains("`tai_khoan`"),
            "{}",
            kq.value
        );
    }
    assert!(sv.requests().is_empty());
}

#[test]
fn i_wf_08_conflict_is_retried_once_then_fails() {
    let xung_dot = || {
        route(
            "PATCH /v1.0/sites/s1/lists/l1/items/7/fields",
            "412 Precondition Failed",
            json!({}),
        )
    };
    let args = json!({"nguon": "N1", "don": "7", "sua": {"do_kho": 2}});
    {
        let (rig, sv) = rig(ghi(vec![xung_dot().once()]));
        let kq = act(&rig, &sv, "block", "sua-don", &args, true);
        assert!(kq.ok, "one conflict: read again and succeed: {}", kq.stderr);
        assert_eq!(requests(&sv, "PATCH ").len(), 2);
    }

    let (rig, sv) = rig(ghi(vec![xung_dot()]));
    let kq = act(&rig, &sv, "block", "sua-don", &args, true);
    assert!(!kq.ok);
    assert_eq!(
        requests(&sv, "PATCH ").len(),
        2,
        "exactly two attempts, never an overwrite"
    );
    assert!(
        kq.value.as_str().unwrap().contains("người khác sửa"),
        "{}",
        kq.value
    );
}

/// AHW's gate must never see one send post twice: with `mot_lan` a 5xx on the first post is
/// not followed by the link form (the first post may have arrived).
#[test]
fn i_mot_lan_01_a_server_error_is_not_followed_by_a_second_post() {
    for (mot_lan, posts) in [(false, 2), (true, 1)] {
        let loi = route(
            "POST /v1.0/teams/g1/channels/k1/messages",
            "502 Bad Gateway",
            json!({}),
        )
        .once();
        let (rig, sv) = rig(ghi(vec![loi]));
        let mut args = json!({"nguon": "N1", "don": "8", "tai_khoan": "AI", "noi_dung": "x"});
        args["mot_lan"] = json!(mot_lan);
        let kq = act(&rig, &sv, "tool", "gui-tin", &args, true);
        assert_eq!(kq.ok, !mot_lan, "{}", kq.value);
        assert_eq!(
            requests(&sv, "POST /v1.0/teams/g1/channels/k1/messages ").len(),
            posts
        );
    }
}

/// A clear refusal of the card still falls back to the link form.
#[test]
fn i_mot_lan_02_a_refused_card_is_still_posted_as_a_link() {
    let loi = route(
        "POST /v1.0/teams/g1/channels/k1/messages",
        "403 Forbidden",
        json!({}),
    )
    .once();
    let (rig, sv) = rig(ghi(vec![loi]));
    let args =
        json!({"nguon": "N1", "don": "8", "tai_khoan": "AI", "noi_dung": "x", "mot_lan": true});
    let kq = act(&rig, &sv, "tool", "gui-tin", &args, true);
    assert!(kq.ok, "{}", kq.value);
}
