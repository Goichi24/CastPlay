<div align="center">

<img src="src/assets/castplay-logo.png" alt="CastPlay Logo" width="112" height="112" style="border-radius: 24px;" />

# CastPlay

### แอปสะท้อนหน้าจอไร้สาย (AirPlay) สำหรับ Windows 11

ตัวรับสัญญาณที่รองรับ AirPlay พัฒนาด้วย **Rust + Tauri v2 + React** และขับเคลื่อนด้วยเอนจินภาพ/เสียง **UxPlay + GStreamer D3D11**

<p>
  <a href="https://github.com/Goichi24/CastPlay/releases/latest">
    <img src="https://img.shields.io/badge/Release-v1.5.0-0A84FF?style=for-the-badge&logo=github" alt="Release v1.5.0" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2011%20x64-0078D6?style=for-the-badge&logo=windows11&logoColor=white" alt="Windows 11" />
  <img src="https://img.shields.io/badge/Backend-Rust%20%2B%20Tauri%20v2-DEA584?style=for-the-badge&logo=rust&logoColor=black" alt="Rust + Tauri v2" />
  <img src="https://img.shields.io/badge/Frontend-React%2018%20%2B%20TS-61DAFB?style=for-the-badge&logo=react&logoColor=black" alt="React 18" />
  <img src="https://img.shields.io/badge/License-GPL--3.0-2EA44F?style=for-the-badge" alt="GPL-3.0 License" />
</p>

<p>
  <a href="README.md">🇺🇸 English</a> &nbsp;|&nbsp; <b>🇹🇭 ภาษาไทย</b>
</p>

<p>
  <a href="#-ฟีเจอร์เด่น">ฟีเจอร์เด่น</a> •
  <a href="#-ดาวน์โหลดและติดตั้ง">ดาวน์โหลด</a> •
  <a href="#-วิธีใช้งาน">วิธีใช้งาน</a> •
  <a href="#-โครงสร้างระบบ-architecture">โครงสร้างระบบ</a> •
  <a href="#-วิวัฒนาการเวอร์ชัน-v100--v150">ประวัติเวอร์ชัน</a> •
  <a href="#-การ-build-จากซอร์สโค้ด">วิธี Build</a>
</p>

</div>

---

