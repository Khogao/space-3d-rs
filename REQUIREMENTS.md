# Mandatory Engineering Requirements — Space 3D RS

> **BẮT BUỘC (NON-NEGOTIABLE):** Mọi tính năng, giao diện (HUD, Dock, Wiki, Modal, Label 3D) và camera 3D **phải chạy mượt, hiển thị đúng tỷ lệ, không tràn/cắt/chồng lấn** trên toàn bộ dải màn hình và tỷ lệ khung hình dưới đây trước khi commit hoặc phát hành.

---

## 1. Ma trận Thiết bị & Tỷ lệ Màn hình Bắt buộc

| Nhóm thiết bị | Độ phân giải / Viewport chuẩn | Tỷ lệ (Aspect) | Chế độ bố cục |
| :--- | :--- | :--- | :--- |
| **iPhone (Dọc)** | `375×667`, `390×844`, `430×932` (14 Pro Max) | `9:19.5` (`~0.46`) | Compact Mobile (Dock 1 hàng, popover `...`, Wiki bottom-sheet) |
| **iPhone (Ngang)** | `667×375`, `844×390`, `932×430` | `19.5:9` (`~2.16`) | Compact Short-Height (Dock 1 hàng, ẩn legend, Wiki giới hạn chiều cao `h - 96px`) |
| **iPad (Dọc & Ngang)** | `768×1024`, `820×1180`, `1024×1366`, `1180×820` | `3:4` / `4:3` (`0.75–1.33`) | Compact khi `width < 900px`; Full Console khi `width >= 900px` |
| **Laptop / PC tiêu chuẩn** | `1280×800`, `1440×900`, `1512×982`, `1920×1080`, `2560×1440` | `16:10` / `16:9` (`1.60–1.78`) | Full Observatory Console + Shortcut Legend (`K`) |
| **Màn hình 4K / HiDPI** | `3840×2160` (`DPR 1x–2x`) | `16:9` (`1.78`) | Full Console, Wiki giới hạn `max-height <= 760pt`, nét chuẩn Retina |
| **Ultrawide (21:9)** | `2560×1080`, `3440×1440`, `3840×1600` | `21:9` (`2.33–2.40`) | Adaptive FOV chống méo viền, tăng mật độ nhãn 3D (`28` nhãn) |
| **Super-Ultrawide (32:9)** | `5120×1440` | `32:9` (`3.55`) | Adaptive FOV `42°`, Dock căn giữa gọn, Wiki neo góc phải không kéo giãn quá cao |

---

## 2. Quy chuẩn Kỹ thuật Bắt buộc

1. **Camera 3D Adaptive FOV (Chống cắt ngang trên điện thoại dọc & chống méo mắt cá trên Ultrawide):**
   - Tỷ lệ dọc (`aspect < 0.85`, iPhone/iPad Portrait): tự động mở rộng `fov_y` mượt từ `48°` lên tối đa `62°` để khung cảnh Hệ Mặt Trời / Dải Ngân Hà không bị xén hẹp hai bên.
   - Tỷ lệ tiêu chuẩn (`0.85 <= aspect <= 2.05`): giữ chuẩn `48°`.
   - Tỷ lệ Ultrawide (`aspect > 2.05`, `21:9` & `32:9`): tự động thu hẹp mượt `fov_y` xuống `42°` để tránh biến dạng phối cảnh ở hai rìa màn hình.
2. **Breakpoint đa chiều (Cả `width` lẫn `height`):**
   - `is_compact = width < 900.0 || height < 520.0`: luôn dùng thanh điều khiển gọn để **không bao giờ tràn viền** trên iPhone dọc, iPhone ngang, hoặc iPad dọc.
   - `is_short = height < 540.0`: tự động co gọn chiều cao Wiki & HUD trên điện thoại xoay ngang để không đè lên thanh điều khiển dưới đáy.
3. **Vùng chạm & Safe Area:**
   - Thiết bị cảm ứng (`is_compact`): chiều cao nút bấm tối thiểu `38pt`, tuân thủ `viewport-fit=cover` và không để nút bị che bởi thanh Home Indicator của iPhone.
4. **Khóa chủ đề tối (Obsidian-Glass Dark):**
   - Luôn ép `egui::Theme::Dark` trên Native & WASM để HUD không bị đổi màu trắng khi macOS/iOS bật Light Mode.
5. **Cổng kiểm định trước khi phát hành:**
   - `cargo test` (100% PASS) + `cargo clippy --no-deps -- -D warnings` (0 lỗi, 0 cảnh báo) + kiểm tra 0 thiếu font glyph tiếng Việt.
