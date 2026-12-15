# Tasks: Plugin Teams cho AHW

Bước 5 (Tasks) và bước 6 (Analyze). AI tự làm, không cần duyệt. Spec: [plugin-teams.md](plugin-teams.md). Plan: [plugin-teams-plan.md](plugin-teams-plan.md).

Mỗi việc là một nhánh và một PR. Cột "Xong khi" trỏ tới test trong [plugin-teams-tests.md](plugin-teams-tests.md).

## Việc ở repo ahworkflow

Mỗi việc đi theo quy trình 9 bước của repo đó (spec, test riêng), PR vào `staging`, tiêu đề tiếng Việt.

| # | Việc | Yêu cầu | Cần trước | Xong khi |
|---|---|---|---|---|
| A1 | Lệnh tab nhận cài đặt plugin, che bí mật | KH2 | | A-KH2-* |
| A2 | Cài đè plugin, giữ cài đặt | KH7 | | A-KH7-* |
| A3 | Tiến trình nghe của plugin; khối nguồn tạo job từ dòng `job`, có `ack` | KH4 | | A-KH4-* |
| A4 | Job đỗ chờ `resume`; khối thường xin đỗ bằng mã thoát; `cancel` | KH8 | A3 | A-KH8-* |
| A5 | `max_in_flight` của khối nguồn, trần theo plugin, dòng `done` | KH5 | A3, A4 | A-KH5-* |
| A6 | Khối `run_workflow` | KH6 | A3 | A-KH6-* |
| A7 | Ô nhập trên nút tab, gửi giá trị qua stdin; `timeout_s` của nút | KH1a, KH9 | A1 | A-KH1-01..04, A-KH9-* |
| A8 | Bấm dòng của bảng | KH1b | A7 | A-KH1-05..06 |
| A9 | Kiểu `thread` | KH1c | | A-KH1-07..09 |
| A10 | Kiểu `sections` | KH1d | A9 | A-KH1-10..11 |

## Việc ở repo này

| # | Việc | Yêu cầu | Cần trước | Xong khi |
|---|---|---|---|---|
| P1 | Khung workspace: hai crate, CI (fmt, clippy, test, quét riêng tư), `plugin.toml` rỗng | | | CI xanh; I-RT-01 |
| P2 | Chép và soát mã phân tích JSON (`parse_graph`, `chat`, `edit_order`, `models`, delta), test đơn vị với tên giả | | P1 | U-* |
| P3 | `TokenStore` (keyring + giả), `accounts.json`, đổi refresh token; thử giới hạn 2560 byte | TK4 đến TK6, TK8, TK10 | P1 | I-TK-04..06, I-TK-08, I-TK-10 |
| P4 | Đăng nhập PKCE (`login`) | TK2, TK3 | P3 | I-TK-02, I-TK-03, M-01 |
| P5 | `GraphClient` theo tài khoản: bỏ hàm tĩnh, nhận `TokenStore`, `tenantId`, `clientId`, thư mục đệm | TK11, TK12 | P2, P3 | I-TK-11, I-TK-12 |
| P6 | Nguồn và vai cột: `sources.json`, phân giải vai → cột | WF7 | P5 | I-WF-07 |
| P7 | Hành động đọc: liệt kê đơn, đọc đơn, liệt kê tệp, tải tệp, đọc chuỗi (khối + công cụ) | bảng hành động, WF1, WF2, WF4 | P6 | I-HD-01..05, I-WF-01, I-WF-02, I-WF-04 |
| P8 | Hành động ghi: sửa đơn, đính tệp, gửi tin (khối + công cụ) | bảng hành động, WF5, WF6, WF8 | P7 | I-HD-06..10, I-WF-05, I-WF-06, I-WF-08 |
| P9 | Thành viên kênh; ghi người bằng id site (`ensureuser`) | GD6 (dữ liệu) | P5 | I-GD-06a |
| P10 | `listen`: khung giao thức, dòng `blocks`, đọc cấu hình khối | | A3, P5 | I-DV-00 |
| P11 | `listen`: đơn mới bằng delta, bộ lọc, trạng thái trên đĩa | DV1 đến DV7, DV11, DV12 | P10, P6 | I-DV-01..07, I-DV-11, I-DV-12 |
| P12 | `listen`: chờ phản hồi | CP1 đến CP7 | P10, A4, P7 | I-CP-01..07 |
| P13 | `listen`: chạy tiếp sau đăng nhập lại; khối xin đỗ khi cần đăng nhập | WF3 | P10, A4 | I-WF-03 |
| P14 | Tab Tài khoản | TK1, TK7, TK9 | P4, A7 | I-TK-01, I-TK-07, I-TK-09 |
| P15 | Tab Thiết lập | GD8 | P6, A7 | I-GD-08 |
| P16 | Tab Đơn | GD1, GD5 | P7, A8 | I-GD-01, I-GD-05 |
| P17 | Chi tiết đơn: cột, sửa, chuỗi, soạn tin, tệp | GD2, GD3, GD4, GD6 | P8, P9, A10 | I-GD-02..04, I-GD-06b |
| P18 | Tab Kho hoàn thành | GD7 | A7 | I-GD-07 |
| P19 | Workflow mẫu: phân loại → làm đơn → gửi check → chờ phản hồi → gọi lại chính nó | DV8 đến DV10, CP8 | A5, A6, P11, P12 | M-05, M-06 |
| P20 | Converge: chạy thử tay trên tenant thật, 2 theme, 375px | GD9, mọi M-* | tất cả | M-* |