> **โปรเจกต์ Portfolio นักศึกษา โดย [By.Goichi24](https://github.com/Goichi24)** — แสดงการพัฒนาแอปเดสก์ท็อปแบบครบวงจร ทั้งการทำงานร่วมกับ Win32 / DWM Acrylic, ระบบเครือข่าย mDNS แบบเลือกการ์ดได้, Windows Job Objects และการยกเครื่องระบบจาก **.NET 9 / WPF** มาเป็น **Rust / Tauri v2**

---

## ✨ ฟีเจอร์เด่น

| ฟีเจอร์ | รายละเอียด |
| :--- | :--- |
| ⚡ **หลังบ้าน Rust + Tauri v2** | สถาปัตยกรรม **Tokio Async** แบบไม่บล็อกหน้าจอ พร้อม `Mutex`, debounce, `CancellationToken` และ **Windows Job Objects** ไม่เหลือโปรเซส `uxplay.exe` ค้าง |
| 🪟 **หน้าต่าง Liquid Glass แบบรวมเดียว** | ความโปร่งใส **Windows 11 Acrylic** ของจริง ขอบมนเนียนตา ปรับความใสได้อิสระ **4 ระดับ** พร้อมป้ายสถานะ `ON / OFF` ชัดเจน |
| 📡 **เลือกการ์ดเครือข่าย mDNS ได้เอง** | รองรับการผูกตรงกับ `LAN` / `Wi-Fi` / `VPN` (เช่น Radmin VPN) เพื่อให้อุปกรณ์มองเห็นกันง่ายขึ้น |
| 🎬 **ถอดรหัสภาพด้วย GPU** | ใช้เอนจิน **UxPlay + GStreamer D3D11** รองรับ H.264/H.265, **อัดวิดีโอ MP4 แบบ Zero-CPU** และ **แคปหน้าจอ Auto-Crop** |
| 🔐 **รหัส PIN 4 หลัก** | ป้องกันคนอื่นในวงเน็ตเดียวกันเผลอกดสะท้อนหน้าจอเข้ามา |
| 🇹🇭 / 🇬🇧 **รองรับ 2 ภาษา** | ไทย / อังกฤษ ตรวจจับภาษา Windows อัตโนมัติ พร้อมหน้าคู่มือวิธีใช้งานในตัว |
| 🔊 **System Tray & Volume Mixer** | เมนูลัด Liquid Glass ตรงมุมขวาล่าง พร้อมชื่อและไอคอน CastPlay ใน Volume Mixer |
| 🪶 **ไฟล์เล็กลงกว่า 61%** | ขนาดตัวติดตั้งลดลงจาก **~142 MB** (`v1.0.0`, .NET 9 WPF) เหลือเพียง **~55 MB** (`v1.5.0`, Rust + Tauri v2) |

---

## 📸 ภาพหน้าจอตัวอย่าง

> _หมายเหตุ: สามารถนำภาพหน้าจอจริงมาวางในโฟลเดอร์ `docs/` (เช่น `docs/main-window.png`, `docs/tray-flyout.png`) แล้วเปิดคอมเมนต์ด้านล่างเพื่อโชว์ภาพในหน้า Repo ได้เลยครับ_

<!--
<div align="center">
  <img src="docs/main-window.png" alt="CastPlay Main Window" width="360" />
  &nbsp;&nbsp;
  <img src="docs/tray-flyout.png" alt="CastPlay Tray Flyout" width="260" />
</div>
-->

---

## 📥 ดาวน์โหลดและติดตั้ง

1. ไปที่หน้า **[Latest Release (v1.5.0)](https://github.com/Goichi24/CastPlay/releases/latest)**
2. ดาวน์โหลดไฟล์ **`CastPlay-Setup-v1.5.0.exe`** (~55 MB)
3. เปิดติดตั้งตามปกติ (ตัวติดตั้งจะตั้งค่ากฎ Windows Firewall สำหรับ AirPlay ให้อัตโนมัติ)

> **⚠️ หมายเหตุเรื่อง Windows SmartScreen**  
> CastPlay เป็นโปรเจกต์ Portfolio นักศึกษาที่ **ยังไม่ได้ใส่ลายเซ็นดิจิทัล (Code Signing Certificate)** หาก Windows ขึ้นหน้าสีฟ้าว่า *"Windows protected your PC"*:
> 1. กด **More info** (*ข้อมูลเพิ่มเติม*)
> 2. กด **Run anyway** (*เรียกใช้ต่อไป*)
>
> *(ไฟล์เวอร์ชัน `v1.5.0` ได้ถูกส่งไปให้ Microsoft Security Intelligence ตรวจสอบความปลอดภัยเรียบร้อยแล้ว)*

---

## 📖 วิธีใช้งาน

1. เชื่อมต่อ **iPhone / iPad / Mac** และ **PC Windows** ให้อยู่ในวง **Wi-Fi / LAN เดียวกัน**
2. เปิดโปรแกรม **CastPlay** (และเลือกการ์ดเครือข่ายให้ตรงหากใช้ LAN / Radmin VPN)
3. กดเปิดรับสัญญาณให้สถานะเป็น **ON** (หรือเปิดจากไอคอนมุมขวาล่าง **System Tray**)
4. บนอุปกรณ์ Apple เปิด **Control Center → Screen Mirroring (การสะท้อนหน้าจอ)** แล้วเลือกชื่อ CastPlay ของเครื่องคุณ
5. *(ถ้าตั้งค่าไว้)* กรอกรหัส **PIN 4 หลัก** ที่แสดงบนหน้าจอเพื่อเริ่มสะท้อนหน้าจอ

---

## 🏗️ โครงสร้างระบบ (Architecture)

```mermaid
flowchart TB
    subgraph UI["Frontend UI (WebView2)"]
        Main["หน้าต่างหลัก<br/>index.html (React 18 + Liquid Glass)"]
        Tray["Tray Flyout<br/>tray.html (เมนูลัด)"]
    end

    subgraph Core["CastPlay Core (Rust + Tauri v2)"]
        Coord["Coordinator & Commands<br/>(Tokio Async + CancellationToken)"]
        MDNS["mDNS Broadcaster<br/>(mdns-sd, เลือกการ์ดเน็ตได้)"]
        Win32["Win32 Integration<br/>(DWM Acrylic • Job Objects • WASAPI2)"]
    end

    subgraph Engine["External Media Engine (engine/)"]
        UxPlay["uxplay.exe (GPL-3.0)"]
        GSt["GStreamer D3D11 + WASAPI2"]
    end

    UI <-->|"Tauri IPC"| Coord
    Coord --> MDNS
    Coord --> Win32
    Coord -->|"Supervised Child Process"| UxPlay
    UxPlay --> GSt
```

การแยก `uxplay.exe` ออกมาเป็น **โปรเซสลูกภายนอก** ที่ควบคุมด้วย **Windows Job Object** ช่วยแยกขอบเขตระหว่างตัวแอป CastPlay กับเอนจิน GPL-3.0 ได้ชัดเจน และมั่นใจได้ว่าจะถูกปิดอัตโนมัติทุกครั้งเมื่อออกจากโปรแกรม

---

## 📈 วิวัฒนาการเวอร์ชัน (`v1.0.0` → `v1.5.0`)

ดูรายละเอียดทั้งหมดได้ที่ **[CHANGELOG.md](CHANGELOG.md)**

| เวอร์ชัน | เทคโนโลยีหลัก | ขนาดตัวติดตั้ง | Git Tag |
| :--- | :--- | :---: | :---: |
| **v1.0.0** | .NET 9 / WPF (`AirPlayReceiver`) | ~142 MB | [`v1.0.0`](https://github.com/Goichi24/CastPlay/tree/v1.0.0) |
| **v1.1.0 – v1.1.3** | .NET 9 / WPF | ~142 MB | [`v1.1.0`](https://github.com/Goichi24/CastPlay/tree/v1.1.0) – [`v1.1.3`](https://github.com/Goichi24/CastPlay/tree/v1.1.3) |
| **v1.2.0 – v1.2.1** | .NET 9 / WPF (เปลี่ยนชื่อเป็น **CastPlay**) | ~142–143 MB | เก็บไฟล์ติดตั้งแยก |
| **v1.3.0 – v1.4.0** | .NET 9 / WPF | ~119 MB | เก็บไฟล์ติดตั้งแยก |
| **v1.4.1** | .NET 9 / WPF (เวอร์ชันสุดท้ายก่อนย้ายระบบ) | ~119 MB | [`v1.4.1`](https://github.com/Goichi24/CastPlay/tree/v1.4.1) |
| **v1.5.0** | **Rust + Tauri v2 + React + TypeScript** | **~55 MB** | [`v1.5.0`](https://github.com/Goichi24/CastPlay/tree/v1.5.0) |

---

## 🛠️ การ Build จากซอร์สโค้ด

<details>
<summary><b>คลิกเพื่อดูสิ่งที่ต้องติดตั้งและคำสั่ง Build</b></summary>

### สิ่งที่ต้องมี
- **Node.js** (LTS) และ `npm`
- **Rust toolchain** (`rustup`, MSVC build tools)
- **WebView2 Runtime** (ติดตั้งมากับ Windows 11 อยู่แล้ว)
- **[Inno Setup 6](https://jrsoftware.org/isinfo.php)** *(เผื่อต้องการสร้างไฟล์ติดตั้ง `.exe`)*
- ไฟล์เอนจินภายนอกวางไว้ที่ `publish/win-x64/engine/` (`uxplay.exe` + ไฟล์ DLL ของ GStreamer) — ไม่ได้นำขึ้น Git เพื่อไม่ให้ Repo ใหญ่เกินไป

### คำสั่ง
```bash
# ติดตั้ง dependencies ฝั่ง Frontend
npm install

# รันโหมดพัฒนา (Dev)
npm run tauri dev

# Build ไฟล์ใช้งานจริง (Production)
npm run tauri build
```

</details>

---

## ⚖️ สัญญาอนุญาตและเครดิต Open Source

- เผยแพร่ภายใต้สัญญาอนุญาต **[GNU General Public License v3.0 (GPL-3.0)](LICENSE)**
- ดูรายชื่อและเครดิตซอฟต์แวร์โอเพนซอร์สทั้งหมด (**UxPlay**, **GStreamer**, **FFmpeg**, **Tauri v2**, **React**, และ Rust crates) ได้ที่ **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)**
- *AirPlay เป็นเครื่องหมายการค้าของ Apple Inc. โปรเจกต์ CastPlay เป็นผลงาน Portfolio เพื่อการศึกษา ไม่ได้มีส่วนเกี่ยวข้องหรือได้รับการรับรองจาก Apple Inc.*

---

<div align="center">
  <sub>Made with ❤️ by <b>By.Goichi24</b></sub>
</div>
