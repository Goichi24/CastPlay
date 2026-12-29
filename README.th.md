<div align="center">

<a href="https://github.com/Goichi24/CastPlay/releases/latest/download/CastPlaySetup.exe">
  <img src="docs/hero-glass.svg" alt="CastPlay v1.7.5 — iOS 26 Liquid Glass Engine" width="100%" />
</a>

<br/><br/>

<a href="README.md">🇺🇸 English</a> &nbsp;&nbsp;·&nbsp;&nbsp; <b>🇹🇭 ภาษาไทย</b> &nbsp;&nbsp;·&nbsp;&nbsp; <a href="docs/PATCH_NOTES.th.md">📝 ประวัติการพัฒนา &amp; Patch Notes</a>

<br/><br/>

<a href="https://github.com/Goichi24/CastPlay/releases/latest/download/CastPlaySetup.exe">
  <img src="https://img.shields.io/badge/ดาวน์โหลด-CastPlay-059669?style=for-the-badge&logo=windows11&logoColor=white" alt="ดาวน์โหลด CastPlay" />
</a>
&nbsp;
<a href="#โครงสร้างระบบ">
  <img src="https://img.shields.io/badge/Engine-Native%20Rust%20%2B%20wgpu-15803d?style=for-the-badge&logo=rust&logoColor=white" alt="Native Rust + wgpu" />
</a>
&nbsp;
<a href="LICENSE">
  <img src="https://img.shields.io/badge/License-GPL--3.0-10b981?style=for-the-badge&logo=gnu&logoColor=white" alt="GPL-3.0 License" />
</a>

<br/><br/>

<a href="#จุดเด่นของ-castplay">จุดเด่น</a> &nbsp;·&nbsp;
<a href="#หน้าตาโปรแกรม">หน้าตาโปรแกรม</a> &nbsp;·&nbsp;
<a href="#วิธีใช้งาน">วิธีใช้งาน</a> &nbsp;·&nbsp;
<a href="#โครงสร้างระบบ">โครงสร้างระบบ</a> &nbsp;·&nbsp;
<a href="#วิวัฒนาการ">วิวัฒนาการ</a> &nbsp;·&nbsp;
<a href="docs/PATCH_NOTES.th.md">Patch Notes</a> &nbsp;·&nbsp;
<a href="#วิธี-build">วิธี Build</a>

</div>

<br/>

