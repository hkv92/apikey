import { useEffect, useRef, useState } from "react";
import type { MouseEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import { LogicalSize, PhysicalPosition } from "@tauri-apps/api/dpi";
import { cost, money, tokens } from "./format";
import type { FloatConfig, FloatData } from "./types";

const win = getCurrentWindow();

/** Cao cố định của popup (bớt khoảng trống trên dưới); chiều rộng tự co giãn. */
const POPUP_HEIGHT = 36;

export function Popup() {
  const [data, setData] = useState<FloatData | null>(null);
  const [pinned, setPinned] = useState(true);
  const dataRef = useRef<HTMLSpanElement>(null);
  const actionsRef = useRef<HTMLDivElement>(null);
  /** Chiều rộng đã đặt cho popup lần gần nhất, để không gọi lại khi không đổi. */
  const lastWidthRef = useRef(0);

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

  /**
   * Chiều rộng popup tự co giãn theo nội dung số liệu: dòng dài ra thì mở
   * khung, ngắn lại thì co khung, tránh số bị cắt. Chiều cao cố định để bớt
   * khoảng trống trên dưới.
   *
   * Mỗi lần đổi khổ đều giữ nguyên mép phải (phía hai nút ghim/đóng), nên khung
   * chỉ nở/co về bên trái. Nhờ vậy nút không bị đẩy ra ngoài màn hình, và vị trí
   * không trôi dần khi số liệu dài–ngắn thay đổi nhiều lần. Toạ độ luôn tính lại
   * từ khổ thật của khung nên lần mở app đầu tiên cũng đúng.
   */
  const fit = async () => {
    const line = dataRef.current;
    if (!line) return;
    const dataW = line.scrollWidth; // chiều rộng tự nhiên của dòng, kể cả phần bị cắt
    const actW = actionsRef.current?.offsetWidth ?? 0;
    const H_PAD = 9; // padding trái + phải của .float-popup
    const GAP = 6; // khoảng cách giữa khối số liệu và khối nút
    const total = Math.max(120, Math.ceil(dataW + actW + GAP + H_PAD * 2));
    // Cùng khổ thì thôi, tránh đổi khổ ↔ nội dung đổi thành vòng lặp.
    if (Math.abs(total - lastWidthRef.current) < 2) return;

    try {
      const [size, pos, scale] = await Promise.all([
        win.innerSize(),
        win.innerPosition(),
        win.scaleFactor(),
      ]);
      const curW = size.width / scale; // khổ hiện tại, theo đơn vị giao diện
      lastWidthRef.current = total;
      if (Math.abs(total - curW) < 1) return; // đã đúng khổ

      await win.setSize(new LogicalSize(total, POPUP_HEIGHT));

      // Dịch sang trái/phải đúng phần chênh để mép phải đứng yên.
      let x = pos.x + Math.round((curW - total) * scale);
      // Chặn không cho khung vượt ra ngoài màn hình đang chứa nó.
      const monitor = await currentMonitor();
      if (monitor) {
        const widthPhys = Math.round(total * scale);
        const left = monitor.position.x;
        const maxX = monitor.position.x + monitor.size.width - widthPhys;
        x = Math.min(Math.max(x, left), Math.max(left, maxX));
      }
      if (x !== pos.x) await win.setPosition(new PhysicalPosition(x, pos.y));
    } catch (e) {
      console.error(e);
    }
  };

  // Chạy lại khi có dữ liệu mới (đổi dòng số) và khi chiều cao/nội dung đổi.
  useEffect(() => {
    fit();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data]);

  useEffect(() => {
    const ro = new ResizeObserver(fit);
    if (dataRef.current) ro.observe(dataRef.current);
    if (actionsRef.current) ro.observe(actionsRef.current);
    return () => ro.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <main className="float-popup" onMouseDown={drag}>
      <div className="float-data">
        <span ref={dataRef} className="float-line">
          {data?.last || data?.balance != null ? (
            <>
              {data?.balance != null && (
                <>
                  <b className="usage-balance">{money(data.balance)}</b>
                  {data?.last ? " · " : null}
                </>
              )}
              {data?.last && (
                <>
                  <b className="usage-in">{tokens(data.last.input_tokens)}↑</b>{" "}
                  <b className="usage-sep">·</b>{" "}
                  <b className="usage-out">{tokens(data.last.output_tokens)}↓</b> ·{" "}
                  <b className="usage-cost">{cost(data.last.cost)}</b>
                </>
              )}
            </>
          ) : (
            <>Đang chờ dữ liệu…</>
          )}
        </span>
      </div>

      <div className="float-actions" ref={actionsRef}>
        <button
          className={`neu-icon${pinned ? "" : " is-tilt"}`}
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
    </main>
  );
}
