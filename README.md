# apikey

App desktop (Tauri 2 + React) quản lý nhiều nhà cung cấp API cho **Claude Code**.

Mỗi provider gồm: tên, API key, base URL, model mặc định và 4 slot `Sonnet / Opus / Haiku / Fable`.
Bấm **Áp dụng vào Claude Code** là ghi thẳng vào `~/.claude/settings.json` (toàn cục).

## Tính năng

- Nhiều provider, chuyển qua lại bằng danh sách bên trái hoặc **menu chuột phải ở tray icon**
- Nút **Lấy model**: gọi `/v1/models` của provider, sau khi lấy xong các ô model tự chuyển thành dropdown
- API key được mã hoá bằng **DPAPI** (chỉ tài khoản Windows hiện tại giải mã được)
- Trước mỗi lần ghi `settings.json` đều tạo backup `settings.json.backup.<timestamp>`
- Chỉ sửa các khoá `ANTHROPIC_*` trong `env`, giữ nguyên `permissions`, `plugins`, `theme`…
- Đóng cửa sổ (X) = thu xuống tray. Thoát hẳn bằng menu tray → **Thoát**
- Chuột trái vào tray icon = mở cửa sổ

## Chạy khi phát triển

```bash
npm install
npm run app        # = tauri dev
```

## Build bản cài

```bash
npm run release    # = tauri build
```

File cài nằm ở `src-tauri/target/release/bundle/nsis/`.

## Ghi chú

- Sau khi bấm Áp dụng, **mở phiên Claude Code mới** thì biến môi trường mới có hiệu lực.
- Provider thiếu model Haiku thì slot Haiku fallback về Sonnet; thiếu Fable thì fallback
  về Opus, tránh lỗi khi Claude Code gọi các model này cho tác vụ nền.
- Khoá `ANTHROPIC_API_KEY` (nếu có) sẽ bị xoá khi áp dụng, vì để cả key gốc lẫn
  `ANTHROPIC_AUTH_TOKEN` dễ khiến Claude Code dùng nhầm key cũ.
- Danh sách provider lưu ở `%APPDATA%\com.apikey.app\providers.json`.
