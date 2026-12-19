# G15 việc 2: đồng bộ kho đơn (plan, việc, test)

Phạm vi: spec G15 điều 4, 5, 6, 11 (`kho dong-bo`). Tìm kiếm là B4; lập kho nền khi mở tab và đồng bộ sau ghi là B5 (gọi `teams_graph::kho_dong_bo::dong_bo`).

## Cách làm
- `items/delta?$expand=fields($select=Title,<cột vai>,<cột người>LookupId)&$top=2000`. Cột người chỉ trả khi chọn tên `…LookupId` (kiểm thật N1).
- Mỗi trang Graph là một lô, một giao dịch SQLite (`Kho::luu_lo`) cùng với liên kết đang đọc. Liên kết trang kế hoặc liên kết delta nằm ở `kho_meta.delta`, nên vòng bị ngắt chạy tiếp từ trang cuối.
- Một vòng một kho: khóa không chờ bằng tệp `kho-<khoa>.lock` (`BEGIN IMMEDIATE`); kẻ thua trả `dang_chay_khac`.
- Hạn `toi_da_giay` (30): hết giờ thì trả `con_nua`.
- 410: đọc lại vào bản bóng (`khoa#`), xong đổi chỗ trong một giao dịch; kho cũ vẫn tìm được.
- Mất mạng, 429, 5xx: giữ kho, cờ `cu`. 401/403: lỗi "Cần đăng nhập lại". 404: báo, không xóa kho.

## Việc
1. `Kho`: `meta_khoa`, `mo_bong`, `lam_lai`, `luu_lo`; `xoa` xóa cả bản bóng.
2. `kho_dong_bo.rs`: vòng đồng bộ.
3. `kho dong-bo [nguon [tai_khoan]]` trong `kho_lenh.rs`.

## Test (`crates/teams-plugin/tests/kd_dong_bo.rs`)
KD-09 đủ trang và chạy tiếp từ lô cuối (cũng phủ lõi KD-20), KD-10 delta, KD-11 410, KD-12 lỗi, KD-13 khóa, KD-14 hạn giờ, lệnh `kho dong-bo`.
