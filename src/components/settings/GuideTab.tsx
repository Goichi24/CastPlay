import { BookOpen, Keyboard, Lightbulb } from "lucide-react";
import { UIStrings } from "../../i18n";

interface GuideTabProps {
  t: UIStrings;
}

export function GuideTab({ t }: GuideTabProps) {
  return (
    <>
      <div className="glass-card">
        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <BookOpen size={18} color="var(--accent)" />
          <div>
            <div className="setting-title">{t.guideTitle}</div>
            <div className="setting-desc">{t.guideSubtitle}</div>
          </div>
        </div>
      </div>

      {/* Connection Steps */}
      <div className="glass-card">
        <span className="setting-title">{t.guideStepsTitle}</span>
        <div className="stack-grid">
          {t.guideSteps.map((step) => (
            <div key={step.title} className="stack-item">
              <div className="stack-item-title">{step.title}</div>
              <div className="stack-item-desc">{step.desc}</div>
            </div>
          ))}
        </div>
      </div>

      {/* Shortcuts & Controls */}
      <div className="glass-card">
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <Keyboard size={16} color="var(--accent)" />
          <span className="setting-title">{t.guideControlsTitle}</span>
        </div>
        <div className="stack-grid">
          {t.guideControls.map((ctrl) => (
            <div key={ctrl.key} className="stack-item">
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                <span className="stack-item-title">{ctrl.label}</span>
                <span className="kbd-pill">{ctrl.key}</span>
              </div>
              <div className="stack-item-desc">{ctrl.desc}</div>
            </div>
          ))}
        </div>
      </div>

      {/* Troubleshooting Tips */}
      <div className="glass-card">
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <Lightbulb size={16} color="var(--amber)" />
          <span className="setting-title">{t.guideTipsTitle}</span>
        </div>
        <ul className="release-list">
          {t.guideTips.map((tip, i) => (
            <li key={i}>{tip}</li>
          ))}
        </ul>
      </div>
    </>
  );
}
