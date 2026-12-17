# Tasks: Tab Đơn xem theo chế độ xem

Bước 5 (Tasks) và bước 6 (Analyze). AI tự làm, không cần duyệt. Spec: [tab-don-che-do-xem.md](tab-don-che-do-xem.md). Plan: [plan](tab-don-che-do-xem-plan.md). Test: [tests](tab-don-che-do-xem-tests.md).

| # | Việc | Yêu cầu | Cần trước | Xong khi |
|---|---|---|---|---|
| T0 | Thử tay `views`, `fields`, `RenderListDataAsStream` trên danh sách thật; ghi kiểu phản hồi (đã xóa tên, GUID, host) và chốt G1–G5 | | | Mục 9 của plan cập nhật; sai khác với test thì quay lại bước 7 |
| T1 | `che_do_xem.rs`: mô hình, `viewxml()`, thoát ký tự | CX9, CX10 | T0 | I-CX-09, I-CX-15 (ViewXml) |
| T2 | Đọc `views`, `fields`; lọc chế độ xem dạng bảng, không ẩn | CX1, CX2, CX19 | T0 | I-CX-01 |
| T3 | `RenderListDataAsStream`, phân trang, vẽ ô, gom nhóm | CX3–CX7, CX20 | T1, T2 | I-CX-02..05 |
| T4 | `tab_don.rs`: ô chọn chế độ xem, ẩn lọc vai cột, đường lùi, chế độ xem bị xóa | CX1, CX2, CX18, CX21 | T3 | I-CX-06..08 |
| T5 | `views.json` đọc/ghi an toàn, chế độ xem dùng cột đã mất | CX13, CX14, CX17 | T1 | I-CX-14, I-CX-15 |
| T6 | Tab `che-do-xem`: tạo, kiểm hợp lệ, sửa, xóa | CX9–CX12 | T4, T5 | I-CX-09..12 |
| T7 | Nhân bản chế độ xem SharePoint | CX12 | T6 | I-CX-13 |
| T8 | Khai lệnh trong `plugin.toml` | | T6 | I-RT-01 vẫn xanh |

PR theo plan mục 10: B = T0–T3, C = T4–T5, D = T6–T8.

## Analyze: spec, plan, việc có lệch nhau không

Soát 2026-12-17. Không có chỗ lệch chặn; các điểm cần biết:

| # | Điểm | Xử lý |
|---|---|---|
| 1 | Spec CX17 nói "chế độ xem dùng phép chưa hỗ trợ", plan chỉ xử lý khi nhân bản và cột đã mất | Chế độ xem SharePoint do server chạy nên không có phép "chưa hỗ trợ"; CX17 chỉ còn hai trường hợp đó. Không đổi spec, ghi vào test. |
| 2 | CX16 (hai theme, 375px) không test tự động được | Test tay M-CX-01 ở bước 9 |
| 3 | CX5 "của tôi" và số đếm nhóm khớp Teams phụ thuộc SharePoint | Test giả chỉ kiểm plugin gửi đúng; khớp thật kiểm M-CX-02 |
| 4 | Plan mục 11 câu 1 đã thành CX18 | Khớp |
| 5 | Biểu mẫu CX9 dùng ô nhiều dòng (plan mục 6) | Test I-CX-09..11 viết theo định dạng dòng đó |
| 6 | CX9/CX10 giới hạn (80 ký tự, 30 cột, phép hợp kiểu cột) QA chốt ở checklist | Đã vào I-CX-10, I-CX-11 |
| 7 | Plan G3 (dòng không `id` không bấm được) | I-CX-03 kiểm tiêu đề không có `id`; hành vi bấm kiểm ở M-CX-01 |
