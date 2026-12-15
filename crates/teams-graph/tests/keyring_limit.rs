//! Manual probe of the Windows Credential Manager size limit (plan risk 1).
//! Writes then deletes one test credential. Run: cargo test --test keyring_limit -- --ignored --nocapture

#[test]
#[ignore = "touches the real credential store"]
fn probe_secret_size_limit() {
    let e = keyring::Entry::new("ahw-plugin-teams-probe", "limit").unwrap();
    for n in [1000usize, 1270, 1280, 1290, 2000, 2550, 2560, 2570, 4000] {
        let ok =
            e.set_password(&"a".repeat(n)).is_ok() && e.get_password().is_ok_and(|s| s.len() == n);
        println!("{n} chars: {}", if ok { "ok" } else { "FAIL" });
    }
    let _ = e.delete_credential();
    assert!(e.get_password().is_err(), "probe credential removed");
}
