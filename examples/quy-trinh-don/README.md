# Workflow mẫu: phân loại, làm đơn, gửi check, chờ phản hồi, gọi lại chính nó

Hai workflow đi cùng nhau. Chép cả hai thư mục (`phan-loai`, `lam-don`) vào thư mục dữ liệu của AHW. Tên thư mục `lam-don` phải giữ nguyên, vì `phan-loai` gọi theo tên đó.

## phan-loai (DV10)

`teams_don_moi` tự nhận đơn ở trạng thái `Mới` -> `if` loại đơn khó -> `run_workflow` gọi `lam-don` ở khối `don`. Đơn khó đi vào nhánh `de_nguoi` để người làm.

## lam-don (DV8 đến DV10, CP8)

`teams_don_moi` (tắt `tu_nhan`, chỉ nhận job được gọi) -> `ai` làm đơn -> `teams_gui_tin` gửi check -> `ai` ghép `nguon`, `id` -> `teams_cho_phan_hoi` đỗ tới khi người check trả lời có tag tài khoản AI -> `ai` xử lý phản hồi -> `if`:
- `ket_qua == "ok"`: kết thúc;
- còn lại: `run_workflow` với workflow `__self__`, khối `don`, gọi lại chính nó với cùng đơn. Job gọi không chờ nên giới hạn 1 không tự khóa vòng.

## Cần sửa trước khi chạy

- Điền `nguon` và `tai_khoan` ở các khối Teams (để trống thì dùng nguồn duy nhất và tài khoản mặc định).
- `trang_thai = "Mới"` và `do_kho != "Khó"` là giá trị giả định; đổi theo danh sách cột của nguồn.
- Đặt `model` cho 3 khối `ai`.
- Khối `ai` xen giữa là chỗ biến dữ liệu khối này thành dạng khối sau cần (AHW chưa có khối biến đổi JSON). Công cụ ghi của AI (`teams_sua_don`) cần được cho phép trong hộp hỏi của AHW.
- `max_in_flight = 1` ở `don`: mỗi lúc chỉ một đơn chạy, đơn khác xếp hàng (DV9). Trần chung của plugin (mặc định 3) chỉnh ở tab Thiết lập (Cài đặt › Plugin › Teams).

## Thử tay

- M-05: cho 3 đơn khớp vào `phan-loai`; từng đơn chạy lần lượt ở `lam-don`, hai đơn kia nằm trong hàng đợi.
- M-06: người check trả lời có tag tài khoản AI; job chạy tiếp trong khoảng 2 phút, vòng hai lại đỗ ở `cho`.

Test cấu trúc: `crates/teams-plugin/tests/i_mau.rs` (khối, cổng, dây khớp `plugin/plugin.toml`).
