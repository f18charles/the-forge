import { useEffect, useRef, useState } from "react";
import SettingRow from "./SettingRow";
import Toggle from "@/components/ui/Toggle";
import Button from "@/components/ui/Button";
import { getBridge } from "@/bridge";
import { useAppStore } from "@/store/useAppStore";
import type { ProviderConfig, ProviderTestResult, Settings } from "@/types/protocol";

function headersToText(headers: Record<string, string>): string {
  return Object.entries(headers)
    .map(([k, v]) => `${k}: ${v}`)
    .join("\n");
}

function textToHeaders(text: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const line of text.split("\n")) {
    const idx = line.indexOf(":");
    if (idx <= 0) continue;
    const name = line.slice(0, idx).trim();
    const value = line.slice(idx + 1).trim();
    if (name) out[name] = value;
  }
  return out;
}

export default function SettingsPage() {
  const current = useAppStore((s) => s.settings);
  const saveSettings = useAppStore((s) => s.saveSettings);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const setStatus = useAppStore((s) => s.setStatus);
  const [draft, setDraft] = useState<Settings>(current);
  const [saved, setSaved] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [apiKey, setApiKey] = useState("");
  const [editingId, setEditingId] = useState<string>(current.providers[0]?.id ?? "");
  const [testModel, setTestModel] = useState("");
  const [testResult, setTestResult] = useState<ProviderTestResult | null>(null);
  const [modelStatus, setModelStatus] = useState("");
  const [newModelId, setNewModelId] = useState("");

  useEffect(() => {
    setDraft(current);
    if (!current.providers.some((p) => p.id === editingId)) {
      setEditingId(current.providers[0]?.id ?? "");
    }
  }, [current, editingId]);

  const editing: ProviderConfig | undefined =
    draft.providers.find((p) => p.id === editingId) ?? draft.providers[0];

  useEffect(() => {
    if (!editing) return;
    setTestModel((prev) => (prev ? prev : editing.models[0]?.id ?? ""));
  }, [editing?.id]);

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

  const patchProvider = (id: string, patch: Partial<ProviderConfig>) => {
    update({
      providers: draft.providers.map((p) => (p.id === id ? { ...p, ...patch } : p)),
    });
  };

  const saveKey = async () => {
    if (!editing || !apiKey.trim()) return;
    try {
      const next = await getBridge().setApiKey(editing.id, apiKey.trim());
      setApiKey("");
      setDraft(next);
      await saveSettings(next);
    } catch (e) {
      setStatus((e as { message?: string }).message ?? "Could not save the API key");
    }
  };

  const refreshModels = async () => {
    if (!editing) return;
    setModelStatus("Fetching…");
    try {
      const models = await getBridge().listModels(editing.id);
      patchProvider(editing.id, { models });
      setModelStatus(`${models.length} models`);
    } catch (e) {
      setModelStatus((e as { message?: string }).message ?? "Could not fetch models");
    }
  };

  const testConnection = async () => {
    if (!editing) return;
    setTestResult(null);
    const modelId = testModel.trim() || editing.models[0]?.id || "";
    try {
      const result = await getBridge().testProvider(editing.id, modelId);
      setTestResult(result);
    } catch (e) {
      setTestResult({
        ok: false,
        latencyMs: 0,
        error: {
          kind: "badRequest",
          message: (e as { message?: string }).message ?? "test failed",
          hint: "Check the provider settings.",
        },
      });
    }
  };

  const addProvider = () => {
    const id = `custom-${Date.now().toString(36)}`;
    update({
      providers: [
        ...draft.providers,
        {
          id,
          name: "Custom provider",
          kind: "openai",
          baseUrl: "",
          headers: {},
          models: [],
          apiKeySet: false,
        },
      ],
    });
    setEditingId(id);
  };

  const removeProvider = async (id: string) => {
    const providers = draft.providers.filter((p) => p.id !== id);
    const fallback = providers[0];
    const provider = draft.provider === id && fallback ? fallback.id : draft.provider;
    const repoint = (ref: Settings["models"]["architect"]) =>
      ref.provider === id && fallback
        ? { provider: fallback.id, model: fallback.models[0]?.id ?? "" }
        : ref;
    update({
      providers,
      provider,
      models: {
        architect: repoint(draft.models.architect),
        builder: repoint(draft.models.builder),
      },
    });
    try {
      await getBridge().clearApiKey(id);
    } catch {
      /* the provider is gone from settings even if the keychain call failed */
    }
  };

  const modelRefValue = (ref: Settings["models"]["architect"]) => `${ref.provider}/${ref.model}`;

  const modelOptions = draft.providers.flatMap((p) =>
    p.models.map((m) => ({ value: `${p.id}/${m.id}`, label: `${p.name} · ${m.id}` })),
  );

  const setRoleModel = (role: "architect" | "builder", value: string) => {
    const [provider, ...rest] = value.split("/");
    const model = rest.join("/");
    update({ models: { ...draft.models, [role]: { provider, model } } });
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
          <SettingRow label="Default provider" hint="Used for new sessions">
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1"
              value={draft.provider}
              onChange={(e) => update({ provider: e.target.value })}
            >
              {draft.providers.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
          </SettingRow>
          <SettingRow label="Edit provider" hint="Keys stay in the OS keychain">
            <div className="flex items-center gap-2">
              <select
                className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1"
                value={editing?.id ?? ""}
                onChange={(e) => {
                  setEditingId(e.target.value);
                  setTestResult(null);
                  setModelStatus("");
                  setTestModel("");
                }}
              >
                {draft.providers.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
              <Button variant="outline" size="sm" onClick={addProvider}>
                + Add provider
              </Button>
            </div>
          </SettingRow>
          {editing && (
            <>
              <SettingRow label="Name">
                <input
                  className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-64"
                  value={editing.name}
                  onChange={(e) => patchProvider(editing.id, { name: e.target.value })}
                />
              </SettingRow>
              <SettingRow label="Kind" hint="openai-compatible or anthropic messages">
                <select
                  className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1"
                  value={editing.kind}
                  onChange={(e) =>
                    patchProvider(editing.id, {
                      kind: e.target.value as ProviderConfig["kind"],
                    })
                  }
                >
                  <option value="openai">OpenAI-compatible</option>
                  <option value="anthropic">Anthropic</option>
                </select>
              </SettingRow>
              <SettingRow label="Base URL">
                <input
                  className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-64"
                  value={editing.baseUrl}
                  onChange={(e) => patchProvider(editing.id, { baseUrl: e.target.value })}
                />
              </SettingRow>
              <SettingRow label="Extra headers" hint="One per line: Name: value">
                <textarea
                  className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-64 h-16 font-mono text-[12px]"
                  value={headersToText(editing.headers)}
                  onChange={(e) =>
                    patchProvider(editing.id, { headers: textToHeaders(e.target.value) })
                  }
                />
              </SettingRow>
              <SettingRow
                label="API key"
                hint={
                  editing.apiKeySet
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
                    placeholder={editing.apiKeySet ? "••••••••" : "sk-…"}
                  />
                  <Button variant="outline" size="sm" onClick={saveKey}>
                    Save key
                  </Button>
                </div>
              </SettingRow>
              <SettingRow
                label="Test connection"
                hint={
                  testResult
                    ? testResult.ok
                      ? `OK · ${testResult.latencyMs}ms`
                      : `${testResult.error?.message ?? "failed"} — ${testResult.error?.hint ?? ""}`
                    : "Sends one tiny request"
                }
              >
                <div className="flex items-center gap-2">
                  <input
                    className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-48"
                    value={testModel}
                    onChange={(e) => setTestModel(e.target.value)}
                    placeholder="model id"
                  />
                  <Button variant="outline" size="sm" onClick={testConnection}>
                    Test
                  </Button>
                </div>
              </SettingRow>
              <SettingRow label="Models" hint={modelStatus || "Refresh fetches GET /models"}>
                <div className="flex flex-col gap-2 w-72">
                  <div className="flex items-center gap-2">
                    <Button variant="outline" size="sm" onClick={refreshModels}>
                      Refresh models
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => void removeProvider(editing.id)}
                    >
                      Remove provider
                    </Button>
                  </div>
                  {editing.models.map((m) => (
                    <div key={m.id} className="flex items-center gap-2 text-[12px]">
                      <span className="text-info font-mono flex-1 truncate">{m.id}</span>
                      <button
                        type="button"
                        aria-label={`Remove ${m.id}`}
                        className="text-faint hover:text-error"
                        onClick={() =>
                          patchProvider(editing.id, {
                            models: editing.models.filter((x) => x.id !== m.id),
                          })
                        }
                      >
                        ✕
                      </button>
                    </div>
                  ))}
                  <div className="flex items-center gap-2">
                    <input
                      className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-40"
                      value={newModelId}
                      onChange={(e) => setNewModelId(e.target.value)}
                      placeholder="model id"
                    />
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => {
                        const id = newModelId.trim();
                        if (!id || editing.models.some((m) => m.id === id)) return;
                        patchProvider(editing.id, {
                          models: [
                            ...editing.models,
                            {
                              id,
                              name: id,
                              contextWindow: null,
                              supportsTools: true,
                              supportsReasoning: false,
                            },
                          ],
                        });
                        setNewModelId("");
                      }}
                    >
                      Add model
                    </Button>
                  </div>
                </div>
              </SettingRow>
            </>
          )}
          <SettingRow label="Architect model" hint="Planning and design decisions">
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-64"
              value={modelRefValue(draft.models.architect)}
              onChange={(e) => setRoleModel("architect", e.target.value)}
            >
              {modelOptions.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </select>
          </SettingRow>
          <SettingRow label="Builder agents" hint="Code and tests">
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 w-64"
              value={modelRefValue(draft.models.builder)}
              onChange={(e) => setRoleModel("builder", e.target.value)}
            >
              {modelOptions.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </select>
          </SettingRow>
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
