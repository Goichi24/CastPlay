import { EffectiveLang } from "./types";

export interface UIStrings {
  // Window & Main
  minimize: string;
  resizeReset: string;
  hideToTray: string;
  powerAria: string;
  settingsBtnTitle: string;
  back: string;
  backToStream: string;
  goToSystem: string;

  // Status hover text
  connectedTo: (name: string) => string;
  connectedGeneric: string;
  starting: string;
  waitingReady: (name: string) => string;
  statusError: string;
  engineMissingHint: string;
  statusOff: (name: string) => string;

  // Stream Control Bar
  pause: string;
  resume: string;
  mute: string;
  unmute: string;
  streamVolumeLabel: string;
  screenshot: string;
  pinTooltip: string;
  fullscreenTooltip: string;
  pausedBanner: string;
  resumeShortcut: string;
  screenshotShortcut: string;
  connectingVideo: string;
  shortcutsLine: string;
  fsHint: string;
  savedScreenshotToast: (w: number, h: number) => string;
  saveScreenshotError: (err: string) => string;
  pinnedToast: string;
  unpinnedToast: string;
  copiedLogsToast: string;
  copiedDiagReportToast: string;
  copyLogsFailedToast: string;
  saveSettingsError: (err: string) => string;
  saveScreenshotDialogTitle: string;

  // Gear Tabs
  tabSettings: string;
  tabGuide: string;
  tabSystem: string;
  tabAbout: string;
  tabLicenses: string;

  // Settings Tab
  deviceNameTitle: string;
  deviceNameDesc: string;
  networkTitle: string;
  networkDesc: string;
  networkAuto: string;
  displayModeTitle: string;
  displayModeDesc: string;
  targetMonitorTitle: string;
  targetMonitorDesc: string;
  targetMonitorAuto: string;
  targetMonitorPrimaryTag: string;
  resolutionTitle: string;
  resolutionDesc: string;
  fpsTitle: string;
  fpsDesc: string;
  smoothTitle: string;
  smoothDesc: string;
  hevcTitle: string;
  hevcDesc: string;
  sleepTitle: string;
  sleepDesc: string;
  pinTitle: string;
  pinDesc: string;
  pinInputTitle: string;
  pinInvalidWarn: string;
  pinValidOk: string;
  trustedTitle: string;
  trustedDesc: string;
  mp4Title: string;
  mp4Desc: string;
  openFolder: string;
  notifTitle: string;
  notifDesc: string;
  notifSoundTitle: string;
  notifSoundDesc: string;
  recentDevicesTitle: string;
  recentDevicesDesc: string;
  recentDevicesEmpty: string;
  recentDevicesClear: string;
  recentDevicesClearedToast: string;
  recentDevicesTimes: (n: number) => string;
  alwaysOnTopTitle: string;
  alwaysOnTopDesc: string;
  fixedPortsTitle: string;
  fixedPortsDesc: string;
  startupTitle: string;
  startupDesc: string;
  autoStartTitle: string;
  autoStartDesc: string;
  themeTitle: string;
  themeDesc: string;
  accentTitle: string;
  accentDesc: string;
  accentSystem: string;
  accentCustomPickerTitle: string;
  accentPaste: string;
  accentCopy: string;
  accentCopiedToast: (hex: string) => string;
  accentInvalidHex: string;
  opacityTitle: string;
  opacityDesc: string;
  opacityClear: string;
  opacityNormal: string;
  opacityFrosted: string;
  opacitySolid: string;
  languageTitle: string;
  languageDesc: string;
  languageAuto: string;
  languageTh: string;
  languageEn: string;

  // Guide Tab
  guideTitle: string;
  guideSubtitle: string;
  guideStepsTitle: string;
  guideSteps: { title: string; desc: string }[];
  guideControlsTitle: string;
  guideControls: { key: string; label: string; desc: string }[];
  guideTipsTitle: string;
  guideTips: string[];

  // System Tab
  sysEngineTitle: string;
  sysReady: string;
  sysMissing: string;
  sysMissingDesc: string;
  sysAutoDownload: string;
  sysBrowse: string;
  sysBrowseTitle: string;
  sysMdnsTitle: string;
  sysMdnsBonjourActive: string;
  sysMdnsBuiltinActive: string;
  sysBonjourBtn: string;
  sysFirewallTitle: string;
  sysFirewallBtn: string;
  sysRefreshBtn: string;
  sysLogsTitle: string;
  sysCopy: string;
  sysClear: string;
  sysLogsEmpty: string;

