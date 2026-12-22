/**
 * Accent color utilities for CastPlay v1.5.0 Liquid Glass UI.
 * Normalizes hex inputs (#RGB / RGB / #RRGGBB / RRGGBB), derives harmonious
 * gradient shades + WCAG contrast text color, and applies CSS custom properties live.
 */

export const DEFAULT_ACCENT_HEX = "#38BDF8";

export const ACCENT_PRESETS: readonly { hex: string; nameTh: string; nameEn: string }[] = [
  { hex: "#38BDF8", nameTh: "ฟ้าสกาย", nameEn: "Sky Blue" },
  { hex: "#6366F1", nameTh: "คราม", nameEn: "Indigo" },
  { hex: "#A855F7", nameTh: "ม่วง", nameEn: "Violet" },
  { hex: "#EC4899", nameTh: "ชมพูโรส", nameEn: "Rose" },
  { hex: "#EF4444", nameTh: "แดงทับทิม", nameEn: "Crimson" },
  { hex: "#F59E0B", nameTh: "อำพัน", nameEn: "Amber" },
  { hex: "#10B981", nameTh: "มรกต", nameEn: "Emerald" },
];

/**
 * Normalizes a hex string (with or without `#`, 3-digit or 6-digit) into `"#RRGGBB"`,
 * or returns `null` if invalid.
 */
export function normalizeHexColor(raw: string): string | null {
  const clean = raw.trim().replace(/^#+/, "");
  if (/^[0-9a-fA-F]{6}$/.test(clean)) {
    return `#${clean.toUpperCase()}`;
  }
  if (/^[0-9a-fA-F]{3}$/.test(clean)) {
    const [r, g, b] = clean.split("");
    return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
  }
  return null;
}

function hexToRgb(hex: string): [number, number, number] {
  const norm = normalizeHexColor(hex) ?? DEFAULT_ACCENT_HEX;
  const r = parseInt(norm.slice(1, 3), 16);
  const g = parseInt(norm.slice(3, 5), 16);
  const b = parseInt(norm.slice(5, 7), 16);
  return [r, g, b];
}

function clampByte(n: number): number {
  return Math.max(0, Math.min(255, Math.round(n)));
}

function rgbToHex(r: number, g: number, b: number): string {
  return (
    "#" +
    [r, g, b]
      .map((v) => clampByte(v).toString(16).padStart(2, "0"))
      .join("")
      .toUpperCase()
  );
}

/**
 * Computes CSS accent variables and writes them onto `document.documentElement`
 * so every Liquid Glass element (Power Orb, ON badge, toggles, sliders, buttons,
 * dropdowns, and Tray Flyout) reflects the chosen accent instantly.
 */
export function applyAccentCssVariables(hex: string): void {
  const norm = normalizeHexColor(hex) ?? DEFAULT_ACCENT_HEX;
  const [r, g, b] = hexToRgb(norm);

  // Slightly deeper shade for button gradient secondary stop & light-mode accents
  const darkHex = rgbToHex(r * 0.72, g * 0.72, b * 0.78);
  const darkRgb = `${clampByte(r * 0.72)}, ${clampByte(g * 0.72)}, ${clampByte(b * 0.78)}`;

  // Soft bright highlight for borders / glow rims
  const lightRgb = `${clampByte(r + (255 - r) * 0.45)}, ${clampByte(g + (255 - g) * 0.45)}, ${clampByte(b + (255 - b) * 0.45)}`;

  // Relative luminance (WCAG) so text on solid accent buttons stays crisp even for bright yellow/white
  const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  const contrastText = lum > 0.68 ? "#0f172a" : "#ffffff";

  const root = document.documentElement.style;
  root.setProperty("--accent", norm);
  root.setProperty("--accent-rgb", `${r}, ${g}, ${b}`);
  root.setProperty("--accent-strong", darkHex);
  root.setProperty("--accent-strong-rgb", darkRgb);
  root.setProperty("--accent-light-rgb", lightRgb);
  root.setProperty("--accent-contrast", contrastText);
}
