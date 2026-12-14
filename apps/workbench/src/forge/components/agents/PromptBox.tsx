import { useEffect, useRef, useState } from "react";
import Button from "@/components/ui/Button";
import { useAppStore } from "@/store/useAppStore";
import { selectActiveSession } from "@/store/selectors";

export default function PromptBox() {
  const session = useAppStore(selectActiveSession);
  const sendPrompt = useAppStore((s) => s.sendPrompt);
  const stopSession = useAppStore((s) => s.stopSession);
  const focusPrompt = useAppStore((s) => s.focusPrompt);
  const [text, setText] = useState("");
  const taRef = useRef<HTMLTextAreaElement | null>(null);

  useEffect(() => {
    if (focusPrompt > 0) taRef.current?.focus();
  }, [focusPrompt]);

  useEffect(() => {
    const ta = taRef.current;
    if (!ta) return;
    ta.style.height = "auto";
    ta.style.height = `${Math.min(ta.scrollHeight, 160)}px`;
  }, [text]);

  const submit = async () => {
    if (!text.trim() || !session) return;
    const t = text;
    setText("");
    await sendPrompt(t);
  };

  const running = session?.state === "running" || session?.state === "queued";
  const disabled = !session;

  return (
    <div className="p-3 border-t border-line bg-panel2 shrink-0">
      <div className="bg-card border border-line rounded-lg p-2">
        <textarea
          ref={taRef}
          rows={2}
          className="w-full bg-transparent text-text placeholder:text-faint outline-none resize-none font-ui text-[13px] leading-5"
          placeholder="Tell the agent what to change… (Enter to send, Shift+Enter for newline)"
          value={text}
          disabled={disabled}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              void submit();
            }
          }}
        />
        <div className="flex items-center justify-between text-muted text-[11px]">
          <div className="flex gap-2">
            <span className="bg-[#2a2a2a] rounded px-1.5 py-0.5" title="coming soon">
              @ file
            </span>
            <span className="bg-[#2a2a2a] rounded px-1.5 py-0.5" title="coming soon">
              / command
            </span>
            <span className="bg-[#2a2a2a] rounded px-1.5 py-0.5" title="coming soon">
              Plan mode
            </span>
          </div>
          {running ? (
            <Button
              variant="danger"
              size="sm"
              onClick={() => session && stopSession(session.id)}
            >
              ■ Stop
            </Button>
          ) : (
            <Button variant="primary" size="sm" disabled={disabled} onClick={submit}>
              Send ↵
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}