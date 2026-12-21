# Kiểm thật chat (issue #61): bảng test

Chạy **ghi thật** chỉ trên chuỗi chat của **đơn thử do PO chỉ định**, bằng **tài khoản AI**. Không ghi mã đơn, tên người, tên công ty, id kênh, tenant id, GUID hay token vào repo, báo cáo hoặc log.

Nếu Graph trả `403 Failed to get license information` (tài khoản AI chưa có giấy phép Teams) thì dừng ngay và báo PO (việc admin), không đổi tài khoản.

Các lệnh/mã liên quan: `teams_doc_chuoi`, `teams_gui_tin`, `tab cua-so-don chat-doc | chat-gui | chat-cam-xuc | chat-thanh-vien`, `crates/teams-graph/src/chat.rs`, `crates/teams-graph/src/ghi.rs`, `crates/teams-plugin/src/ghi.rs`, `crates/teams-plugin/src/cua_so_don.rs`.

## 1. Bảng test kiểm thật trên Teams

| Mã | Mục | Cách kiểm | Kết quả mong đợi | Dọn sau kiểm |
|---|---|---|---|---|
| KC-00 | Điều kiện tài khoản & chuỗi gốc | Đọc chuỗi của đơn thử bằng tài khoản AI (`chat-doc`) | Trả về `chuoi[]`, `toi`, `bo_cam_xuc` (6 loại); không lỗi `403` giấy phép; ghi nhận số tin ban đầu và ID tin cuối | Không ghi gì |
| KC-01 | Gửi tin chữ | Gửi một tin văn bản thuần vào chuỗi đơn thử (`chat-gui` / `teams_gui_tin`), đọc lại chuỗi | `tao_chuoi_moi: false`; tin mới hiện trong chuỗi với `la_toi: true`, đúng nội dung chữ | Xóa tin thử (`softDelete`) |
| KC-02 | Gửi tin có `@` một người | Tra một thành viên kênh bằng `chat-thanh-vien`, gửi tin có `tag` (và trường hợp có sẵn `@Tên` trong `noi_dung`), đọc lại chuỗi | Tin mới chứa thẻ `<at id="0">...</at>`; trường `nhac` của `chat-doc` trả đúng người được tag | Xóa tin thử |
| KC-03 | Gửi tin có tệp nhỏ (≤ 4 MB) | Tạo tệp nhị phân thử (ví dụ 64 KB), gửi kèm tin (`PUT .../content`), tải tệp về từ URL đính kèm và so SHA-256 | Tin có `attachments` dạng `reference`; tệp tải về khớp SHA-256 byte-từng-byte với tệp gốc | Xóa tin thử và xóa tệp trên thư mục Files của kênh |
| KC-04 | Gửi tin có tệp lớn (> 4 MB, ≤ 25 MB) | Tạo tệp thử (ví dụ 5 MB > `NGUONG_PHIEN = 4 MB`), gửi kèm tin qua `createUploadSession` (2 mảnh, không kèm `Authorization` ở request PUT mảnh), tải về và so SHA-256 | Phiên tải lên trả `200`/`201` có `webUrl`; tin có `attachments` trỏ tới tệp; SHA-256 khớp byte-từng-byte | Xóa tin thử và xóa tệp trên thư mục Files của kênh |
| KC-05 | Thả và gỡ từng cảm xúc (`BO_CAM_XUC`, M19) | Trên một tin thử do tài khoản AI gửi, lần lượt gọi `chat-cam-xuc` `bat: true` rồi `bat: false` cho đủ 6 loại: `like`, `heart`, `laugh`, `surprised`, `sad`, `angry`; đọc lại chuỗi sau mỗi bước | Ghi rõ từng loại: Graph nhận hay từ chối (mã lỗi nếu có). Loại nhận được phải hiện `cua_toi: true` khi thả và biến mất khi gỡ | Gỡ cảm xúc (nếu còn), xóa tin thử |
| KC-06 | Thả và gỡ cảm xúc trên tin gốc của chuỗi | (Nếu chuỗi chưa có cảm xúc thử của mình) thả `like` rồi gỡ `like` trên tin gốc (`tin_id == conv_id`) để kiểm nhánh không `/replies/` trong `dat_cam_xuc` | Thả và gỡ đúng trên tin gốc, không trả `404`/`400` | Gỡ ngay cảm xúc vừa thả |
| KC-07 | Xác nhận tải tệp lên chat lặp lại (reuse) | Gửi lại tệp nhỏ trùng tên và dung lượng với KC-03 (trước khi xóa tệp KC-03) hoặc kiểm nhánh reuse trong `chep_tep_sang_kenh` | Không báo lỗi xung đột tên; vẫn gắn đúng tệp và SHA-256 khớp | Xóa tin thử và tệp trên thư mục Files của kênh |
| KC-08 | Dọn sạch và đối chiếu cuối | Đọc lại chuỗi đơn thử (`chat-doc`) và thư mục tệp kênh của đơn | Không còn tin thử (tất cả đã bị xóa); không còn tệp thử trong thư mục Files của kênh; số tin trở về như KC-00 | — |

## 2. Ghi chú kỹ thuật cần theo dõi khi chạy

- `gui_tin_vao` / `dang_tra_loi` hiện trả `Result<(), LoiTeams>` (không trả `id` tin mới). Khi chạy kiểm thật, cần đọc lại chuỗi sau khi gửi để lấy `id` tin thử dùng cho KC-05 và xóa tin.
- `teams-graph` hiện chưa có hàm xóa tin (`softDelete`) hay xóa tệp trên thư mục Files của kênh; bước dọn sạch sẽ gọi trực tiếp Graph bằng token phiên của tài khoản AI (không in token ra log).
- Giới hạn hiện tại trong mã: tối đa 25 MB mỗi tệp (`TOI_DA_BYTE`), tối đa 10 tệp mỗi tin (`TOI_DA_TEP_TIN`), ngưỡng upload theo phiên 4 MB (`NGUONG_PHIEN`), mỗi mảnh 3,2 MB (`MANH_PHIEN`).

## 3. Tiêu chí sửa mã (nếu kiểm thật bắt lỗi)

- Chỉ sửa mã khi kiểm thật bắt được lỗi thật. Không đổi tính năng ngoài phạm vi issue #61.
- Mỗi lỗi bắt được phải có test tương ứng (Graph giả trong `crates/teams-plugin/tests/` hoặc unit test trong `crates/teams-graph/`), dữ liệu bịa, không in token.
- Nếu kiểm thật không bắt lỗi nào: chỉ ghi báo cáo vào `specs/kiem-that-chat.md`, không sửa mã.

## 4. Ràng buộc trước khi PR

- Chạy `node tools/scan-private.mjs` — không có tên riêng, id, mã đơn thật.
- Kết quả `specs/kiem-that-chat.md` có bảng việc / kết quả / thời gian cho đủ các mục KC-00 đến KC-08.
- Nếu có sửa mã: chạy `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace -j 4` và dán kết quả thật vào mô tả PR.
