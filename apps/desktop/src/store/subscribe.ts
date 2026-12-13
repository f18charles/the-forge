import { getBridge } from "@/bridge";
import { EVENT } from "@/types/protocol";
import { useAppStore } from "./useAppStore";

type Handler = (data: string) => void;
const terminalHandlers = new Map<string, Set<Handler>>();
const terminalBuffers = new Map<string, string>();
const SCROLLBACK_LIMIT = 200 * 1024;

export const terminalBus = {
  on(processId: string, cb: Handler): () => void {
    let set = terminalHandlers.get(processId);
    if (!set) {
      set = new Set();
      terminalHandlers.set(processId, set);
    }
    set.add(cb);
    return () => set!.delete(cb);
  },
  emit(processId: string, data: string) {
    const prev = terminalBuffers.get(processId) ?? "";
    const next = prev + data;
    terminalBuffers.set(
      processId,
      next.length > SCROLLBACK_LIMIT ? next.slice(next.length - SCROLLBACK_LIMIT) : next,
    );
    const set = terminalHandlers.get(processId);
    if (set) for (const cb of set) cb(data);
  },
  /** Write the buffered scrollback into a freshly mounted terminal. */
  replay(processId: string, cb: Handler) {
    const buf = terminalBuffers.get(processId);
    if (buf) cb(buf);
  },
  clear(processId: string) {
    terminalBuffers.delete(processId);
  },
};

export async function initBridge(): Promise<() => void> {
  const bridge = getBridge();
  const store = useAppStore.getState();
  const snap = await bridge.getSnapshot();
  store.applySnapshot(snap);

  const unsubs: Array<() => void> = [];

  // Stream deltas are coalesced to one rAF flush.
  let pendingDeltas: Record<string, string> = {};
  let scheduled = false;
  const flush = () => {
    scheduled = false;
    const local = pendingDeltas;
    pendingDeltas = {};
    for (const [itemId, text] of Object.entries(local)) {
      useAppStore.setState((s) => ({
        streaming: { ...s.streaming, [itemId]: (s.streaming[itemId] ?? "") + text },
      }));
    }
  };

  const register = async (event: string, handler: (payload: any) => void) => {
    const un = await bridge.on(event, handler);
    unsubs.push(un);
  };

  for (const event of Object.values(EVENT)) {
    if (event === EVENT.streamDelta) {
      await register(event, (payload) => {
        const p = payload as { sessionId: string; itemId: string; text: string };
        pendingDeltas[p.itemId] = (pendingDeltas[p.itemId] ?? "") + p.text;
        if (!scheduled) {
          scheduled = true;
          requestAnimationFrame(flush);
        }
      });
    } else if (event === EVENT.terminalOutput) {
      await register(event, (payload) => {
        const p = payload as { processId: string; data: string };
        terminalBus.emit(p.processId, p.data);
      });
    } else {
      await register(event, (payload) => {
        useAppStore.getState().applyEvent(event, payload);
      });
    }
  }

  return () => {
    for (const un of unsubs) un();
  };
}