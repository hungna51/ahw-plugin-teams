# G16 việc B7: kế hoạch (dữ liệu cho cửa sổ đơn)

Nguồn: spec G16 điều 16 đến 23 (phần plugin). Hợp đồng với AHW: `docs/hop-dong-cua-so-don.md`.

## Cách làm

- Lệnh con của tab: `teams-plugin tab cua-so-don <lenh>`, cùng kiểu `tab che-do-xem-luu`. Không thêm `[[tool]]` (test `i_hd_10` đếm 8).
- Mô-đun `crates/teams-plugin/src/cua_so_don.rs`, tái dùng `form_don` (form G13), `ghi::luu_cot`, `ghi::dinh_tep`, `ghi::gui_tin_vao` (gửi vào chuỗi chỉ định), `tab_chi_tiet::{tai_anh_cuc_bo, mo_tep}` và định nghĩa cột của tab Đơn.
- `teams-graph`: phản ứng và mã người gửi trong `TinNhan`; `xoa_tep_don`; `dat_cam_xuc`; phiên tải lên cho tệp kênh trên 4 MB; `tai_chuoi_cua` (một chuỗi); `YeuCau` thêm `content_range`, `khong_token`.
- Cài đặt mới `cot_chuoi` (cột giữ mã chuỗi).

## Quyết định

Ghi ở `docs/decisions.md` mục "G16 việc B7" (55 đến 59).

## Chưa làm / ngoài phạm vi

Avatar người dùng, dịch tin (AHW dùng tài khoản AI), tiến độ tải lên từng phần trăm (một tiến trình, một kết quả).
