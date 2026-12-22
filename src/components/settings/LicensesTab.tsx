import { UIStrings } from "../../i18n";

interface LicensesTabProps {
  t: UIStrings;
}

const LICENSES = [
  {
    name: "UxPlay",
    license: "GNU General Public License v3.0 (GPLv3)",
    desc: "Open-Source AirPlay mirroring & audio-streaming server (https://github.com/FDH2/UxPlay)",
  },
  {
    name: "GStreamer",
    license: "GNU Lesser General Public License v2.1+ (LGPL v2.1+)",
    desc: "Open-Source Multimedia Framework (https://gstreamer.freedesktop.org) — Direct3D 11 & WASAPI2",
  },
  {
    name: "Tauri v2",
    license: "MIT License / Apache License 2.0",
    desc: "Lightweight Rust desktop application framework & native WebView2 bridge (https://v2.tauri.app)",
  },
  {
    name: "Rust Core Crates (Tokio, mdns-sd, windows-rs, serde, reqwest, image, zip)",
    license: "MIT License / Apache License 2.0",
    desc: "Async runtime, mDNS/DNS-SD broadcaster, Win32/DWM/WASAPI2 bindings, image Auto-Crop & downloader",
  },
  {
    name: "React, Vite & Lucide Icons",
    license: "MIT License / ISC License",
    desc: "Liquid Glass UI frontend & minimal vector icons",
  },
];

export function LicensesTab({ t }: LicensesTabProps) {
  return (
    <div className="glass-card">
      <span className="setting-title">{t.licensesTitle}</span>
      <span className="setting-desc">{t.licensesSubtitle}</span>

      <div style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 4 }}>
        {LICENSES.map((item) => (
          <div key={item.name} className="stack-item">
            <div style={{ display: "flex", justifyContent: "space-between", gap: 8, flexWrap: "wrap" }}>
              <span className="stack-item-title">{item.name}</span>
              <span style={{ fontSize: 11, fontWeight: 600, color: "var(--accent)" }}>
                {item.license}
              </span>
            </div>
            <div className="stack-item-desc">{item.desc}</div>
          </div>
        ))}
      </div>
    </div>
  );
}
