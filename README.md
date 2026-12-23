<p align="center">
  <img src="assets/logo.png" alt="QHTube" width="120">
</p>

<h1 align="center">QHTube</h1>

<p align="center">
  Ứng dụng xem YouTube và nghe nhạc trên Windows.<br>
  Không quảng cáo, không cần trình duyệt.
</p>

## Tải về

Vào [trang Releases](https://github.com/Dinh-Ngoc-Quang-Huy/QHTube/releases/latest), tải `QHTube-<phiên bản>-setup.exe` rồi chạy. Cài cho riêng tài khoản Windows của bạn, không cần quyền admin.

Nếu Windows báo "Windows protected your PC" (app chưa có chữ ký số), bấm **More info** rồi **Run anyway**.

Không muốn cài thì tải file `.zip`, giải nén và chạy `qhtube.exe`.

Yêu cầu Windows 10 hoặc 11, 64-bit.

## Tính năng

- **Minibar:** thanh điều khiển nhỏ nổi trên màn hình, ẩn biểu tượng taskbar. Kéo để di chuyển, kéo góc để phóng to, thu nhỏ.
- **Picture in picture:** cửa sổ video nổi, double click hai bên để tua, có nút video trước và video sau.
- **Né sếp:** trong Picture in picture, đưa chuột ra ngoài là màn hình đen. Chọn vẫn phát tiếng hoặc tạm dừng.
- **Chế độ nghe nhạc:** thanh phát nhạc và trang Đang phát.
- **Đề xuất theo tài khoản:** kết nối phiên trình duyệt trong *Settings → General → YouTube watch history* để Trang chủ và danh sách Tiếp theo giống youtube.com.
- **Không quảng cáo**, có SponsorBlock, DeArrow và Return YouTube Dislike.
- **Tải video, âm thanh** qua yt-dlp.

## Tự cập nhật

Mỗi lần mở, app kiểm tra bản mới, tải về, đối chiếu mã SHA-256 rồi tự cài. Khi app mở liên tục, mỗi ngày kiểm tra lại một lần và chỉ hỏi. Tắt ở mục *Check for updates at startup* trong Settings.

## Tự build

Cần Rust và `libmpv-2.dll` (đặt trong `third_party/mpv/`, lấy từ [mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases)).

```powershell
cargo build --release
```

Phát hành bản mới: đổi `version` trong `Cargo.toml`, rồi push tag `v<phiên bản>`.

## Giấy phép

[MIT](LICENSE). QHTube được phát triển từ mã nguồn [Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop) của Avaneesh Inamdar.