  // About & Licenses
  aboutSubtitle: string;
  aboutDesc: string;
  aboutAuthorLabel: string;
  aboutTechTitle: string;
  aboutReleaseTitle: string;
  aboutReleaseNotes: string[];
  diagTitle: string;
  diagDesc: string;
  diagCopyBtn: string;
  diagShowLogs: string;
  diagHideLogs: string;
  updaterTitle: string;
  updaterDesc: string;
  updaterCheckBtn: string;
  updaterChecking: string;
  updaterUpToDate: (v: string) => string;
  updaterAvailable: (v: string) => string;
  updaterInstallNow: string;
  updaterLater: string;
  updaterOffline: string;
  updaterAutoCheckTitle: string;
  licensesTitle: string;
  licensesSubtitle: string;

  // Tray Flyout
  trayStart: string;
  trayStop: string;
  trayOpenMain: string;
  trayExit: string;
}

const TH: UIStrings = {
  minimize: "ย่อหน้าต่าง",
  resizeReset: "ขยาย / รีเซ็ตขนาดหน้าต่าง",
  hideToTray: "ซ่อนลง System Tray",
  powerAria: "เปิดหรือปิดรับสัญญาณ AirPlay",
  settingsBtnTitle: "ตั้งค่าและวิธีใช้งาน",
  back: "ย้อนกลับ",
  backToStream: "กลับไปหน้าจอสตรีม",
  goToSystem: "ไปตั้งค่าระบบ",

  connectedTo: (name) => `เชื่อมต่อกับ ${name}`,
  connectedGeneric: "กำลังเชื่อมต่อ AirPlay",
  starting: "กำลังเริ่มต้นรับสัญญาณ...",
  waitingReady: (name) => `พร้อมรับสัญญาณ: ${name}`,
  statusError: "เกิดข้อผิดพลาด — ตรวจสอบที่ไอคอนเฟือง",
  engineMissingHint: "ยังไม่พบ uxplay.exe — กดเฟืองเพื่อติดตั้ง",
  statusOff: (name) => `ปิดอยู่ • ${name}`,

  pause: "หยุดภาพ",
  resume: "เล่นต่อ",
  mute: "ปิดเสียง",
  unmute: "เปิดเสียง",
  streamVolumeLabel: "ระดับเสียงสตรีม",
  screenshot: "แคปภาพ",
  pinTooltip: "ปักหมุดหน้าต่างด้านบนเสมอ (Always on Top)",
  fullscreenTooltip: "เต็มหน้าจอ (F11)",
  pausedBanner: "หยุดภาพชั่วคราว (ยังเชื่อมต่อ AirPlay อยู่)",
  resumeShortcut: "เล่นต่อ (Space)",
  screenshotShortcut: "แคปภาพ (S)",
  connectingVideo: "กำลังเชื่อมต่อภาพจาก iPhone / iPad...",
  shortcutsLine: "Space: หยุดภาพ • S: แคปภาพ • F11: เต็มหน้าจอ",
  fsHint: "Space: หยุดภาพ • S: แคปภาพ • Esc / F11 ออกเต็มหน้าจอ",
  savedScreenshotToast: (w, h) => `บันทึกภาพแล้ว (${w}×${h})`,
  saveScreenshotError: (err) => `ไม่สามารถบันทึกภาพได้: ${err}`,
  pinnedToast: "ปักหมุดหน้าต่างด้านบนแล้ว",
  unpinnedToast: "ยกเลิกปักหมุดด้านบนแล้ว",
  copiedLogsToast: "คัดลอก Log ไปยังคลิปบอร์ดแล้ว",
  copiedDiagReportToast: "คัดลอก Diagnostic Log ไปยังคลิปบอร์ดแล้ว",
  copyLogsFailedToast: "ไม่สามารถคัดลอก Log ได้",
  saveSettingsError: (err) => `บันทึกการตั้งค่าไม่สำเร็จ: ${err}`,
  saveScreenshotDialogTitle: "บันทึกภาพแคปหน้าจอ CastPlay",

  tabSettings: "ตั้งค่า",
  tabGuide: "วิธีใช้งาน",
  tabSystem: "ติดตั้งและระบบ",
  tabAbout: "เกี่ยวกับ",
  tabLicenses: "โอเพนซอร์ส",

  deviceNameTitle: "ชื่ออุปกรณ์ AirPlay",
  deviceNameDesc: "ชื่อที่จะปรากฏในรายการ Screen Mirroring บน iPhone และ iPad",
  networkTitle: "เครือข่ายที่ใช้เชื่อมต่อ (Network Interface)",
  networkDesc: "เลือกการ์ดเครือข่ายเองได้ (เช่น LAN/Wi-Fi หรือ Radmin VPN) หากไม่เลือก ระบบจะใช้ LAN/Wi-Fi จริงอัตโนมัติ",
  networkAuto: "อัตโนมัติ (แนะนำ: LAN / Wi-Fi จริง)",
  displayModeTitle: "รูปแบบหน้าต่างแสดงภาพ (Display Mode)",
  displayModeDesc: "สลับได้ทันทีขณะเชื่อมต่อ หรือกด F11 / Esc",
  targetMonitorTitle: "หน้าจอมอนิเตอร์แสดงผล (Target Monitor)",
  targetMonitorDesc: "เลือกจอที่จะเปิดหน้าต่าง Mirror หรือ Fullscreen (ค่าเริ่มต้นใช้จอหลัก)",
  targetMonitorAuto: "อัตโนมัติ (จอหลัก)",
  targetMonitorPrimaryTag: "จอหลัก",
  resolutionTitle: "ความละเอียดภาพ (Resolution)",
  resolutionDesc: "ความละเอียดสูงสุดที่แจ้งให้ iPhone / iPad ส่งภาพเข้ามา",
  fpsTitle: "เฟรมเรต (FPS)",
  fpsDesc: "แนะนำ 60 FPS เพื่อความลื่นไหลสูงสุด",
  smoothTitle: "โหมดความลื่นไหลแบบ TV (Smooth Buffer)",
  smoothDesc: "เปิด = เสียงและวิดีโอลื่นนิ่งไม่กระตุก | ปิด = ตอบสนองไวแบบ Realtime",
  hevcTitle: "รองรับวิดีโอ H.265 / HEVC",
  hevcDesc: "ภาพคมชัดระดับ 4K และใช้แบนด์วิดท์ Wi-Fi น้อยลง",
  sleepTitle: "ป้องกันหน้าจอคอมดับเฉพาะตอน Mirror (Smart Screen Sleep)",
  sleepDesc: "กันจอดับ/เครื่องหลับเฉพาะเมื่อมีอุปกรณ์ Apple เชื่อมต่ออยู่จริง (ตอนเปิดรอสแตนด์บายปล่อย Windows หลับตามปกติ)",
  pinTitle: "รหัส PIN 4 หลัก (Access PIN)",
  pinDesc: "ต้องกรอกรหัส 4 หลักบน iPhone / iPad ก่อนเชื่อมต่อเข้าคอมพิวเตอร์เครื่องนี้",
  pinInputTitle: "ตั้งรหัส PIN (0001–9999)",
  pinInvalidWarn: "กรุณากรอกตัวเลข 4 หลักระหว่าง 0001 ถึง 9999 (ห้ามใช้ 0000)",
  pinValidOk: "พร้อมใช้งานทันทีหลังบันทึก",
  trustedTitle: "จำอุปกรณ์ที่เคยอนุญาตแล้ว (Remember Trusted Devices)",
  trustedDesc: "เปิด = ใส่ PIN แค่ครั้งแรกต่ออุปกรณ์ | ปิด = ถามรหัสใหม่ทุกครั้ง",
  mp4Title: "บันทึกวิดีโอ MP4 อัตโนมัติ (Zero-CPU Native Record)",
  mp4Desc: "บันทึกคุณภาพต้นฉบับลงโฟลเดอร์ Videos\\CastPlay โดยไม่ใช้ CPU เข้ารหัสใหม่",
  openFolder: "เปิดโฟลเดอร์",
  notifTitle: "แจ้งเตือนเมื่ออุปกรณ์เชื่อมต่อ / ตัดการเชื่อมต่อ",
  notifDesc: "แสดงการแจ้งเตือนบน Windows แม้พับแอปเก็บไว้ใน System Tray",
  notifSoundTitle: "เสียงแจ้งเตือนการเชื่อมต่อ",
  notifSoundDesc: "เล่นเสียงเบาๆ เมื่อมี iPhone / iPad เชื่อมต่อเข้ามาหรือตัดการเชื่อมต่อ",
  recentDevicesTitle: "ประวัติอุปกรณ์ที่เคยเชื่อมต่อล่าสุด (Recent Devices)",
  recentDevicesDesc: "แสดงรายการอุปกรณ์ Apple สูงสุด 10 เครื่องล่าสุดที่เคยสะท้อนหน้าจอเข้ามา",
  recentDevicesEmpty: "ยังไม่มีประวัติการเชื่อมต่ออุปกรณ์",
  recentDevicesClear: "ล้างประวัติ",
  recentDevicesClearedToast: "ล้างประวัติอุปกรณ์ล่าสุดเรียบร้อยแล้ว",
  recentDevicesTimes: (n) => `${n} ครั้ง`,
  alwaysOnTopTitle: "อยู่ด้านบนเสมอ (Always on Top)",
  alwaysOnTopDesc: "ปักหมุดหน้าต่างสตรีมให้อยู่เหนือหน้าต่างอื่นตลอดเวลา",
  fixedPortsTitle: "ใช้พอร์ตมาตรฐานคงที่ (Fixed Ports 7000)",
  fixedPortsDesc: "ช่วยให้เชื่อมต่อผ่าน Windows Firewall ได้เสถียรยิ่งขึ้น",
  startupTitle: "เปิดเมื่อเริ่มต้น Windows (Start with Windows)",
  startupDesc: "รันโปรแกรมซ่อนใน System Tray (--minimized) อัตโนมัติตอนเปิดคอม",
  autoStartTitle: "เริ่มรับสัญญาณอัตโนมัติเมื่อเปิดโปรแกรม",
  autoStartDesc: "เปิดรับสัญญาณ AirPlay ทันทีเมื่อเปิด CastPlay",
  themeTitle: "โหมดสีกระจก (Glass Theme)",
  themeDesc: "ปรับโทนกระจกให้คมชัดทั้งบน Wallpaper สีอ่อนและสีเข้ม",
  accentTitle: "สีธีมหลัก (Accent Color)",
  accentDesc: "ค่าเริ่มต้นตามสีของ Windows หรือเลือกสีเอง / วางรหัสสี Hex (#RRGGBB) ได้อิสระ",
  accentSystem: "ตามระบบ",
  accentCustomPickerTitle: "เลือกสีอิสระ",
  accentPaste: "วางสี",
  accentCopy: "คัดลอก",
  accentCopiedToast: (hex) => `คัดลอกรหัสสี ${hex} แล้ว`,
  accentInvalidHex: "รหัสสีไม่ถูกต้อง — กรุณาใส่รูปแบบ #RRGGBB เช่น #38BDF8",
  opacityTitle: "ระดับความใสของหน้าต่าง (Glass Transparency)",
  opacityDesc: "ลากเส้นได้อย่างอิสระ หรือกดเลือกไอคอนทั้ง 4 ระดับ (ใสมาก → ปกติ → ขุ่น → ทึบ)",
  opacityClear: "ใสมาก",
  opacityNormal: "ปกติ",
  opacityFrosted: "ขุ่น",
  opacitySolid: "ทึบ",
  languageTitle: "ภาษาของโปรแกรม (Language)",
  languageDesc: "ค่าเริ่มต้นตั้งตามภูมิภาคของ Windows (ไทย = ภาษาไทย, ภูมิภาคอื่น = English)",
  languageAuto: "อัตโนมัติตามเครื่อง",
  languageTh: "ไทย",
  languageEn: "English",

  guideTitle: "วิธีใช้งาน CastPlay v1.6.0",
  guideSubtitle: "สะท้อนหน้าจอ iPhone / iPad ขึ้นคอมพิวเตอร์ Windows แบบไร้สายได้ในไม่กี่วินาที",
  guideStepsTitle: "ขั้นตอนการเชื่อมต่อ (4 ขั้นตอน)",
  guideSteps: [
    {
      title: "1. เชื่อมต่อ Wi-Fi / LAN วงเดียวกัน",
      desc: "ให้คอมพิวเตอร์และ iPhone / iPad อยู่ในเครือข่าย Router เดียวกัน (หากมี Radmin VPN หรือ VPN อื่น ให้เลือกการ์ด LAN/Wi-Fi จริงในแท็บ ตั้งค่า)",
    },
    {
      title: "2. กดปุ่มเปิด (Power Orb) ที่หน้าหลัก",
      desc: "เมื่อปุ่มเรืองแสงสีฟ้าและป้ายด้านบนขึ้นว่า ON แสดงว่าคอมพิวเตอร์พร้อมรับสัญญาณ AirPlay แล้ว",
    },
    {
      title: "3. เปิด Screen Mirroring บน iPhone / iPad",
      desc: "ปัดมุมขวาบนลงเพื่อเปิด Control Center → แตะไอคอน Screen Mirroring (การสะท้อนหน้าจอ) → เลือกชื่อคอมพิวเตอร์ของคุณ",
    },
    {
      title: "4. ควบคุมหน้าจอได้ทันทีในหน้าต่างเดียว",
      desc: "หน้าต่าง CastPlay จะขยายเป็นจอสตรีมอัตโนมัติ พร้อมปุ่มหยุดภาพ แคปภาพ ปักหมุด และเต็มหน้าจอที่แถบด้านบน",
    },
  ],
  guideControlsTitle: "ปุ่มควบคุมและคีย์ลัดระหว่างสตรีม",
  guideControls: [
    { key: "Space / P", label: "หยุดภาพ (Pause)", desc: "แช่แข็งเฟรมปัจจุบันโดยไม่หลุดการเชื่อมต่อ AirPlay" },
    { key: "S", label: "แคปหน้าจอ (Auto-Crop)", desc: "บันทึกภาพความละเอียดต้นฉบับพร้อมตัดขอบดำอัตโนมัติ" },
    { key: "F11 / Esc", label: "เต็มหน้าจอ", desc: "สลับโหมดเต็มหน้าจอและกลับโหมดหน้าต่างได้อย่างรวดเร็ว" },
  ],
  guideTipsTitle: "เคล็ดลับแก้ปัญหาเบื้องต้น",
  guideTips: [
    "หาก iPhone / iPad หาชื่อเครื่องไม่เจอ: ไปที่แท็บ ตั้งค่า → เลือกเครือข่ายเป็น LAN / Wi-Fi จริง แล้วไปที่แท็บ ติดตั้งและระบบ → กด ตั้งค่า Firewall",
    "หากเปิดบันทึก MP4 อัตโนมัติ: ไฟล์วิดีโอคุณภาพต้นฉบับจะถูกเก็บไว้ที่โฟลเดอร์ Videos\\CastPlay โดยอัตโนมัติ",
    "กดปุ่ม × มุมขวาบนจะเป็นการซ่อนลง System Tray (ยังไม่หยุดรับสัญญาณ) — หากต้องการปิดโปรแกรมถาวร ให้คลิกไอคอน CastPlay ที่มุมขวาล่างแล้วกด ออกจากโปรแกรม",
  ],

  sysEngineTitle: "1. AirPlay Engine (uxplay.exe + GStreamer)",
  sysReady: "พร้อมใช้งาน",
  sysMissing: "ยังไม่พบไฟล์",
  sysMissingDesc: "ยังไม่ได้ติดตั้ง — กดดาวน์โหลดอัตโนมัติหรือเลือกไฟล์ uxplay.exe เอง",
  sysAutoDownload: "ดาวน์โหลดอัตโนมัติ",
  sysBrowse: "เลือกไฟล์...",
  sysBrowseTitle: "เลือกไฟล์ uxplay.exe",
  sysMdnsTitle: "2. ระบบค้นหา AirPlay (UxPlay DNS-SD + Rust mDNS)",
  sysMdnsBonjourActive: "Apple Bonjour Service กำลังทำงาน + มี Rust mDNS (mdns-sd) ผูกการ์ดเครือข่ายที่เลือกอัตโนมัติ",
  sysMdnsBuiltinActive: "ใช้ระบบ DNS-SD ในตัวของ UxPlay 1.74 ร่วมกับ Rust mDNS ผูกตรงการ์ดเครือข่ายที่เลือก",
  sysBonjourBtn: "Bonjour (เสริม)",
  sysFirewallTitle: "3. Windows Firewall & ข้อมูลเครือข่าย",
  sysFirewallBtn: "ตั้งค่า Firewall",
  sysRefreshBtn: "ตรวจสอบอีกครั้ง",
  sysLogsTitle: "บันทึกการทำงาน (Live Engine Logs)",
  sysCopy: "คัดลอก",
  sysClear: "ล้าง Log",
  sysLogsEmpty: "ยังไม่มีบันทึกการทำงาน — กดปุ่มเปิดรับสัญญาณที่หน้าหลักเพื่อเริ่มต้น",

  aboutSubtitle: "Wireless Screen Mirroring for Windows 11",
  aboutDesc: "แอปพลิเคชันรับสัญญาณ Apple AirPlay Screen Mirroring (ภาพและเสียง) สำหรับ Windows ด้วยสถาปัตยกรรม Rust Backend ความเร็วสูงและหน้าตา Liquid Glass ปรับระดับความใสได้อิสระ",
  aboutAuthorLabel: "ผู้จัดทำ:",
  aboutTechTitle: "เทคโนโลยีที่ใช้ (Technology Stack v1.6.0)",
  aboutReleaseTitle: "อัปเดตใหม่ในเวอร์ชัน v1.6.0",
  aboutReleaseNotes: [
    "ระบบ Auto-Updater สไตล์ Discord: เช็กอัปเดตอัตโนมัติตอนเปิดแอป โหลดไว ตรวจ SHA-256 และรีสตาร์ทเองโดยไม่ติด UAC",
    "ควบคุมเสียงสตรีมในแอปและ Tray Flyout: ปุ่ม Mute (คีย์ลัด M) และ Volume Slider ซิงก์ตรงกับ Windows WASAPI2",
    "จำขนาดและตำแหน่งหน้าต่างล่าสุดอัตโนมัติ (กันหน้าต่างล่องหนเมื่อถอดจอ) พร้อมเลือกจอมอนิเตอร์แสดงผล (Multi-Monitor)",
    "สถานะสดแบบเรียลไทม์: ตัวนับเวลาเชื่อมต่อ, ป้าย REC mm:ss, แจ้งเตือนพร้อมเสียงเมื่อเชื่อมต่อ/หลุด และประวัติอุปกรณ์ล่าสุด 10 เครื่อง",
    "ระบบ Diagnostic Logs พร้อมปุ่มคัดลอกในคลิกเดียว และโหมดกันคอม Sleep อัจฉริยะเฉพาะตอนกำลัง Mirror จริง",
  ],
  diagTitle: "Log วินิจฉัยปัญหา (Diagnostic Logs)",
  diagDesc: "รวมข้อมูลเวอร์ชัน สถานะเครือข่าย และเหตุการณ์ล่าสุด (ซ่อนข้อมูลส่วนตัวและรหัส PIN อัตโนมัติ) สำหรับตรวจสอบปัญหา",
  diagCopyBtn: "คัดลอก Diagnostic Log",
  diagShowLogs: "ดู Log วินิจฉัย",
  diagHideLogs: "ซ่อน Log",
  updaterTitle: "อัปเดตอัตโนมัติ (Auto-Updater)",
  updaterDesc: "ตรวจสอบเวอร์ชันล่าสุดจาก GitHub Releases พร้อมยืนยันไฟล์ด้วย SHA-256 ทุกครั้ง",
  updaterCheckBtn: "เช็กอัปเดต",
  updaterChecking: "กำลังเช็กอัปเดต...",
  updaterUpToDate: (v) => `คุณใช้เวอร์ชันล่าสุดแล้ว (v${v})`,
  updaterAvailable: (v) => `พบเวอร์ชันใหม่ v${v} พร้อมอัปเดต!`,
  updaterInstallNow: "อัปเดตเลย",
  updaterLater: "ไว้ทีหลัง",
  updaterOffline: "ไม่สามารถเชื่อมต่อ GitHub ได้ (เข้าใช้งานตามปกติ)",
  updaterAutoCheckTitle: "เช็กอัปเดตอัตโนมัติเมื่อเปิดแอป",
  licensesTitle: "เครดิตโอเพนซอร์สและสัญญาอนุญาต (Open Source Licenses)",
  licensesSubtitle: "CastPlay v1.6.0 พัฒนาขึ้นโดยอาศัยซอฟต์แวร์และไลบรารีโอเพนซอร์สคุณภาพสูงดังต่อไปนี้:",

  trayStart: "เปิดรับสัญญาณ AirPlay",
  trayStop: "ปิดรับสัญญาณ AirPlay",
  trayOpenMain: "เปิดหน้าต่างหลัก",
  trayExit: "ออกจากโปรแกรม",
};

