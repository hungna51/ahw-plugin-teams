# Báo cáo kiểm thật chat (issue #61)

Ngày chạy: **2026-12-21**. Tài khoản chạy: **tài khoản AI** (đã đăng nhập sẵn, có giấy phép Microsoft 365 có Teams).
Đối tượng kiểm: **chuỗi chat của đơn thử do PO chỉ định** (kênh của chuỗi thuộc nhóm khác nhóm gốc của nguồn đơn).

Không có tên người, tên công ty, mã đơn, id kênh, tenant id, GUID hay token trong báo cáo này.

## 1. Kết quả theo bảng test (`specs/kiem-that-chat-tests.md`)

| Mã | Mục | Kết quả | Thời gian | Ghi chú |
|---|---|---|---|---|
| KC-00 | Điều kiện tài khoản & chuỗi gốc | **Qua** | 4,85 s | `chat-doc` trả `bo_cam_xuc` (6 loại), `toi.id` hợp lệ, 2 chuỗi; không lỗi `403` giấy phép |
| KC-01 | Gửi tin chữ | **Qua** | gửi 3,99 s / đọc 3,91 s | `tao_chuoi_moi: false`, tin hiện với `la_toi: true`, đúng nội dung chữ |
| KC-02 | Gửi tin có `@` một người | **Qua** | gửi 5,80 s / đọc 3,91 s | `chat-thanh-vien` (3,52 s) tìm được thành viên; tin trả về có `nhac_count: 1`, khớp đúng người được tag |
| KC-03 | Gửi tin có tệp nhỏ (≤ 4 MB) | **Lỗi → Đã sửa** | 1,70 s (lỗi) / vòng tải 64 KB: up 1,49 s, down 0,53 s | `chep_tep_sang_kenh` dùng `n.nhom_id` thay vì `self.nhom_cua_kenh(n, kenh_id)` → `Graph 404: [NotFound] Channel does not belong to Team.` Đã kiểm lại bằng nhóm đã giải: upload 64 KB, tải về khớp **SHA-256**, xóa thành công |
| KC-04 | Gửi tin có tệp lớn (> 4 MB, 5 MB) | **Lỗi → Đã sửa** | 2,07 s (lỗi) / vòng tải 5 MB: up 3,50 s, down 2,24 s | Cùng nguyên nhân với KC-03. Đã kiểm lại bằng nhóm đã giải qua `createUploadSession` (2 mảnh, không `Authorization`): upload 5 MB, tải về khớp **SHA-256**, xóa thành công |
| KC-05 | Thả & gỡ 6 cảm xúc (`BO_CAM_XUC`, M19) | **Lỗi → Đã sửa** | xem bảng mục 2 | Cả 6 tên chuỗi (`like`, `heart`, `laugh`, `surprised`, `sad`, `angry`) đều trả `Graph 400: [BadRequest] Unicode '<loại>' in the payload is not supported`. Khi gửi emoji Unicode (`👍`, `❤️`, `😆`, `😮`, `😢`, `😠`), cả 6 đều **thả thành công**, hiện đúng `cua_toi: true`, và **gỡ thành công** |
| KC-06 | Thả & gỡ cảm xúc trên tin gốc | **Lỗi** (cùng nguyên nhân KC-05) | thả 3,18 s / gỡ 2,88 s | Với `"like"` trả `Graph 400` cùng lỗi Unicode. Sửa trong `dat_cam_xuc` áp dụng cho cả tin gốc và tin trả lời |
| KC-07 | Gửi lặp lại tệp nhỏ (reuse) | **Lỗi** (cùng nguyên nhân KC-03) | 1,71 s (lỗi) | Chưa qua được bước `filesFolder` do lỗi `n.nhom_id` trước khi sửa |
| KC-08 | Dọn sạch và đối chiếu cuối | **Sạch một phần** | — | Tệp thử (`kc_test_tmp/` 64 KB và 5 MB): **đã xóa sạch** (`delete_ok: true`, `folder_cleanup_ok: true`). Cảm xúc thử (6 loại): **đã gỡ sạch**. **2 tin thử (`KC-01`, `KC-02`)**: chưa tự xóa được qua API vì token tài khoản AI thiếu quyền `ChannelMessage.ReadWrite` (`Graph 403`). PO cần xóa tay 2 tin này trong chuỗi đơn thử nếu muốn |

## 2. Chi tiết 6 cảm xúc M19 (KC-05)

| Tên trong `BO_CAM_XUC` | Gửi tên chuỗi | Gửi emoji Unicode | Graph trả về | Thả (ms) | Gỡ (ms) |
|---|---|---|---|---|---|
| `like` | `400` không hỗ trợ | `👍` — **Qua** | `👍` | 3.014 | 2.027 |
| `heart` | `400` không hỗ trợ | `❤️` — **Qua** | `❤️` | 2.081 | 2.092 |
| `laugh` | `400` không hỗ trợ | `😆` — **Qua** | `😆` | 2.255 | 2.260 |
| `surprised` | `400` không hỗ trợ | `😮` — **Qua** | `😮` | 1.766 | 2.356 |
| `sad` | `400` không hỗ trợ | `😢` — **Qua** | `😢` | 1.811 | 2.049 |
| `angry` | `400` không hỗ trợ | `😠` — **Qua** | `😠` | 2.332 | 2.418 |

## 3. Lỗi đã sửa trong PR này

1. **`crates/teams-graph/src/ghi.rs` — `chep_tep_sang_kenh`**: gọi `self.nhom_cua_kenh(n, kenh_id).await?` thay cho `n.nhom_id` khi gọi `/teams/{team}/channels/{channel}/filesFolder` (đồng bộ với sửa lỗi PR #56 ở `tai_chuoi_cua`, `dat_cam_xuc`, `dang_tra_loi`).
2. **`crates/teams-graph/src/ghi.rs` — `reaction_unicode` + `dat_cam_xuc`**: ánh xạ 6 tên cũ (`like`, `heart`, `laugh`, `surprised`, `sad`, `angry`) sang ký tự emoji Unicode (`👍`, `❤️`, `😆`, `😮`, `😢`, `😠`) trước khi gửi `setReaction` / `unsetReaction`. Giữ nguyên các chuỗi khác (đã là Unicode).
3. **`crates/teams-plugin/tests/i_cs.rs` (CS-10)**: cập nhật kiểm tra payload gửi lên `setReaction` từ `"like"` sang `"👍"` theo hành vi thật của Graph v1.0.

## 4. Lưu ý để theo dõi

- Khi đọc tin bằng `chat-doc`, Microsoft Graph trả `reactions[].reactionType` dạng emoji Unicode (`👍`, `❤️`, ...), không phải `"like"`, `"heart"`. Nếu UI cần khớp 1-1 với `bo_cam_xuc` khi bấm lại để gỡ cảm xúc, nên cân nhắc đổi `BO_CAM_XUC` sang emoji ở một PR sau (giữ ngoài phạm vi issue #61 để tránh đổi hợp đồng giao diện).
- Xóa tin kênh qua Graph (`softDelete`) yêu cầu quyền `ChannelMessage.ReadWrite`; tài khoản AI hiện chỉ có `ChannelMessage.Read.All` và `ChannelMessage.Send`.