> พัฒนาโดย **[By.Goichi24](https://github.com/Goichi24)** เป็นโปรเจกต์ Portfolio นักศึกษา — วิวัฒนาการจาก **.NET 9 / WPF** (`v1.0–v1.4`) สู่ **Tauri v2** (`v1.5`) และล่าสุด **Native Rust + wgpu Liquid Glass แท้ 100% (`v1.7.5`)** ที่หักเหพื้นหลัง Windows จริงแบบเรียลไทม์ผ่าน **DXGI Desktop Duplication**, มุมโค้ง **28px และอนิเมชั่นหน้าต่างผ่าน DirectComposition**, ลากหน้าต่างลื่น **144Hz–240Hz**, ปรับแต่ง **แผ่นลากกระจกเล็ก & หยดน้ำแยกอิสระ**, สวิตช์เปิด-ปิด **เอฟเฟกต์กระจกและอนิเมชั่น**, โหมด **Smooth Buffer + Fast Realtime Mode**, **Rust mDNS** เลือกการ์ดเครือข่าย และ **Windows Job Objects**

<br/>

## จุดเด่นของ CastPlay

<div align="center">
  <img src="docs/features-glass-th.svg" alt="จุดเด่น CastPlay v1.6.3 ธีมกระจก iOS 26" width="100%" />
</div>

<br/>

## หน้าตาโปรแกรม

<div align="center">
  <img src="docs/screenshots/home-on-clear.jpg" alt="CastPlay กระจกใส ON" width="265" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/home-on-dark.jpg" alt="CastPlay กระจกเข้ม ON" width="265" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/home-off-th.jpg" alt="CastPlay ภาษาไทย OFF" width="265" />
</div>

<p align="center">
  <sub><b>กระจกใส (ON)</b> &nbsp;·&nbsp; <b>กระจกเข้ม (ON)</b> &nbsp;·&nbsp; <b>ภาษาไทย (OFF)</b></sub>
</p>

<br/>

<div align="center">
  <img src="docs/screenshots/settings.jpg" alt="หน้าตั้งค่า CastPlay" width="420" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/about.jpg" alt="หน้า About CastPlay" width="420" />
</div>

<p align="center">
  <sub><b>หน้า Settings</b> (ปรับความใสกระจก, ธีม, สี Accent, ภาษา, เลือกการ์ดเน็ต) &nbsp;·&nbsp; <b>หน้า About</b> (Auto-Updater, Diagnostic Report &amp; Release Notes)</sub>
</p>

<details>
<summary><b>ดูหน้าเครดิตโอเพนซอร์ส (Licenses)</b></summary>
<br/>
<div align="center">
  <img src="docs/screenshots/licenses.jpg" alt="หน้า Open Source Credits & Licenses" width="680" />
</div>
</details>

<br/>

## วิธีใช้งาน

1. ดาวน์โหลด **`CastPlaySetup.exe`** (~55.8 MB — **All-in-One Installer**) ได้ที่ **[ดาวน์โหลดทันที](https://github.com/Goichi24/CastPlay/releases/latest/download/CastPlaySetup.exe)** *(รวมตัวแอปและ Media Engine ไว้ในไฟล์เดียว ติดตั้งได้แม้ไม่มีอินเทอร์เน็ต ลงที่ `%LocalAppData%\Programs\CastPlay` และรองรับอัปเดตอัตโนมัติในแอป)*
2. เชื่อมต่อ **iPhone / iPad / Mac** และ **PC Windows** ให้อยู่ในวง **Wi-Fi / LAN เดียวกัน**
3. เปิด **CastPlay**, เลือกการ์ดเครือข่ายให้ตรง (`Wi-Fi`, `LAN` หรือ `VPN`) แล้วกด **ปุ่มกระจก Power Orb** ให้เป็น **ON**
4. บนอุปกรณ์ Apple เปิด **Control Center → Screen Mirroring (การสะท้อนหน้าจอ)** แล้วเลือกชื่อ CastPlay ของเครื่องคุณ
5. *(ถ้าเปิดใช้งานไว้)* กรอกรหัส **PIN 4 หลัก** ที่แสดงบนหน้าจอ

> [!NOTE]
> **หมายเหตุ SmartScreen:** โปรเจกต์นี้เป็นผลงาน Portfolio นักศึกษาที่ยังไม่มี Code Signing Certificate หาก Windows แสดงหน้าสีฟ้า *"Windows protected your PC"* ให้กด **More info (ข้อมูลเพิ่มเติม) → Run anyway (เรียกใช้ต่อไป)** เพื่อติดตั้งได้ทันที

<br/>

## โครงสร้างระบบ

<div align="center">
  <img src="docs/architecture-glass.svg" alt="โครงสร้างระบบ CastPlay v1.6.3 Native Rust" width="100%" />
</div>

<p align="center">
  <sub>การรัน <code>uxplay.exe</code> แยกเป็นโปรเซสลูกภายใต้ <b>Windows Job Object</b> ช่วยแยกขอบเขตระหว่างตัวแอป CastPlay กับเอนจิน GPL-3.0 ได้ชัดเจน และปิดโปรเซสลูกอัตโนมัติทุกครั้งที่ออกจากโปรแกรม</sub>
</p>

<br/>

## วิวัฒนาการ

<div align="center">
  <img src="docs/size-evolution.svg" alt="กราฟวิวัฒนาการขนาดตัวติดตั้ง CastPlay" width="100%" />
</div>

<br/>

| เวอร์ชัน | สถาปัตยกรรม | ขนาดตัวติดตั้ง | Patch Notes | Tag |
| :--- | :--- | :---: | :---: | :---: |
| **v1.0.0** | .NET 9 / WPF (`AirPlayReceiver`) | ~142 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v100--2026-12-06) | [`v1.0.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.0.0) |
| **v1.1.0 – v1.1.3** | .NET 9 / WPF (กันเปิดซ้อน, Volume Mixer, Pause & Auto-Crop Screenshot) | ~142 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v113--2026-12-08) | [`v1.1.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.0) – [`v1.1.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.3) |
| **v1.2.0 – v1.4.0** | .NET 9 / WPF (เปลี่ยนชื่อเป็น **CastPlay**) | ~119–143 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v120--v140--2026-12-08-ถง-2026-12-20) | Archive |
| **v1.4.1** | .NET 9 / WPF (เวอร์ชัน WPF สุดท้าย: PIN, อัด MP4, Now Playing) | ~119 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v141--2026-12-20) | [`v1.4.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.4.1) |
| **v1.5.0** | Rust + Tauri v2 + React (Job Objects, Rust mDNS, 2 ภาษา ไทย/อังกฤษ) | ~55.9 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v150--2026-12-22) | [`v1.5.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.5.0) |
| **v1.6.0** | Native Rust + wgpu Liquid Glass แท้ 100% (`rust-glass` + DXGI + Zero-UAC Updater) | 55.8 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v160--2026-12-25) | [`v1.6.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.0) |
| **v1.6.1** | Native Rust + wgpu (Zero-Wakeup Tray, รีใช้บัฟเฟอร์ DXGI และอัปเกรด Auto-Updater) | 55.8 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v161--2026-12-25) | [`v1.6.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.1) |
| **v1.6.2** | Native Rust + wgpu (รีลอนช์อัตโนมัติแบบ Seamless หลัง Silent Update, ย้ายลง `%LocalAppData%` และเก็บกวาดไฟล์ชั่วคราว) | 55.8 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v162--2026-12-25) | [`v1.6.2`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.2) |
| **v1.6.3** | Native Rust + wgpu (One-Click Web Installer, แก้ Cold-Boot ค้างขาว, ลากปรับขนาด 8 ทิศทาง & ปรับกระจก TabBar) | 55.8 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v163--2026-12-25) | [`v1.6.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.3) |
| **v1.6.5** | Native Rust + wgpu (สะท้อนพื้นหลังเรียลไทม์ขณะลาก/ย่อขยาย, ปรับขนาด Stream 8 ทิศทาง, Tray 2 ภาษา 100% & ส่ง Feedback ในแอป) | 55.8 MB | [อ่านเพิ่ม](docs/PATCH_NOTES.th.md#v165--2026-12-25) | [`v1.6.5`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.5) |
| **v1.6.55** | **มุมโค้ง 28px DirectComposition, ลาก Zero-Copy UV 144–240Hz, สปริงมอร์ฟ, แก้จอดำ VM/WARP & พื้นหลัง Obsidian Studio** | **55.8 MB** | [**อ่านเพิ่ม**](docs/PATCH_NOTES.th.md#v1655--2026-12-27) | [`v1.6.55`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.55) |

อ่าน **ประวัติการพัฒนา, Patch Notes และรายการแก้บั๊ก (What's Fixed)** อย่างละเอียดตั้งแต่เวอร์ชันแรกได้ที่ **[docs/PATCH_NOTES.th.md](docs/PATCH_NOTES.th.md)** ([English](docs/PATCH_NOTES.md)) หรือสรุปย่อใน **[CHANGELOG.md](CHANGELOG.md)**

<br/>

## วิธี Build

<details>
<summary><b>กดเพื่อดูสิ่งที่ต้องมีและคำสั่ง Build ด้วย Rust</b></summary>

- **Rust toolchain** (`rustup` 1.90+, MSVC build tools) — ไม่ต้องใช้ Node.js หรือ WebView2
- **[Inno Setup 6](https://jrsoftware.org/isinfo.php)** *(ตัวเลือกเสริมสำหรับสร้างตัวติดตั้ง `CastPlay-Setup-*.exe`)*
- ไฟล์เอนจินวางใน `publish/win-x64/engine/` (`uxplay.exe` + GStreamer DLLs) — ไม่ได้นำขึ้น Git

```bash
cargo run               # โหมดพัฒนา
cargo test              # รัน Unit & Lifecycle Tests
cargo build --release   # Build ใช้งานจริง (target/release/CastPlay.exe)
```

</details>

<br/>

## สัญญาอนุญาต

- **[GNU GPL v3.0](LICENSE)** · เครดิตโอเพนซอร์สครบทั้งหมด (**UxPlay**, **GStreamer**, **FFmpeg**, **rust-glass**, **wgpu**, **winit**, **tray-icon**, Rust crates) ดูได้ที่ **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)**
- *AirPlay เป็นเครื่องหมายการค้าจดทะเบียนของ Apple Inc. CastPlay เป็นโปรเจกต์ Portfolio นักศึกษาเพื่อการศึกษา*

<br/>

<div align="center">
  <sub>ออกแบบในสไตล์ <b>iOS 26 Liquid Glass</b> · Native Rust แท้ 100% · <b>By.Goichi24</b></sub>
</div>
