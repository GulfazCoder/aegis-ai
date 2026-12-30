import { FormEvent, useCallback, useEffect, useMemo, useState } from "react";
import {
  AegisApiClient,
  ApprovalRecord,
  DeviceRecord,
  MessageRecord,
  TaskEventRecord,
  TaskRecord,
} from "./api/client";

type NavTab = "command" | "tasks" | "devices" | "policy";

const GATEWAY_URL =
  import.meta.env.VITE_AEGIS_GATEWAY_URL ?? "http://127.0.0.1:8080";

function statusTone(status: string): "cyan" | "amber" | "crimson" | "emerald" | "" {
  switch (status) {
    case "ONLINE":
    case "COMPLETED":
    case "APPROVED":
      return "emerald";
    case "RUNNING":
    case "QUEUED":
    case "VERIFYING":
    case "UNDERSTANDING":
    case "PLANNED":
      return "cyan";
    case "AWAITING_APPROVAL":
    case "PENDING":
    case "VERIFICATION_REQUIRED":
    case "COMPLETED_WITH_WARNINGS":
      return "amber";
    case "FAILED":
    case "CANCELLED":
    case "REVOKED":
    case "REJECTED":
    case "ERROR":
      return "crimson";
    default:
      return "";
  }
}

export function App() {
  const [tab, setTab] = useState<NavTab>("command");
  const [token, setToken] = useState<string | null>(() =>
    sessionStorage.getItem("aegis_token"),
  );
  const [secretInput, setSecretInput] = useState("");
  const [authError, setAuthError] = useState<string | null>(null);
  const [gatewayOnline, setGatewayOnline] = useState<boolean>(true);
  const [loading, setLoading] = useState(false);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);

  const [devices, setDevices] = useState<DeviceRecord[]>([]);
  const [selectedDeviceId, setSelectedDeviceId] = useState<string | null>(null);
  const [tasks, setTasks] = useState<TaskRecord[]>([]);
  const [selectedTaskId, setSelectedTaskId] = useState<string | null>(null);
  const [taskEvents, setTaskEvents] = useState<TaskEventRecord[]>([]);
  const [approvals, setApprovals] = useState<ApprovalRecord[]>([]);
  const [messages, setMessages] = useState<MessageRecord[]>([]);
  const [chatInput, setChatInput] = useState("");
  const [pairName, setPairName] = useState("");
  const [pairPlatform, setPairPlatform] = useState<"windows" | "kali_linux">("windows");
  const [pairingOutput, setPairingOutput] = useState<string | null>(null);
  const [stopStatus, setStopStatus] = useState<string | null>(null);

  const api = useMemo(
    () => new AegisApiClient(GATEWAY_URL, () => token),
    [token],
  );

  const refreshAll = useCallback(async () => {
    try {
      await api.healthLive();
      setGatewayOnline(true);
    } catch {
      setGatewayOnline(false);
      return;
    }

    if (!token) return;
    setLoading(true);
    setErrorBanner(null);
    try {
      const [devs, tks, apps, msgs] = await Promise.all([
        api.listDevices(),
        api.listTasks(),
        api.listApprovals(),
        api.listMessages(),
      ]);
      setDevices(devs);
      setTasks(tks);
      setApprovals(apps);
      setMessages(msgs);
      if (!selectedDeviceId && devs.length > 0) {
        setSelectedDeviceId(devs[0].id);
      }
      if (!selectedTaskId && tks.length > 0) {
        setSelectedTaskId(tks[0].id);
      }
    } catch (e) {
      setErrorBanner(e instanceof Error ? e.message : "Failed to refresh state");
    } finally {
      setLoading(false);
    }
  }, [api, token, selectedDeviceId, selectedTaskId]);

  useEffect(() => {
    void refreshAll();
    const timer = setInterval(() => void refreshAll(), 5000);
    return () => clearInterval(timer);
  }, [refreshAll]);

  useEffect(() => {
    if (!token || !selectedTaskId) {
      setTaskEvents([]);
      return;
    }
    void api
      .listTaskEvents(selectedTaskId)
      .then(setTaskEvents)
      .catch(() => setTaskEvents([]));
  }, [api, token, selectedTaskId, tasks]);

  async function handleLogin(e: FormEvent) {
    e.preventDefault();
    setAuthError(null);
    try {
      const session = await api.login(secretInput);
      sessionStorage.setItem("aegis_token", session.access_token);
      setToken(session.access_token);
      setSecretInput("");
    } catch (err) {
      setAuthError(err instanceof Error ? err.message : "Authentication failed");
    }
  }

  async function handleSendChat(e: FormEvent) {
    e.preventDefault();
    const text = chatInput.trim();
    if (!text) return;
    setChatInput("");
    setErrorBanner(null);
    try {
      await api.sendChat(text);
      await refreshAll();
    } catch (err) {
      setErrorBanner(err instanceof Error ? err.message : "Chat failed");
    }
  }

  async function handleApproval(a: ApprovalRecord, approve: boolean) {
    setErrorBanner(null);
    try {
      await api.decideApproval(a.id, approve, a.action_digest);
      await refreshAll();
    } catch (err) {
      setErrorBanner(err instanceof Error ? err.message : "Approval decision failed");
    }
  }

  async function handleEmergencyStop() {
    setStopStatus("Stop requested...");
    const active = tasks.filter(
      (t) => !["COMPLETED", "COMPLETED_WITH_WARNINGS", "FAILED", "CANCELLED"].includes(t.status),
    );
    try {
      await Promise.all(active.map((t) => api.cancelTask(t.id)));
      setStopStatus(`Stop confirmed (${active.length} active task(s) cancelled)`);
      await refreshAll();
    } catch (err) {
      setStopStatus(err instanceof Error ? err.message : "Stop failed");
    }
  }

  async function handleStartPairing(e: FormEvent) {
    e.preventDefault();
    if (!pairName.trim()) return;
    try {
      const res = await api.startPairing(pairName.trim(), pairPlatform);
      setPairingOutput(
        `Device ID: ${res.device.id} | Challenge: ${res.pairing_challenge}`,
      );
      setPairName("");
      await refreshAll();
    } catch (err) {
      setErrorBanner(err instanceof Error ? err.message : "Pairing failed");
    }
  }

  const selectedTask = tasks.find((t) => t.id === selectedTaskId) ?? null;

  if (!token) {
    return (
      <div
        style={{
          height: "100vh",
          display: "grid",
          placeItems: "center",
          background: "var(--aegis-obsidian)",
        }}
      >
        <form
          onSubmit={handleLogin}
          className="aegis-panel"
          style={{ width: 380, padding: 24, gap: 12 }}
        >
          <div className="aegis-brand" style={{ fontSize: 18 }}>
            <span className="aegis-brand-mark" />
            AEGIS AI
          </div>
          <div style={{ fontSize: 13, color: "var(--aegis-muted)" }}>
            Sign in with your local Aegis bootstrap secret.
          </div>
          {!gatewayOnline && (
            <div className="aegis-pill crimson">Gateway unreachable at {GATEWAY_URL}</div>
          )}
          {authError && <div className="aegis-pill crimson">{authError}</div>}
          <input
            type="password"
            className="aegis-input"
            placeholder="Bootstrap secret"
            value={secretInput}
            onChange={(e) => setSecretInput(e.target.value)}
            aria-label="Bootstrap secret"
          />
          <button type="submit" className="aegis-btn aegis-btn-primary">
            Authenticate Session
          </button>
        </form>
      </div>
    );
  }

  return (
    <div className="aegis-shell">
      <header className="aegis-topbar">
        <div className="aegis-brand">
          <span className="aegis-brand-mark" />
          AEGIS AI
          <span className={`aegis-pill ${gatewayOnline ? "emerald" : "crimson"}`}>
            {gatewayOnline ? "GATEWAY ONLINE" : "DISCONNECTED"}
          </span>
        </div>

        <nav className="aegis-nav" aria-label="Primary navigation">
          {(
            [
              ["command", "Command Center"],
              ["tasks", `Task Orchestrator (${tasks.length})`],
              ["devices", `Device Registry (${devices.length})`],
              ["policy", `Policy Engine (${approvals.length})`],
            ] as [NavTab, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              className={`aegis-nav-btn ${tab === id ? "active" : ""}`}
              onClick={() => setTab(id)}
            >
              {label}
            </button>
          ))}
        </nav>

        <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
          <button
            type="button"
            className="aegis-btn aegis-btn-crimson"
            onClick={handleEmergencyStop}
          >
            EMERGENCY STOP
          </button>
          <button
            type="button"
            className="aegis-btn"
            onClick={() => {
              void api.logout().catch(() => undefined);
              sessionStorage.removeItem("aegis_token");
              setToken(null);
            }}
          >
            Sign Out
          </button>
        </div>
      </header>

      <main style={{ overflow: "hidden", display: "flex", flexDirection: "column" }}>
        {(errorBanner || stopStatus || loading) && (
          <div
            style={{
              padding: "6px 14px",
              display: "flex",
              gap: 10,
              borderBottom: "1px solid var(--aegis-border)",
              fontSize: 12,
            }}
          >
            {loading && <span className="aegis-pill cyan">Syncing with Aegis Core...</span>}
            {stopStatus && <span className="aegis-pill amber">{stopStatus}</span>}
            {errorBanner && <span className="aegis-pill crimson">{errorBanner}</span>}
          </div>
        )}

        {tab === "command" && (
          <div className="aegis-grid-3">
            {/* Device Panel */}
            <section className="aegis-panel" aria-label="Device panel">
              <div className="aegis-panel-header">
                <span>Devices</span>
                <span className="aegis-pill">{devices.length}</span>
              </div>
              <div className="aegis-panel-body">
                {devices.length === 0 ? (
                  <div style={{ fontSize: 13, color: "var(--aegis-muted)" }}>
                    No paired devices yet. Pair one in Device Registry.
                  </div>
                ) : (
                  devices.map((d) => (
                    <div
                      key={d.id}
                      className="aegis-card"
                      style={{
                        cursor: "pointer",
                        borderColor:
                          selectedDeviceId === d.id
                            ? "var(--aegis-cyan)"
                            : "var(--aegis-border)",
                      }}
                      onClick={() => setSelectedDeviceId(d.id)}
                    >
                      <div
                        style={{
                          display: "flex",
                          justifyContent: "space-between",
                          marginBottom: 4,
                        }}
                      >
                        <strong style={{ fontSize: 13 }}>{d.name}</strong>
                        <span className={`aegis-pill ${statusTone(d.status)}`}>
                          {d.status}
                        </span>
                      </div>
                      <div style={{ fontSize: 12, color: "var(--aegis-muted)" }}>
                        {d.platform} · v{d.agent_version}
                      </div>
                    </div>
                  ))
                )}
              </div>
            </section>

            {/* Task Panel */}
            <section className="aegis-panel" aria-label="Task panel">
              <div className="aegis-panel-header">
                <span>Active & Recent Tasks</span>
                <span className="aegis-pill">{tasks.length}</span>
              </div>
              <div className="aegis-panel-body">
                {approvals.map((a) => (
                  <div
                    key={a.id}
                    className="aegis-card"
                    style={{ borderColor: "var(--aegis-amber)" }}
                  >
                    <div
                      style={{
                        display: "flex",
                        justifyContent: "space-between",
                        marginBottom: 6,
                      }}
                    >
                      <span className="aegis-pill amber">APPROVAL REQUIRED</span>
                      <span style={{ fontSize: 11, color: "var(--aegis-muted)" }}>
                        Expires {new Date(a.expires_at).toLocaleTimeString()}
                      </span>
                    </div>
                    <div style={{ fontSize: 13, fontWeight: 600, marginBottom: 4 }}>
                      {a.action_summary}
                    </div>
                    <div
                      style={{
                        fontSize: 11,
                        color: "var(--aegis-muted)",
                        marginBottom: 8,
                        wordBreak: "break-all",
                      }}
                    >
                      Digest: {a.action_digest}
                    </div>
                    <div style={{ display: "flex", gap: 8 }}>
                      <button
                        type="button"
                        className="aegis-btn aegis-btn-amber"
                        onClick={() => handleApproval(a, true)}
                      >
                        Approve Exact Action
                      </button>
                      <button
                        type="button"
                        className="aegis-btn aegis-btn-crimson"
                        onClick={() => handleApproval(a, false)}
                      >
                        Reject
                      </button>
                    </div>
                  </div>
                ))}

                {tasks.length === 0 ? (
                  <div style={{ fontSize: 13, color: "var(--aegis-muted)" }}>
                    No tasks created yet.
                  </div>
                ) : (
                  tasks.map((t) => (
                    <div
                      key={t.id}
                      className="aegis-card"
                      style={{
                        cursor: "pointer",
                        borderColor:
                          selectedTaskId === t.id
                            ? "var(--aegis-cyan)"
                            : "var(--aegis-border)",
                      }}
                      onClick={() => setSelectedTaskId(t.id)}
                    >
                      <div
                        style={{
                          display: "flex",
                          justifyContent: "space-between",
                          marginBottom: 4,
                        }}
                      >
                        <strong style={{ fontSize: 13 }}>
                          {t.original_instruction}
                        </strong>
                        <span className={`aegis-pill ${statusTone(t.status)}`}>
                          {t.status}
                        </span>
                      </div>
                      <div style={{ fontSize: 12, color: "var(--aegis-muted)" }}>
                        {t.progress_summary ?? "No summary"}
                      </div>
                    </div>
                  ))
                )}
              </div>
            </section>

            {/* Assistant Panel */}
            <section className="aegis-panel" aria-label="Assistant panel">
              <div className="aegis-panel-header">
                <span>Assistant</span>
                <span className="aegis-pill cyan">GEMINI</span>
              </div>
              <div className="aegis-panel-body">
                {messages.length === 0 ? (
                  <div style={{ fontSize: 13, color: "var(--aegis-muted)" }}>
                    Ask a question or submit an instruction.
                  </div>
                ) : (
                  messages.map((m) => (
                    <div key={m.id} className="aegis-card">
                      <div
                        style={{
                          fontSize: 11,
                          fontWeight: 700,
                          color:
                            m.role === "assistant"
                              ? "var(--aegis-cyan)"
                              : "var(--aegis-muted)",
                          marginBottom: 4,
                        }}
                      >
                        {m.role.toUpperCase()}
                      </div>
                      <div style={{ fontSize: 13, whiteSpace: "pre-wrap" }}>
                        {m.content}
                      </div>
                    </div>
                  ))
                )}
              </div>
              <form
                onSubmit={handleSendChat}
                style={{
                  padding: 10,
                  borderTop: "1px solid var(--aegis-border)",
                  display: "flex",
                  gap: 8,
                }}
              >
                <input
                  className="aegis-input"
                  placeholder="Message Aegis AI..."
                  value={chatInput}
                  onChange={(e) => setChatInput(e.target.value)}
                />
                <button type="submit" className="aegis-btn aegis-btn-primary">
                  Send
                </button>
              </form>
            </section>
          </div>
        )}

        {tab === "tasks" && (
          <div style={{ padding: 14, overflowY: "auto" }}>
            <div className="aegis-panel">
              <div className="aegis-panel-header">
                <span>Task Orchestrator</span>
                {selectedTask && (
                  <button
                    type="button"
                    className="aegis-btn aegis-btn-crimson"
                    onClick={() => void api.cancelTask(selectedTask.id).then(refreshAll)}
                  >
                    Cancel Selected
                  </button>
                )}
              </div>
              <div className="aegis-panel-body">
                {selectedTask ? (
                  <>
                    <div className="aegis-card">
                      <strong>{selectedTask.original_instruction}</strong>
                      <div style={{ marginTop: 6 }}>
                        <span className={`aegis-pill ${statusTone(selectedTask.status)}`}>
                          {selectedTask.status}
                        </span>
                      </div>
                    </div>
                    <h4 style={{ fontSize: 13, margin: "12px 0 8px" }}>
                      Backend Event Timeline
                    </h4>
                    {taskEvents.map((ev) => (
                      <div key={ev.id} className="aegis-card">
                        <span className="aegis-pill cyan">#{ev.sequence_no}</span>{" "}
                        <strong style={{ fontSize: 13 }}>{ev.event_type}</strong>
                        <span
                          style={{
                            float: "right",
                            fontSize: 11,
                            color: "var(--aegis-muted)",
                          }}
                        >
                          {new Date(ev.created_at).toLocaleTimeString()}
                        </span>
                      </div>
                    ))}
                  </>
                ) : (
                  <div style={{ color: "var(--aegis-muted)", fontSize: 13 }}>
                    Select a task from Command Center to inspect its timeline.
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        {tab === "devices" && (
          <div style={{ padding: 14, overflowY: "auto" }}>
            <div className="aegis-panel" style={{ marginBottom: 12 }}>
              <div className="aegis-panel-header">Pair New Device</div>
              <form
                onSubmit={handleStartPairing}
                className="aegis-panel-body"
                style={{ display: "flex", gap: 8, alignItems: "center" }}
              >
                <input
                  className="aegis-input"
                  placeholder="Device name (e.g. kali-box)"
                  value={pairName}
                  onChange={(e) => setPairName(e.target.value)}
                />
                <select
                  className="aegis-input"
                  style={{ width: 160 }}
                  value={pairPlatform}
                  onChange={(e) =>
                    setPairPlatform(e.target.value as "windows" | "kali_linux")
                  }
                >
                  <option value="windows">Windows</option>
                  <option value="kali_linux">Kali Linux</option>
                </select>
                <button type="submit" className="aegis-btn aegis-btn-primary">
                  Create Challenge
                </button>
              </form>
              {pairingOutput && (
                <div style={{ padding: "0 14px 12px", fontSize: 12, color: "var(--aegis-cyan)" }}>
                  {pairingOutput}
                </div>
              )}
            </div>

            <div className="aegis-panel">
              <div className="aegis-panel-header">Registered Devices</div>
              <div className="aegis-panel-body">
                {devices.map((d) => (
                  <div
                    key={d.id}
                    className="aegis-card"
                    style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}
                  >
                    <div>
                      <strong>{d.name}</strong>{" "}
                      <span className={`aegis-pill ${statusTone(d.status)}`}>{d.status}</span>
                      <div style={{ fontSize: 12, color: "var(--aegis-muted)", marginTop: 4 }}>
                        {d.platform} · {d.id}
                      </div>
                    </div>
                    {d.status !== "REVOKED" && (
                      <button
                        type="button"
                        className="aegis-btn aegis-btn-crimson"
                        onClick={() => void api.revokeDevice(d.id).then(refreshAll)}
                      >
                        Revoke
                      </button>
                    )}
                  </div>
                ))}
              </div>
            </div>
          </div>
        )}

        {tab === "policy" && (
          <div style={{ padding: 14, overflowY: "auto" }}>
            <div className="aegis-panel">
              <div className="aegis-panel-header">Pending Action-Bound Approvals</div>
              <div className="aegis-panel-body">
                {approvals.length === 0 ? (
                  <div style={{ fontSize: 13, color: "var(--aegis-muted)" }}>
                    No pending approvals.
                  </div>
                ) : (
                  approvals.map((a) => (
                    <div key={a.id} className="aegis-card">
                      <strong>{a.action_summary}</strong>
                      <div style={{ fontSize: 12, color: "var(--aegis-muted)", margin: "4px 0 8px" }}>
                        Task: {a.task_id} · Digest: {a.action_digest}
                      </div>
                      <div style={{ display: "flex", gap: 8 }}>
                        <button
                          type="button"
                          className="aegis-btn aegis-btn-amber"
                          onClick={() => handleApproval(a, true)}
                        >
                          Approve
                        </button>
                        <button
                          type="button"
                          className="aegis-btn aegis-btn-crimson"
                          onClick={() => handleApproval(a, false)}
                        >
                          Reject
                        </button>
                      </div>
                    </div>
                  ))
                )}
              </div>
            </div>
          </div>
        )}
      </main>
    </div>
  );
}
