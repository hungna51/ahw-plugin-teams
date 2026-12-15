# Quyết định thiết kế

## Grill 2026-12-15

1. **Phạm vi.** Đơn trên Microsoft Lists, tin nhắn Teams, tệp đính kèm. Không có Phòng AI.
2. **Hình thức.** Plugin là tiến trình riêng theo khung plugin hiện có (`plugin.toml`, JSON qua stdin/stdout). Không dựng thẳng vào `ahw-app`.
3. **Giao diện.** Đầy đủ như OhtaTeams, dựng bằng tab của plugin. Khung tab của AHW được mở rộng thêm kiểu hiển thị mới khi plugin cần (chuỗi tin nhắn, ô soạn tin).
4. **Mã nguồn.** Exe Rust mới, dùng lại crate `ohta-teams-core`. Crate được sửa để hỗ trợ nhiều tài khoản.
5. **Nơi đặt mã.** Repo mới riêng cho plugin. Repo ahworkflow chỉ nhận phần mở rộng khung chung.
6. **Tài khoản.** Nhiều tài khoản, một tenant, đăng nhập cùng lúc, mỗi tài khoản một nhãn.
7. **Đăng nhập.** OAuth PKCE qua trình duyệt hệ thống. Dùng lại app Entra của OhtaTeams (cùng `clientId`, cùng scope), thêm redirect `http://localhost`. Token lưu trong Windows Credential Manager, riêng cho từng nhãn.
8. **Workflow.** Plugin cung cấp hành động (khối và công cụ). Sự kiện Teams kích hoạt workflow để bản sau.
9. **Chọn tài khoản trong khối.** Khối ghi nhãn; để trống thì dùng tài khoản cho workflow.
10. **Chọn tài khoản khi AI gọi.** Công cụ nhận nhãn tùy chọn; để trống thì dùng tài khoản AI. AI được truyền nhãn khác khi người dùng yêu cầu. Không có hộp hỏi riêng cho việc chọn tài khoản.
11. **Gửi ra ngoài.** Công cụ ghi (gửi tin, sửa đơn, đính tệp) khai mức `irreversible`. Trợ lý hỏi trước khi gửi và hộp hỏi ghi rõ nhãn tài khoản. Khối `ai` chỉ tự gửi khi bật `allow_irreversible`.
12. **Duyệt trong workflow.** Dùng khối `approval` sẵn có, đặt theo từng bước. Không thêm cơ chế duyệt mới.
13. **Token hết hạn.** Khối tạm dừng kèm lý do; đăng nhập lại thì khối chạy tiếp.
14. **Giao hàng.** Một đợt duy nhất.
