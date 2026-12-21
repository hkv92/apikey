# KẾ HOẠCH: CÔNG CỤ ĐỔI TÀI KHOẢN CLAUDE DESKTOP

> File kế hoạch chuyển tiếp giữa các phiên làm việc. Tên app sẽ quyết định sau, tạm gọi "app".
> Ngày lập: 2026-12-17

## 1. BỐI CẢNH ĐÃ XÁC MINH (quan trọng — đã kiểm tra trên máy thật)

- Claude Desktop đang dùng là bản **Microsoft Store**, gói
  `C:\Program Files\WindowsApps\Claude_19.28495.1.0_x64__pzs8sxrjxfjjc\app\Claude.exe`, version `19.28495.1`.
- **App KHÔNG có tính năng switch account cho người dùng.** Đã mổ xẻ `app.asar`:
  - Có sẵn nền móng nhiều tài khoản trong code: `multiAccount`, `activeAccountChanged`,
    `getHeldSignInIds`, `heldSignInIds`, `switchAccount` (dataset trong web đăng nhập)…
  - Nhưng bị chặn sau cờ tính năng máy chủ: `multiAccount:!Y().authentication.disableMultiAccount && X("96101707")?NU:{status:"unavailable"}` — không bật được từ phía client.
- **App chạy single-instance** (`requestSingleInstanceLock`), không mở được 2 cửa sổ 2 tài khoản.
- Đổi tài khoản duy nhất cách chính thức: Settings → Sign out → đăng nhập lại (mất cookie cũ nếu không snapshot).

### Vị trí dữ liệu trên máy (Windows)

