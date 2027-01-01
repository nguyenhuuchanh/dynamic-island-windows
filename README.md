# Dynamic Island for Windows

Ứng dụng **Dynamic Island** nổi trên màn hình Windows, gồm phiên bản chính viết bằng **Rust (Win32 / Direct2D / DirectWrite / DirectComposition)** và phiên bản trước viết bằng **C# (WPF / .NET 9)**.

## Giao diện thực tế

![Thanh Dynamic Island thu gọn với hiệu ứng mây trôi và viền AppleGlow](docs/images/island-compact.png)

![Tab Nhạc mở rộng hiển thị sóng âm, tiến độ phát và điều khiển âm lượng](docs/images/island-expanded-music.png)

![Tab Khay kéo thả tệp tạm thời với tính năng quét tiến trình đang khóa tệp](docs/images/island-expanded-shelf.png)

![Tab Tập trung với đồng hồ Pomodoro, theo dõi CPU/RAM và nút chế độ tiết kiệm](docs/images/island-expanded-focus.png)

*Ảnh chụp thật từ bản Rust `v10.3.6` biên dịch trực tiếp từ mã nguồn công khai trong kho này trên nền tối sạch (chế độ dữ liệu tạm không lưu lịch sử riêng tư).*

## Có gì mới ở v10.3.6

- **Cải thiện hình ảnh (`v10.3.5`):** bỏ vòng bầu dục bậc thang `draw_soft_orb()` và đốm tròn trắng thô; thêm 6 gradient tròn mượt (`ID2D1RadialGradientBrush`) và tinh thể tuyết 6 cánh mảnh; giữ nguyên hiệu ứng mây trôi `CloudWaves`.
- **Sửa 12 lỗi logic & độ ổn định (`v10.3.6`):**
  - Sửa lỗi gộp bit (`Some(32 | 5 | 33)`) khiến cơ chế thử lại khi tệp cài đặt bị khóa không chạy; bổ sung sao lưu `.bak` an toàn khi ghi nguyên tử (`ReplaceFileW`) để tránh mất `settings.conf` / `shelf.txt` ở mã lỗi `1175–1177`.
  - Tự khôi phục đường ống đồ họa khi `resize_surface()` lỗi; nhận diện thêm `DXGI_ERROR_ACCESS_LOST` và `DXGI_ERROR_DRIVER_INTERNAL_ERROR`.
  - Đọc số thứ tự clipboard **sau** `CloseClipboard()` để tránh tự ghi lặp khi sao chép lại từ tab `Clip` / `Khay`.
  - Chặn báo nhầm HUD pin chuột/phím Bluetooth lúc mới khởi động và reset cờ bận nếu luồng dò Bluetooth lỗi.
  - Khóa thanh trượt âm lượng hệ thống và từng ứng dụng theo `pid` khi đang kéo (không giật/nhảy nhầm app).
  - Đồng hồ Pomodoro đếm theo thời gian thực (`Instant`) nên không đứng im khi bật **Tạm ẩn 10 giây**; tự hiện lại khi hết giờ.
  - Giới hạn hàng đợi lệnh nền (`sync_channel(64)`) kèm ô nhớ giữ mức âm lượng cuối; bỏ mẫu `0%` giả trên biểu đồ CPU khi mới mở tab `Tập trung`.
  - Chặn mở chồng luồng **Quét khóa** (`RestartManager`); đồng bộ tên `Cốc Cốc`, siết so khớp tên cửa sổ (`>= 3` ký tự); tự khôi phục icon khay khi `explorer.exe` khởi động lại (`TaskbarCreated`); đồng bộ lệnh menu `Mở rộng` khi đang ẩn.
- **Kiểm thử & build:** `50 passed; 0 failed`, `cargo build --release` đạt `0 warnings, 0 errors`.

## Tải nhanh (Release)

1. Tải **`dynamic-island-windows-v10.3.6-win-x64.zip`** tại mục **Releases** và giải nén.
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
