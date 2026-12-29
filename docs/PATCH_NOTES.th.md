<div align="center">

# CastPlay — ประวัติการพัฒนา, Patch Notes & บันทึกการแก้บั๊ก (What's Fixed)

[🇺🇸 English](PATCH_NOTES.md) &nbsp;&nbsp;·&nbsp;&nbsp; **🇹🇭 ภาษาไทย** &nbsp;&nbsp;·&nbsp;&nbsp; [🏠 หน้าหลัก (README)](../README.th.md) &nbsp;&nbsp;·&nbsp;&nbsp; [📋 CHANGELOG](../CHANGELOG.md) &nbsp;&nbsp;·&nbsp;&nbsp; [📦 GitHub Releases](https://github.com/Goichi24/CastPlay/releases)

<sub>บันทึกประวัติการพัฒนาเชิงเทคนิค, Patch Notes และรายการแก้บั๊กอย่างละเอียดทุกเวอร์ชันของ <b>CastPlay</b> (เดิมชื่อ <b>AirPlayReceiver</b>) ตั้งแต่ <code>v1.0.0</code> จนถึง <code>v1.7.5</code></sub>

</div>

---

## ภาพรวมวิวัฒนาการของโปรเจกต์ (3 ยุคหลัก)

ตลอดการพัฒนา CastPlay ถูกออกแบบและรื้อสร้างใหม่ถึง **3 สถาปัตยกรรมหลัก** เพื่อให้ได้ความหน่วงต่ำที่สุด (Ultra-Low Latency), กิน RAM น้อยที่สุด, ขนาดตัวติดตั้งเล็กลงกว่าครึ่ง และแสดงผลกระจกสไตล์ **iOS 26 Liquid Glass** ด้วย GPU แท้ 100%:

| ยุค (Era) | เวอร์ชัน | เทคโนโลยีและเอนจิน UI | ขนาดตัวติดตั้ง | จุดเปลี่ยนสำคัญของสถาปัตยกรรม |
| :--- | :--- | :--- | :---: | :--- |
| **ยุคที่ 1: จุดเริ่มต้น** | `v1.0.0` – `v1.4.1` | C# / .NET 9 / WPF + Win32 Interop | `~142 MB` → `~119 MB` | ตัวรับ AirPlay ยุคแรกครอบเอนจิน `UxPlay + GStreamer` ก่อนรีแบรนด์เป็น **CastPlay** และเพิ่ม PIN, อัด MP4, Now Playing |
| **ยุคที่ 2: Hybrid Rust** | `v1.5.0` | Rust + Tauri v2 + Tokio + React/TS | `~55.9 MB` | รีไรต์ Backend เป็น Rust ทั้งหมด เพิ่ม **Windows Job Objects**, `mdns-sd` เลือกการ์ดเน็ต, กระจก Acrylic และรองรับ 2 ภาษา ไทย/อังกฤษ (ลดขนาดลง >50%) |
| **ยุคที่ 3: Native Rust แท้** | `v1.6.0` – `v1.7.5` | Native Rust 100% + `wgpu` + `winit` + `rust-glass` + DXGI + DirectComposition | `55.8 MB` All-in-One / `0.83 MB` Web | ตัด WebView2 และ Node.js ทิ้งทั้งหมด หักเหพื้นหลัง Windows จริงแบบเรียลไทม์ผ่าน DXGI, มุมโค้ง 28px และอนิเมชั่น DirectComposition, แยกปรับแต่งลากกระจกเล็ก/หยดน้ำ, ลื่น 144–240Hz และ Auto-Updater ไม่เด้ง UAC |

---

## สารบัญเวอร์ชันทั้งหมด (คลิกข้ามไปอ่านทันที)

| เวอร์ชัน | วันที่ปล่อย | ยุคสถาปัตยกรรม | สรุปไฮไลต์ & สิ่งที่แก้ไข | Tag / Release |
| :--- | :---: | :--- | :--- | :---: |
| [**v1.7.5**](#v175--2026-12-29) | 2026-12-29 | Native Rust + wgpu | แก้หน้าต่างดำตอนเปิดคอมใหม่, แก้เสียงกระตุกและเสียงหายหลังเชื่อมใหม่ (ไม่กระทบดีเลย์ภาพ), แถบบน Stream กะทัดรัดรับมุมโค้ง, คืนค่าอนิเมชั่นเปิด/ย่อ/ปิด/ขยาย Stream, แก้ Disconnect/Exit ค้าง, แก้กระจกใสสุด, สวิตช์ปิดกระจกและอนิเมชั่น, แยกหมวดตั้งค่า, สีเน้นไอคอน, แยกปรับลากกระจกเล็ก & หยดน้ำ, Smooth Buffer หลัก + Fast Realtime Mode | [`v1.7.5`](https://github.com/Goichi24/CastPlay/releases/tag/v1.7.5) |
| [**v1.7.0**](#v170--2026-12-28) | 2026-12-28 | Native Rust + wgpu | Liquid Glass Droplet Lab (12 ค่า + 4 พรีเซ็ต), แก้บั๊กลากข้ามจอแบบ Non-Modal, เลือกโฟลเดอร์บันทึกเอง, ปุ่มเปิดโฟลเดอร์, สกรอลล์ปรับเสียง ±5%, จำแท็บตั้งค่าล่าสุด | [`v1.7.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.7.0) |
| [**v1.6.55**](#v1655--2026-12-27) | 2026-12-27 | Native Rust + wgpu | มุมโค้ง 28px ผ่าน DirectComposition, ลากหน้าต่าง Zero-Copy UV 144–240Hz, สปริงย่อขยายซิงก์, แก้จอดำบน VM/WARP, ภาพหลัก Obsidian Studio | [`v1.6.55`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.55) |
| [**v1.6.5**](#v165--2026-12-25) | 2026-12-25 | Native Rust + wgpu | สะท้อนพื้นหลังเรียลไทม์ขณะลาก/ย่อขยาย (`BUG-01`), ปรับขนาดหน้า Stream 8 ทิศทาง (`BUG-03`), Tray 2 ภาษา 100%, แก้ `BUG-01`–`BUG-13`, ระบบส่ง Feedback ในแอป | [`v1.6.5`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.5) |
| [**v1.6.3**](#v163--2026-12-25) | 2026-12-25 | Native Rust + wgpu | แก้จอกระพริบขาวตอนเปิดแอป/เรียกจาก Tray, ลากปรับขนาดหน้าต่าง 8 ทิศทาง, ปรับขนาดหยดกระจก TabBar, Web Installer ขนาด `0.83 MB` | [`v1.6.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.3) |
| [**v1.6.2**](#v162--2026-12-25) | 2026-12-25 | Native Rust + wgpu | เปิดแอปอัตโนมัติหลัง Silent Update (`--relaunch`), บังคับย้ายจาก Program Files ลง `%LocalAppData%`, เก็บกวาดไฟล์ temp เก่า | [`v1.6.2`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.2) |
| [**v1.6.1**](#v161--2026-12-25) | 2026-12-25 | Native Rust + wgpu | Tray แบบ Event-Driven 0 Wakeups, พัก DXGI บน Condvar ตอนพับลง Tray, รีใช้บัฟเฟอร์ Ping-Pong, กันเปิดซ้อน Named Mutex | [`v1.6.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.1) |
| [**v1.6.0**](#v160--2026-12-25) | 2026-12-25 | Native Rust + wgpu | ย้ายจาก Tauri/WebView2 สู่ Native Rust `rust-glass` + DXGI หักเหจริง, WASAPI2 Mute/Volume, เลือกจอหลายจอ, Zero-UAC Auto-Updater | [`v1.6.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.0) |
| [**v1.5.0**](#v150--2026-12-22) | 2026-12-22 | Rust + Tauri v2 | รีไรต์ Backend จาก .NET 9 เป็น Rust, คุมโปรเซสด้วย Windows Job Object, Rust mDNS เลือกการ์ดเน็ต, รองรับไทย/อังกฤษ | [`v1.5.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.5.0) |
| [**v1.4.1**](#v141--2026-12-20) | 2026-12-20 | .NET 9 / WPF | เวอร์ชัน WPF สุดท้าย: รหัส PIN 4 หลัก, อัดวิดีโอ MP4 Zero-CPU, หมุนจอ, กันจอพัก, แสดงหน้าปกเพลง Now Playing | [`v1.4.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.4.1) |
| [**v1.2.0 – v1.4.0**](#v120--v140--2026-12-08-ถง-2026-12-20) | 2026-12-08 – 12-20 | .NET 9 / WPF | เปลี่ยนชื่อจาก `AirPlayReceiver` → **CastPlay**, ลดขนาดตัวติดตั้งจาก `143 MB` เหลือ `119 MB`, ทยอยเพิ่มฟีเจอร์ยุค v1.4 | Archive |
| [**v1.1.3**](#v113--2026-12-08) | 2026-12-08 | .NET 9 / WPF | อัปเกรดภาพ Pause ให้คมชัดและตัดขอบดำอัตโนมัติ + ปรับ `DisplayWindow` ให้รองรับธีม Light/Dark | [`v1.1.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.3) |
| [**v1.1.2**](#v112--2026-12-08) | 2026-12-08 | .NET 9 / WPF | ระบบตัดขอบดำอัตโนมัติ (Auto-Crop) และแคปภาพหน้าจอความละเอียดสูง | [`v1.1.2`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.2) |
| [**v1.1.1**](#v111--2026-12-08) | 2026-12-08 | .NET 9 / WPF | แก้สีตัวอักษรการ์ดใน Dark Mode อ่านยาก, เพิ่มปุ่มหยุดภาพชั่วคราว (Pause) และปุ่มแคปภาพลง `Downloads` | [`v1.1.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.1) |
| [**v1.1.0**](#v110--2026-12-07) | 2026-12-07 | .NET 9 / WPF | ป้องกันเปิดโปรแกรมซ้อน, ใส่ชื่อ/ไอคอนใน Windows Volume Mixer, ปรับปรุงความเสถียร mDNS, Tray Flyout กระจก และหน้า About | [`v1.1.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.0) |
| [**v1.0.0**](#v100--2026-12-06) | 2026-12-06 | .NET 9 / WPF | ปล่อยเวอร์ชันแรก **AirPlayReceiver** พร้อมตัวแสดงวิดีโอ D3D11, เอนจิน UxPlay + GStreamer และตัวติดตั้ง Inno Setup | [`v1.0.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.0.0) |

---

## บันทึกการพัฒนาและรายละเอียดแต่ละเวอร์ชัน

---

## [v1.7.5] — 2026-12-29
> **ยุค:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.7.5`](https://github.com/Goichi24/CastPlay/releases/tag/v1.7.5) · **ตัวติดตั้ง:** `CastPlaySetup.exe` (`0.83 MB` Web Installer) · **เอนจิน:** `v1.74`

### 🛠️ การแก้ไขบั๊ก (What's Fixed)
- **แก้ปัญหาหน้าต่างดำตอนเปิดคอมใหม่ (Cold Boot Black Window):**
  - ย้ายการตั้งค่าสไตล์หน้าต่างไร้ขอบไปทำก่อน `set_visible(true)`, เพิ่ม `Renderer::invalidate()`, พรีเซนต์เฟรมจริงหลังหน้าต่างแสดงผลพร้อมบังคับ `IDCompositionDevice::Commit()` และรีเฟรชซ้ำเพื่อความชัวร์ตอนเปิดเครื่องใหม่หรือเรียกกลับจาก System Tray
- **แก้ปัญหาเสียงกระตุกหนักมาก & เสียงหายเมื่อเชื่อมใหม่ (ไม่กระทบความหน่วงวิดีโอ 100%):**
  - ปรับจูนเฉพาะท่อเสียง GStreamer WASAPI2 (`-as` / `-al`) โดยคงท่อวิดีโอ `d3d11videosink` และ `-vsync no` ใน Fast Realtime Mode ไว้เหมือนเดิมทุกประการ
  - ถอด `min-threshold-time=120000000` (ต้นเหตุเสียงขาดเป็นห้วง), ถอด `leaky=downstream` และ `low-latency=true` / `processing-deadline=0` พร้อมจูน `buffer-time`, `latency-time=20000`, `slave-method=skew`, `alignment-threshold`, `drift-tolerance` และ `continue-on-error=true`
  - ถอด `-nohold` เพื่อกันเครื่องที่ 2 แย่งสัญญาณจนสตรีมหลุดกลางคัน พร้อมรีเฟรชท่อเสียงอัตโนมัติหลังจบแต่ละ session และรี-อัปเดต WASAPI2 ทุกครั้งที่เริ่มสตรีม ทำให้เสียงไม่หายตอนเชื่อมต่อใหม่หรือสลับเครื่อง
- **แก้แถบกระจกหน้า Stream ล้นขอบโค้ง และย่อขนาดให้กะทัดรัด:**
  - ปรับ Top Bar หน้า Stream เป็นกรอบแคปซูลกระจก `32px` รับกับมุมโค้ง `28px` พอดี ลดขนาดปุ่มเป็น `24px` และปรับความสูง `Slider` ตามสเกลให้ปุ่มทุกตัวอยู่กึ่งกลางกรอบเป๊ะไม่ล้นขอบ
- **คืนค่าอนิเมชั่นหน้าต่างครบทุกจังหวะ:**
  - เพิ่มอนิเมชั่น DirectComposition GPU ตอน **เปิด/กู้คืนหน้าต่าง**, **ย่อหน้าต่าง (Minimize)** และ **ปิด/ซ่อนโปรแกรม (Close / Hide)** รวมถึงอนิเมชั่นสปริงขยายเข้าโหมด **Stream** และหดกลับหน้า **Home** ตอนกด Disconnect
- **แก้บั๊กตัดการเชื่อมต่อไม่สมบูรณ์ (Disconnect / Exit Session Leak):**
  - ส่ง `WM_CLOSE` ให้หน้าต่างวิดีโอ GStreamer + สัญญาณปิดอย่างสะอาด + mDNS Goodbye (TTL=0) + เว้นช่วงปิดพอร์ต 1.05 วิ เพื่อให้ iPhone/iPad หลุดจาก Screen Mirroring สมบูรณ์ทุกครั้งทั้งตอนกด Disconnect และปิดโปรแกรม
- **แก้โหมดหน้าต่างใสสุด (100% Clear):**
  - ปรับวัสดุกระจกระดับ 0% (`ใสสุด`) ให้มีความใสแต่คงมิติเหลือบขุ่นและแสงสะท้อนขอบบางสวยงามเหมือนแผ่นลากกระจก (Liquid Glass Slider Pill)

### ✨ ฟีเจอร์ใหม่และการปรับปรุง UI/UX (What's New)
- **สวิตช์เปิด-ปิดเอฟเฟกต์กระจกอิสระ (Liquid Glass Effects Toggle):** ค่าเริ่มต้นเปิด ปิดได้เพื่อความลื่นไหลสูงสุด 100% โดยข้ามงานเบลอ/หักเห GPU และ DXGI Capture ทั้งหมด
- **แยกหมวดหมู่หน้าตั้งค่าชัดเจน:** แบ่งเป็น **คุณภาพและประสิทธิภาพ (Quality & Performance)** และ **การตกแต่งโปรแกรม (Appearance & Customization)** พร้อมจำหมวดล่าสุดอัตโนมัติ
- **สวิตช์ใช้สีเน้น (Accent Color) กับไอคอนตั้งค่าทั้งหมด:** เลือกเปลี่ยนสีพื้นหลังไอคอนตั้งค่าทุกแถวตามสีเน้นหรือใช้สีปกติได้ทันที
- **ปรับแต่ง "แผ่นลากกระจกเล็ก (Mini Glass Slider)" และ "หยดน้ำ (Liquid Droplet)" แยกอิสระ:** มีปุ่มเปิด-ปิด พรีเซ็ต และสไลเดอร์ปรับแต่งแยกออกจากกันพร้อมแถบทดลองลากสด
- **สวิตช์เปิด-ปิดอนิเมชั่นของโปรแกรม:** เลือกเปิดหรือปิดอนิเมชั่นการเปิด ย่อ ปิด และขยายหน้าต่างได้ตามต้องการ
- **ตั้ง Smooth Buffer เป็นโหมดหลัก และเพิ่มสวิตช์ Fast Realtime Mode:** ใช้ Smooth Buffer เป็นโหมดเริ่มต้นหลัก และสลับเข้า Fast Realtime Mode เมื่อต้องการความหน่วงต่ำพิเศษ

---

## [v1.7.0] — 2026-12-28
> **ยุค:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.7.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.7.0) · **ตัวติดตั้ง:** `CastPlaySetup.exe` (`0.83 MB` Web Installer) · **เอนจิน:** `v1.74`

### ✨ ฟีเจอร์ใหม่และการอัปเกรด (What's New)
- **Liquid Glass Droplet Lab และค่าแสง iOS 26 เทียบเครื่องจริง 100%:**
  - จูนหยดกระจกลากของ TabBar, Slider, Toggle และ Segmented ให้ตรงกับ iOS 26 จริง (กลางหยดน้ำใส 100%, รุ้งบางๆ โฟกัสตามมุมโค้ง, ขอบบน–ล่างกระชับ, ความเด้ง 100%)
  - เพิ่มเมนูพับขยาย **ปรับแต่งกระจกหยดน้ำแบบละเอียด (Liquid Glass Droplet Lab)** ใน Settings ปรับได้ละเอียด **12 พารามิเตอร์** พร้อม **4 พรีเซ็ตสำเร็จรูป** (`iOS 26`, `ใสบริสุทธิ์`, `รุ้งปริซึม`, `เยลลี่เด้ง`) ดูผลสดได้ทันทีและกดรีเซ็ตกลับค่าเริ่มต้นในคลิกเดียว
- **เลือกโฟลเดอร์บันทึกภาพหน้าจอและวิดีโอเองได้ (Custom Save Folder):**
  - เพิ่ม `custom_save_dir` ใน `AirPlaySettings` (ค่าว่างใช้ค่าเริ่มต้น `Downloads` / `Videos\CastPlay` เหมือนเดิม 100%) พร้อมตัวเลือกโฟลเดอร์ Windows แท้ (`IFileOpenDialog`), ระบบตรวจความปลอดภัยพาธ (กัน relative path / null byte / device prefix), ทดสอบสิทธิ์เขียนไฟล์ และ fallback อัตโนมัติพร้อมแจ้งเตือน 2 ภาษา
- **ปุ่มเปิดโฟลเดอร์บันทึกในคลิกเดียว (One-Click Open Output Folder):**
  - เปิดโฟลเดอร์อย่างปลอดภัยผ่าน `explorer.exe` แบบแยกอาร์กิวเมนต์ (ไม่ผ่าน `cmd /c`) ได้ทั้งจากหน้า Settings และปุ่มไอคอนโฟลเดอร์พร้อม Tooltip 2 ภาษาบน Stream Topbar รวมถึงข้อความแจ้งเตือนหลังแคปภาพ (`S`) หรือหยุดอัดวิดีโอ
- **หมุนลูกกลิ้งเมาส์ปรับเสียงบน Stream Topbar (Scroll Wheel Volume):**
  - วางเมาส์บนกลุ่ม Mute / Volume Slider / `%` แล้วเลื่อนลูกกลิ้งขึ้น–ลงเพื่อปรับเสียงทีละ **±5%** (`0..=100%`) อัปเดต UI + WASAPI2 + Tray ทันที พร้อม debounce บันทึกลงไฟล์
- **จำแท็บการตั้งค่าล่าสุด (Remember Last Settings Tab):**
  - จำและคืนค่าแท็บล่าสุด (`last_settings_tab`) ทั้งตอนปิด–เปิด Settings และตอนเปิดแอปใหม่

### 🐛 สิ่งที่แก้ไข (What's Fixed)
- **แก้บั๊กลากหน้าต่างข้ามจอ Glitch และค้างบนจอที่ 2 (Multi-Monitor & Mixed-DPI Drag):**
  - เปลี่ยนระบบลากหน้าต่างทั้งหมด (Titlebar, Stream Topbar และพื้นที่ว่าง Home) เป็น **Non-Modal (`ManualWindowDrag`)** พร้อมจุดจับแบบสัดส่วน ลากข้ามไป–กลับได้ลื่นทุกจอและทุกค่า DPI
  - เพิ่มการจับภาพช่วงรอยต่อ 2 จอแบบ Virtual Desktop (`capture_gdi_window_region`), กัน UV ยืดนอกขอบเท็กซ์เจอร์ และจัดการ `ScaleFactorChanged` อย่างสะอาดไร้รอยต่อ

---

## [v1.6.55] — 2026-12-27
> **ยุค:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.55`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.55) · **Commits:** `c3d1ad0`..`4345d73` (8 คอมมิต) · **ตัวติดตั้ง:** `CastPlaySetup.exe` (`55.8 MB` All-in-One) · **เอนจิน:** `v1.74`

### ✨ ฟีเจอร์ใหม่และการอัปเกรด (What's New)
- **มุมหน้าต่างโค้ง 28px สไตล์ iOS 26 แบบ GPU Anti-Aliased ผ่าน DirectComposition (`19facd1`, `f29876a`):**
  - ย้ายหน้าต่างไร้ขอบไปใช้ `WS_POPUP` แท้ร่วมกับ **Windows DirectComposition** (`CompositionVisual` + `WS_EX_NOREDIRECTIONBITMAP`) ได้มุมโค้งลึก **28px** เรียบเนียนไร้รอยหยัก พร้อมแสงขอบกระจก Liquid Glass และลากปรับขนาดได้ครบ 8 ทิศทาง
- **แอนิเมชันสปริงย่อ–ขยายหน้าต่างซิงก์สมูท (`18674cc`):**
  - ซิงก์การขยาย/หดขนาดหน้าต่าง OS เข้ากับแอนิเมชันสปริงภายในตอนสลับระหว่างหน้า **Home** และ **Settings** ให้ไหลลื่นต่อเนื่องไม่กระตุก
- **ลากหน้าต่างลื่นระดับ 144Hz–240Hz ด้วย Zero-Copy Full-Monitor UV & Mailbox Present (`a674cbf`):**
  - เปลี่ยนวิธีคำนวณภาพหักเหพื้นหลังมาใช้พิกัด UV บนเทกซ์เจอร์เต็มจอโดยไม่ต้องตัดภาพบน CPU ทุกเฟรม ร่วมกับ `PresentMode::Mailbox` ทำให้ลากหน้าต่างบนจอ Refresh Rate สูงได้ลื่นติดมือ
- **เปลี่ยนภาพพื้นหลังเริ่มต้นเป็น `Obsidian Studio` (`4345d73`):**
  - ตั้งค่าภาพพื้นหลังเริ่มต้นสำหรับการติดตั้งใหม่จาก `Sequoia Aurora` เป็น **`Obsidian Studio`** (`DEFAULT_WALLPAPER_PRESET_INDEX = 3`) โดยไม่ทับค่าเดิมของผู้ใช้ที่ตั้งไว้แล้ว
- **เชื่อมต่อ Feedback Worker จริงบน Production (`c3d1ad0`):**
  - ผูกฟอร์ม **ส่งข้อเสนอแนะ (Send Feedback)** ในหน้า About เข้ากับ Cloudflare Worker จริงเพื่อส่งเรื่องตรงเข้า GitHub Issues (`Goichi24/CastPlay`)

### 🛠️ รายการแก้ไขบั๊ก (What's Fixed)
- **แก้จอดำบน Windows 10 VM / เครื่องที่ไม่มีการ์ดจอ DX12 (WARP Software Adapter) (`4345d73`):**
  - เพิ่มการตรวจสอบ `Gpu::is_software_adapter()` ก่อนสร้างหน้าต่าง หากพบว่าเครื่องใช้การ์ดจอซอฟต์แวร์ (`DeviceType::Cpu` เช่น Microsoft Basic Render Driver บน VMware Workstation Windows 10) ระบบจะหลีกเลี่ยง `DirectComposition` + `WS_EX_NOREDIRECTIONBITMAP` แล้วสลับไปใช้ `HWND` swapchain ปกติพร้อมตัดมุมโค้งด้วย GDI (`CreateRoundRectRgn`) และปรับเป็น `Quality::Low` อัตโนมัติ ส่วนเครื่องที่มีการ์ดจอจริงยังคงใช้ DirectComposition 28px เต็มรูปแบบ
- **ลบเส้นขอบนอกส่วนเกินและสามเหลี่ยมมุมแหลมของ DWM (`41bf2da`):**
  - กำจัดปัญหาเงาสามเหลี่ยมมุมแหลมของ Windows DWM ที่โผล่พ้นมุมโค้ง 28px และลบเส้นขอบนอกซ้ำซ้อน
- **แก้การนับ Rate Limit ของ Feedback Worker (`2be62ec`):**
  - แก้ `docs/feedback-worker/worker.js` ให้นับโควตา Rate Limit เฉพาะเมื่อสร้าง GitHub Issue สำเร็จแล้วเท่านั้น (ไม่เสียโควตาหากเน็ตหลุดหรือ API มีปัญหา)
- **จัดระเบียบ UI หน้า Settings และปุ่มเลือกสี Accent (`4345d73`):**
  - ปรับขนาดปุ่ม **เลือกรูป PNG/JPG** ให้กว้างและสูงเท่ากับกล่องเลือก Preset พื้นหลัง (`ComboBox`) พอดี
  - เพิ่มเมธอด `.size(f32)` ให้ `ColorPicker`, ขยายขนาดปุ่มเลือกสีอิสระเป็น `32px` (ใหญ่กว่าปุ่มสีแนะนำ `26px` เล็กน้อย) พร้อมเว้นระยะห่างด้านข้าง `12px` ให้แยกสัดส่วนชัดเจน

### 📁 ไฟล์/โมดูลหลักที่ปรับปรุง
`crates/rust-glass/src/gpu/mod.rs`, `crates/rust-glass/src/app.rs`, `crates/rust-glass/src/widgets/color_picker.rs`, `src/desktop_capture.rs`, `src/main.rs`, `src/wallpaper.rs`, `src/ui/settings_tab.rs`, `src/services/feedback.rs`, `docs/feedback-worker/worker.js`

---

## [v1.6.5] — 2026-12-25
> **ยุค:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.5`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.5) · **Commits:** `8860def`..`5e65756` (3 คอมมิต) · **ตัวติดตั้ง:** `CastPlaySetup.exe` (`55.8 MB` All-in-One)

### ✨ ฟีเจอร์ใหม่และการอัปเกรด (What's New)
- **ระบบส่งข้อเสนอแนะในแอป (In-App Feedback System) (`src/services/feedback.rs`, `src/ui/other_tabs.rs`, `docs/feedback-worker/`):**
  - เพิ่มการ์ด **ส่งข้อเสนอแนะ (Send Feedback)** ในแท็บ **เกี่ยวกับ (About)** เลือกหมวดได้ (แจ้งบั๊ก / เสนอฟีเจอร์ / ทั่วไป), พิมพ์ข้อความได้ `5–2,000` ตัวอักษรพร้อมตัวนับ, ช่องติดต่อกลับ (ไม่บังคับ), สวิตช์แนบข้อมูลระบบแบบตัดข้อมูลส่วนตัวออกอัตโนมัติ, สำรองข้อความลง Clipboard และปุ่ม **Report on GitHub** กรณีส่งไม่สำเร็จ
- **รวมตัวติดตั้งเป็น `CastPlaySetup.exe` (All-in-One) ไฟล์เดียว + ตรวจ SHA-256 ผ่าน GitHub Digest (`053ace0`):**
  - รวมประสบการณ์ดาวน์โหลดให้กดโหลดไฟล์เดียวใช้งานได้ทันทีทั้งออฟไลน์และอัปเดตอัตโนมัติ
- **ปรับชื่อหัวข้อใน Settings ให้กระชับขึ้น (`src/ui/settings_tab.rs`):**
  - เปลี่ยน `"AirPlay Device Name"` → **`"Set Device Name"`** และ `"Zero-CPU Native MP4 Recording"` → **`"Recording"`**

### 🛠️ รายการแก้ไขบั๊ก (`BUG-01` ถึง `BUG-13`)
- **`BUG-01` — สะท้อนพื้นหลัง Windows แบบเรียลไทม์ขณะลากและย่อขยาย:** สั่งวาดเฟรม GPU ทันทีเมื่อเกิด `HostEvent::Wake`, `WindowEvent::Moved` และ `WindowEvent::Resized` แม้อยู่ใน Win32 modal move/size loop พร้อมอัปเดตกรอบตัดภาพพื้นหลังตามตำแหน่งจริงแบบ 1:1 บนจอ 60/120/144/240Hz
- **`BUG-02` & `BUG-12` — แปลภาษา System Tray, Tooltip และแจ้งเตือนครบ 100%:** เก็บ handle ของ `item_vol_100` และ `item_vol_50` ไว้บน `NativeTray` และแปลเมนูครบทั้ง 7 รายการ, Tooltip ทั้ง 5 สถานะ, Toast, ข้อความแจ้งเตือนเน็ตหลุด, ความคืบหน้าโหลดเอนจิน และข้อความ Error ทั้งหมด ไม่มีภาษาไทยหลุดในโหมดอังกฤษ
- **`BUG-03` — ลากปรับขนาดหน้าต่างโหมด Stream ได้ครบ 8 ทิศทาง:** เว้นขอบสีดำแนบเนียน `6px` ด้านซ้าย/ขวา/ล่างของคอนเทนเนอร์วิดีโอ Direct3D11 ในโหมด Windowed (`0px` เต็มขอบในโหมด `F11` Full Screen) พร้อมซิงก์ `VideoHostController::update_layout()` ทันทีขณะลากปรับขนาด
- **`BUG-04` — แอนิเมชันปิดหน้าต่างยืนยัน Disconnect:** รอให้แอนิเมชันสปริงปิดโมดอลเล่นจบครบก่อนนำเลเยอร์วิดีโอ Direct3D11 กลับมาแสดงด้านบน
- **`BUG-05` — จุดเริ่ม Bubble Morph และจำขนาดหน้าต่างแยก:** ยึดจุดแตกฟองของ Settings Bubble Morph ตามตำแหน่งจริงของปุ่มฟันเฟืองบนหน้า Home และจำขนาดหน้าต่างที่ผู้ใช้ย่อขยายไว้แยกกันระหว่างหน้า Home และ Settings
- **`BUG-06` — แยกตำแหน่ง Scroll ของแต่ละแท็บใน Settings:** แยก `ScrollArea` ID ของทั้ง 5 แท็บ (`Settings`, `Guide`, `System`, `About`, `Licenses`) ไม่ให้ระยะเลื่อนปนกันเวลาสลับแท็บ
- **`BUG-07` — ป้องกันการลากหน้าต่างไปแย่งคลิกในการ์ด Settings:** หยุดการลากพื้นหลังไม่ให้ไปจับคลิกบนการ์ดใน Settings และเพิ่มระยะเริ่มลาก (threshold `5px`) บนพื้นที่ว่างหน้า Home
- **`BUG-08` — รูปแบบรหัสสี Hex ใน ColorPicker:** แก้จากรหัส RGBA 8 หลักเป็นรหัส `#RRGGBB` 6 หลักมาตรฐาน
- **`BUG-09` — ลบข้อความความละเอียดจอซ้ำซ้อน:** แก้ชื่อจอในตัวเลือก Target Monitor ไม่ให้แสดงความละเอียดเบิ้ลซ้ำ
- **`BUG-10`, `BUG-11`, `BUG-13` — Responsive Layout, ประหยัด GPU ตอนสแตนด์บาย & Debounce:** ปรับแถบด้านบนโหมด Stream และ Settings ให้รับหน้าต่างแคบได้ดีขึ้น, จำกัดเฟรมแอนิเมชันแสงปุ่ม Power Orb และจุด REC ไว้ที่ ~30 FPS, และหน่วงเวลาบันทึกชื่อเครื่อง (Debounce) เพื่อลดการเขียนไฟล์ซ้ำ

---

## [v1.6.3] — 2026-12-25
> **ยุค:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.3) · **Commit:** `434b496` · **ไฟล์:** `CastPlaySetup.exe` (`0.83 MB` Web Installer) และ `CastPlay-Setup-v1.6.3-Offline.exe` (`55.77 MB`)

### ✨ ฟีเจอร์ใหม่และการอัปเกรด (What's New)
- **ตัวติดตั้ง Native Rust One-Click Web Installer (`crates/castplay-installer` → `CastPlaySetup.exe`, `0.83 MB`):**
  - สร้างตัวติดตั้งแบบคลิกเดียวจบ (`Zero-Wizard` / `Zero-UAC`, ฝัง manifest `asInvoker` + `PerMonitorV2`, UI มุมโค้ง Windows 11 `360×400`, สลับธีมมืด/สว่างอัตโนมัติ)
  - ปิดแอปที่ค้างอยู่ให้อัตโนมัติ, โหลด `CastPlay.exe` และเอนจิน `CastPlay-Engine-v1.74.zip` พร้อมตรวจ SHA-256 100%, ติดตั้งลง `%LocalAppData%\Programs\CastPlay`, คัดลอกตัวเองเป็น `Update.exe`, สร้างชอร์ตคัต Desktop/Start Menu ผ่าน COM (`IShellLinkW`), ลงทะเบียนถอนการติดตั้งใน Windows Installed Apps และเปิดแอปทันที
- **ลากปรับขนาดหน้าต่างไร้ขอบได้ครบ 8 ทิศทาง & ลากจากพื้นที่ว่าง:**
  - เพิ่มการจับขอบทั้ง 4 ด้านและมุมทั้ง 4 มุมพร้อมเปลี่ยนเคอร์เซอร์ลูกศรตามทิศทาง (`EwResize`, `NsResize`, `NwseResize`, `NeswResize`), ล็อกขนาดขั้นต่ำ, อัปเดต DXGI เรียลไทม์, บันทึก `WindowBounds` และลากหน้าต่างจากพื้นที่ว่างด้านข้างได้ทั้งหน้า Home และ Settings
- **ขยายสกีมา `update-manifest.json` (`src/services/updater.rs`):**
  - เพิ่มฟิลด์ `engine_zip_name`, `engine_sha256`, `web_installer_name`, `web_installer_sha256` แบบเข้ากันได้ย้อนหลัง เพื่อรองรับทั้ง Fast Binary Swap และการอัปเกรดเอนจินแบบ Zero-UAC

### 🛠️ รายการแก้ไขบั๊ก (What's Fixed)
- **แก้หน้าต่างขาววาบตอนเปิดแอปครั้งแรก (Cold-Boot) และตอนเรียกคืนจาก System Tray:**
  - เรียงลำดับใหม่ใน `resumed()` และ `HostCommand::Show` ให้เรนเดอร์และส่งเฟรมแรกบน GPU จนเสร็จสมบูรณ์ **ก่อน** เรียก `window.set_visible(true)` พร้อมจัดการรีคอนฟิก swapchain อัตโนมัติหากเกิด `Outdated`/`Lost`
  - ตั้งค่า `DWMWA_USE_IMMERSIVE_DARK_MODE` และสีล้างหน้าจอ GPU ให้เข้ากับธีม, ย้ายการลบไฟล์ขยะออกจาก UI thread และเปลี่ยนการสร้างวอลเปเปอร์บน CPU (`1200×800`) ในเฟรมแรกเป็นพื้นหลัง GPU ทันที + โหลดภาพแบบ Async (`480×320`)
- **เอาปุ่ม Maximize ส่วนเกินออกจากแถบหัวหน้าต่าง:**
  - ลบปุ่ม Maximize ที่เกินมาใน `draw_standard_titlebar()` ให้เหลือเฉพาะปุ่มย่อ `-` และซ่อนลง Tray `×` พร้อมปิดความสามารถ Maximize ระดับ Win32 (ยังคงใช้ `F11` เต็มจอในโหมด Stream ได้ตามปกติ)
- **ปรับสัดส่วนหยดกระจก Floating TabBar (`crates/rust-glass/src/widgets/tab_bar.rs`):**
  - กระชับขนาดหยดกระจกตอนยกตัวจาก `pill_w + 26 × 82` เหลือ `pill_w + 14 × 68` และลดระดับการขยายไอคอนจาก `0.16` เหลือ `0.10` ให้ดูพอดีตาและพรีเมียมขึ้น

---

## [v1.6.2] — 2026-12-25
> **ยุค:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.2`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.2) · **Commit:** `c3144b9` · **ตัวติดตั้ง:** `CastPlay-Setup-v1.6.2.exe` (`55.76 MB`)

### 🛠️ รายการแก้ไขบั๊ก (What's Fixed)
- **เปิดโปรแกรมกลับขึ้นมาอัตโนมัติหลัง Silent Auto-Update (`installer/AirPlayReceiver.iss`):**
  - เพิ่มคำสั่ง `[Run]` แยกเฉพาะโหมด Silent (`--relaunch`, `Flags: nowait runasoriginaluser skipifnotsilent`) คู่กับโหมดติดตั้งปกติ (`skipifsilent`) ทำให้เมื่ออัปเดตแบบ `/VERYSILENT /NORESTART` เสร็จ แอปจะเด้งกลับมาทันทีด้วยสิทธิ์ผู้ใช้ปกติโดยไม่เปิดซ้อนสองหน้าต่าง
- **บังคับย้ายการติดตั้งรุ่นเก่าจาก `Program Files` ลง `%LocalAppData%`:**
  - เพิ่ม `UsePreviousAppDir=no` และให้ `PrepareToInstall` เก็บกวาดโฟลเดอร์เก่าทั้ง `{autopf}\CastPlay` และ `{autopf}\AirPlay Receiver` โดยไม่แตะต้อง `settings.json` เพื่อให้ผู้ใช้เก่าทุกคนได้รับสิทธิ์อัปเดตแบบ Zero-UAC ตั้งแต่ `v1.6.2` เป็นต้นไป
- **เก็บกวาดไฟล์ชั่วคราวของ Auto-Updater อัตโนมัติ (`src/services/updater.rs`):**
  - อัปเกรด `cleanup_old_binary()` ให้กวาดไฟล์ค้าง `CastPlay_update_*.exe` และ `CastPlay_update_*.tmp` ทั้งใน `%TEMP%` และโฟลเดอร์แอปทุกครั้งที่เปิดโปรแกรม พร้อมชุด Unit Test 33 เคสผ่านครบ

---

## [v1.6.1] — 2026-12-25
> **ยุค:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.1) · **Commit:** `be2069b` · **ตัวติดตั้ง:** `CastPlay-Setup-v1.6.1.exe` (`55.76 MB`)

### ⚡ การปรับปรุงประสิทธิภาพและความเสถียร
- **System Tray แบบ Event-Driven 0 Idle CPU Wakeups (`src/services/tray.rs`):**
  - ยกเลิกเธรดวนเช็คทุก `50ms` (`20 wakeups/วินาที`) เปลี่ยนเป็น Push Callback แท้ (`TrayIconEvent::set_event_handler` + `MenuEvent::set_event_handler`) ลดการใช้ CPU ตอนอยู่เฉยเหลือ **0 wakeups/วินาที**
- **รีใช้บัฟเฟอร์ DXGI แบบ Ping-Pong & พักเธรดเมื่อพับลง Tray (`src/desktop_capture.rs`, `src/main.rs`):**
  - รีใช้ `Vec<u8>` แบบสลับไปมาระหว่าง `DesktopCapture` กับ `rust-glass` ไม่ต้องจองหน่วยความจำใหม่ทุกเฟรมขณะลากหน้าต่าง 144Hz–240Hz
  - คืนทรัพยากร `IDXGIOutputDuplication` ทันทีและพักเธรดบน `Condvar` (**0 wakeups/วินาที**) เมื่อแอปถูกซ่อนลง System Tray รวมถึงข้ามการคำนวณ UI Layout ขณะซ่อน
- **ป้องกันการเปิดโปรแกรมซ้อนด้วย Windows Named Mutex (`src/main.rs`):**
  - เพิ่ม `Local\CastPlay_SingleInstance_Mutex_v1` หากกดเปิดซ้ำจะดึงหน้าต่างเดิมขึ้นมาแทน และทำงานประสานกับ `--relaunch` ของ Auto-Updater ได้ไร้รอยต่อ

### 🛠️ รายการแก้ไขบั๊ก (What's Fixed)
- **อัปเกรดความแข็งแกร่งของ Zero-UAC Auto-Updater (`src/services/updater.rs`, `src/coordinator.rs`):**
  - แยก Timeout ระหว่างการเรียก GitHub API กับการดาวน์โหลด `update-manifest.json` / `SHA256SUMS.txt` จาก CDN พร้อมระบบสลับไปอ่าน `SHA256SUMS.txt` อัตโนมัติ
  - จัดลำดับการปิดระบบก่อนสลับไฟล์อย่างแม่นยำ: โหลดและตรวจ SHA-256 → ปิด `uxplay.exe` และคืนค่าการพักหน้าจอ → สลับไฟล์แบบ Atomic (`CastPlay.exe` → `CastPlay.exe.old`) พร้อม Rollback หากล้มเหลว → ปิด DXGI, ลบไอคอน Tray และปลด Named Mutex → เปิดเวอร์ชันใหม่
  - เพิ่มการลบ `CastPlay.exe.old` แบบ retry เบื้องหลังกรณี Windows ยังล็อกไฟล์สั้นๆ ช่วงเปลี่ยนถ่ายโปรเซส
- **กู้คืน DXGI อัตโนมัติหลังจอหลับ / เปลี่ยน DPI / เปลี่ยนความละเอียดจอ:**
  - แก้ปัญหา `DXGI_ERROR_ACCESS_LOST` และการจับเฟรมแรกบนเดสก์ท็อปนิ่ง
- **ทำความสะอาดโค้ดระดับ Zero-Warning:**
  - ลบ `#[allow(dead_code)]` ทั้งหมด, ลบโค้ด Tauri/WebView2 เก่าและ crate `base64` ที่ไม่ใช้, ลบ `.expect()` ที่อาจทำให้แครชในโค้ดจริง และผ่าน **32/32 Unit Tests** โดยมี **0 Clippy Warnings**

---

## [v1.6.0] — 2026-12-25
> **ยุค:** Native Rust + wgpu Liquid Glass (รื้อสร้างใหม่ครั้งใหญ่รอบที่ 2) · **Tag:** [`v1.6.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.0) · **Commits:** `3b077cc`..`65e951c` (8 คอมมิต: Phase 1–5 + ย้ายสู่ `rust-glass`) · **ตัวติดตั้ง:** `CastPlay-Setup-v1.6.0.exe` (`55.75 MB`)

### ✨ ฟีเจอร์ใหม่และการอัปเกรด (What's New)
- **เอนจิน UI Native Rust + `wgpu` Liquid Glass แท้ 100% (`crates/rust-glass`, `271551f`):**
  - ยกเลิก Tauri v2 + WebView2 + React ทั้งหมด เปลี่ยนเป็น UI วาดด้วย GPU ผ่าน Rust (`wgpu` + `winit` + `cosmic-text`) ตัดภาระ RAM ของเบราว์เซอร์ WebView2 เหลือศูนย์ รองรับเฟรมเรต 120Hz/144Hz/240Hz และกิน GPU 0% ตอนสแตนด์บาย
- **หักเหแสงพื้นหลัง Windows จริงแบบเรียลไทม์ (`src/desktop_capture.rs`):**
  - จับภาพหน้าจอ Windows ด้านหลังแอปผ่าน `IDXGIOutputDuplication` + `WDA_EXCLUDEFROMCAPTURE` มาหักเหแสงผ่านกระจก Liquid Glass แบบสดๆ (พร้อม GDI Fallback และสวิตช์ปิดสำหรับโปรแกรมอัดจอ/แชร์จอ)
- **UI สปริงมอร์ฟสไตล์ iOS 26 & Floating Optical TabBar:**
  - ขยาย–หดหน้าต่างแบบสปริงจากหน้า Home (`440×540`) สู่หน้า Settings (`820×620`) พร้อมแถบ TabBar ลอยตรงกลางด้านล่างที่มีเอฟเฟกต์กระจายแสงสีรุ้งตามขอบกระจก
- **Native Windows System Tray & เปิดพร้อม Windows แบบซ่อน (`--minimized`):**
  - ใช้ `tray-icon` + `muda` แบบเนทีฟพร้อมฝังไอคอนและข้อมูลเวอร์ชันในไฟล์ `.exe` (`winresource`)
- **Phase 1 — บันทึก Diagnostic Log & กันจอพักเฉพาะตอนเชื่อมต่อ (`3b077cc`):**
  - เพิ่ม Ring Buffer เก็บ Log การทำงานของระบบพร้อมปิดบังรหัส PIN และชื่อโฟลเดอร์ผู้ใช้อัตโนมัติ + ปุ่ม **คัดลอกรายงานวินิจฉัย** ในหน้า About
  - ใช้ `SetThreadExecutionState` กันจอหลับ **เฉพาะตอนที่มีอุปกรณ์ Apple สะท้อนหน้าจออยู่** (ตอนสแตนด์บายปล่อยให้ Windows พักจอได้ปกติ)
- **Phase 2 — ปุ่มปิดเสียง (Mute) & แถบปรับเสียง WASAPI2 ซิงก์กัน (`0457895`):**
  - เพิ่มคีย์ลัด `M` ปิดเสียงและแถบปรับระดับเสียงผ่าน `ISimpleAudioVolume` ที่ซิงก์ตรงกันทั้งในแถบ Stream และเมนู System Tray
- **Phase 3 — จำขนาด/ตำแหน่งหน้าต่าง & เลือกจอแสดงผลหลายจอ (`c9057c2`):**
  - บันทึกขนาดและพิกัดหน้าต่างลง `settings.json` พร้อมกู้ตำแหน่งกลับจอหลักหากถอดจอนอก และเลือกจอเป้าหมายสำหรับเปิด Mirror / Full Screen ได้
- **Phase 4 — ตัวจับเวลา Session / `REC mm:ss`, การแจ้งเตือน & ประวัติอุปกรณ์ล่าสุด (`0c085f3`):**
  - แสดงเวลาเชื่อมต่อและเวลาอัดวิดีโอสดๆ, เสียง/ข้อความแจ้งเตือนเมื่อมีเครื่องเชื่อม และเก็บประวัติอุปกรณ์ล่าสุดสูงสุด 10 เครื่อง
- **Phase 5 — ระบบ Auto-Updater สไตล์ Discord ไม่เด้ง UAC (`e262530`):**
  - ย้ายโฟลเดอร์ติดตั้งลง `%LocalAppData%\Programs\CastPlay` พร้อมเช็คอัปเดตจาก GitHub Releases, ตรวจ SHA-256 และสลับไฟล์ `CastPlay.exe` อัตโนมัติ

---

## [v1.5.0] — 2026-12-22
> **ยุค:** Rust + Tauri v2 + React (รื้อสร้างใหม่ครั้งใหญ่รอบที่ 1) · **Tag:** [`v1.5.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.5.0) · **Commits:** `15f812c`..`e6b573e` · **ตัวติดตั้ง:** `CastPlay-Setup-v1.5.0.exe` (`~55.9 MB`)

### ✨ ฟีเจอร์ใหม่และการอัปเกรด (What's New)
- **รีไรต์ Backend จาก .NET 9 / WPF เป็น Rust + Tauri v2 + Tokio Async:**
  - ลดขนาดตัวติดตั้งจาก **`~119 MB`** (`v1.4.1`) / **`~142 MB`** (`v1.0.0`) ลงมาเหลือเพียง **`~55 MB`** (ลดลงกว่า **53%**)
- **ควบคุมโปรเซสลูกด้วย Windows Job Objects:**
  - ผูก `uxplay.exe` เข้ากับ Win32 Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) รับประกันว่าไม่มีโปรเซสค้างใน Task Manager แม้โปรแกรมจะปิดกะทันหัน
- **หน้าต่าง Unified Morphing Liquid Glass (Win32 Acrylic):**
  - ปรับความโปร่งใสกระจกได้ 4 ระดับแบบต่อเนื่องพร้อมหน้าต่างรวมศูนย์
- **เลือกการ์ดเครือข่าย (`LAN` / `Wi-Fi` / `VPN`) & Rust mDNS (`mdns-sd`):**
  - แก้ปัญหา iPhone มองไม่เห็นเครื่องเวลาเปิด VPN หรือมีการ์ดเน็ตหลายใบ
- **รองรับ 2 ภาษา ไทย / อังกฤษ เต็มรูปแบบ & คู่มือใช้งานในแอป:**
  - ตรวจจับภาษา Windows อัตโนมัติ, มีแท็บคู่มือในตัว และย้ายค่าตั้งค่า `settings.json` จาก `v1.4.1` ให้อัตโนมัติครบทั้ง PIN 4 หลัก, อัด MP4 และแคปภาพตัดขอบดำ

---

## [v1.4.1] — 2026-12-20
> **ยุค:** .NET 9 / WPF (เวอร์ชัน WPF สุดท้ายก่อนย้ายสู่ Rust) · **Tag:** [`v1.4.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.4.1) · **Commit:** `00bc48a` · **ตัวติดตั้ง:** `CastPlay-Setup-v1.4.1.exe` (`~119 MB`)

### ✨ ฟีเจอร์ใหม่ (What's New)
- **ระบบรหัสผ่าน PIN 4 หลัก (`0001`–`9999`):** ป้องกันคนอื่นแอบเชื่อมต่อพร้อมตัวเลือกจดจำอุปกรณ์ที่เชื่อถือได้ (*Remember Trusted Devices*)
- **บันทึกวิดีโอ MP4 แบบ Zero-CPU:** อัดสตรีม H.264/HEVC ลงโฟลเดอร์ `Videos\CastPlay` โดยตรงไม่กินแรง CPU เข้ารหัสซ้ำ
- **หมุนภาพวิดีโอ (`0° / 90° / 180° / 270°`) & ระบบกันหน้าจอพัก (`PowerSleepService`):** ป้องกันจอดับระหว่างพรีเซนต์หรือดูวิดีโอ
- **แสดงข้อมูลเพลงและหน้าปกอัลบั้ม (`NowPlayingInfo`):** สำหรับโหมดส่งเสียงอย่างเดียว (Audio-Only) โดยไม่รบกวนโหมดสะท้อนหน้าจอ
- **อัปเกรดแบรนด์และไอคอน `CastPlay`:** ปรับไอคอนความละเอียดสูงและตั้งชื่อใน Volume Mixer เป็น `CastPlay`

### 🛠️ รายการแก้ไขบั๊ก (What's Fixed)
- **แก้เสียงกระตุก / ล้นบัฟเฟอร์ในโหมด Realtime (`UxPlayService.cs`):** เลิกส่งพารามิเตอร์ `-vsync no` (ที่บังคับ `wasapi2sink sync=false` จนเสียงสะดุด) เปลี่ยนมาใช้ pre-buffer queue `45ms` และจูน WASAPI2 low-latency ที่ `0.12s`
- **แก้ TXT Record mDNS ชนกัน:** ให้ UxPlay `1.74` ประกาศ DNS-SD โดยตรงไม่ให้ชนกับตัวประกาศ C# ซ้อนกัน
- **ระบบลบโฟลเดอร์ชั่วคราวค้าง (`CleanupOrphanedSnapshotDirectories` / `MetadataDirectories`):** กวาดไฟล์ temp ที่อาจค้างหลังปิดโปรแกรม

---

## [v1.2.0 – v1.4.0] — 2026-12-08 ถึง 2026-12-20
> **ยุค:** .NET 9 / WPF *(เวอร์ชันรอยต่อที่เก็บไฟล์ติดตั้งไว้และรวมซอร์สเข้าสู่ `v1.4.1`)*

### ✨ เหตุการณ์สำคัญ
- **รีแบรนด์จาก `AirPlayReceiver` เป็น `CastPlay`:** เปลี่ยนชื่อแอป, ตัวติดตั้ง (`CastPlay-Setup-v1.2.0.exe` เป็นต้นไป) และหน้าตาแบรนด์ทั้งหมด
- **ลดขนาดแพ็กเกจตัวติดตั้ง:** ปรับปรุงการแพ็ก `.NET 9` และเอนจิน ลดขนาดลงจาก **`~143 MB`** (`v1.2.0`–`v1.2.1`) เหลือ **`~119 MB`** (`v1.3.0`–`v1.4.0`)
- **พัฒนาและทดสอบฟีเจอร์ยุค v1.4:** ทยอยสร้างและทดสอบ PIN, MP4 Recording, Video Rotation, PowerSleep และ Now Playing จนนิ่งใน `v1.4.1`

---

## [v1.1.3] — 2026-12-08
> **ยุค:** .NET 9 / WPF (`AirPlayReceiver`) · **Tag:** [`v1.1.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.3) · **Commit:** `beb829f`

### ✨ ฟีเจอร์ใหม่ & 🛠️ การแก้ไข
- **ภาพ Pause ความละเอียดสูงพร้อมตัดขอบดำอัตโนมัติ:** อัปเกรดระบบหยุดภาพชั่วคราวให้ใช้ท่อจับภาพความละเอียดสูงและตัดขอบดำแบบเดียวกับระบบ Screenshot
- **ปรับ `DisplayWindow` รองรับธีม Light/Dark:** แก้สีปุ่มและแถบควบคุมบนหน้าต่างแสดงวิดีโอให้เปลี่ยนตามธีม Windows ได้อย่างถูกต้อง

---

## [v1.1.2] — 2026-12-08
> **ยุค:** .NET 9 / WPF (`AirPlayReceiver`) · **Tag:** [`v1.1.2`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.2) · **Commit:** `59c73e1`

### ✨ ฟีเจอร์ใหม่ & 🛠️ การแก้ไข
- **ตัดขอบดำอัตโนมัติ (Auto-Crop Black Bars):** ตรวจจับและตัดขอบดำด้านข้าง/บนล่างของจอ iPhone/iPad ออกอัตโนมัติเมื่อกดแคปภาพ
- **แคปภาพความละเอียดสูง (High-Res Screenshot):** เก็บความคมชัดเต็มความละเอียดของสตรีม AirPlay แทนการแคปจากขนาดหน้าต่างที่ถูกย่อ

---

## [v1.1.1] — 2026-12-08
> **ยุค:** .NET 9 / WPF (`AirPlayReceiver`) · **Tag:** [`v1.1.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.1) · **Commit:** `c05156c`

### ✨ ฟีเจอร์ใหม่
- **โหมดหยุดภาพชั่วคราว (Pause Freeze-Frame):** กดค้างภาพบนหน้าจอแสดงผลไว้ชั่วคราวได้ทันที
- **ปุ่มแคปภาพลงโฟลเดอร์ `Downloads`:** กดปุ่มเดียวบันทึกภาพหน้าจอเป็นไฟล์ PNG ลงโฟลเดอร์ Downloads อัตโนมัติ

### 🛠️ รายการแก้ไขบั๊ก
- **แก้สีตัวอักษรบนการ์ดใน Dark Mode (`MainWindow.xaml`):** แก้ปัญหาตัวหนังสือสีเข้มจมกลืนไปกับพื้นหลังการ์ดเวลาเปิดโหมดมืด

---

## [v1.1.0] — 2026-12-07
> **ยุค:** .NET 9 / WPF (`AirPlayReceiver`) · **Tag:** [`v1.1.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.0) · **Commit:** `ce812ba`

### ✨ ฟีเจอร์ใหม่
- **ป้องกันการเปิดโปรแกรมซ้ำ (Single-Instance Guard):** ป้องกันพอร์ต AirPlay ชนกัน หากเปิดซ้ำจะสลับไปหน้าต่างเดิมทันที
- **ใส่แบรนด์ใน Windows Volume Mixer (`AudioSessionBrandingService.cs`):** แสดงชื่อแอปและไอคอนในตัวปรับเสียงของ Windows แทนชื่อโปรเซส `uxplay.exe`
- **System Tray Flyout สไตล์ Liquid Glass:** ปรับหน้าต่างป๊อปอัปตรงมุมขวาล่างให้โปร่งแสงสวยงามพร้อมปุ่มควบคุมด่วน
- **เพิ่มหน้า About Me:** แสดงข้อมูลผู้พัฒนาและเลขเวอร์ชันในหน้าต่างหลัก

### 🛠️ รายการแก้ไขบั๊ก
- **ปรับปรุงความเสถียรของ mDNS:** แก้ปัญหาการประกาศชื่อเครื่องและการเชื่อมต่อใหม่เมื่อเปลี่ยนเครือข่าย

---

## [v1.0.0] — 2026-12-06
> **ยุค:** .NET 9 / WPF (`AirPlayReceiver` — เวอร์ชันเริ่มต้น) · **Tag:** [`v1.0.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.0.0) · **Commit:** `91925e7` · **ตัวติดตั้ง:** `AirPlayReceiver-Setup.exe` (`~142 MB`)

### ✨ ฟีเจอร์รุ่นเปิดตัว
- **ตัวรับ AirPlay Screen Mirroring & Audio-Only สำหรับ Windows:** พัฒนาเวอร์ชันแรกด้วย **C# / .NET 9 / WPF** เชื่อมต่อกับเอนจิน **UxPlay + GStreamer**
- **หน้าต่างแสดงผลวิดีโอฝังเนทีฟ (`NativeVideoHost.cs`, `DisplayWindow.xaml`):** รองรับโหมดหน้าต่าง (Windowed), เต็มจอ (Full Screen) และปักหมุดทับหน้าต่างอื่น (Always on Top)
- **การตั้งค่าหลักและการบันทึกค่า (`AirPlaySettings.cs`, `SettingsService.cs`):** ตั้งชื่อเครื่อง, ความละเอียด (`1920×1080`), 60 FPS, เปิด/ปิด HEVC, โหมด Smooth Buffer, ล็อกพอร์ตคงที่, เปิดพร้อม Windows และธีม Light/Dark/System บันทึกลง `%LocalAppData%\AirPlayReceiver\settings.json`
- **ตัวตรวจสอบระบบ, mDNS และตัวติดตั้ง Inno Setup:** พร้อมตั้งค่า Windows Firewall ให้อัตโนมัติตอนติดตั้ง

---

<div align="center">
  <sub>ดูแลและพัฒนาโดย <b>By.Goichi24</b> · <a href="../README.th.md">กลับหน้าหลัก (README)</a> · <a href="PATCH_NOTES.md">Read in English</a></sub>
</div>