- Thư mục dữ liệu chính (README trong đó ghi rõ không được xóa/di chuyển):
  `%LOCALAPPDATA%\Claude-Data\claude_pzs8sxrjxfjjc\`
  - **Cookie / phiên đăng nhập:** thư mục `Network\` (Cookies SQLite + Network Persistent State + TransportSecurity + Trust Tokens)
  - `config.json` — trạng thái app, có `lastKnownAccountUuid`
  - `claude_desktop_config.json` — cấu hình app (có `keptLaunchLatchedOrganization`, prefs)
  - `plan-usage-history.json` — lịch sử dùng hạn
  - `Local Storage\leveldb\`, `Session Storage\`, `IndexedDB\` — dữ liệu web bên trong app
  - `Preferences`, `Local State` (Chromium)
- Cũng tồn tại nhưng rỗng/không dùng cho việc này: `%LOCALAPPDATA%\Claude` (logs chính), `%LOCALAPPDATA%\Claude-3p` (rỗng).
- Cờ cho phép đổi thư mục dữ liệu: `claude-make-data-folder.exe` nằm trong package (chưa cần dùng, ghi nhận lại).

### Kết luận kỹ thuật nền tảng

Phiên đăng nhập nằm gọn trong thư mục `Network\` (+ vài file lân cận) →
**snapshot/restore thư mục này khi app đã đóng là cơ chế đổi tài khoản khả thi.**
Chưa kiểm chứng 100% việc restore (cần thử thật), nhưng cấu trúc cho thấy khả năng cao chạy được.

## 2. MỤC TIÊU APP

Đổi nhanh giữa nhiều tài khoản Claude Desktop trên 1 máy, kèm theo dõi dùng hạn để xoay vòng tài khoản hợp lý. KHÔNG tự động hóa thao tác trên web claude.ai, KHÔNG đụng dữ liệu chat.

## 3. TÍNH NĂNG (theo thứ tự ưu tiên)

### M1 — Đổi tài khoản nhanh (tính năng gốc, MVP)
1. Snapshot: chụp trạng thái đăng nhập hiện tại thành "hồ sơ" có tên do user đặt.
2. Restore: đóng app Desktop an toàn → phục hồi hồ sơ khác → mở lại app → vào thẳng tài khoản đó.
3. Nút 1 lần cho cả chuỗi: đóng → swap → mở.

### M2 — Quản lý hồ sơ
- Danh sách hồ sơ đã lưu, kèm tên/email hiển thị (đọc từ dữ liệu), tên tự đặt.
- Chỉ ra hồ sơ đang active.
- Cảnh báo cookie có nguy cơ hết hạn (hồ sơ cũ lâu không dùng).

### M3 — Bảng dùng hạn mỗi tài khoản
- Đọc `plan-usage-history.json` + dữ liệu dùng hạn trong hồ sơ → hiện còn lượt/giờ reset.
- Gợi ý "A sắp hết, chuyển sang B".

### M4 — Lịch sử chuyển đổi
- Ghi lần đổi gần nhất mỗi hồ sơ.

### CẤM làm (nguyên tắc an toàn)
- Không sửa/đụng phiên chat, không đụng `~/.claude/projects`.
- Trước mỗi lần ghi: backup bản hiện tại; dữ liệu hỏng thì dừng, không ghi đè.
- Không tự động hóa web, không tự đăng nhập.

## 4. KIẾN TRÚC

- **Stack: Tauri 2 (Rust + React/Vite/Tailwind)** — cùng stack với app apikey của user.
- Rust backend:
  - Copy/restore thư mục `Network` + `config.json` + các file lân cận (snapshot per-profile).
  - Đóng/mở process Claude.exe an toàn (kiểm tra app tắt hẳn trước khi snapshot/restore; không kill cứng khi đang chạy việc).
  - File lock / kiểm tra lockfile của Claude trước khi thao tác (`lockfile` trong thư mục dữ liệu).
- Frontend React: thẻ hồ sơ + nút to "Chuyển tới…".
- Config lưu `%APPDATA%\com.<tên-app>.app\` (giống pattern apikey: `com.apikey.app`).

### Danh sách file cần snapshot/restore (bắt đầu tối thiểu, mở rộng nếu restore không đủ)
- `Network\` (toàn bộ thư mục)
- `config.json`
- `Preferences`
- `Local State`
- Có thể cần thêm: `Local Storage\leveldb\`, `Session Storage\`, `Cookies` trong `Network`, `Trust Tokens`, `TransportSecurity`, `fcache`, `ant-did`
- ❗ KHÔNG snapshot các thư mục cache (`Cache`, `Code Cache`, `GPUCache`, `ShaderCache`…) — to, vô dụng, gây lỗi nếu copy sai trạng thái.

## 5. QUY TRÌNH ĐỔI (thiết kế chuẩn)

1. Kiểm tra Claude.exe có chạy không (process + `lockfile`).
2. Nếu chạy: yêu cầu đóng nhẹ nhàng (graceful), chờ thoát hẳn, chỉ kill cứng nếu user chọn và app rảnh.
3. Snapshot trạng thái hiện tại → hồ sơ "đang dùng" (nếu chưa có hoặc có thay đổi).
4. Restore hồ sơ đích (xóa file đích cũ → copy từ hồ sơ; backup trước khi xóa).
5. Mở lại Claude Desktop (qua shell:AppsFolder hoặc exe trong WindowsApps).
6. Ghi lịch sử chuyển đổi.

## 6. RỦI RO & VIỆC CẦN THỬ NGHIỆM SỚM (spike)

- [ ] Spike 1 (quan trọng nhất): snapshot `Network\` + config khi đăng xuất, restore → app có nhận tài khoản cũ mà không cần đăng nhập lại không?
- [ ] Cookie có bị mã hóa gắn với máy user Windows (DPAPI) không? → cùng máy cùng user thì OK; xác nhận bằng thử restore trên cùng máy.
- [ ] app Desktop có tự phát hiện "accountUuid đổi bất thường" và buộc đăng nhập lại không (nhìn log `[oauth] restored the stored session`)? → thử thật là biết.
- [ ] Store app có chặn ghi vào Claude-Data từ tiến trình ngoài không? (Claude-Data ở %LOCALAPPDATA% nên quyền user là đủ, khả năng cao không chặn).
- [ ] Claude app cập nhật version có phá định dạng dữ liệu không → tool nên đọc version hiện tại và ghi lại vào hồ sơ.

## 7. VIỆC CHƯA QUYẾT

- [ ] Tên app (user bỏ qua ở lần lập kế hoạch này).
- [ ] Tạo project mới riêng hay thêm module vào app apikey có sẵn → đề xuất: project Tauri 2 riêng, scaffold theo cấu trúc apikey.
- [ ] Vị trí lưu snapshot hồ sơ: `%APPDATA%\com.<app>.app\profiles\` hay cạnh Claude-Data (đề xuất: trong %APPDATA% của app).

## 8. BƯỚC TIẾP THEO KHI MỞ PHIÊN MỚI

1. Chạy **Spike 1** trước (thử tay bằng PowerShell: đóng Claude, copy `Network\` + `config.json`, đăng nhập tài khoản B, rồi restore bản A, mở app) — kết quả spike quyết định toàn bộ thiết kế.
2. Nếu spike pass → scaffold project Tauri 2, làm M1 trước.
3. Đọc lại file này + `%LOCALAPPDATA%\Claude-Data\claude_pzs8sxrjxfjjc\` để nắm lại trạng thái máy.
