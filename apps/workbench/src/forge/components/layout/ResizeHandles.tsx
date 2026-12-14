import { useEffect, useState, type CSSProperties } from "react";
import { appWindow } from "@/lib/window";

type ResizeDirection =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

const EDGE = 4;
const CORNER = 8;

const HANDLES: Array<{
  dir: ResizeDirection;
  style: CSSProperties;
  cursor: string;
}> = [
  { dir: "North", style: { top: 0, left: CORNER, right: CORNER, height: EDGE }, cursor: "n-resize" },
  { dir: "South", style: { bottom: 0, left: CORNER, right: CORNER, height: EDGE }, cursor: "s-resize" },
  { dir: "West", style: { left: 0, top: CORNER, bottom: CORNER, width: EDGE }, cursor: "w-resize" },
  { dir: "East", style: { right: 0, top: CORNER, bottom: CORNER, width: EDGE }, cursor: "e-resize" },
  {
    dir: "NorthWest",
    style: { top: 0, left: 0, width: CORNER, height: CORNER },
    cursor: "nw-resize",
  },
  {
    dir: "NorthEast",
    style: { top: 0, right: 0, width: CORNER, height: CORNER },
    cursor: "ne-resize",
  },
  {
    dir: "SouthWest",
    style: { bottom: 0, left: 0, width: CORNER, height: CORNER },
    cursor: "sw-resize",
  },
  {
    dir: "SouthEast",
    style: { bottom: 0, right: 0, width: CORNER, height: CORNER },
    cursor: "se-resize",
  },
];

export default function ResizeHandles() {
  const [active, setActive] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void (async () => {
      const win = await appWindow();
      if (!win) return;
      try {
        const sync = async () => {
          const frameless = !(await win.isDecorated());
          setActive(frameless && !(await win.isMaximized()));
        };
        await sync();
        unlisten = await win.onResized(() => void sync());
      } catch {
        /* window API unavailable */
      }
    })();
    return () => unlisten?.();
  }, []);

  if (!active) return null;

  return (
    <>
      {HANDLES.map(({ dir, style, cursor }) => (
        <div
          key={dir}
          style={{ position: "fixed", zIndex: 90, cursor, ...style }}
          onMouseDown={(e) => {
            if (e.button !== 0) return;
            e.preventDefault();
            void appWindow().then((w) => w?.startResizeDragging(dir));
          }}
        />
      ))}
    </>
  );
}
