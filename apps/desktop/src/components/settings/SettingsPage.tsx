import { useEffect, useRef, useState } from "react";
import SettingRow from "./SettingRow";
import Toggle from "@/components/ui/Toggle";
import Button from "@/components/ui/Button";
import { getBridge } from "@/bridge";
import { useAppStore } from "@/store/useAppStore";
import type { Settings } from "@/types/protocol";

const BASE_URLS: Record<Settings["provider"], string> = {
  deepseek: "https://api.deepseek.com",
  anthropic: "https://api.anthropic.com",
  openai: "https://api.openai.com/v1",
  ollama: "http://localhost:11434/v1",
};

export default function SettingsPage() {
  const current = useAppStore((s) => s.settings);
  const saveSettings = useAppStore((s) => s.saveSettings);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const [draft, setDraft] = useState<Settings>(current);
  const [saved, setSaved] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [apiKey, setApiKey] = useState("");

  useEffect(() => {
    setDraft(current);
  }, [current]);

  const update = (patch: Partial<Settings>) => {
    const next = { ...draft, ...patch };
    setDraft(next);
    setSaved(false);
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(async () => {
      await saveSettings(next);
      setSaved(true);
      setTimeout(() => setSaved(false), 1500);
    }, 500);
  };

  const saveKey = async () => {
    if (!apiKey.trim()) return;
    try {
      await getBridge().setApiKey(apiKey.trim());
      setApiKey("");
      update({ apiKeySet: true });
    } catch {
      /* ignore */
    }
  };

  return (
    <div className="flex flex-col h-full min-h-0">
      <div className="flex items-center justify-between px-6 py-3 bg-panel2 border-b border-line shrink-0">
        <span className="text-[15px]">⚙ Settings</span>
        <div className="flex items-center gap-3">
          {saved && <span className="text-[11px] text-secondary">Saved</span>}
          <Button variant="ghost" size="sm" onClick={() => setMainTab("agents")}>
            ✕ Close
          </Button>
        </div>
      </div>
      <div className="flex-1 overflow-auto">
        <div className="max-w-2xl mx-auto px-6 pb-10">
          <h3 className="text-primary text-[11px] tracking-widest pt-6 pb-1">MODELS</h3>
          <SettingRow label="Provider" hint="Where agent requests are sent">
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1"
              value={draft.provider}
              onChange={(e) => {
                const p = e.target.value as Settings["provider"];
                update({ provider: p, baseUrl: BASE_URLS[p] });
              }}
            >
              <option value="deepseek">DeepSeek</option>
              <option value="anthropic">Anthropic</option>
              <option value="openai">OpenAI</option>
              <option value="ollama">Local (Ollama)</option>
            </select>
          </SettingRow>
          <SettingRow label="Base URL" hint="OpenAI-compatible endpoint">
            <input
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-64"
              value={draft.baseUrl}
              onChange={(e) => update({ baseUrl: e.target.value })}
            />
          </SettingRow>
          <SettingRow
            label="API key"
            hint={
              draft.apiKeySet
                ? "Key stored in the OS keychain"
                : "Stored in the OS keychain, never in project files"
            }
          >
            <div className="flex items-center gap-2">
              <input
                type="password"
                className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-48"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                placeholder={draft.apiKeySet ? "••••••••" : "sk-…"}
              />
              <Button variant="outline" size="sm" onClick={saveKey}>
                Save key
              </Button>
            </div>
          </SettingRow>
          <SettingRow label="Architect model" hint="Planning and design decisions">
            <input
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-48"
              value={draft.models.architect}
              list="model-suggestions"
              onChange={(e) =>
                update({ models: { ...draft.models, architect: e.target.value } })
              }
            />
          </SettingRow>
          <SettingRow label="Builder agents" hint="Code and tests">
            <input
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-48"
              value={draft.models.builder}
              list="model-suggestions"
              onChange={(e) =>
                update({ models: { ...draft.models, builder: e.target.value } })
              }
            />
          </SettingRow>
          <datalist id="model-suggestions">
            <option value="deepseek-v4-pro" />
            <option value="deepseek-flash" />
          </datalist>
          <SettingRow label="Architect reasoning" hint="Thinking effort for planning runs">
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1"
              value={draft.reasoning.architect}
              onChange={(e) =>
                update({
                  reasoning: {
                    ...draft.reasoning,
                    architect: e.target.value as Settings["reasoning"]["architect"],
                  },
                })
              }
            >
              <option value="off">Off</option>
              <option value="low">Low</option>
              <option value="high">High</option>
              <option value="max">Max</option>
            </select>
          </SettingRow>
          <SettingRow label="Builder reasoning" hint="Thinking effort for code and tests">
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1"
              value={draft.reasoning.builder}
              onChange={(e) =>
                update({
                  reasoning: {
                    ...draft.reasoning,
                    builder: e.target.value as Settings["reasoning"]["builder"],
                  },
                })
              }
            >
              <option value="off">Off</option>
              <option value="low">Low</option>
              <option value="high">High</option>
              <option value="max">Max</option>
            </select>
          </SettingRow>
          <SettingRow label="Session budget" hint="Agents pause when spend reaches this">
            <input
              type="number"
              step="0.01"
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-24"
              value={draft.sessionBudgetUsd}
              onChange={(e) =>
                update({ sessionBudgetUsd: parseFloat(e.target.value) || 0 })
              }
            />
          </SettingRow>

          <h3 className="text-primary text-[11px] tracking-widest pt-8 pb-1">
            CONTEXT AND RULES
          </h3>
          <SettingRow label="Gate mode" hint="Agents read context files before any code">
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1"
              value={draft.gateMode}
              onChange={(e) =>
                update({ gateMode: e.target.value as Settings["gateMode"] })
              }
            >
              <option value="hard">Hard gate (recommended)</option>
              <option value="warn">Warn only</option>
            </select>
          </SettingRow>
          <SettingRow
            label="Re-read context every run"
            hint="Reloads all context files before each task"
          >
            <Toggle
              checked={draft.rereadContext}
              onChange={(v) => update({ rereadContext: v })}
              ariaLabel="Re-read context every run"
            />
          </SettingRow>
          <SettingRow label="Context files" hint="Edit them from the Architecture tab">
            <Button variant="ghost" size="sm" onClick={() => setMainTab("arch")}>
              Open →
            </Button>
          </SettingRow>

          <h3 className="text-primary text-[11px] tracking-widest pt-8 pb-1">
            REVIEW AND SAFETY
          </h3>
          <SettingRow label="Per-file review" hint="Always on">
            <Toggle checked disabled onChange={() => {}} />
          </SettingRow>
          <SettingRow label="Ask me on architecture conflicts" hint="Always on">
            <Toggle checked disabled onChange={() => {}} />
          </SettingRow>
          <SettingRow label="Approve shell commands" hint="Ask before agents run commands">
            <Toggle
              checked={draft.approveShellCommands}
              onChange={(v) => update({ approveShellCommands: v })}
            />
          </SettingRow>
          <SettingRow label="Protected paths" hint="One per line. Agents ask before editing.">
            <textarea
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-64 h-20 font-mono text-[12px]"
              value={draft.protectedPaths.join("\n")}
              onChange={(e) =>
                update({
                  protectedPaths: e.target.value
                    .split("\n")
                    .map((s) => s.trim())
                    .filter(Boolean),
                })
              }
            />
          </SettingRow>

          <h3 className="text-primary text-[11px] tracking-widest pt-8 pb-1">EDITOR</h3>
          <SettingRow label="Font size">
            <input
              type="number"
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-20"
              value={draft.editor.fontSize}
              onChange={(e) =>
                update({ editor: { ...draft.editor, fontSize: Number(e.target.value) || 13 } })
              }
            />
          </SettingRow>
          <SettingRow label="Word wrap">
            <Toggle
              checked={draft.editor.wordWrap}
              onChange={(v) => update({ editor: { ...draft.editor, wordWrap: v } })}
            />
          </SettingRow>
          <SettingRow label="Open modified files in" hint="Default view for modified files">
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1"
              value={draft.editor.defaultView}
              onChange={(e) =>
                update({
                  editor: {
                    ...draft.editor,
                    defaultView: e.target.value as "edit" | "changes",
                  },
                })
              }
            >
              <option value="changes">Changes</option>
              <option value="edit">Edit</option>
            </select>
          </SettingRow>

          <h3 className="text-primary text-[11px] tracking-widest pt-8 pb-1">
            APPEARANCE
          </h3>
          <SettingRow label="Theme">
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1"
              value={draft.theme}
              disabled
            >
              <option value="materialDark">Material dark</option>
            </select>
          </SettingRow>
          <SettingRow label="Interface font">
            <input
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-32 text-muted"
              value="Arial"
              readOnly
            />
          </SettingRow>
          <div className="pt-8 text-[11px] text-faint">
            Forge 0.1.0 · Windows and Ubuntu
          </div>
        </div>
      </div>
    </div>
  );
}