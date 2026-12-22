//! `chuoi_cua_kenh`: a working message goes only to the thread of the source channel.

use teams_graph::chat::chuoi_cua_kenh;

const META: &str = r#"{"v1":[
  {"conversationId":"c-khac","channelId":"kenh-khac","teamId":"t1"},
  {"conversationId":"c-nguon","channelId":"kenh-nguon","teamId":"t2"}
]}"#;

#[test]
fn picks_the_thread_of_the_source_channel_not_the_first_one() {
    let h = chuoi_cua_kenh(META, "kenh-nguon").expect("thread of the source channel");
    assert_eq!(h.conv_id, "c-nguon");
}

#[test]
fn none_when_the_order_has_no_thread_in_the_source_channel() {
    assert!(chuoi_cua_kenh(META, "kenh-la").is_none());
    assert!(chuoi_cua_kenh("", "kenh-nguon").is_none());
}
