<div align="center">

<img src="docs/hero-glass.svg" alt="CastPlay — Liquid Glass Edition" width="100%" />

<br/><br/>

<a href="README.md">🇺🇸 English</a> &nbsp;&nbsp;·&nbsp;&nbsp; <b>🇹🇭 ภาษาไทย</b>

<br/>

<a href="https://github.com/Goichi24/CastPlay/releases/latest"><b>ดาวน์โหลด v1.6.0</b></a> &nbsp;•&nbsp;
<a href="#หน้าตาโปรแกรม">หน้าตาโปรแกรม</a> &nbsp;•&nbsp;
<a href="#วิธีใช้งาน">วิธีใช้งาน</a> &nbsp;•&nbsp;
<a href="#โครงสร้างระบบ">โครงสร้างระบบ</a> &nbsp;•&nbsp;
<a href="#วิวัฒนาการ">วิวัฒนาการ</a> &nbsp;•&nbsp;
<a href="#วิธี-build">วิธี Build</a>

</div>

---

> พัฒนาโดย **[By.Goichi24](https://github.com/Goichi24)** เป็นโปรเจกต์ Portfolio นักศึกษา — ศึกษาการทำงานกับ **Windows 11 Win32 Acrylic**, ระบบ **Rust mDNS** แบบเลือกการ์ดเครือข่าย, **Windows Job Objects** และการยกเครื่องทั้งหมดจาก **.NET 9 / WPF** มาเป็น **Rust + Tauri v2**

<br/>

## หน้าตาโปรแกรม

<div align="center">
  <img src="docs/screenshots/home-on-clear.jpg" alt="CastPlay กระจกใส ON" width="260" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/home-on-dark.jpg" alt="CastPlay กระจกเข้ม ON" width="260" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/home-off-th.jpg" alt="CastPlay ภาษาไทย OFF" width="260" />
</div>

<p align="center">
  <sub>ภาพจริงจาก CastPlay v1.5.0 บน Windows 11 — <b>กระจกใส (ON)</b> · <b>กระจกเข้ม (ON)</b> · <b>ภาษาไทย (OFF)</b></sub>
</p>

<br/>

<div align="center">
  <img src="docs/screenshots/settings.jpg" alt="หน้าตั้งค่า CastPlay" width="420" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/about.jpg" alt="หน้า About CastPlay" width="420" />
</div>

<p align="center">
  <sub><b>หน้า Settings</b> (ปรับความใส 4 ระดับ, ธีมกระจก, สี Accent, ภาษา, เลือกการ์ดเน็ต) · <b>หน้า About</b> (Tech Stack & Release Notes)</sub>
</p>

<details>
<summary><b>ดูหน้าเครดิตโอเพนซอร์ส (Licenses)</b></summary>
<br/>
<div align="center">
  <img src="docs/screenshots/licenses.jpg" alt="หน้า Open Source Credits & Licenses" width="680" />
</div>
</details>

<br/>

| | จุดเด่นของ CastPlay |
| :--- | :--- |
| **Liquid Glass** | ความโปร่งใส **Windows 11 Acrylic** ของจริง ปรับความใสได้อิสระ **4 ระดับ** ขอบมนเนียนตา |
| **Rust Core** | หลังบ้าน **Tokio Async** พร้อม `CancellationToken`, debounce และ **Windows Job Objects** ไม่เหลือโปรเซส `uxplay.exe` ค้าง |
| **mDNS เลือกการ์ดได้** | ผูกการกระจายสัญญาณตรงกับ `Wi-Fi`, `LAN` หรือ `VPN` (เช่น Radmin VPN) |
| **เอนจินภาพ GPU** | **UxPlay + GStreamer D3D11** รองรับ H.264/H.265, **อัดวิดีโอ MP4 แบบ Zero-CPU** และ **แคปหน้าจอ Auto-Crop** |
| **เสียง & หลายหน้าจอ** | ปุ่ม **Mute & Volume Slider (WASAPI2)** ซิงก์ระหว่างหน้าหลักกับ Tray Flyout, **เลือกจอมอนิเตอร์แสดงผล**, และ **จำตำแหน่งหน้าต่างล่าสุด** (กันหน้าต่างหลุดจอ) |
| **สถานะสด & แจ้งเตือน** | ตัวนับเวลาเชื่อมต่อ + ป้าย **`REC mm:ss`**, **แจ้งเตือน/เสียงตอนเชื่อมต่อ-หลุด**, **ประวัติอุปกรณ์ล่าสุด 10 เครื่อง**, และ **คัดลอก Diagnostic Log** ในคลิกเดียว |
| **Auto-Updater (ไม่ติด UAC)** | เช็กอัปเดตสไตล์ Discord ตรวจ **SHA-256** ทุกครั้ง อัปเดตตัวเองใน `%LocalAppData%\Programs\CastPlay` พร้อมโหมด **กันคอม Sleep เฉพาะตอน Mirror จริง** |
| **ความปลอดภัย & ภาษา** | ตั้ง **PIN 4 หลัก** ได้ + รองรับ **ไทย / อังกฤษ** ตรวจจับภาษา Windows อัตโนมัติ |

<br/>

## ดาวน์โหลด & SmartScreen

1. ดาวน์โหลด **`CastPlay-Setup-v1.6.0.exe`** (~55 MB) จากหน้า **[Releases](https://github.com/Goichi24/CastPlay/releases/latest)**
2. เปิดติดตั้งตามปกติ — ตัวติดตั้งตั้งค่ากฎ Windows Firewall ให้อัตโนมัติ

> **หมายเหตุ SmartScreen:** โปรเจกต์นี้เป็นผลงาน Portfolio นักศึกษาที่ยังไม่มี Code Signing Certificate หากขึ้นหน้าสีฟ้า *"Windows protected your PC"* ให้กด **More info (ข้อมูลเพิ่มเติม) → Run anyway (เรียกใช้ต่อไป)** เพื่อติดตั้งได้ทันที *(ส่งไฟล์ให้ Microsoft Security Intelligence ตรวจสอบความปลอดภัยแล้ว)*

<br/>

## วิธีใช้งาน

1. เชื่อมต่อ **iPhone / iPad / Mac** และ **PC Windows** ให้อยู่ในวง **Wi-Fi / LAN เดียวกัน**
2. เปิด **CastPlay** และเลือกการ์ดเครือข่ายให้ตรง (`Wi-Fi`, `LAN` หรือ `VPN`)
3. กด **ปุ่มกลมกลางจอ (Power Orb)** ให้เป็น **ON** (หรือเปิดจาก **System Tray** มุมขวาล่าง)
4. บนอุปกรณ์ Apple เปิด **Control Center → Screen Mirroring (การสะท้อนหน้าจอ)** แล้วเลือกชื่อ CastPlay ของเครื่องคุณ
5. *(ถ้าตั้งค่าไว้)* กรอกรหัส **PIN 4 หลัก** ที่แสดงบนหน้าจอ

<br/>

## โครงสร้างระบบ

<div align="center">
  <img src="docs/architecture-glass.svg" alt="โครงสร้างระบบ CastPlay" width="100%" />
</div>

การรัน `uxplay.exe` แยกเป็น **โปรเซสลูกภายนอก** ที่ดูแลด้วย Windows Job Object ช่วยแยกขอบเขตระหว่างตัวแอป CastPlay กับเอนจิน GPL-3.0 ได้ชัดเจน และปิดอัตโนมัติทุกครั้งที่ออกจากโปรแกรม

<br/>

## วิวัฒนาการ

<div align="center">
  <img src="docs/size-evolution.svg" alt="กราฟขนาดตัวติดตั้งแต่ละเวอร์ชัน" width="100%" />
</div>

<br/>

| เวอร์ชัน | เทคโนโลยี | ขนาดตัวติดตั้ง | Tag |
| :--- | :--- | :---: | :---: |
| **v1.0.0** | .NET 9 / WPF (`AirPlayReceiver`) | ~142 MB | [`v1.0.0`](https://github.com/Goichi24/CastPlay/tree/v1.0.0) |
| **v1.1.0 – v1.1.3** | .NET 9 / WPF | ~142 MB | [`v1.1.0`](https://github.com/Goichi24/CastPlay/tree/v1.1.0) – [`v1.1.3`](https://github.com/Goichi24/CastPlay/tree/v1.1.3) |
| **v1.2.0 – v1.2.1** | .NET 9 / WPF (เปลี่ยนชื่อเป็น **CastPlay**) | ~142–143 MB | เก็บไฟล์ติดตั้งแยก |
| **v1.3.0 – v1.4.0** | .NET 9 / WPF | ~119 MB | เก็บไฟล์ติดตั้งแยก |
| **v1.4.1** | .NET 9 / WPF (เวอร์ชันสุดท้ายก่อนย้ายระบบ) | ~119 MB | [`v1.4.1`](https://github.com/Goichi24/CastPlay/tree/v1.4.1) |
| **v1.5.0** | **Rust + Tauri v2 + React** | **~55 MB** | [`v1.5.0`](https://github.com/Goichi24/CastPlay/tree/v1.5.0) |

ดูประวัติเต็มได้ที่ **[CHANGELOG.md](CHANGELOG.md)**

<br/>

## วิธี Build

<details>
<summary><b>กดเพื่อดูสิ่งที่ต้องมีและคำสั่ง Build</b></summary>

- **Node.js** (LTS) & `npm`
- **Rust toolchain** (`rustup`, MSVC build tools)
- **WebView2 Runtime** (มีมากับ Windows 11 อยู่แล้ว)
- **[Inno Setup 6](https://jrsoftware.org/isinfo.php)** *(ตัวเลือกเสริมสำหรับสร้างตัวติดตั้ง)*
- ไฟล์เอนจินวางใน `publish/win-x64/engine/` (`uxplay.exe` + GStreamer DLLs) — ไม่ได้นำขึ้น Git

```bash
npm install
npm run tauri dev     # โหมดพัฒนา
npm run tauri build   # Build ใช้งานจริง
```

</details>

<br/>

## สัญญาอนุญาต

- **[GNU GPL v3.0](LICENSE)** · เครดิตโอเพนซอร์ส (**UxPlay**, **GStreamer**, **FFmpeg**, **Tauri v2**, **React**, Rust crates) ดูได้ที่ **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)**
- *AirPlay เป็นเครื่องหมายการค้าของ Apple Inc. CastPlay เป็นโปรเจกต์ Portfolio เพื่อการศึกษา*

<div align="center">
  <sub>Designed as a Liquid Glass showcase · <b>By.Goichi24</b></sub>
</div>
