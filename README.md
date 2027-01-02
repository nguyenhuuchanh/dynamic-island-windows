# Dynamic Island for Windows

Ứng dụng **Dynamic Island** nổi trên màn hình Windows, gồm phiên bản chính viết bằng **Rust (Win32 / Direct2D / DirectWrite / DirectComposition)** và phiên bản trước viết bằng **C# (WPF / .NET 9)**.

## Giao diện thực tế

![Thanh Dynamic Island thu gọn với hiệu ứng mây trôi và viền AppleGlow](docs/images/island-compact.png)

![Tab Nhạc mở rộng hiển thị sóng âm, tiến độ phát và điều khiển âm lượng](docs/images/island-expanded-music.png)

![Tab Khay kéo thả tệp tạm thời với tính năng quét tiến trình đang khóa tệp](docs/images/island-expanded-shelf.png)

![Tab Tập trung với đồng hồ Pomodoro, theo dõi CPU/RAM và nút chế độ tiết kiệm](docs/images/island-expanded-focus.png)

*Ảnh chụp thật từ bản Rust biên dịch trực tiếp từ mã nguồn công khai trong kho này trên nền tối sạch (chế độ dữ liệu tạm không lưu lịch sử riêng tư).*

## Có gì mới ở v10.4.2

- **Tối ưu hiệu năng & an toàn (`v10.4.2`):**
  - Gộp khóa-nhẹ (lock-free) các lệnh kéo `SetVolume`/`SetAppVolume` vào tối đa 1 ô/loại để không làm rớt `SetPaused`/`Shutdown`; xóa dữ liệu cũ `app_sessions`/`top_processes` khi rời tab tương ứng.
  - Gỡ bitmap không dùng `cached_art_bmp` & hình thừa `hex_flare`, thay `d3d_device.unwrap()` bằng trả lỗi an toàn, chống kết quả quét khóa cũ đè mới, chặn `RestTrim` vẽ khi ẩn, gọi `suspend()` trước khi đổi DPI, giới hạn lát `WM_DROPFILES`, tối ưu `TopProcessSampler` (`OpenProcess` trước khi giải mã tên) & `is_primary_monitor_fullscreen` không cấp phát `String`, dùng `read_unaligned` và `saturating_sub`.
  - **Kiểm thử & build:** `cargo test --offline` đạt `64 passed; 0 failed`, `cargo build --release --offline` đạt `0 warnings, 0 errors`, quét đường dẫn cá nhân `0/0`.

- **Tính năng mới (`v10.4.0`):**
  - **Ánh sáng lan từ ảnh bìa nhạc (Ambient Glow)** + chuyển màu nhấn mượt theo bài hát.
  - **Thanh báo nhanh (Quick HUD):** Âm lượng, Độ sáng màn hình (`\\.\LCD`) và bật/tắt **CapsLock** (có mục bật/tắt trong khay hệ thống).
  - **Kéo thả tệp ra ngoài (OLE Drag-Out)** từ Ngăn tệp (File Shelf) thẳng sang Explorer / Zalo / ứng dụng khác.
  - **Chuyển tab trượt ngang mượt** + tự chọn tab thông minh (đang phát nhạc mở tab Nhạc, đang chạy Pomodoro mở tab Tập trung).
- **Gia cố bảo mật & an toàn (`v10.4.1`):**
  - Chặn đường dẫn mạng UNC (`\\...`, `//...`, `\\?\UNC\...`) tránh rò rỉ xác thực SMB và treo giao diện; cắt đuôi NTFS ADS (`:stream`), dấu `.`/khoảng trắng cuối và mở rộng danh sách chặn tệp thực thi nguy hiểm (`.url`, `.cpl`, `.chm`, `.jar`, `.py`, `.scf`, `.sct`, `.iso`, `.docm`/`.xlsm`/`.pptm`...); giới hạn `WM_DROPFILES` tối đa 32 tệp.
  - Xử lý riêng `WM_CLOSE`, khóa bảo vệ vòng lặp kéo thả/menu (`in_modal_loop`, trần hàng đợi 256), kiểm tra `ole_init_ok`, giới hạn đọc `settings.conf` `≤ 64 KB`, giới hạn ảnh WIC `≤ 4096px`, chống `NaN` lò xo và dọn `.tmp` khi ghi lỗi.
  - Bản phát hành đã biên dịch với `--remap-path-prefix` — **0 đường dẫn tài khoản cá nhân** bên trong `.exe`.
- **Kiểm thử & build:** `cargo test --offline` đạt `63 passed; 0 failed`, `cargo build --release --offline` đạt `0 warnings, 0 errors`.

## Tải nhanh (Release)

1. Tải **`dynamic-island-windows-v10.4.2-win-x64.zip`** tại mục **Releases** và giải nén.
2. Chạy trực tiếp **`dynamic-island-rs.exe`** *(chạy độc lập, không cần cài thêm Rust hay .NET)*.
   - Phím tắt: `Ctrl+Shift+Space` (mở rộng/thu gọn), `Ctrl+Shift+D` (bật/tắt chế độ nghỉ 0% CPU).
   - *Lưu ý:* tệp `.exe` chưa ký chứng chỉ số thương mại nên Windows SmartScreen có thể hiện cảnh báo xanh — bấm **More info → Run anyway** hoặc tự biên dịch từ mã nguồn bên dưới.

## Cấu trúc kho

- `rust/` — Phiên bản chính (nhẹ, tối ưu hiệu năng, hiệu ứng mượt, Direct2D/DirectComposition).
- `csharp/` — Phiên bản C# WPF cũ (kèm bộ unit test `DynamicIsland.Tests`).

## Tính năng chính

- Điều khiển nhạc hệ thống (Windows Media / SMTC), hiển thị sóng âm, tiến độ thời gian thực và thông tin bài hát.
- Kệ lưu tệp kéo thả tạm thời (File Shelf), quét tiến trình đang khóa tệp, cảnh báo trước tệp thực thi nguy hiểm.
- Lịch sử clipboard cục bộ (tự lọc bỏ mã OTP, chuỗi nghi ngờ là khóa bí mật/token, hỗ trợ ghim mục và tạm dừng).
- Hẹn giờ Pomodoro, theo dõi pin/hệ thống, mixer âm lượng từng ứng dụng, tự ẩn khi mở toàn màn hình.
- 9 giao diện kính/nền động và 9 kiểu viền (có chế độ nghỉ tiết kiệm pin).

## Cách biên dịch từ mã nguồn

### Bản Rust (khuyên dùng)

Yêu cầu: Windows 10/11 và bộ công cụ Rust (`cargo`).

```powershell
cd rust
cargo test
cargo build --release
.\target\release\dynamic-island-rs.exe
```

Hoặc đặt tệp thực thi tại `rust/publish/dynamic-island-rs.exe` rồi chạy `Launch-DynamicIsland-Rust.bat`.

### Bản C# WPF (bản cũ)

Yêu cầu: Windows 10/11 và .NET 9 SDK.

```powershell
cd csharp
dotnet build DynamicIsland.sln
dotnet run --project tests\DynamicIsland.Tests\DynamicIsland.Tests.csproj
```

Hoặc xuất bản vào `csharp/publish/DynamicIsland.exe` rồi chạy `Launch-DynamicIsland.bat`.

## Ghi chú riêng tư

- Toàn bộ cài đặt và kệ tệp lưu cục bộ trong `%LOCALAPPDATA%\DynamicIslandRust` của người dùng.
- Không thu thập dữ liệu hay gửi thông tin ra máy chủ bên ngoài.

## Giấy phép

Phát hành theo giấy phép [MIT](./LICENSE).
