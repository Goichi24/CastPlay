# คู่มือเปลี่ยนโลโก้ CastPlay (Logo Replacement Guide)

CastPlay v1.5.0 ใช้ **Placeholder Asset กลางจุดเดียว** เชื่อมต่อกันทุกส่วนของแอปพลิเคชัน เมื่อได้โลโก้จริงแล้ว สามารถแทนที่ไฟล์ต่อไปนี้ได้ทันที **โดยไม่ต้องแก้ไขโค้ดใดๆ**:

## 1. โลโก้ภายใน UI (Titlebar, Tray Flyout, About Me)
| ไฟล์ | คำอธิบาย |
| --- | --- |
| `src/assets/logo-placeholder.svg` | ไฟล์ SVG หลักที่ใช้แสดงใน Custom Titlebar, System Tray Flyout และหน้า About Me (แนะนำสัดส่วน `1:1`, `viewBox="0 0 128 128"`) |

## 2. ไอคอนระดับระบบปฏิบัติการ Windows (App Icon, System Tray, Volume Mixer, Inno Setup)
| ไฟล์ | คำอธิบาย |
| --- | --- |
| `src-tauri/icons/icon.ico` | ไอคอนหลักของ `CastPlay.exe`, System Tray Icon, Windows Volume Mixer (`AudioSessionBrandingService`) และ Inno Setup Installer (`installer/AirPlayReceiver.iss`) — แนะนำ multi-size `16/32/48/64/128/256` px |
| `src-tauri/icons/icon.png` | ไอคอน PNG ความละเอียดสูง (`512x512` px) สำหรับ Tauri bundle |
| `src-tauri/icons/32x32.png` | ไอคอนขนาด `32x32` px |
| `src-tauri/icons/128x128.png` | ไอคอนขนาด `128x128` px |
| `src-tauri/icons/128x128@2x.png` | ไอคอนขนาด `256x256` px |

> **เคล็ดลับ**: หากมีไฟล์ PNG ความละเอียดสูง `1024x1024` เพียงไฟล์เดียว สามารถสั่งรัน `npx tauri icon path/to/new-logo.png` เพื่อสร้างชุดไฟล์ใน `src-tauri/icons/` ทั้งหมดให้อัตโนมัติได้ทันที