## Thứ tự

```
A3 → A4 → A5        A1 → A7 → A8        A9 → A10       A2, A6
P1 → P2 ┐
P1 → P3 → P4
        └→ P5 → P6 → P7 → P8
                  └→ P9
A3 + P5 → P10 → P11, P12, P13
tab: P14..P18 sau các việc A tương ứng
P19 → P20
```

A3, A4, A5 làm trước tiên: đây là phần mới và phức tạp nhất, test được bằng plugin giả mà không cần mã Graph. P1 đến P9 làm song song với chúng.

## Bước 6: Analyze

Soát spec, plan, tasks, tests với nhau ngày 2026-12-15.

**Mọi yêu cầu đều có việc và có test.** Bảng đối chiếu nằm ở cuối [plugin-teams-tests.md](plugin-teams-tests.md).

**Lệch đã tìm thấy và đã sửa:**

| # | Lệch | Sửa |
|---|---|---|
| 1 | Plan mục 1 đến 14 dùng số yêu cầu cũ, mục 15 nói ngược mục 8 (một tiến trình nghe mỗi khối hay mỗi plugin) | Gộp plan thành một bản; chốt: một tiến trình cho mỗi plugin mỗi workflow |
| 2 | Plan ghi "sáu loại dòng" nhưng thiếu dòng báo cấu hình khối | Thêm dòng `blocks`; bảng giao thức có bảy dòng |
| 3 | Plan ghi tab Tài khoản dùng kiểu tab sẵn có, nhưng TK2 cần ô nhập nhãn, và đăng nhập qua trình duyệt lâu hơn 30 giây của lệnh tab | Tab Tài khoản chờ A7; lệnh nút khởi chạy `login` tách rời rồi trả về ngay |
| 4 | DV3 (một job chưa kết thúc mỗi đơn) mâu thuẫn với DV10/CP8 (workflow gọi lại chính nó với cùng đơn) | Spec nói rõ: DV3 chỉ áp cho job tự nhận; job được gọi luôn tạo. `run_workflow` không chờ, job gọi kết thúc ngay |
| 5 | GD6 chọn người từ thành viên kênh, nhưng ghi cột người cần id người dùng của site SharePoint | Plan mục 5: gọi `ensureuser` trước khi ghi |
| 6 | Mã cũ không có lấy thành viên kênh và không đọc `replies` theo mốc | Plan mục 3 ghi "viết mới"; việc P9, P12 |
| 7 | Không có cách trỏ dữ liệu plugin sang thư mục tạm để test | Thêm biến môi trường `AHW_TEAMS_DATA` |
| 8 | Checklist ghi "KH: 8 mục", spec liệt kê KH1, 2, 4, 5, 6, 7, 8, 9 | Đúng là 8; không sửa |

**Lệch còn lại, chấp nhận:**

- Các mục KH chỉ có test mức yêu cầu ở đây (A-KH-*). Spec và test chi tiết của từng mục viết ở ahworkflow khi làm việc đó.
- Spec "giữ ấm hội thoại AI" (quyết định 43) chưa viết. Không việc nào ở đây phụ thuộc nó.

**Rủi ro thứ tự:** P10 trở đi phụ thuộc A3, A4 đã merge vào `staging` của ahworkflow. Nếu các PR đó chậm, P1 đến P9 và các test I-* của chúng vẫn làm được.
