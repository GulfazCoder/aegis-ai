export interface SessionResponse {
  schema_version: string;
  user_id: string;
  session_id: string;
  access_token: string;
  expires_at: string;
}

export interface DeviceRecord {
  id: string;
  user_id: string;
  name: string;
  platform: "windows" | "kali_linux";
  os_version: string | null;
  agent_version: string;
  status: "PENDING" | "ONLINE" | "OFFLINE" | "REVOKED" | "ERROR";
  last_seen_at: string | null;
}

export interface TaskRecord {
  id: string;
  user_id: string;
  device_id: string | null;
  original_instruction: string;
  status: string;
  risk_level: "LOW" | "MEDIUM" | "HIGH" | null;
  progress_summary: string | null;
  created_at: string;
  updated_at: string;
}

export interface TaskEventRecord {
  id: string;
  task_id: string;
  event_type: string;
  sequence_no: number;
  created_at: string;
}

export interface ApprovalRecord {
  id: string;
  task_id: string;
  action_id: string;
  status: "PENDING" | "APPROVED" | "REJECTED" | "EXPIRED" | "CANCELLED";
  action_summary: string;
  action_digest: string;
  expires_at: string;
}

export interface MessageRecord {
  id: string;
  session_id: string;
  role: string;
  content: string;
  created_at: string;
}

export interface ChatOutcome {
  intent: string;
  user_message: MessageRecord;
  assistant_message: MessageRecord;
  clarification_question: string | null;
  validated_plan: Record<string, unknown> | null;
}

export class AegisApiClient {
  constructor(
    private baseUrl: string,
    private getToken: () => string | null,
  ) {}

  private async request<T>(path: string, init: RequestInit = {}): Promise<T> {
    const headers = new Headers(init.headers);
    if (!headers.has("Content-Type") && init.body) {
      headers.set("Content-Type", "application/json");
    }
    const token = this.getToken();
    if (token) {
      headers.set("Authorization", `Bearer ${token}`);
    }

    const res = await fetch(`${this.baseUrl}${path}`, { ...init, headers });
    if (res.status === 204) {
      return undefined as T;
    }
    const data = await res.json().catch(() => null);
    if (!res.ok) {
      const msg = data?.error?.message ?? `Request failed (${res.status})`;
      throw new Error(msg);
    }
    return data as T;
  }

  healthLive(): Promise<{ status: string }> {
    return this.request("/health/live");
  }

  login(secret: string): Promise<SessionResponse> {
    return this.request("/api/v1/auth/login", {
      method: "POST",
      body: JSON.stringify({ secret, client_type: "desktop" }),
    });
  }

  logout(): Promise<void> {
    return this.request("/api/v1/auth/logout", { method: "POST" });
  }

  listMessages(): Promise<MessageRecord[]> {
    return this.request("/api/v1/messages");
  }

  sendChat(content: string): Promise<ChatOutcome> {
    return this.request("/api/v1/chat", {
      method: "POST",
      body: JSON.stringify({ content }),
    });
  }

  listDevices(): Promise<DeviceRecord[]> {
    return this.request("/api/v1/devices");
  }

  startPairing(name: string, platform: "windows" | "kali_linux") {
    return this.request<{ device: DeviceRecord; pairing_challenge: string }>(
      "/api/v1/devices/pairing",
      {
        method: "POST",
        body: JSON.stringify({ name, platform }),
      },
    );
  }

  revokeDevice(deviceId: string): Promise<DeviceRecord> {
    return this.request(`/api/v1/devices/${deviceId}/revoke`, {
      method: "POST",
    });
  }

  listTasks(): Promise<TaskRecord[]> {
    return this.request("/api/v1/tasks");
  }

  listTaskEvents(taskId: string): Promise<TaskEventRecord[]> {
    return this.request(`/api/v1/tasks/${taskId}/events`);
  }

  cancelTask(taskId: string): Promise<TaskRecord> {
    return this.request(`/api/v1/tasks/${taskId}/cancel`, { method: "POST" });
  }

  listApprovals(): Promise<ApprovalRecord[]> {
    return this.request("/api/v1/approvals");
  }

  decideApproval(
    approvalId: string,
    approve: boolean,
    actionDigest: string,
  ): Promise<unknown> {
    const action = approve ? "approve" : "reject";
    return this.request(`/api/v1/approvals/${approvalId}/${action}`, {
      method: "POST",
      body: JSON.stringify({ action_digest: actionDigest }),
    });
  }
}
