import { useEffect, useState } from "react";
import type { RefObject } from "react";

/**
 * Popup cài đặt neo dưới nút bánh răng: đường dẫn settings.json, khởi động cùng
 * Windows, công tắc popup tiền/token và thời gian tự đóng.
 */
export function SettingsPanel(props: {
  rootRef: RefObject<HTMLDivElement>;
  settingsPath: string;
  autostart: boolean;
  onToggleAutostart: () => void;
  floatEnabled: boolean;
  autoCloseSecs: number;
  opacityPct: number;
  onToggleFloat: () => void;
  onResetFloatPosition: () => void;
  onChangeAutoClose: (secs: number) => void;
  onChangeOpacity: (pct: number) => void;
  onOpenFolder: () => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(String(props.autoCloseSecs));

  useEffect(() => {
    setDraft(String(props.autoCloseSecs));
  }, [props.autoCloseSecs]);

  /** Chỉ ghi khi rời ô hoặc Enter, để không lưu mỗi lần gõ. */
  const commit = () => {
    const n = Math.floor(Number(draft));
    const secs = Number.isFinite(n) ? n : props.autoCloseSecs;
    setDraft(String(secs));
    if (secs !== props.autoCloseSecs) props.onChangeAutoClose(secs);
  };

  return (
    <div className="settings-pop" ref={props.rootRef}>
      <div className="sp-head">
        <h3>Cài đặt</h3>
        <button className="neu-icon is-close" title="Đóng" onClick={props.onClose}>
          <svg viewBox="0 0 16 16" width="13" height="13" aria-hidden="true">
            <path
              d="m4.5 4.5 7 7m0-7-7 7"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.5"
              strokeLinecap="round"
            />
          </svg>
        </button>
      </div>

      <div className="sp-row">
        <span className="path" title={props.settingsPath}>
          {props.settingsPath || "~/.claude/settings.json"}
        </span>
        <button className="btn small" onClick={props.onOpenFolder} title="Mở thư mục chứa settings.json">
          Mở thư mục
        </button>
      </div>

      <div className="sp-row">
        <span>Khởi động cùng Windows</span>
        <button
          className={`switch${props.autostart ? " on" : ""}`}
          role="switch"
          aria-checked={props.autostart}
          title="Tự chạy apikey khi đăng nhập Windows"
          onClick={props.onToggleAutostart}
        />
      </div>

      <div className="sp-row">
        <span>Popup tiền và token</span>
        <button
          className={`switch${props.floatEnabled ? " on" : ""}`}
          role="switch"
          aria-checked={props.floatEnabled}
          title="Hiện popup nổi khi số dư hoặc request cuối thay đổi"
          onClick={props.onToggleFloat}
        />
      </div>

      <div className="sp-row">
        <span>Tự đóng sau</span>
        <input
          className="inp mono"
          type="number"
          min={5}
          max={600}
          step={1}
          value={draft}
          disabled={!props.floatEnabled}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit();
          }}
        />
        <span className="sp-unit">giây</span>
      </div>

      <div className="sp-row">
        <span>Độ hiển thị nền</span>
        <select
          className="inp mono"
          value={props.opacityPct}
          disabled={!props.floatEnabled}
          title="Độ hiển thị nền của popup; 0% là không có nền, 100% là nền đục hoàn toàn"
          onChange={(e) => props.onChangeOpacity(Number(e.target.value))}
        >
          {[0, 25, 50, 75, 100].map((n) => (
            <option key={n} value={n}>
              {n}%
            </option>
          ))}
        </select>
      </div>

      <div className="sp-row">
        <span>Vị trí popup</span>
        <button
          className="btn small"
          disabled={!props.floatEnabled}
          title="Đưa popup về giữa màn hình, phòng khi bị kéo ra khỏi màn hình"
          onClick={props.onResetFloatPosition}
        >
          Về giữa màn hình
        </button>
      </div>
    </div>
  );
}
