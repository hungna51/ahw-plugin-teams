//! Every integration test of the crate, as one program: each file here is a module.
//! A new file needs its `mod` line below. One file only: `cargo test -p teams-graph --test all <file>::`.

mod bieu_mau;
mod bieu_thuc;
mod chuoi_cua_kenh;
mod kd_kho;
mod kd_tim;
mod keyring_limit;
mod nguon;
mod token;
mod u_parse;

/// `autotests` is off, so Cargo does not say when a file is left out.
#[test]
fn every_test_file_is_listed() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
    let listed = include_str!("all.rs");
    for entry in std::fs::read_dir(dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let Some(file) = name.strip_suffix(".rs").filter(|f| *f != "all") else {
            continue;
        };
        assert!(
            listed.lines().any(|l| l == format!("mod {file};")),
            "tests/all.rs: thiếu `mod {file};`"
        );
    }
}
