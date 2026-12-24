//! Microsoft Graph client for Lists orders, Teams order threads and attachments.
//!
//! The parsing modules were moved here from the OhtaTeams app and keep its
//! Vietnamese identifiers.

pub mod auto_rule;
pub mod bieu_mau;
pub mod bieu_thuc;
pub mod cau_hinh;
pub mod chat;
pub mod che_do_luu;
pub mod che_do_xem;
pub mod chuyen_tiep;
pub mod dang_nhap;
pub mod delta;
pub mod don;
pub mod edit_order;
pub mod ghi;
pub mod graph_client;
pub mod kho;
pub mod kho_dong_bo;
pub mod loc;
pub mod models;
pub mod nguon;
pub mod nho_tam;
pub mod parse_graph;
pub mod quy_tac_mau;
pub mod song_song;
pub mod tag;
pub mod tai_khoan;
pub mod truy_van;
pub mod truy_van_tim;

pub use reqwest;
