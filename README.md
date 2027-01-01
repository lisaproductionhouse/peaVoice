# peaVoice

Tạo giọng đọc và nhân bản giọng ngay trên máy, dùng `vieneu.exe` của VieNeu-TTS-Rust. Giao diện viết bằng Rust + GPUI Kit.

## Cần có

- Windows 10/11, Rust stable mới nhất (`rustup update`), toolchain MSVC
- Visual Studio Build Tools (Desktop development with C++) kèm Windows SDK
- `vieneu.exe` đã có model (`vieneu.exe download`)

## Chạy

    cargo run --release

App tìm `vieneu.exe` theo thứ tự: đường dẫn đã chọn, biến `VIENEU_EXE`, cạnh `peaVoice.exe`, thư mục làm việc, thư mục con `vieneu\`, `PATH`. Không thấy thì chọn trong nút tuỳ chọn trên thanh công cụ.

Gọn nhất: chép `target\release\peaVoice.exe` vào thư mục chứa `vieneu.exe`.

## Dùng

- Thẻ nghỉ: `[nghỉ 1s]`, `[nghỉ 500ms]`, `[nghỉ 2,5s]` (tối đa 10 giây). App tự chèn khoảng lặng.
- Voice Cloning: chọn tệp mẫu 3–5 giây rồi bấm **Tạo và phát** để dùng ngay, hoặc **Lưu giọng** để dùng lại. Tệp không phải WAV cần có ffmpeg (app cảnh báo ngay khi chọn; cài bằng `winget install Gyan.FFmpeg`).
- Nút tuỳ chọn trên thanh công cụ: đường dẫn `vieneu.exe`, tải model, GPU, giao diện Sáng/Tối, 5 màu nhấn, ngôn ngữ EN / VI / CN.
- Tốc độ 0.5–3× do app xử lý (giữ cao độ).
- **Giải phóng RAM** tắt tiến trình worker. Model cũng tự nhả sau 120 giây không dùng (`idle_timeout_secs` trong `config.json`).
- Model chưa tải: app hỏi tải khi bấm **Tạo và phát**.
- Thiết lập và bản ghi nằm ở `%LOCALAPPDATA%\peaVoice` (dữ liệu cũ trong `vieneu-gpui` được chuyển sang ở lần chạy đầu).

## Logo

`assets/peaVoice.svg` là bản gốc; `assets/peaVoice.ico` được `build.rs` nhúng vào `peaVoice.exe` (icon cửa sổ, taskbar, Explorer). Thanh tiêu đề dùng `assets/logo-*.png` tách từ file `.ico`; đổi logo thì thay cả ba loại.

## Cấu trúc

    build.rs       nhúng icon trên Windows
    assets/        logo
    src/
      main.rs      khởi động, cửa sổ
      engine.rs    vieneu worker (JSON-lines), voices, clone, download
      script.rs    thẻ nghỉ, tách câu, đặt tên tệp
      audio.rs     WAV, cắt lặng, tốc độ, phát
      config.rs    thiết lập, lịch sử
      i18n.rs      chuỗi VI / EN / CN
      theme.rs     bảng màu Sáng/Tối, màu nhấn
      assets.rs    biểu tượng SVG
      ui/          toolbar, sidebar, content, settings, widgets

## Kiểm thử

    cargo test
