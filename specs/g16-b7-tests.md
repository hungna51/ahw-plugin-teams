# G16 việc B7: test

Máy chủ giả của `crates/teams-plugin/tests/support`. Dữ liệu bịa. Tệp: `crates/teams-plugin/tests/i_cs.rs`.

| Mã | Kiểm |
|---|---|
| CS-01 | `doc`: giá trị, kiểu ô (một lựa chọn, số, ngày, người), nhãn, định nghĩa cột, không có `header` |
| CS-02 | `doc` khi không có quyền sửa: mọi ô `editable: false`; `luu` bị từ chối, không PATCH |
| CS-03 | `luu` chỉ ghi ô được gửi (TT, người làm), không ghi ô khác; thiếu `cot` thì lỗi |
| CS-04 | `tep-ds`: tên, dung lượng, thời gian |
| CS-05 | `tep-them`: tệp tốt đi, tệp rỗng và trên 25 MB vào `bo_qua` với câu của spec; 5 MB vẫn một yêu cầu |
| CS-06 | `tep-xoa`: DELETE theo tên; thiếu `ten` thì lỗi |
| CS-07 | `chat-doc`: hai chuỗi, `la_toi`, `nhac`, `cam_xuc` (số, của mình), tin chỉ trong chuỗi hai |
| CS-08 | Cột chuỗi lấy từ cài đặt `cot_chuoi` |
| CS-09 | `chat-gui`: vào chuỗi chỉ định với @ thật; chỉ tệp; tệp trên 4 MB qua phiên tải lên (hai mảnh, không `Authorization`); trên 25 MB, trên 10 tệp, chuỗi lạ: lỗi và không gửi gì |
| CS-10 | `chat-cam-xuc`: tin gốc và trả lời, `setReaction`/`unsetReaction`, loại lạ bị từ chối khi thả nhưng bỏ được |
| CS-11 | `chat-thanh-vien`: lọc bỏ dấu |
| CS-12 | Lệnh sai tên, thiếu `don`, tệp không đọc được: lỗi trước khi gửi bất cứ yêu cầu nào |

Không test nào in token (hàm chạy lệnh của `i_cs.rs` kiểm).
