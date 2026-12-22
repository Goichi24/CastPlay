import castplayLogo from "../../assets/castplay-logo.png";
import { UIStrings } from "../../i18n";

interface AboutTabProps {
  t: UIStrings;
}

export function AboutTab({ t }: AboutTabProps) {
  return (
    <>
      <div className="glass-card">
        <div style={{ display: "flex", alignItems: "center", gap: 16 }}>
          <img
            src={castplayLogo}
            alt="CastPlay Logo"
            style={{ width: 64, height: 64, borderRadius: 16, flexShrink: 0 }}
          />
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <span style={{ fontSize: 20, fontWeight: 700 }}>CastPlay</span>
              <span className="version-pill">v1.5.0</span>
            </div>
            <span className="setting-desc">
              {t.aboutSubtitle} • {t.aboutAuthorLabel}{" "}
              <strong style={{ color: "var(--accent)" }}>By.Goichi24</strong>
            </span>
            <span className="setting-desc">{t.aboutDesc}</span>
          </div>
        </div>
      </div>

      <div className="glass-card">
        <span className="setting-title">{t.aboutTechTitle}</span>
        <div className="stack-grid">
          <div className="stack-item">
            <div className="stack-item-title">Rust + Tauri v2 + Tokio Async</div>
            <div className="stack-item-desc">
              Non-blocking async backend with Mutex, Debounce, CancellationToken &amp; Job Objects
            </div>
          </div>
          <div className="stack-item">
            <div className="stack-item-title">Liquid Glass (Win32 Acrylic)</div>
            <div className="stack-item-desc">
              Real OS desktop translucency with 4-level continuous opacity slider &amp; native corners
            </div>
          </div>
          <div className="stack-item">
            <div className="stack-item-title">UxPlay + GStreamer D3D11</div>
            <div className="stack-item-desc">
              GPU H.264 / H.265 decoding, Zero-CPU MP4 recording &amp; Auto-Crop Screenshot
            </div>
          </div>
          <div className="stack-item">
            <div className="stack-item-title">Rust mDNS &amp; WASAPI2 Branding</div>
            <div className="stack-item-desc">
              Adapter-selectable mDNS (LAN/Wi-Fi/VPN) + Windows Volume Mixer branding
            </div>
          </div>
        </div>
      </div>

      <div className="glass-card">
        <span className="setting-title">{t.aboutReleaseTitle}</span>
        <ul className="release-list">
          {t.aboutReleaseNotes.map((note, idx) => (
            <li key={idx}>{note}</li>
          ))}
        </ul>
      </div>
    </>
  );
}
