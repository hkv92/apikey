import { useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { SettingsPanel } from "./components/SettingsPanel";
import { cost, money, tokens } from "./format";
import type { FloatConfig, Provider, Snapshot } from "./types";

const newId = () => `p${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;

/** Che phần giữa của key, chỉ thấy 4 ký tự đầu và 4 ký tự cuối. */
function maskKey(k: string): string {
  const chars = Array.from(k);
  if (chars.length <= 8) return "•".repeat(chars.length);
  return (
    chars.slice(0, 4).join("") +
    "•".repeat(Math.min(chars.length - 8, 16)) +
    chars.slice(-4).join("")
  );
}

function hostOf(url: string): string {
  return url.trim().replace(/^https?:\/\//, "").replace(/\/+$/, "") || "chưa có URL";
}

/** Hai dòng nhỏ dưới tên provider: số dư còn lại và request cuối. */
function UsageLines(props: { p: Provider }) {
  const { usage_balance: balance, usage_last: last } = props.p;
  if (!props.p.pat.trim()) return null;
  return (
    <>
      {balance != null && (
        <span className="prov-usage">
          <b className="usage-balance">{money(balance)}</b>
        </span>
      )}
      {last && (
        <span className="prov-usage">
          <b className="usage-in">{tokens(last.input_tokens)}↑</b> /{" "}
          <b className="usage-out">{tokens(last.output_tokens)}↓</b> ·{" "}
          <b className="usage-cost">{cost(last.cost)}</b>
        </span>
      )}
    </>
  );
}

/**
 * Giữ số dư/request cuối đang có khi dữ liệu đọc từ đĩa chưa kịp chứa bản mới nhất
 * (ví dụ lần lưu cuối chưa ghi xong trước khi cửa sổ đóng).
 */
function mergeUsage(prev: Provider[], next: Provider[]): Provider[] {
  return next.map((p) => {
    const old = prev.find((x) => x.id === p.id);
    if (!old) return p;
    return {
      ...p,
      usage_balance: p.usage_balance ?? old.usage_balance ?? null,
      usage_last: p.usage_last ?? old.usage_last ?? null,
    };
  });
}

/** Bỏ model trùng (không phân biệt hoa thường) để dropdown hiện đúng số model thật. */
function uniqueModels(list: string[]): string[] {
  const seen = new Set<string>();
  return list.filter((m) => {
    const k = m.trim().toLowerCase();
    if (!k || seen.has(k)) return false;
    seen.add(k);
    return true;
  });
}

/** Tách các cụm số trong tên model để so sánh phiên bản: 4-5 < 5. */
function versionKey(name: string): number[] {
  return (name.match(/\d+/g) ?? []).map(Number);
}

function isNewer(a: string, b: string): boolean {
  const x = versionKey(a);
  const y = versionKey(b);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const diff = (x[i] ?? 0) - (y[i] ?? 0);
    if (diff !== 0) return diff > 0;
  }
  return a.localeCompare(b) > 0;
}

/**
 * Model mới nhất thuộc họ ưu tiên đầu tiên có trong danh sách. Không có họ nào
 * (nhà cung cấp thiếu model) thì lấy model mới nhất còn lại — tức model gần nhất.
 */
function pickNewest(models: string[], families: string[]): string {
  for (const family of families) {
    const hits = models.filter((m) =>
      m.toLowerCase().split(/[^a-z0-9]+/).includes(family)
    );
    if (hits.length) {
      return hits.reduce((best, m) => (isNewer(m, best) ? m : best));
    }
  }
  return models.reduce((best, m) => (isNewer(m, best) ? m : best), models[0] ?? "");
}

function emptyProvider(): Provider {
  return {
    id: newId(),
    name: "",
    key: "",
    pat: "",
    usage_balance: null,
    usage_last: null,
    usage_interval_secs: 5,
    base_url: "",
    model: "",
    sonnet: "",
    opus: "",
    haiku: "",
    fable: "",
    models: [],
  };
}

/** Nút trong ô key: chép giá trị đầy đủ vào clipboard, hiện dấu tích khi đã chép. */
function CopyButton(props: { value: string }) {
  // Nhớ đúng chuỗi đã chép, để đổi provider thì dấu tích không còn hiện nhầm.
  const [copied, setCopied] = useState<string | null>(null);
  const done = copied !== null && copied === props.value;

  useEffect(() => {
    if (copied === null) return;
    const timer = window.setTimeout(() => setCopied(null), 1500);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(props.value.trim());
      setCopied(props.value);
    } catch (e) {
      console.error("Không sao chép được vào clipboard", e);
    }
  };

  return (
    <button
      type="button"
      className="eye copy"
      title={done ? "Đã sao chép" : "Sao chép API key"}
      disabled={!props.value.trim()}
      onClick={copy}
    >
      <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true">
        {done ? (
          <path
            d="M3 8.5l3.2 3.2L13 4.8"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        ) : (
          <path
            d="M6 5.5h6.5v8H6zM10 5.5v-3H3.5v8H6"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.3"
            strokeLinejoin="round"
          />
        )}
      </svg>
    </button>
  );
}

/** Ô nhập API key: che giữa (chỉ thấy 4 ký tự đầu/cuối), nút mắt để xem đầy đủ. */
function KeyInput(props: {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  copyable?: boolean;
}) {
  const [focus, setFocus] = useState(false);
  const [reveal, setReveal] = useState(false);
  const shown = reveal || focus;

  return (
    <div className={props.copyable ? "key-wrap has-copy" : "key-wrap"}>
      <input
        className="inp mono"
        autoComplete="off"
        spellCheck={false}
        placeholder={props.placeholder ?? "sk-..."}
        value={shown ? props.value : maskKey(props.value)}
        readOnly={!shown}
        onFocus={() => setFocus(true)}
        onBlur={() => setFocus(false)}
        onChange={(e) => props.onChange(e.target.value)}
      />
      {props.copyable && <CopyButton value={props.value} />}
      <button
        type="button"
        className="eye"
        title={reveal ? "Ẩn API key" : "Xem API key"}
        onClick={() => setReveal((v) => !v)}
      >
        {reveal ? (
          <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true">
            <path
              d="M1.8 8s2.4-4.1 6.2-4.1S14.2 8 14.2 8s-2.4 4.1-6.2 4.1S1.8 8 1.8 8z"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.3"
            />
            <circle cx="8" cy="8" r="1.8" fill="none" stroke="currentColor" strokeWidth="1.3" />
            <path
              d="M2.6 2.6l10.8 10.8"
              stroke="currentColor"
              strokeWidth="1.3"
              strokeLinecap="round"
            />
          </svg>
        ) : (
          <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true">
            <path
              d="M1.8 8s2.4-4.1 6.2-4.1S14.2 8 14.2 8s-2.4 4.1-6.2 4.1S1.8 8 1.8 8z"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.3"
            />
            <circle cx="8" cy="8" r="1.8" fill="none" stroke="currentColor" strokeWidth="1.3" />
          </svg>
        )}
      </button>
    </div>
  );
}

function ModelPicker(props: {
  value: string;
  options: string[];
  placeholder: string;
  onChange: (v: string) => void;
}) {
  if (props.options.length > 0) {
    return (
      <select
        className="inp mono"
        value={props.value}
        onChange={(e) => props.onChange(e.target.value)}
      >
        <option value="">— chọn model —</option>
        {props.options.map((m) => (
          <option key={m} value={m}>
            {m}
          </option>
        ))}
        {props.value && !props.options.includes(props.value) && (
          <option value={props.value}>{props.value}</option>
        )}
      </select>
    );
  }
  return (
    <input
      className="inp mono"
      spellCheck={false}
      placeholder={props.placeholder}
      value={props.value}
      onChange={(e) => props.onChange(e.target.value)}
    />
  );
}

function ProviderForm(props: {
  p: Provider;
  isActive: boolean;
  fetching: boolean;
  onPatch: (patch: Partial<Provider>) => void;
  /** Chọn model trong ô: tự áp dụng settings nếu provider đang dùng. */
  onModel: (patch: Partial<Provider>) => void;
  onFetch: () => void;
  onRemove: () => void;
  onDuplicate: () => void;
}) {
  const { p, onPatch } = props;
  const hasModels = p.models.length > 0;

  return (
    <div className="card">
      <div className="card-head">
        <h2>{p.name.trim() || "Provider chưa đặt tên"}</h2>
        {props.isActive && <span className="pill">Đang dùng</span>}
        <div className="spacer" />
        <button className="btn small" onClick={props.onDuplicate} title="Nhân bản provider">
          Nhân bản
        </button>
        <button className="btn danger small" onClick={props.onRemove} title="Xoá provider">
          Xoá
        </button>
      </div>

      <div className="grid2">
        <div className="field">
          <label className="label">Tên provider</label>
          <input
            className="inp"
            placeholder="hhtechapi"
            value={p.name}
            onChange={(e) => onPatch({ name: e.target.value })}
          />
        </div>
        <div className="field">
          <label className="label">Base URL</label>
          <input
            className="inp mono"
            spellCheck={false}
            placeholder="https://hhtechapi.com"
            value={p.base_url}
            onChange={(e) => onPatch({ base_url: e.target.value })}
          />
        </div>
      </div>

      <div className="field">
        <label className="label">API key</label>
        <KeyInput value={p.key} onChange={(v) => onPatch({ key: v })} copyable />
      </div>

      <div className="grid2" style={{ marginTop: 12 }}>
        <div className="field">
          <label className="label">PAT (không bắt buộc)</label>
          <KeyInput
            value={p.pat}
            onChange={(v) => onPatch({ pat: v })}
            placeholder="pat-..."
          />
        </div>
        <div className="field">
          <label className="label">Chu kỳ kiểm tra (giây)</label>
          <input
            className="inp mono"
            type="number"
            min={1}
            max={3600}
            step={1}
            value={p.usage_interval_secs ?? 5}
            onChange={(e) => {
              const raw = e.target.value;
              const n = Math.floor(Number(raw));
              onPatch({
                usage_interval_secs:
                  raw === "" || !Number.isFinite(n)
                    ? 5
                    : Math.min(3600, Math.max(1, n)),
              });
            }}
          />
        </div>
      </div>
      <div className="note" style={{ marginTop: 6 }}>
        Chỉ provider có API quản lý (ví dụ Vilao) mới dùng được — dùng để hiện số dư và request
        cuối dưới tên provider.
      </div>

      <div className="row end" style={{ marginTop: 10 }}>
        <span className="note">
          {hasModels
            ? `${p.models.length} model — chọn trong danh sách bên dưới`
            : "Lấy model để các ô bên dưới chuyển thành dropdown"}
        </span>
        <button className="btn" onClick={props.onFetch} disabled={props.fetching}>
          {props.fetching && <span className="spin" />}
          {props.fetching ? "Đang lấy model…" : "Lấy model"}
        </button>
      </div>

      <div className="slots">
        <Slot
          title="Model mặc định"
          envKey="ANTHROPIC_MODEL"
          placeholder="claude-sonnet-5-5"
          value={p.model}
          options={p.models}
          onChange={(v) => props.onModel({ model: v })}
        />
        <Slot
          title="Sonnet"
          envKey="ANTHROPIC_DEFAULT_SONNET_MODEL"
          placeholder="claude-sonnet-..."
          value={p.sonnet}
          options={p.models}
          onChange={(v) => props.onModel({ sonnet: v })}
        />
        <Slot
          title="Opus"
          envKey="ANTHROPIC_DEFAULT_OPUS_MODEL"
          placeholder="claude-opus-..."
          value={p.opus}
          options={p.models}
          onChange={(v) => props.onModel({ opus: v })}
        />
        <Slot
          title="Haiku"
          envKey="ANTHROPIC_DEFAULT_HAIKU_MODEL"
          placeholder="claude-haiku-..."
          value={p.haiku}
          options={p.models}
          onChange={(v) => props.onModel({ haiku: v })}
        />
        <Slot
          title="Fable"
          envKey="ANTHROPIC_DEFAULT_FABLE_MODEL"
          placeholder="claude-fable-..."
          value={p.fable}
          options={p.models}
          onChange={(v) => props.onModel({ fable: v })}
        />
      </div>
    </div>
  );
}

function Slot(props: {
  title: string;
  envKey: string;
  placeholder: string;
  value: string;
  options: string[];
  onChange: (v: string) => void;
}) {
  return (
    <div className="slot">
      <div className="slot-title">
        <b>{props.title}</b>
        <span>{props.envKey}</span>
      </div>
      <ModelPicker
        value={props.value}
        options={props.options}
        placeholder={props.placeholder}
        onChange={props.onChange}
      />
    </div>
  );
}

const appWindow = getCurrentWindow();

/** Thanh tiêu đề tự vẽ: kéo để di chuyển, cài đặt, thu nhỏ và đóng xuống tray. */
function TitleBar(props: {
  settingsOpen: boolean;
  onToggleSettings: () => void;
  settingsButtonRef: RefObject<HTMLButtonElement>;
}) {
  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="tb-brand" data-tauri-drag-region>
        <img src="/key.png" alt="" draggable={false} />
        <span className="tb-title" data-tauri-drag-region>
          apikey
        </span>
      </div>
      <div className="tb-spacer" data-tauri-drag-region />
      <div className="tb-actions">
        <button
          ref={props.settingsButtonRef}
          className={`neu-icon${props.settingsOpen ? " is-on" : ""}`}
          title="Cài đặt"
          onClick={props.onToggleSettings}
        >
          <svg
            viewBox="0 0 24 24"
            width="14"
            height="14"
            aria-hidden="true"
            fill="none"
            stroke="currentColor"
            strokeWidth="2.1"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
            <circle cx="12" cy="12" r="3" />
          </svg>
        </button>
        <button className="neu-icon" title="Thu nhỏ" onClick={() => appWindow.minimize()}>
          <svg viewBox="0 0 16 16" width="13" height="13" aria-hidden="true">
            <path d="M3.5 8h9" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
          </svg>
        </button>
        <button
          className="neu-icon is-close"
          title="Ẩn xuống tray"
          onClick={() => appWindow.close()}
        >
          <svg viewBox="0 0 16 16" width="13" height="13" aria-hidden="true">
            <path
              d="M4.6 4.6l6.8 6.8M11.4 4.6l-6.8 6.8"
              stroke="currentColor"
              strokeWidth="1.7"
              strokeLinecap="round"
            />
          </svg>
        </button>
      </div>
    </header>
  );
}

export default function App() {
  const [providers, setProviders] = useState<Provider[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [settingsPath, setSettingsPath] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [fetchingId, setFetchingId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [autostart, setAutostart] = useState(true);
  /** Popup cài đặt mở dưới nút bánh răng. */
  const [settingsOpen, setSettingsOpen] = useState(false);
  /** Cấu hình popup nổi do backend giữ; giao diện chỉ hiển thị. */
  const [floatCfg, setFloatCfg] = useState<FloatConfig>({
    enabled: true,
    pinned: true,
    auto_close_secs: 20,
    opacity_pct: 0,
  });
  const settingsRef = useRef<HTMLDivElement>(null);
  const settingsButtonRef = useRef<HTMLButtonElement>(null);
  /** Lỗi gần nhất, hiện ngay trên thanh dưới cùng thay vì bật popup. */
  const [notice, setNotice] = useState<string | null>(null);
  /** Provider đang chờ xác nhận xoá; null = không hiện hộp thoại. */
  const [pendingRemove, setPendingRemove] = useState<Provider | null>(null);
  /** Provider đang được kéo và provider đang bị rê chuột lên, để vẽ vạch báo vị trí thả. */
  const [dragId, setDragId] = useState<string | null>(null);
  const [overId, setOverId] = useState<string | null>(null);
  const firstSave = useRef(true);

  useEffect(() => {
    invoke<Snapshot>("load_state")
      .then((s) => {
        setProviders((prev) =>
          mergeUsage(
            prev,
            s.providers.map((p) => ({ ...p, models: uniqueModels(p.models) }))
          )
        );
        setActive(s.active);
        setSettingsPath(s.settings_path);
        setSelected(s.active ?? s.providers[0]?.id ?? null);
      })
      .catch((e) => setNotice(String(e)))
      .finally(() => setLoaded(true));

    invoke<boolean>("autostart_enabled")
      .then(setAutostart)
      .catch(() => {});
  }, []);

  // Popup nổi: đọc cấu hình đã lưu (bật/tắt, ghim, thời gian tự đóng).
  useEffect(() => {
    invoke<FloatConfig>("get_float_config")
      .then(setFloatCfg)
      .catch(() => {});
  }, []);

  // Khi chuyển provider từ menu tray, backend bắn sự kiện để UI đồng bộ lại.
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    listen("state-changed", () => {
      invoke<Snapshot>("load_state")
        .then((s) => {
          setProviders((prev) =>
            mergeUsage(
              prev,
              s.providers.map((p) => ({ ...p, models: uniqueModels(p.models) }))
            )
          );
          setActive(s.active);
        })
        .catch(() => {});
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  // Chuyển provider từ tray thất bại (thiếu key/model) thì hiện lý do.
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    listen<string>("apply-error", (e) => {
      setNotice(e.payload);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  // Backend tự hỏi số dư và bắn danh sách mới; giao diện chỉ hiển thị lại.
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    listen<Provider[]>("usage-changed", (e) => {
      setProviders((prev) =>
        mergeUsage(
          prev,
          e.payload.map((p) => ({ ...p, models: uniqueModels(p.models) }))
        )
      );
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  // Bấm ra ngoài hoặc Esc thì đóng popup cài đặt.
  useEffect(() => {
    if (!settingsOpen) return;
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (settingsRef.current?.contains(target)) return;
      // Bấm lại nút bánh răng do onClick xử lý, không coi là bấm ra ngoài.
      if (settingsButtonRef.current?.contains(target)) return;
      setSettingsOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setSettingsOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [settingsOpen]);

  // Tự lưu danh sách sau khi ngừng gõ, để tray luôn thấy provider mới nhất.
  useEffect(() => {
    if (!loaded) return;
    if (firstSave.current) {
      firstSave.current = false;
      return;
    }
    const timer = setTimeout(() => {
      invoke("save_state", { providers }).catch((e) => setNotice(String(e)));
    }, 600);
    return () => clearTimeout(timer);
  }, [providers, loaded]);

  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(null), 8000);
    return () => clearTimeout(timer);
  }, [notice]);

  const current = providers.find((p) => p.id === selected) ?? null;

  const update = (id: string, patch: Partial<Provider>) =>
    setProviders((list) => list.map((p) => (p.id === id ? { ...p, ...patch } : p)));

  const add = () => {
    const p = emptyProvider();
    setProviders((list) => [...list, p]);
    setSelected(p.id);
  };

  const remove = (p: Provider) => {
    setPendingRemove(p);
  };

  const confirmRemove = () => {
    const p = pendingRemove;
    if (!p) return;
    const next = providers.filter((x) => x.id !== p.id);
    setProviders(next);
    if (selected === p.id) setSelected(next[0]?.id ?? null);
    setPendingRemove(null);
  };

  /** Kéo provider `fromId` tới vị trí của `toId`. Thứ tự này cũng là thứ tự trong menu tray
   *  vì danh sách được tự lưu và tray dựng lại theo đúng thứ tự đã lưu. */
  const reorder = (fromId: string, toId: string) => {
    if (fromId === toId) return;
    setProviders((list) => {
      const from = list.findIndex((x) => x.id === fromId);
      const to = list.findIndex((x) => x.id === toId);
      if (from < 0 || to < 0) return list;
      const next = [...list];
      const [moved] = next.splice(from, 1);
      next.splice(to, 0, moved);
      return next;
    });
  };

  const duplicate = (p: Provider) => {
    const copy = { ...p, id: newId(), name: `${p.name} - Bản sao` };
    setProviders((list) => [...list, copy]);
    setSelected(copy.id);
  };

  /**
   * Đổi ô model: cập nhật danh sách và, nếu provider đang dùng, tự viết lại
   * file settings để model mới có hiệu lực ngay — không cần bật lại công tắc.
   */
  const applyModelChange = async (p: Provider, patch: Partial<Provider>) => {
    update(p.id, patch);
    if (p.id !== active) return;
    const list = providers.map((x) => (x.id === p.id ? { ...x, ...patch } : x));
    try {
      await invoke("apply_provider", { providers: list, id: p.id });
    } catch (e) {
      setNotice(String(e));
    }
  };

  const fetchModels = async (p: Provider) => {
    setFetchingId(p.id);
    try {
      const models = uniqueModels(
        await invoke<string[]>("fetch_models", {
          baseUrl: p.base_url,
          apiKey: p.key,
        })
      );
      // Danh sách vừa lấy thay hẳn danh sách cũ, không giữ lại model đã lưu trước đó.
      // Mỗi ô tự điền lại model mới nhất của đúng họ; thiếu họ đó thì lấy model gần nhất.
      const sonnet = pickNewest(models, ["sonnet"]);
      const opus = pickNewest(models, ["opus", "sonnet"]);
      const patch: Partial<Provider> = {
        models,
        sonnet,
        opus,
        haiku: pickNewest(models, ["haiku", "sonnet"]),
        fable: pickNewest(models, ["fable", "sonnet", "opus"]),
        model: sonnet,
      };
      // Chỉ tự áp dụng khi lấy được danh sách (tránh ghi settings rỗng).
      if (models.length > 0) await applyModelChange(p, patch);
    } catch (e) {
      setNotice(String(e));
    } finally {
      setFetchingId(null);
    }
  };

  /** Bật/tắt khởi động cùng Windows; lỗi thì trả công tắc về trạng thái cũ. */
  const toggleAutostart = async () => {
    const next = !autostart;
    setAutostart(next);
    try {
      await invoke("set_autostart", { enabled: next });
    } catch (e) {
      setAutostart(!next);
      setNotice(String(e));
    }
  };

  /** Bật/tắt popup số dư. Bật không hiện ngay, chờ lần biến động kế tiếp. */
  const toggleFloat = async () => {
    const next = !floatCfg.enabled;
    setFloatCfg((c) => ({ ...c, enabled: next }));
    try {
      await invoke("set_float_enabled", { enabled: next });
    } catch (e) {
      setFloatCfg((c) => ({ ...c, enabled: !next }));
      setNotice(String(e));
    }
  };

  /** Đổi thời gian tự đóng; backend kẹp trong khoảng 5–600 giây. */
  const changeAutoClose = async (secs: number) => {
    const next = Math.min(600, Math.max(5, Math.floor(secs)));
    const prev = floatCfg.auto_close_secs;
    setFloatCfg((c) => ({ ...c, auto_close_secs: next }));
    try {
      await invoke("set_float_auto_close", { secs: next });
    } catch (e) {
      setFloatCfg((c) => ({ ...c, auto_close_secs: prev }));
      setNotice(String(e));
    }
  };

  /** Reset popup: về giữa màn hình và bật lại chế độ ghim; lỗi thì hiện thông báo. */
  const resetFloat = () => {
    invoke("reset_float")
      .then(() => invoke<FloatConfig>("get_float_config").then(setFloatCfg))
      .catch((e) => setNotice(String(e)));
  };

  /** Đổi độ trong suốt của popup; backend kẹp trong khoảng 0–100%. */
  const changeOpacity = async (pct: number) => {
    const next = Math.min(100, Math.max(0, Math.floor(pct)));
    const prev = floatCfg.opacity_pct;
    setFloatCfg((c) => ({ ...c, opacity_pct: next }));
    try {
      await invoke("set_float_opacity", { pct: next });
    } catch (e) {
      setFloatCfg((c) => ({ ...c, opacity_pct: prev }));
      setNotice(String(e));
    }
  };

  const applyProvider = async (p: Provider) => {
    setBusy(true);
    try {
      await invoke("apply_provider", { providers, id: p.id });
      setActive(p.id);
    } catch (e) {
      setNotice(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="app">
      <TitleBar
        settingsOpen={settingsOpen}
        onToggleSettings={() => setSettingsOpen((v) => !v)}
        settingsButtonRef={settingsButtonRef}
      />
      {settingsOpen && (
        <SettingsPanel
          rootRef={settingsRef}
          settingsPath={settingsPath}
          autostart={autostart}
          onToggleAutostart={toggleAutostart}
          floatEnabled={floatCfg.enabled}
          autoCloseSecs={floatCfg.auto_close_secs}
          opacityPct={floatCfg.opacity_pct}
          onToggleFloat={toggleFloat}
          onResetFloat={resetFloat}
          onChangeAutoClose={changeAutoClose}
          onChangeOpacity={changeOpacity}
          onOpenFolder={() => invoke("open_settings_folder").catch(() => {})}
          onClose={() => setSettingsOpen(false)}
        />
      )}

      <div className="shell">
        <aside className="rail">
          <div className="rail-head">
            <h2>Nhà cung cấp</h2>
            <span className="count">{providers.length}</span>
          </div>

          <div className="list">
            {providers.map((p) => (
              <div
                key={p.id}
                className={`prov${p.id === selected ? " sel" : ""}${
                  p.id === dragId ? " dragging" : ""
                }${
                  dragId && p.id === overId && p.id !== dragId ? " over" : ""
                }`}
                draggable
                onDragStart={(e) => {
                  e.dataTransfer.effectAllowed = "move";
                  e.dataTransfer.setData("text/plain", p.id);
                  setDragId(p.id);
                }}
                onDragOver={(e) => {
                  if (!dragId) return;
                  e.preventDefault();
                  e.dataTransfer.dropEffect = "move";
                  if (overId !== p.id) setOverId(p.id);
                }}
                onDrop={(e) => {
                  e.preventDefault();
                  if (dragId) reorder(dragId, p.id);
                  setDragId(null);
                  setOverId(null);
                }}
                onDragEnd={() => {
                  setDragId(null);
                  setOverId(null);
                }}
                role="button"
                tabIndex={0}
                onClick={() => setSelected(p.id)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") setSelected(p.id);
                }}
                onContextMenu={(e) => {
                  e.preventDefault();
                  setSelected(p.id);
                  const menu = document.createElement("div");
                  menu.className = "context-menu";
                  menu.style.left = `${e.clientX}px`;
                  menu.style.top = `${e.clientY}px`;
                  menu.innerHTML = `
                    <button class="ctx-item" data-action="duplicate">Nhân bản</button>
                    <button class="ctx-item danger" data-action="remove">Xoá</button>
                  `;
                  document.body.appendChild(menu);

                  const handleClick = (ev: MouseEvent) => {
                    const target = ev.target as HTMLElement;
                    if (target.classList.contains("ctx-item")) {
                      const action = target.getAttribute("data-action");
                      if (action === "duplicate") duplicate(p);
                      if (action === "remove") remove(p);
                    }
                    menu.remove();
                    document.removeEventListener("click", handleClick);
                  };

                  setTimeout(() => document.addEventListener("click", handleClick), 0);
                }}
              >
                <button className="prov-pick" onClick={() => setSelected(p.id)}>
                  <span className="prov-name">{p.name.trim() || "Chưa đặt tên"}</span>
                  <UsageLines p={p} />
                </button>
                <button
                  className={`switch${p.id === active ? " on" : ""}`}
                  role="switch"
                  aria-checked={p.id === active}
                  disabled={busy}
                  title={
                    p.id === active
                      ? "Đang áp dụng cho Claude Code"
                      : "Bật để áp dụng provider này cho Claude Code"
                  }
                  onClick={() => {
                    setSelected(p.id);
                    if (p.id !== active) applyProvider(p);
                  }}
                />
              </div>
            ))}
            {providers.length === 0 && loaded && (
              <div className="prov-host" style={{ padding: "8px 6px", whiteSpace: "normal" }}>
                Chưa có provider nào.
              </div>
            )}
          </div>

          <button className="btn" onClick={add}>
            + Thêm nhà cung cấp
          </button>
        </aside>

        <main className="main">
          {current ? (
            <ProviderForm
              p={current}
              isActive={current.id === active}
              fetching={fetchingId === current.id}
              onPatch={(patch) => update(current.id, patch)}
              onModel={(patch) => applyModelChange(current, patch)}
              onFetch={() => fetchModels(current)}
              onRemove={() => remove(current)}
              onDuplicate={() => duplicate(current)}
            />
          ) : (
            <div className="empty">
              <div>
                <div className="big">🔑</div>
                <h2>Chưa có provider</h2>
                <p>Thêm một provider rồi dán API key, base URL và bấm “Lấy model”.</p>
                <button className="btn primary" onClick={add}>
                  + Thêm nhà cung cấp
                </button>
              </div>
            </div>
          )}

          {notice && (
            <div className="footer">
              <span className="notice" title={notice}>
                {notice}
              </span>
            </div>
          )}
        </main>
      </div>

      {pendingRemove && (
        <div className="modal-backdrop" onClick={() => setPendingRemove(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <h3>Xoá nhà cung cấp?</h3>
            <p>
              “{pendingRemove.name.trim() || hostOf(pendingRemove.base_url)}” sẽ bị xoá khỏi danh
              sách. Cấu hình đang áp dụng cho Claude Code vẫn giữ nguyên.
            </p>
            <div className="row end">
              <button className="btn small" onClick={() => setPendingRemove(null)}>
                Huỷ
              </button>
              <button className="btn danger small" onClick={confirmRemove}>
                Xoá
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
