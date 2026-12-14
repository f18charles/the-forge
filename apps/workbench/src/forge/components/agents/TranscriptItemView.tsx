import ContextLoadedCard from "./ContextLoadedCard";
import ReviewRequestCard from "./ReviewRequestCard";
import ConflictCard from "./ConflictCard";
import type { TranscriptItem } from "@/types/protocol";
import { useAppStore } from "@/store/useAppStore";
import { selectActiveSession } from "@/store/selectors";
import { cn } from "@/lib/cn";

function renderInline(text: string): React.ReactNode {
  const parts: React.ReactNode[] = [];
  const re = /`([^`]+)`/g;
  let last = 0;
  let m: RegExpExecArray | null;
  let key = 0;
  while ((m = re.exec(text))) {
    if (m.index > last) parts.push(text.slice(last, m.index));
    parts.push(
      <code key={`c${key++}`} className="font-mono text-info bg-white/5 px-1 rounded text-[12px]">
        {m[1]}
      </code>,
    );
    last = re.lastIndex;
  }
  if (last < text.length) parts.push(text.slice(last));
  return parts;
}

function renderMarkdown(text: string): React.ReactNode[] {
  const lines = text.split("\n");
  const blocks: React.ReactNode[] = [];
  let i = 0;
  let key = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (line.startsWith("```")) {
      const lang = line.slice(3).trim();
      const body: string[] = [];
      i++;
      while (i < lines.length && !lines[i].startsWith("```")) {
        body.push(lines[i]);
        i++;
      }
      i++;
      blocks.push(
        <pre
          key={`pre${key++}`}
          className="font-mono text-[12px] bg-[#161616] rounded p-2 my-1 overflow-auto"
        >
          {lang ? <div className="text-faint text-[10px] mb-1">{lang}</div> : null}
          <code>{body.join("\n")}</code>
        </pre>,
      );
      continue;
    }
    if (/^\s*[-*]\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*[-*]\s+/.test(lines[i])) {
        items.push(lines[i].replace(/^\s*[-*]\s+/, ""));
        i++;
      }
      blocks.push(
        <ul key={`ul${key++}`} className="list-disc ml-5 space-y-0.5 my-1">
          {items.map((it, idx) => (
            <li key={idx}>{renderInline(it)}</li>
          ))}
        </ul>,
      );
      continue;
    }
    if (/^\s*\d+\.\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
        items.push(lines[i].replace(/^\s*\d+\.\s+/, ""));
        i++;
      }
      blocks.push(
        <ol key={`ol${key++}`} className="list-decimal ml-5 space-y-0.5 my-1">
          {items.map((it, idx) => (
            <li key={idx}>{renderInline(it)}</li>
          ))}
        </ol>,
      );
      continue;
    }
    if (line.trim() === "") {
      i++;
      continue;
    }
    blocks.push(
      <p key={`p${key++}`} className="my-1">
        {renderInline(line)}
      </p>,
    );
    i++;
  }
  return blocks;
}

export default function TranscriptItemView({ item }: { item: TranscriptItem }) {
  const session = useAppStore(selectActiveSession);

  switch (item.type) {
    case "userMessage":
      return (
        <div className="bg-[#2a2140] border border-line rounded-lg p-3 ml-12">
          <div className="text-[11px] text-primary mb-1">YOU</div>
          <div className="whitespace-pre-wrap">{item.text}</div>
        </div>
      );
    case "agentMessage":
      return (
        <div className="bg-card border border-line rounded-lg p-3">
          <div className="text-[11px] text-secondary mb-1 uppercase">
            {session?.name ?? "Agent"}
          </div>
          <div className="text-[#bdbdbd]">{renderMarkdown(item.text)}</div>
        </div>
      );
    case "reasoning":
      return (
        <details className="bg-card/60 border border-line rounded-lg px-3 py-2 text-[12px] text-muted">
          <summary className="cursor-pointer select-none text-faint">Thinking…</summary>
          <div className="whitespace-pre-wrap mt-2 font-mono text-[11px]">{item.text}</div>
        </details>
      );
    case "toolCall":
      return (
        <div className="bg-card border border-line rounded-lg px-3 py-2 font-mono text-[12px] text-muted flex items-center">
          <span className="text-faint mr-1">▸</span>
          <span className="text-info">{item.name}</span>
          <span className="ml-1">{item.summary}</span>
          <span className="ml-auto">
            {item.status === "running" && (
              <span className="inline-block w-3 h-3 border-2 border-secondary border-t-transparent rounded-full animate-spin" />
            )}
            {item.status === "ok" && (
              <span className="text-secondary">✓ {item.durationMs ?? 0}ms</span>
            )}
            {item.status === "error" && <span className="text-error">✕</span>}
          </span>
        </div>
      );
    case "contextLoaded":
      return <ContextLoadedCard files={item.files} tokens={item.tokens} />;
    case "reviewRequest":
      return (
        <ReviewRequestCard
          path={item.path}
          additions={item.additions}
          deletions={item.deletions}
          kind={item.kind}
        />
      );
    case "conflictRaised":
      return <ConflictCard conflictId={item.conflictId} />;
    case "error":
      return (
        <div className="bg-card border border-error/60 rounded-lg p-3">
          <div className="text-[11px] text-error mb-1">ERROR</div>
          <div className="text-[#bdbdbd]">{item.message}</div>
        </div>
      );
    default:
      return null;
  }
}

// Keep cn available for parity with mockup styling helpers.
void cn;