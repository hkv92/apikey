import { useEffect, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import { LogicalSize, PhysicalPosition } from "@tauri-apps/api/dpi";
import { cost, money, tokens } from "./format";
import type { FloatConfig, FloatData } from "./types";

const win = getCurrentWindow();
/** Cửa sổ popup là cửa sổ trong suốt: nền trang phải trong để thấy màn hình phía sau. */
document.documentElement.classList.add("float-doc");

/** Cao cố định của popup (bớt khoảng trống trên dưới); chiều rộng tự co giãn. */
const POPUP_HEIGHT = 36;

export function Popup() {
  const [data, setData] = useState<FloatData | null>(null);
  const [pinned, setPinned] = useState(true);
  /** Độ trong suốt popup (%); 0 = đục hoàn toàn. */
  const [opacityPct, setOpacityPct] = useState(0);
  const dataRef = useRef<HTMLSpanElement>(null);
  const actionsRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const load = () => {
      invoke<FloatData | null>("get_float_data")
        .then(setData)
        .catch(console.error);
    };
    const loadConfig = () => {
      invoke<FloatConfig>("get_float_config")
        .then((c) => {
          setPinned(c.pinned);
          setOpacityPct(c.opacity_pct ?? 0);
        })
        .catch(console.error);
    };
    load();
    loadConfig();
    const stop = listen("usage-changed", load);
    const stopConfig = listen("float-config-changed", loadConfig);
    return () => {
      stop.then((fn) => fn());
      stopConfig.then((fn) => fn());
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

  /** Dấu để lần đo cũ (khi nội dung chưa kịp sắp xếp) không ghi đè lần đo mới. */
  const fitSeq = useRef(0);

  /**
   * Chiều rộng popup tự co giãn theo nội dung số liệu: dòng dài ra thì mở
   * khung, ngắn lại thì co khung, tránh số bị cắt. Chiều cao cố định để bớt
   * khoảng trống trên dưới.
   *
   * Đo chiều dài dòng (scrollWidth) sau khi trình duyệt đã "sắp xếp xong"
   * nội dung mới (đợi hai vòng requestAnimationFrame) — nếu đo ngay khi render
   * thì đọc được khổ cũ nên lần bật đầu bị cắt. So "đã đúng khổ chưa" theo khổ
   * thật của khung (innerSize), không theo mốc ghi nhớ hay bị lỗi. Mỗi lần đổi
   * khổ giữ nguyên mép phải (phía hai nút) nên khung chỉ nở/co về bên trái:
   * nút không bị đẩy ra ngoài màn hình, vị trí không trôi dần.
   */
  const fit = () => {
    const seq = ++fitSeq.current;
    void (async () => {
      // Cửa sổ đang ẩn thì vòng chờ vẽ không chạy, đo luôn thay vì chờ vẽ —
      // để khung giãn kịp trước khi popup được bật lên (không bị cắt lúc đầu).
      try {
        if (await win.isVisible()) {
          requestAnimationFrame(() => {
            requestAnimationFrame(() => {
              void doFit(seq);
            });
          });
          return;
        }
      } catch {
        /* không biết trạng thái ẩn thì cứ đo luôn */
      }
      void doFit(seq);
    })();
  };

  const doFit = async (seq: number) => {
    if (seq !== fitSeq.current) return; // có lần đo mới hơn, bỏ lần cũ
    const line = dataRef.current;
    if (!line) return;
    const dataW = line.scrollWidth; // chiều dài thật của dòng, kể cả phần bị cắt
    const actW = actionsRef.current?.offsetWidth ?? 0;
    const H_PAD = 9; // padding trái + phải của .float-popup
    const GAP = 6; // khoảng cách giữa khối số liệu và khối nút
    const total = Math.max(120, Math.ceil(dataW + actW + GAP + H_PAD * 2));

    try {
      const [size, pos, scale] = await Promise.all([
        win.innerSize(),
        win.innerPosition(),
        win.scaleFactor(),
      ]);
      if (seq !== fitSeq.current) return;
      const curW = size.width / scale; // khổ hiện tại, theo đơn vị giao diện
      if (Math.abs(total - curW) < 1) return; // đã đúng khổ, không đổi

      await win.setSize(new LogicalSize(total, POPUP_HEIGHT));

      // Dịch sang trái/phải đúng phần chênh để mép phải đứng yên.
      let x = pos.x + Math.round((curW - total) * scale);
      // Chặn không cho khung vượt ra ngoài màn hình đang chứa nó.
      const monitor = await currentMonitor();
      if (seq !== fitSeq.current) return;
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
    // Khi vừa hiện lên từ trạng thái ẩn, khung đã được giãn đúng từ lúc còn ẩn
    // (nhờ fit đo ngay), nên chỉ cần resize observer chạy lại để giữ khổ.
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
    <main
      className="float-popup"
      style={{ "--float-bg-opacity": opacityPct / 100 } as CSSProperties}
      onMouseDown={drag}
    >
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
          className={`neu-icon is-pin${pinned ? "" : " is-tilt"}`}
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