const EN: UIStrings = {
  minimize: "Minimize",
  resizeReset: "Expand / Reset Window Size",
  hideToTray: "Hide to System Tray",
  powerAria: "Toggle AirPlay Receiver",
  settingsBtnTitle: "Settings & Guide",
  back: "Back",
  backToStream: "Back to Stream",
  goToSystem: "Open System",

  connectedTo: (name) => `Connected to ${name}`,
  connectedGeneric: "AirPlay Connected",
  starting: "Starting receiver...",
  waitingReady: (name) => `Ready: ${name}`,
  statusError: "Error — Check Settings > System",
  engineMissingHint: "uxplay.exe not found — Click gear to install",
  statusOff: (name) => `Off • ${name}`,

  pause: "Pause",
  resume: "Resume",
  mute: "Mute",
  unmute: "Unmute",
  streamVolumeLabel: "Stream Volume",
  screenshot: "Screenshot",
  pinTooltip: "Always on Top",
  fullscreenTooltip: "Full Screen (F11)",
  pausedBanner: "Frame Paused (AirPlay still connected)",
  resumeShortcut: "Resume (Space)",
  screenshotShortcut: "Screenshot (S)",
  connectingVideo: "Connecting video from iPhone / iPad...",
  shortcutsLine: "Space: Pause • S: Screenshot • F11: Full Screen",
  fsHint: "Space: Pause • S: Screenshot • Esc / F11 Exit Full Screen",
  savedScreenshotToast: (w, h) => `Screenshot saved (${w}×${h})`,
  saveScreenshotError: (err) => `Failed to save screenshot: ${err}`,
  pinnedToast: "Window pinned on top",
  unpinnedToast: "Window unpinned",
  copiedLogsToast: "Logs copied to clipboard",
  copiedDiagReportToast: "Diagnostic log copied to clipboard",
  copyLogsFailedToast: "Could not copy logs",
  saveSettingsError: (err) => `Failed to save settings: ${err}`,
  saveScreenshotDialogTitle: "Save CastPlay Screenshot",

  tabSettings: "Settings",
  tabGuide: "How to Use",
  tabSystem: "System",
  tabAbout: "About",
  tabLicenses: "Licenses",

  deviceNameTitle: "AirPlay Device Name",
  deviceNameDesc: "Name shown in Screen Mirroring on your iPhone and iPad",
  networkTitle: "Network Interface",
  networkDesc: "Choose which adapter to broadcast on (e.g. LAN/Wi-Fi or Radmin VPN). Auto prefers physical LAN/Wi-Fi.",
  networkAuto: "Auto (Recommended: Physical LAN / Wi-Fi)",
  displayModeTitle: "Display Mode",
  displayModeDesc: "Switch anytime during mirroring or press F11 / Esc",
  targetMonitorTitle: "Target Display Monitor",
  targetMonitorDesc: "Choose which monitor opens the Mirror / Full Screen window (defaults to Primary)",
  targetMonitorAuto: "Auto (Primary Display)",
  targetMonitorPrimaryTag: "Primary",
  resolutionTitle: "Resolution",
  resolutionDesc: "Maximum mirroring resolution advertised to iPhone / iPad",
  fpsTitle: "Frame Rate (FPS)",
  fpsDesc: "60 FPS recommended for smoothest motion",
  smoothTitle: "Smooth TV Buffer Mode",
  smoothDesc: "On = jitter-free smooth A/V playback | Off = ultra-low-latency Realtime",
  hevcTitle: "H.265 / HEVC Video",
  hevcDesc: "Sharper 4K clarity with lower Wi-Fi bandwidth usage",
  sleepTitle: "Prevent Screen Sleep (Only While Mirroring)",
  sleepDesc: "Keeps your PC awake only while an Apple device is actively mirroring (idle standby lets Windows sleep normally)",
  pinTitle: "4-Digit Access PIN",
  pinDesc: "Require a 4-digit PIN on iPhone / iPad before mirroring",
  pinInputTitle: "Access PIN (0001–9999)",
  pinInvalidWarn: "Enter 4 digits between 0001 and 9999 (0000 is not allowed)",
  pinValidOk: "Ready to use once saved",
  trustedTitle: "Remember Trusted Devices",
  trustedDesc: "On = ask PIN once per device | Off = require PIN on every connection",
  mp4Title: "Zero-CPU Native MP4 Recording",
  mp4Desc: "Saves original stream to Videos\\CastPlay without CPU re-encoding",
  openFolder: "Open Folder",
  notifTitle: "Connection Notifications",
  notifDesc: "Show Windows toast notifications on connect/disconnect even when minimized to System Tray",
  notifSoundTitle: "Connection Alert Sound",
  notifSoundDesc: "Play a subtle system chime when an Apple device connects or disconnects",
  recentDevicesTitle: "Recent Devices",
  recentDevicesDesc: "Up to 10 recently connected Apple devices with last connected time",
  recentDevicesEmpty: "No devices connected yet",
  recentDevicesClear: "Clear History",
  recentDevicesClearedToast: "Recent devices history cleared",
  recentDevicesTimes: (n) => (n === 1 ? "1 time" : `${n} times`),
  alwaysOnTopTitle: "Always on Top",
  alwaysOnTopDesc: "Keep the stream window pinned above other windows",
  fixedPortsTitle: "Fixed Standard Ports (7000)",
  fixedPortsDesc: "Improves connection stability with Windows Firewall",
  startupTitle: "Start with Windows",
  startupDesc: "Launch minimized in System Tray automatically at Windows login",
  autoStartTitle: "Auto-start Receiver",
  autoStartDesc: "Start accepting AirPlay connections automatically on app launch",
  themeTitle: "Glass Color Theme",
  themeDesc: "Adapts contrast cleanly over both light and dark wallpapers",
  accentTitle: "Accent Color",
  accentDesc: "Defaults to your Windows system accent, or pick any color / paste a Hex code (#RRGGBB)",
  accentSystem: "System",
  accentCustomPickerTitle: "Pick custom color",
  accentPaste: "Paste",
  accentCopy: "Copy",
  accentCopiedToast: (hex) => `Copied color ${hex}`,
  accentInvalidHex: "Invalid hex code — use #RRGGBB format (e.g. #38BDF8)",
  opacityTitle: "Window Transparency",
  opacityDesc: "Drag freely or click any of the 4 preset icons (Crystal Clear → Normal → Frosted → Solid)",
  opacityClear: "Clear",
  opacityNormal: "Normal",
  opacityFrosted: "Frosted",
  opacitySolid: "Solid",
  languageTitle: "Language",
  languageDesc: "Auto detects Windows region (Thailand → Thai, other regions → English)",
  languageAuto: "System Auto",
  languageTh: "ไทย",
  languageEn: "English",

  guideTitle: "How to Use CastPlay v1.6.0",
  guideSubtitle: "Wirelessly mirror your iPhone or iPad to Windows in seconds",
  guideStepsTitle: "Quick Connection Steps",
  guideSteps: [
    {
      title: "1. Connect to the Same Wi-Fi / LAN",
      desc: "Ensure your PC and iPhone/iPad share the same local network. If you use Radmin VPN or another VPN, select your real LAN/Wi-Fi adapter in Settings.",
    },
    {
      title: "2. Turn ON CastPlay",
      desc: "Click the center Power Orb until the top badge lights up blue (ON). Your PC is now discoverable.",
    },
    {
      title: "3. Open Screen Mirroring on iPhone / iPad",
      desc: "Swipe down from the top-right corner to open Control Center → tap Screen Mirroring → select your PC name.",
    },
    {
      title: "4. Control Everything in One Window",
      desc: "CastPlay morphs directly into the display canvas with Pause, Auto-Crop Screenshot, Pin, and Full Screen controls.",
    },
  ],
  guideControlsTitle: "Stream Controls & Keyboard Shortcuts",
  guideControls: [
    { key: "Space / P", label: "Pause Frame", desc: "Freeze the current frame without disconnecting AirPlay" },
    { key: "S", label: "Auto-Crop Screenshot", desc: "Capture full native resolution and automatically trim black bars" },
    { key: "F11 / Esc", label: "Full Screen", desc: "Toggle borderless full screen and return to windowed mode" },
  ],
  guideTipsTitle: "Troubleshooting Tips",
  guideTips: [
    "iPhone / iPad cannot see your PC? Go to Settings → pick your real LAN / Wi-Fi adapter under Network Interface, then open System → Configure Firewall.",
    "With Zero-CPU MP4 Recording enabled, native-quality videos are automatically saved in Videos\\CastPlay.",
    "Clicking × hides CastPlay to the System Tray while keeping AirPlay active. To quit completely, click the Tray icon and select Exit.",
  ],

  sysEngineTitle: "1. AirPlay Engine (uxplay.exe + GStreamer)",
  sysReady: "Ready",
  sysMissing: "Not Found",
  sysMissingDesc: "Engine not installed — click Auto Download or select uxplay.exe manually",
  sysAutoDownload: "Auto Download",
  sysBrowse: "Browse...",
  sysBrowseTitle: "Select uxplay.exe",
  sysMdnsTitle: "2. AirPlay Discovery (UxPlay DNS-SD + Rust mDNS)",
  sysMdnsBonjourActive: "Apple Bonjour Service running + Rust mDNS bound to your selected network adapter",
  sysMdnsBuiltinActive: "UxPlay 1.74 built-in DNS-SD + Rust mDNS bound directly to your selected adapter",
  sysBonjourBtn: "Bonjour (Optional)",
  sysFirewallTitle: "3. Windows Firewall & Network Info",
  sysFirewallBtn: "Configure Firewall",
  sysRefreshBtn: "Refresh",
  sysLogsTitle: "Live Engine Logs",
  sysCopy: "Copy",
  sysClear: "Clear",
  sysLogsEmpty: "No logs yet — click the Power Orb on the home screen to start receiving",

  aboutSubtitle: "Wireless Screen Mirroring for Windows 11",
  aboutDesc: "Apple AirPlay Screen Mirroring (Video + Audio) receiver for Windows built with a high-speed Rust backend and customizable Liquid Glass UI.",
  aboutAuthorLabel: "Author:",
  aboutTechTitle: "Technology Stack (v1.6.0)",
  aboutReleaseTitle: "What's New in v1.6.0",
  aboutReleaseNotes: [
    "Discord-style Auto-Updater: fast non-blocking startup check, SHA-256 verified binary swap & automatic relaunch without UAC.",
    "Synced Stream Audio Controls: instant Mute (shortcut M) & Volume Slider in both Stream Toolbar and Tray Flyout via Windows WASAPI2.",
    "Window Bounds Persistence (with off-screen recovery) and Multi-Monitor Target Display Selector for Windowed & Full Screen mirroring.",
    "Live Session Duration & REC mm:ss timers, Connection/Disconnection notifications + sound alerts, and Recent Devices history (last 10).",
    "One-click Diagnostic Logs with automatic sensitive-data redaction and Mirroring-Only Smart Screen Sleep prevention.",
  ],
  diagTitle: "Diagnostic Logs",
  diagDesc: "Includes app version, network status, and recent events (sensitive paths and PIN codes are automatically redacted).",
  diagCopyBtn: "Copy Diagnostic Log",
  diagShowLogs: "View Logs",
  diagHideLogs: "Hide Logs",
  updaterTitle: "Auto-Updater",
  updaterDesc: "Checks GitHub Releases for updates with mandatory SHA-256 verification.",
  updaterCheckBtn: "Check for Updates",
  updaterChecking: "Checking for updates...",
  updaterUpToDate: (v) => `You're up to date (v${v})`,
  updaterAvailable: (v) => `CastPlay v${v} is available!`,
  updaterInstallNow: "Update Now",
  updaterLater: "Later",
  updaterOffline: "Could not reach GitHub (continuing offline)",
  updaterAutoCheckTitle: "Check for updates automatically on startup",
  licensesTitle: "Open Source Credits & Licenses",
  licensesSubtitle: "CastPlay v1.6.0 is made possible by these open-source projects:",

  trayStart: "Start AirPlay",
  trayStop: "Stop AirPlay",
  trayOpenMain: "Open Main Window",
  trayExit: "Exit",
};

export function getStrings(lang: EffectiveLang): UIStrings {
  return lang === "en" ? EN : TH;
}
