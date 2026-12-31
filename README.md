# Dynamic Island for Windows

Ứng dụng **Dynamic Island** nổi trên màn hình Windows, gồm phiên bản chính viết bằng **Rust (Win32 / Direct2D / DirectWrite)** và phiên bản trước viết bằng **C# (WPF / .NET 9)**.

## Cấu trúc kho

- `rust/` — Phiên bản chính (nhẹ, tối ưu hiệu năng, hiệu ứng mượt, Direct2D/DirectComposition).
- `csharp/` — Phiên bản C# WPF cũ (kèm bộ unit test `DynamicIsland.Tests`).

## Tính năng chính

- Điều khiển nhạc hệ thống (Windows Media / SMTC), hiển thị sóng âm và thông tin bài hát.
- Kệ lưu tệp kéo thả tạm thời (File Shelf).
- Lịch sử clipboard cục bộ (tự lọc bỏ mã OTP, chuỗi nghi ngờ là khóa bí mật/token, hỗ trợ ghim mục và tạm dừng).
- Hẹn giờ Pomodoro, theo dõi pin/hệ thống, tự ẩn khi mở toàn màn hình.
- Nhiều giao diện kính, viền động và hiệu ứng nền (có chế độ nghỉ tiết kiệm pin).

## Cách biên dịch & chạy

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

- Toàn bộ cài đặt và kệ tệp lưu cục bộ trong `%LOCALAPPDATA%` của người dùng.
- Không thu thập dữ liệu hay gửi thông tin ra máy chủ bên ngoài.

## Giấy phép

Phát hành theo giấy phép [MIT](./LICENSE).
