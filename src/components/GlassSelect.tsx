import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown } from "lucide-react";

export interface GlassSelectOption {
  value: string;
  label: string;
}

interface GlassSelectProps {
  value: string;
  options: GlassSelectOption[];
  onChange: (value: string) => void;
  width?: number | string;
}

interface MenuPos {
  top?: number;
  bottom?: number;
  right: number;
  minWidth: number;
  upward: boolean;
}

/**
 * Custom rounded Liquid Glass dropdown replacing native OS `<select>` popups
 * via a document.body Portal so the menu has smooth curved corners and is never
 * clipped by scroll containers or sibling cards.
 */
export function GlassSelect({ value, options, onChange, width = 200 }: GlassSelectProps) {
  const [open, setOpen] = useState(false);
  const [menuPos, setMenuPos] = useState<MenuPos | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const selected = options.find((o) => o.value === value) ?? options[0];

  useEffect(() => {
    if (!open) return;

    const handleClickOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        triggerRef.current?.contains(target) ||
        menuRef.current?.contains(target)
      ) {
        return;
      }
      setOpen(false);
    };

    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setOpen(false);
      }
    };

    const handleScrollOrResize = (e: Event) => {
      // Allow scrolling inside the dropdown menu itself without closing it
      if (menuRef.current && e.target instanceof Node && menuRef.current.contains(e.target)) {
        return;
      }
      setOpen(false);
    };

    document.addEventListener("mousedown", handleClickOutside);
    document.addEventListener("keydown", handleKey, true);
    window.addEventListener("resize", handleScrollOrResize);
    window.addEventListener("scroll", handleScrollOrResize, true);
    return () => {
      document.removeEventListener("mousedown", handleClickOutside);
      document.removeEventListener("keydown", handleKey, true);
      window.removeEventListener("resize", handleScrollOrResize);
      window.removeEventListener("scroll", handleScrollOrResize, true);
    };
  }, [open]);

  const toggleOpen = () => {
    if (open) {
      setOpen(false);
      return;
    }

    if (triggerRef.current) {
      const rect = triggerRef.current.getBoundingClientRect();
      const spaceBelow = window.innerHeight - rect.bottom;
      const estimatedHeight = Math.min(220, options.length * 36 + 14);
      const upward = spaceBelow < estimatedHeight + 12 && rect.top > estimatedHeight + 12;
      setMenuPos({
        top: upward ? undefined : rect.bottom + 6,
        bottom: upward ? window.innerHeight - rect.top + 6 : undefined,
        right: Math.max(8, window.innerWidth - rect.right),
        minWidth: Math.max(rect.width, 160),
        upward,
      });
    }
    setOpen(true);
  };

  return (
    <div className="gselect-root" style={{ width }}>
      <button
        ref={triggerRef}
        type="button"
        className={`gselect-trigger ${open ? "open" : ""}`}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={toggleOpen}
      >
        <span className="gselect-value">{selected?.label ?? ""}</span>
        <ChevronDown
          size={14}
          className={`gselect-chevron ${open ? "rotated" : ""}`}
        />
      </button>

      {open &&
        menuPos &&
        createPortal(
          <div
            ref={menuRef}
            className={`gselect-menu gselect-portal ${menuPos.upward ? "upward" : ""}`}
            role="listbox"
            style={{
              top: menuPos.top,
              bottom: menuPos.bottom,
              right: menuPos.right,
              minWidth: menuPos.minWidth,
            }}
          >
            {options.map((opt) => {
              const isSelected = opt.value === value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  className={`gselect-option ${isSelected ? "selected" : ""}`}
                  onClick={() => {
                    onChange(opt.value);
                    setOpen(false);
                  }}
                >
                  <span className="gselect-option-label">{opt.label}</span>
                  {isSelected && <Check size={13} className="gselect-check" />}
                </button>
              );
            })}
          </div>,
          document.body
        )}
    </div>
  );
}
