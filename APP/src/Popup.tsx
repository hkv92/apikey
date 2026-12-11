import { useEffect, useState } from "react";
import type { MouseEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { cost, money, tokens } from "./format";
import type { FloatConfig, FloatData } from "./types";

const win = getCurrentWindow();

export function Popup() {
  const [data, setData] = useState<FloatData | null>(null);
  const [pinned, setPinned] = useState(true);

  useEffect(() => {
    const load = () => {
      invoke<FloatData | null>("get_float_data")
        .then(setData)
        .catch(console.error);
    };
    load();
    invoke<FloatConfig>("get_float_config")
      .then((c) => setPinned(c.pinned))
      .catch(console.error);
    const stop = listen("usage-changed", load);
    return () => {
      stop.then((fn) => fn());
    };
  }, []);

  const togglePin = async () => {
    const next = !pinned;
    setPinned(next);
    try {
      await invoke("set_float_pinned", { pinned: next });
    } catch (e) {
      setPinned(!next);
      console.error(e);
    }
  };

  const close = () => {
    invoke("hide_float").catch(console.error);
  };

  /** Kéo ở mọi chỗ trên popup, trừ hai nút ghim và đóng. */
  const drag = (e: MouseEvent<HTMLElement>) => {
    if ((e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    win.startDragging().catch(console.error);
  };

  return (
    <main className="float-popup" onMouseDown={drag}>
      <div className="float-data">
        {data?.balance != null && (
          <span>
            <b className="usage-balance">{money(data.balance)}</b>
          </span>
        )}
        {data?.last && (
          <span>
            <b className="usage-in">{tokens(data.last.input_tokens)}↑</b> /{" "}
            <b className="usage-out">{tokens(data.last.output_tokens)}↓</b> ·{" "}
            <b className="usage-cost">{cost(data.last.cost)}</b>
          </span>
        )}
        {data?.balance == null && !data?.last && <span>Đang chờ dữ liệu…</span>}
      </div>
      <div className="float-head">
        <span className="float-head-spacer" aria-hidden="true" />
        <span className="float-name" title={data?.name || ""}>
          {data?.name || "Nhà cung cấp"}
        </span>
        <div className="float-actions">
          <button
            className={`neu-icon${pinned ? " is-on" : ""}`}
            title={pinned ? "Bỏ ghim" : "Ghim luôn trên cùng"}
            onClick={togglePin}
          >
            <svg
              viewBox="0 0 16 16"
              width="12"
              height="12"
              aria-hidden="true"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.4"
              strokeLinecap="round"
              strokeLinejoin="round"
            >
              <path d="M9.6 2h-3.2M10.2 2v5.1l2.1 2.4v1.1H3.7V9.5l2.1-2.4V2M8 10.6v3.4" />
            </svg>
          </button>
          <button className="neu-icon is-close" title="Đóng" onClick={close}>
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
      </div>
    </main>
  );
}
