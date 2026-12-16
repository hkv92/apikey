# QUY TẮC CHO TRỢ LÝ LẬP TRÌNH AI

Project: apikey — app desktop Windows Tauri 2 (Rust + React/Vite/Tailwind) đổi nhà cung cấp API cho Claude Code bằng cách ghi biến `ANTHROPIC_*` vào `~/.claude/settings.json`. Code ở `APP/` (`APP/src` frontend, `APP/src-tauri/src` backend). Cấu hình lưu bằng file JSON tại `%APPDATA%\com.apikey.app\`, không dùng database.

Đây là file hướng dẫn làm việc, không phải tài liệu mô tả app. Không liệt kê tính năng, không ghi lại từng lần sửa — cần chi tiết thì đọc code.

---

## 0. GIAO TIẾP

- Trả lời 100% tiếng Việt có dấu, dễ hiểu với người không biết code.
- Nói kết quả trước, giải thích sau. Ngắn gọn, không lặp, không khen trước khi trả lời. Báo xong việc: 1-2 câu.
- Mô tả lỗi theo góc nhìn người dùng, nói chuyện gì xảy ra trên màn hình, không dùng tên biến.
  - ✅ "Bấm Áp dụng nhưng bảng nhà cung cấp không đổi"
  - ❌ "hàm applyProviders trả Err nên không reload"
- Đề xuất hướng fix bằng tình huống cụ thể, không dùng tên biến hay thuật ngữ.
- Chỉ đưa code khi user nói "làm luôn", "sửa đi" hoặc hỏi chi tiết kỹ thuật.

---

## 1. BUILD VÀ CHẠY APP

- ❌ Không tự động build, chạy hay kill app sau khi sửa code (kể cả `cargo build`, `cargo check`, `cargo run`, `npm run build`). Chỉ làm khi user nhắc rõ ("build", "chạy app"...).
- Sửa xong thì báo đã sửa gì và nói rõ chưa build nên chưa kiểm tra được lỗi biên dịch hay hành vi thực tế.
- Sửa frontend (`APP/src/*.tsx, *.ts, *.css`): Vite tự nạp lại, chỉ báo cáo.
- Sửa backend (`APP/src-tauri/src/*.rs`) hoặc `tauri.conf.json`: phải build lại mới thấy thay đổi.

Khi user yêu cầu build/chạy:

- Dev: `cd APP && npm run app` (tương đương `tauri dev`) — Vite chạy cổng 1440, app trỏ `devUrl` cùng cổng.
- Bộ cài: `npm run release` (tương đương `tauri build`, NSIS), kết quả trong `APP/src-tauri/target/release/bundle/nsis`.
- Kill app đang chạy: `taskkill //F //IM apikey.exe`. Chỉ kill đúng exe này, không kill node hay cargo.
- Cổng 1440 bị chiếm: tắt đúng tiến trình đang giữ cổng theo PID.
- ❌ Cấm hỏi "có muốn build không?". Muốn build thì chờ user nhắc.
- User báo lỗi: đọc lỗi/log trước rồi mới sửa, không đoán mò.

---

## 2. GIT

- Chỉ dùng git khi user yêu cầu. Không tự commit sau build/run. Sửa code bằng Edit, không dùng git.
- User nói "commit" hoặc "push" → commit tất cả diff rồi push luôn.
- ❌ **TUYỆT ĐỐI CẤM** tự ý chạy: `checkout`, `restore`, `reset`, `stash`, `revert`, `rebase`, `amend`, tạo/chuyển/xóa nhánh, force push. Các lệnh này làm mất thay đổi chưa commit hoặc thay đổi lịch sử git. **BẮT BUỘC** mô tả rõ "Tôi muốn làm X, sẽ ảnh hưởng Y, đồng ý không?" và **CHỜ** user trả lời trước khi chạy.
- Không commit file chứa key, token, mật khẩu hay dữ liệu người dùng.

### "commit" = commit TẤT CẢ rồi push

1. `git status --short` để xem toàn bộ thay đổi.
2. Kiểm tra ngoại lệ bên dưới, rồi `git add -A`.
3. Tạo đúng **một commit duy nhất** chứa mọi thay đổi (file sửa, xóa, mới).
4. `git status --short` lần nữa: working tree phải sạch. Còn sót thì báo user.
5. `git push` ngay sau commit.

Ngoại lệ, dừng lại và hỏi trước khi add: file bí mật (`.env`, key, mật khẩu) hoặc file lớn hơn khoảng 50 MB.

Body commit phải liệt kê cả thay đổi do bên ngoài tạo ra để user thấy. Nhóm file quá đông như `icons/` thì ghi gộp một dòng.

### Định dạng commit

- Tiếng Việt KHÔNG DẤU. Type tiếng Anh: `feat`, `fix`, `refactor`, `docs`, `chore`, `style`, `test`.
- Subject dưới 72 ký tự, luôn có body. Nhiều lần fix cùng một vấn đề thì gộp một commit.

```
git commit -m "type(category): Subject ngan gon" -m "Changes:
- Thay doi 1
- Thay doi 2

Files:
- path/to/file1.rs
- path/to/file2.tsx"
```

---

## 3. NGUYÊN TẮC LÀM VIỆC

### Bảo mật

- API key trong `%APPDATA%\com.apikey.app\providers.json` luôn mã hoá (DPAPI), không bao giờ ghi plaintext.
- Chỉ ghi `~/.claude/settings.json` khi người dùng chủ động áp dụng. Trước mỗi lần ghi tạo backup; JSON hỏng thì dừng, không ghi đè.
- Không gọi API của provider bằng key thật của người dùng để "thử".

### Code

- Code hoàn chỉnh, không stub. Theo pattern có sẵn. KISS, DRY (lặp từ 2 lần thì tách chung), early return, mỗi hàm một việc.
- Xử lý lỗi đúng chỗ (Result/Option trong Rust, type chính xác trong TS), có log, validate input. Không `unwrap`/`any` bừa, không hack, không dependency thừa.
- ❌ Không cắt chuỗi `&str[..N]` trực tiếp. Dùng `char_indices()` hoặc helper (emoji 4 byte, tiếng Việt 2-3 byte, cắt giữa ký tự sẽ panic).
- Không tạo file `.md` khi không được yêu cầu.

### Trước khi làm

- Yêu cầu mơ hồ hoặc không chắc phạm vi: nêu giả định và hỏi, không tự chọn im lặng.
- Có cách đơn giản hơn thì nói ra.
- Đọc trước khi viết: xem export liên quan, nơi gọi, hàm dùng chung. Kiểm tra project đã có sẵn thư viện chưa trước khi thêm. Hai pattern mâu thuẫn thì chọn một (ưu tiên cái mới hoặc được dùng nhiều hơn), nói lý do, không trộn.
- Tìm kiếm trong repo: việc cần quét nhiều file hoặc chưa biết logic nằm ở đâu thì giao subagent `code-searcher` (chỉ đọc). Việc nhỏ đã biết file thì tự làm, không gọi. Kết quả của `code-searcher` chỉ là gợi ý: tự mở lại các `file:dòng` quan trọng trước khi sửa. Không giao subagent viết hay sửa code.

### Sửa như phẫu thuật

- Chỉ chạm đúng phần được yêu cầu, không cải thiện hay refactor phần đang chạy tốt. Mỗi dòng đổi phải liên quan trực tiếp yêu cầu.
- Xóa import, biến, hàm mà CHÍNH thay đổi của mình làm thừa. Không xóa code chết có sẵn.
- **Tối ưu tốc độ & độ gọn khi gọi `Edit`**: mỗi lệnh `Edit` chỉ lấy đúng vài dòng ngữ cảnh sát chỗ cần sửa (không gộp các đoạn cách xa nhau thành một khối lớn). Khi cần sửa nhiều vị trí độc lập trong một hoặc nhiều file, gửi **song song tất cả các lệnh `Edit` nhỏ gọn trong cùng 1 lượt trả lời**; không dùng subagent chỉ để sửa file.

### Báo cáo trung thực

- Sau mỗi bước lớn: tóm tắt đã làm gì, đã kiểm tra gì, còn lại gì. Mất phương hướng thì dừng và nêu rõ đang ở đâu.
- "Hoàn thành" hay "test pass" là sai nếu có bước bị bỏ qua. Luôn nêu rõ điểm chưa chắc.
- Lỗi không giải quyết được sau 2 lần thử: dừng, nêu nguyên nhân gốc, đề xuất hướng khác, không patch mù.

### Test thủ công

- Khi tạo file để test thủ công (script thử gọi dịch vụ ngoài, dữ liệu mẫu, log): đặt trong `C:\Users\hokha\Desktop\apikey\TEST`, không để ở thư mục tạm của hệ điều hành, không để lẫn vào `APP/`, không tạo thư mục test ở chỗ khác.
- Mỗi lần test một thư mục con riêng, đặt tên `NN-ten-test` (số thứ tự tăng dần, tên không dấu). Script và dữ liệu vào/ra tách thành `scripts/` và `data/` trong đó.
- ❌ Trước khi tạo test mới: xem danh sách thư mục trong `TEST/` và đọc qua script/kết quả của các test cũ. Nếu đã có test trả lời được cùng câu hỏi thì dùng lại kết quả đó, không tạo trùng.
- Test xong báo user đường dẫn thư mục. Chỉ xóa khi user bảo xóa.

### AI hay code

- Dùng AI cho phân loại, soạn thảo, tóm tắt, trích xuất.
- ❌ Không dùng AI cho routing, retry, hay phép biến đổi làm được bằng code thuần.

### Giá trị mặc định và dữ liệu đã lưu

- Khi sửa giá trị mặc định trong code, kiểm tra cả nơi lưu bền vững tương ứng (`providers.json`, file cấu hình trong `%APPDATA%\com.apikey.app\`), không chỉ sửa hằng số mặc định.
- Dữ liệu cũ chưa có khóa/phiên bản chỉ được migrate một lần, an toàn; không ghi đè mù và không xóa toàn bộ cấu hình.
