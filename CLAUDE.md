# apikey

App desktop Windows (Tauri 2 + React + TypeScript) đổi nhà cung cấp API cho Claude Code bằng cách ghi biến `ANTHROPIC_*` vào `~/.claude/settings.json`.

Đây là file hướng dẫn làm việc, không phải tài liệu mô tả app. Không liệt kê tính năng, không ghi lại từng lần sửa, không cập nhật theo mỗi thay đổi — cần chi tiết thì đọc code.

---

## Bảo mật

- API key trong `%APPDATA%\com.apikey.app\providers.json` luôn mã hoá (DPAPI), không bao giờ ghi plaintext.
- Chỉ ghi `~/.claude/settings.json` khi người dùng chủ động áp dụng. Trước mỗi lần ghi tạo backup; JSON hỏng thì dừng, không ghi đè.
- Không gọi API của provider bằng key thật của người dùng để "thử".

## Build

- **Không tự build, chạy hay kill app khi chưa được nhắc** (kể cả `cargo check`, `npm run build`). Sửa xong thì báo đã sửa gì và nói rõ chưa build nên chưa kiểm tra được lỗi biên dịch hay hành vi thực tế.
- Chỉ tự build khi thật cần thiết (ví dụ vừa sửa chính script build) và nói lý do trước.
- `cd APP && npm run app` (dev, cổng 1439) · `npm run release` (bộ cài) · `cd APP/src-tauri && cargo test`.
- Sửa frontend thì Vite tự nạp lại; sửa Rust hoặc `tauri.conf.json` phải build lại.
- Trước khi build phải tắt `apikey.exe` đang chạy. Cổng 1439 bị chiếm thì tắt đúng tiến trình giữ cổng, không kill node/cargo chung.

## Code

- Hoàn chỉnh, không stub. KISS, DRY (lặp 2 lần thì tách hàm), mỗi hàm một việc, early return. Thư viện mới chỉ khi thật cần.
- Lỗi xử lý đúng chỗ: Rust trả `Result` với thông báo tiếng Việt cho người dùng; TS không dùng `any` bừa; không `unwrap()` ở chỗ có thể lỗi thật.
- Không cắt chuỗi UTF-8 bằng chỉ số byte.
- Sửa như phẫu thuật: chỉ chạm phần được yêu cầu, không refactor hay dọn code ngoài phạm vi.
- Không tự tạo file `.md`.
- Giao diện neumorphism, dùng lại class trong `index.css`, không thêm thư viện UI.

## Git

- Chỉ dùng git khi được yêu cầu; không tự commit sau khi build.
- ❌ Không tự chạy `checkout`, `restore`, `reset`, `stash`, `revert`, `rebase`, `amend`, tạo/chuyển/xoá nhánh, force push — mô tả tác động rồi chờ đồng ý.
- "commit" = commit hết thay đổi rồi push. Subject tiếng Việt không dấu, type tiếng Anh, dưới 72 ký tự, body liệt kê file đã đổi.
- Không commit file chứa key thật.

## Giao tiếp

- 100% tiếng Việt có dấu, dễ hiểu với người không đọc code. Kết quả trước, giải thích sau, ngắn gọn, không lặp.
- Mô tả lỗi theo những gì người dùng thấy trên màn hình, không đọc tên biến.
- Không nói "hoàn thành" hay "test pass" khi còn bước bị bỏ qua. Lỗi sau 2 lần thử thì dừng, nêu nguyên nhân gốc.
