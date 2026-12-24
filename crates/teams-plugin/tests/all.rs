//! Every integration test of the crate, as one program: each file here is a module.
//! A new file needs its `mod` line below. One file only: `cargo test -p teams-plugin --test all <file>::`.

mod support;

mod i_bg;
mod i_bm;
mod i_cm;
mod i_cp;
mod i_cs;
mod i_ct;
mod i_cx;
mod i_dv;
mod i_gd;
mod i_ghi;
mod i_graph;
mod i_hd;
mod i_kh;
mod i_login;
mod i_mau;
mod i_nhanh;
mod i_nv;
mod i_rt;
mod i_sn;
mod i_td;
mod i_tg;
mod i_tk;
mod i_tl;
mod kd_dong_bo;
mod kd_kho;
mod kd_noi_tab;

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
