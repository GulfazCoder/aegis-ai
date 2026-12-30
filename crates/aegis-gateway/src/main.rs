use std::net::SocketAddr;
use std::sync::Arc;

use aegis_config::AegisConfig;
use aegis_core::auth::{AuthError, AuthService};
use aegis_core::chat::{ChatError, ChatService};
use aegis_core::delegation::{DelegationError, DelegationService};
use aegis_core::devices::{DeviceError, DeviceService};
use aegis_core::tasks::{CreateTaskParams, TaskError, TaskService, VerifyTaskParams};
use aegis_db::postgres::PostgresStore;
use aegis_db::{AegisStore, ClientType, InMemoryStore};
use aegis_device_protocol::{DeviceCapability, DevicePlatform, DeviceWsMessage};
use aegis_domain::{ErrorCode, ErrorDetail, ErrorEnvelope, SCHEMA_VERSION_V1};
use aegis_gemini::{
    ConversationTurn, GeminiError, GeminiModelConfig, GeminiProvider, HttpGeminiAdapter,
    InterpretationOutput, StructuredTaskPlan,
};
use aegis_hermes::{HermesRuntime, HttpHermesAdapter, UnconfiguredHermesRuntime};
use aegis_observability::init_tracing;
use async_trait::async_trait;
use axum::extract::ws::{Message as WsMessage, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;
use tracing::info;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AegisConfig>,
    pub auth: Arc<AuthService>,
    pub chat: Arc<ChatService>,
    pub tasks: Arc<TaskService>,
    pub delegation: Arc<DelegationService>,
    pub devices: Arc<DeviceService>,
}

struct UnconfiguredGeminiProvider;

#[async_trait]
impl GeminiProvider for UnconfiguredGeminiProvider {
    async fn interpret(
        &self,
        _history: &[ConversationTurn],
        _user_message: &str,
    ) -> Result<InterpretationOutput, GeminiError> {
        Err(GeminiError::NotConfigured)
    }
}

#[derive(Serialize)]
struct HealthStatus {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

#[derive(Deserialize)]
struct LoginRequest {
    secret: String,
    client_type: ClientType,
}

#[derive(Serialize)]
struct SessionResponse {
    schema_version: &'static str,
    user_id: Uuid,
    session_id: Uuid,
    access_token: String,
    expires_at: chrono::DateTime<Utc>,
}

#[derive(Serialize)]
struct MeResponse {
    schema_version: &'static str,
    user_id: Uuid,
    username: String,
    session_id: Uuid,
    client_type: ClientType,
}

#[derive(Deserialize)]
struct CreateMessageRequest {
    content: String,
}

#[derive(Deserialize)]
struct ListMessagesQuery {
    #[serde(default = "default_limit")]
    limit: usize,
    #[serde(default)]
    offset: usize,
}

fn default_limit() -> usize {
    50
}

fn error_response(
    status: StatusCode,
    code: ErrorCode,
    message: impl Into<String>,
    retryable: bool,
) -> (StatusCode, Json<ErrorEnvelope>) {
    (
        status,
        Json(ErrorEnvelope {
            schema_version: SCHEMA_VERSION_V1.to_string(),
            error: ErrorDetail {
                code,
                message: message.into(),
                request_id: Uuid::now_v7().to_string(),
                retryable,
            },
        }),
    )
}

fn extract_bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .filter(|s| !s.is_empty())
}

async fn health_live() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(HealthStatus {
            status: "live",
            reason: None,
        }),
    )
}

async fn health_ready(State(state): State<AppState>) -> impl IntoResponse {
    let db_ready = state
        .config
        .database_url
        .as_deref()
        .is_some_and(|u| !u.is_empty());

    if db_ready {
        (
            StatusCode::OK,
            Json(HealthStatus {
                status: "ready",
                reason: None,
            }),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(HealthStatus {
                status: "not_ready",
                reason: Some("database_unconfigured"),
            }),
        )
    }
}

async fn auth_login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> impl IntoResponse {
    match state
        .auth
        .login(&payload.secret, payload.client_type, Utc::now())
        .await
    {
        Ok(issued) => (
            StatusCode::OK,
            Json(SessionResponse {
                schema_version: SCHEMA_VERSION_V1,
                user_id: issued.user.id,
                session_id: issued.session.id,
                access_token: issued.access_token,
                expires_at: issued.session.expires_at,
            }),
        )
            .into_response(),
        Err(_) => error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Invalid authentication credentials.",
            false,
        )
        .into_response(),
    }
}

async fn auth_refresh(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };

    match state.auth.refresh(token, Utc::now()).await {
        Ok(issued) => (
            StatusCode::OK,
            Json(SessionResponse {
                schema_version: SCHEMA_VERSION_V1,
                user_id: issued.user.id,
                session_id: issued.session.id,
                access_token: issued.access_token,
                expires_at: issued.session.expires_at,
            }),
        )
            .into_response(),
        Err(_) => error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response(),
    }
}

async fn auth_logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };

    match state.auth.logout(token, Utc::now()).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response(),
    }
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };

    match state.auth.authenticate(token, Utc::now()).await {
        Ok((user, session)) => (
            StatusCode::OK,
            Json(MeResponse {
                schema_version: SCHEMA_VERSION_V1,
                user_id: user.id,
                username: user.username,
                session_id: session.id,
                client_type: session.client_type,
            }),
        )
            .into_response(),
        Err(_) => error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response(),
    }
}

async fn create_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<CreateMessageRequest>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };

    let Ok((user, session)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state
        .auth
        .append_message(user.id, session.id, "user", &payload.content, Utc::now())
        .await
    {
        Ok(msg) => (StatusCode::CREATED, Json(msg)).into_response(),
        Err(AuthError::Forbidden) => error_response(
            StatusCode::FORBIDDEN,
            ErrorCode::PermissionDenied,
            "Access denied.",
            false,
        )
        .into_response(),
        Err(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::ActionExecutionFailed,
            "Unable to persist message.",
            true,
        )
        .into_response(),
    }
}

async fn list_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListMessagesQuery>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };

    let Ok((user, session)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    let limit = query.limit.min(200);
    match state
        .auth
        .list_messages(user.id, session.id, limit, query.offset)
        .await
    {
        Ok(msgs) => (StatusCode::OK, Json(msgs)).into_response(),
        Err(_) => error_response(
            StatusCode::FORBIDDEN,
            ErrorCode::PermissionDenied,
            "Access denied.",
            false,
        )
        .into_response(),
    }
}

async fn chat_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<CreateMessageRequest>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };

    let Ok((user, session)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state
        .chat
        .handle_message(user.id, session.id, &payload.content)
        .await
    {
        Ok(outcome) => (StatusCode::OK, Json(outcome)).into_response(),
        Err(ChatError::Provider(GeminiError::RateLimited)) => error_response(
            StatusCode::TOO_MANY_REQUESTS,
            ErrorCode::ProviderRateLimited,
            "Gemini rate limit exceeded. Please try again shortly.",
            true,
        )
        .into_response(),
        Err(ChatError::Provider(GeminiError::NotConfigured | GeminiError::Unavailable)) => {
            error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorCode::ProviderUnavailable,
                "Gemini provider is not available.",
                true,
            )
            .into_response()
        }
        Err(ChatError::Provider(GeminiError::Timeout)) => error_response(
            StatusCode::GATEWAY_TIMEOUT,
            ErrorCode::ProviderUnavailable,
            "Gemini request timed out.",
            true,
        )
        .into_response(),
        Err(ChatError::Provider(GeminiError::MalformedOutput(_) | GeminiError::InvalidPlan(_))) => {
            error_response(
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorCode::ActionRejectedByPolicy,
                "Model output failed Aegis plan validation.",
                false,
            )
            .into_response()
        }
        Err(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::ActionExecutionFailed,
            "Unable to process chat request.",
            true,
        )
        .into_response(),
    }
}

#[derive(Deserialize)]
struct CreateTaskRequest {
    instruction: String,
    device_id: Option<Uuid>,
    idempotency_key: Option<String>,
    plan: StructuredTaskPlan,
}

#[derive(Deserialize, Default)]
struct ApprovalDecisionRequest {
    action_digest: Option<String>,
}

fn task_error_response(err: TaskError) -> axum::response::Response {
    match err {
        TaskError::InvalidPlan(e) => error_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            ErrorCode::ActionRejectedByPolicy,
            e.to_string(),
            false,
        )
        .into_response(),
        TaskError::PolicyDenied(msg) => error_response(
            StatusCode::FORBIDDEN,
            ErrorCode::ActionRejectedByPolicy,
            msg,
            false,
        )
        .into_response(),
        TaskError::Forbidden => error_response(
            StatusCode::FORBIDDEN,
            ErrorCode::PermissionDenied,
            "Access denied.",
            false,
        )
        .into_response(),
        TaskError::NotFound => error_response(
            StatusCode::NOT_FOUND,
            ErrorCode::TaskStateConflict,
            "Task or approval not found.",
            false,
        )
        .into_response(),
        TaskError::Conflict(msg) => error_response(
            StatusCode::CONFLICT,
            ErrorCode::TaskStateConflict,
            msg,
            false,
        )
        .into_response(),
        TaskError::Storage(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::ActionExecutionFailed,
            "Task storage error.",
            true,
        )
        .into_response(),
    }
}

async fn create_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<CreateTaskRequest>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, session)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state
        .tasks
        .create_and_plan_task(CreateTaskParams {
            user_id: user.id,
            session_id: Some(session.id),
            device_id: payload.device_id,
            instruction: payload.instruction,
            plan: payload.plan,
            idempotency_key: payload.idempotency_key,
            now: Utc::now(),
        })
        .await
    {
        Ok(outcome) => {
            let status = if outcome.created_new {
                StatusCode::CREATED
            } else {
                StatusCode::OK
            };
            (status, Json(outcome)).into_response()
        }
        Err(e) => task_error_response(e),
    }
}

async fn list_tasks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListMessagesQuery>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state
        .tasks
        .list_tasks(user.id, query.limit.min(200), query.offset)
        .await
    {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(e) => task_error_response(e),
    }
}

async fn get_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<Uuid>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state.tasks.get_task(user.id, task_id).await {
        Ok(task) => (StatusCode::OK, Json(task)).into_response(),
        Err(e) => task_error_response(e),
    }
}

async fn list_task_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<Uuid>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state.tasks.list_task_events(user.id, task_id).await {
        Ok(events) => (StatusCode::OK, Json(events)).into_response(),
        Err(e) => task_error_response(e),
    }
}

async fn cancel_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<Uuid>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state.tasks.cancel_task(user.id, task_id, Utc::now()).await {
        Ok(task) => (StatusCode::OK, Json(task)).into_response(),
        Err(e) => task_error_response(e),
    }
}

async fn list_approvals(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state
        .tasks
        .list_pending_approvals(user.id, Utc::now())
        .await
    {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(e) => task_error_response(e),
    }
}

async fn decide_approval_handler(
    state: AppState,
    headers: HeaderMap,
    approval_id: Uuid,
    approve: bool,
    payload: Option<Json<ApprovalDecisionRequest>>,
) -> axum::response::Response {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    let digest = payload.and_then(|p| p.0.action_digest);
    match state
        .tasks
        .decide_approval(user.id, approval_id, digest.as_deref(), approve, Utc::now())
        .await
    {
        Ok((approval, task)) => (
            StatusCode::OK,
            Json(serde_json::json!({ "approval": approval, "task": task })),
        )
            .into_response(),
        Err(e) => task_error_response(e),
    }
}

async fn approve_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(approval_id): Path<Uuid>,
    payload: Option<Json<ApprovalDecisionRequest>>,
) -> impl IntoResponse {
    decide_approval_handler(state, headers, approval_id, true, payload).await
}

async fn reject_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(approval_id): Path<Uuid>,
    payload: Option<Json<ApprovalDecisionRequest>>,
) -> impl IntoResponse {
    decide_approval_handler(state, headers, approval_id, false, payload).await
}

#[derive(Deserialize)]
struct DelegateTaskRequest {
    allowed_capabilities: Vec<String>,
    workspace_scope: Option<String>,
}

async fn delegate_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<Uuid>,
    Json(payload): Json<DelegateTaskRequest>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state
        .delegation
        .delegate_queued_task(
            user.id,
            task_id,
            payload.allowed_capabilities,
            payload.workspace_scope,
            Utc::now(),
        )
        .await
    {
        Ok(out) => (StatusCode::OK, Json(out)).into_response(),
        Err(DelegationError::Forbidden) => error_response(
            StatusCode::FORBIDDEN,
            ErrorCode::PermissionDenied,
            "Access denied.",
            false,
        )
        .into_response(),
        Err(DelegationError::NotFound) => error_response(
            StatusCode::NOT_FOUND,
            ErrorCode::TaskStateConflict,
            "Task not found.",
            false,
        )
        .into_response(),
        Err(DelegationError::InvalidState(msg)) => error_response(
            StatusCode::CONFLICT,
            ErrorCode::TaskStateConflict,
            msg,
            false,
        )
        .into_response(),
        Err(_) => error_response(
            StatusCode::BAD_GATEWAY,
            ErrorCode::ProviderUnavailable,
            "Delegation failed.",
            true,
        )
        .into_response(),
    }
}

async fn list_task_runs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<Uuid>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state.delegation.list_runs(user.id, task_id).await {
        Ok(runs) => (StatusCode::OK, Json(runs)).into_response(),
        Err(DelegationError::Forbidden) => error_response(
            StatusCode::FORBIDDEN,
            ErrorCode::PermissionDenied,
            "Access denied.",
            false,
        )
        .into_response(),
        Err(_) => error_response(
            StatusCode::NOT_FOUND,
            ErrorCode::TaskStateConflict,
            "Task not found.",
            false,
        )
        .into_response(),
    }
}

#[derive(Deserialize)]
struct StartPairingRequest {
    name: String,
    platform: DevicePlatform,
}

#[derive(Deserialize)]
struct CompletePairingRequest {
    device_id: Uuid,
    pairing_challenge: String,
    agent_version: String,
    os_version: Option<String>,
    capabilities: Vec<DeviceCapability>,
}

fn device_error_response(err: DeviceError) -> axum::response::Response {
    match err {
        DeviceError::Forbidden => error_response(
            StatusCode::FORBIDDEN,
            ErrorCode::PermissionDenied,
            "Device access denied or revoked.",
            false,
        )
        .into_response(),
        DeviceError::NotFound => error_response(
            StatusCode::NOT_FOUND,
            ErrorCode::DeviceOffline,
            "Device not found.",
            false,
        )
        .into_response(),
        DeviceError::Storage(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::ActionExecutionFailed,
            "Device storage error.",
            true,
        )
        .into_response(),
    }
}

async fn list_devices(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state.devices.list_devices(user.id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(e) => device_error_response(e),
    }
}

async fn start_device_pairing(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<StartPairingRequest>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state
        .devices
        .start_pairing(user.id, &payload.name, payload.platform, Utc::now())
        .await
    {
        Ok(out) => (StatusCode::CREATED, Json(out)).into_response(),
        Err(e) => device_error_response(e),
    }
}

async fn complete_device_pairing(
    State(state): State<AppState>,
    Json(payload): Json<CompletePairingRequest>,
) -> impl IntoResponse {
    match state
        .devices
        .complete_pairing(
            payload.device_id,
            &payload.pairing_challenge,
            payload.agent_version,
            payload.os_version,
            payload.capabilities,
            Utc::now(),
        )
        .await
    {
        Ok(out) => (StatusCode::OK, Json(out)).into_response(),
        Err(e) => device_error_response(e),
    }
}

async fn get_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(device_id): Path<Uuid>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state.devices.get_device(device_id, user.id).await {
        Ok(dev) => (StatusCode::OK, Json(dev)).into_response(),
        Err(e) => device_error_response(e),
    }
}

async fn revoke_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(device_id): Path<Uuid>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state
        .devices
        .revoke_device(device_id, user.id, Utc::now())
        .await
    {
        Ok(dev) => (StatusCode::OK, Json(dev)).into_response(),
        Err(e) => device_error_response(e),
    }
}

async fn get_device_capabilities(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(device_id): Path<Uuid>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state.devices.list_capabilities(device_id, user.id).await {
        Ok(caps) => (StatusCode::OK, Json(caps)).into_response(),
        Err(e) => device_error_response(e),
    }
}

async fn device_ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(device_id): Path<Uuid>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Device authentication required.",
            false,
        )
        .into_response();
    };

    if state
        .devices
        .authenticate_device(device_id, token, Utc::now())
        .await
        .is_err()
    {
        return error_response(
            StatusCode::FORBIDDEN,
            ErrorCode::PermissionDenied,
            "Device credential invalid or revoked.",
            false,
        )
        .into_response();
    }

    ws.on_upgrade(move |socket| handle_device_ws(socket, state, device_id))
}

async fn handle_device_ws(mut socket: WebSocket, state: AppState, device_id: Uuid) {
    while let Some(Ok(msg)) = socket.recv().await {
        if let WsMessage::Text(text) = msg {
            if let Ok(DeviceWsMessage::Heartbeat { .. }) =
                serde_json::from_str::<DeviceWsMessage>(&text)
            {
                if state
                    .devices
                    .heartbeat(device_id, Utc::now())
                    .await
                    .is_err()
                {
                    let revoked = DeviceWsMessage::Revoked { device_id };
                    if let Ok(payload) = serde_json::to_string(&revoked) {
                        let _ = socket.send(WsMessage::Text(payload.into())).await;
                    }
                    break;
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct VerifyTaskRequest {
    action_type: String,
    reported_success: bool,
    evidence: Option<serde_json::Value>,
    #[serde(default)]
    warnings: Vec<String>,
}

async fn verify_task_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<Uuid>,
    Json(payload): Json<VerifyTaskRequest>,
) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Authentication required.",
            false,
        )
        .into_response();
    };
    let Ok((user, _)) = state.auth.authenticate(token, Utc::now()).await else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            ErrorCode::AuthRequired,
            "Session is invalid or expired.",
            false,
        )
        .into_response();
    };

    match state
        .tasks
        .verify_task(VerifyTaskParams {
            user_id: user.id,
            task_id,
            action_type: &payload.action_type,
            reported_success: payload.reported_success,
            evidence: payload.evidence.as_ref(),
            warnings: payload.warnings,
            now: Utc::now(),
        })
        .await
    {
        Ok((task, report)) => (
            StatusCode::OK,
            Json(serde_json::json!({ "task": task, "verification": report })),
        )
            .into_response(),
        Err(e) => task_error_response(e),
    }
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health/live", get(health_live))
        .route("/health/ready", get(health_ready))
        .route("/api/v1/auth/login", post(auth_login))
        .route("/api/v1/auth/refresh", post(auth_refresh))
        .route("/api/v1/auth/logout", post(auth_logout))
        .route("/api/v1/me", get(me))
        .route("/api/v1/chat", post(chat_message))
        .route("/api/v1/messages", get(list_messages).post(create_message))
        .route("/api/v1/tasks", get(list_tasks).post(create_task))
        .route("/api/v1/tasks/{task_id}", get(get_task))
        .route("/api/v1/tasks/{task_id}/events", get(list_task_events))
        .route("/api/v1/tasks/{task_id}/cancel", post(cancel_task))
        .route("/api/v1/tasks/{task_id}/delegate", post(delegate_task))
        .route("/api/v1/tasks/{task_id}/runs", get(list_task_runs))
        .route("/api/v1/tasks/{task_id}/verify", post(verify_task_handler))
        .route("/api/v1/approvals", get(list_approvals))
        .route(
            "/api/v1/approvals/{approval_id}/approve",
            post(approve_action),
        )
        .route(
            "/api/v1/approvals/{approval_id}/reject",
            post(reject_action),
        )
        .route("/api/v1/devices", get(list_devices))
        .route("/api/v1/devices/pairing", post(start_device_pairing))
        .route(
            "/api/v1/devices/pairing/complete",
            post(complete_device_pairing),
        )
        .route("/api/v1/devices/{device_id}", get(get_device))
        .route("/api/v1/devices/{device_id}/revoke", post(revoke_device))
        .route(
            "/api/v1/devices/{device_id}/capabilities",
            get(get_device_capabilities),
        )
        .route("/ws/v1/devices/{device_id}", get(device_ws_handler))
        .with_state(state)
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TraceLayer::new_for_http())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = AegisConfig::from_env()?;
    init_tracing(&config.env, &config.log_level);

    let store: Arc<dyn AegisStore> = if let Some(db_url) = config.database_url.as_deref() {
        let pg = PostgresStore::connect(db_url).await?;
        pg.migrate().await?;
        info!("Connected to PostgreSQL and applied migrations");
        Arc::new(pg)
    } else {
        info!("DATABASE_URL unset; using InMemoryStore");
        Arc::new(InMemoryStore::default())
    };

    let addr: SocketAddr = format!("{}:{}", config.bind_address, config.port).parse()?;
    let gemini: Arc<dyn GeminiProvider> = if let Some(api_key) = config.gemini_api_key.clone() {
        Arc::new(HttpGeminiAdapter::new(
            api_key,
            GeminiModelConfig {
                model_id: config.gemini_model_id.clone(),
                timeout_secs: 20,
            },
        )?)
    } else {
        info!("GEMINI_API_KEY unset; chat provider disabled until configured");
        Arc::new(UnconfiguredGeminiProvider)
    };

    let hermes: Arc<dyn HermesRuntime> = if let Some(base_url) = config.hermes_base_url.clone() {
        Arc::new(HttpHermesAdapter::new(
            base_url,
            config.hermes_auth_token.clone(),
            60,
        )?)
    } else {
        info!("HERMES_BASE_URL unset; Hermes delegation disabled until configured");
        Arc::new(UnconfiguredHermesRuntime)
    };

    let auth = Arc::new(AuthService::new(
        store.clone(),
        config.token_signing_key.clone(),
    ));
    let chat = Arc::new(ChatService::new(store.clone(), gemini));
    let tasks = Arc::new(TaskService::new(store.clone()));
    let delegation = Arc::new(DelegationService::new(store.clone(), hermes));
    let devices = Arc::new(DeviceService::new(store));
    let recovered = tasks.reconcile_on_startup(Utc::now()).await?;
    if recovered > 0 {
        info!(recovered, "Reconciled transient tasks on startup");
    }
    let state = AppState {
        config: Arc::new(config),
        auth,
        chat,
        tasks,
        delegation,
        devices,
    };
    let app = build_router(state);

    info!(%addr, "Aegis Gateway listening");
    let listener = TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::Request;
    use std::collections::HashMap;
    use tower::ServiceExt;

    fn test_state(with_db: bool) -> AppState {
        let mut map = HashMap::new();
        map.insert("AEGIS_TOKEN_SIGNING_KEY", "test-bootstrap-secret");
        if with_db {
            map.insert(
                "DATABASE_URL",
                "postgres://aegis:change-me@localhost:5432/aegis",
            );
        }
        let cfg = AegisConfig::from_lookup(|k| map.get(k).map(|v| (*v).to_string())).unwrap();
        let store = Arc::new(InMemoryStore::default());
        let auth = Arc::new(AuthService::new(
            store.clone(),
            cfg.token_signing_key.clone(),
        ));
        let chat = Arc::new(ChatService::new(
            store.clone(),
            Arc::new(UnconfiguredGeminiProvider),
        ));
        let tasks = Arc::new(TaskService::new(store.clone()));
        let delegation = Arc::new(DelegationService::new(
            store.clone(),
            Arc::new(UnconfiguredHermesRuntime),
        ));
        let devices = Arc::new(DeviceService::new(store));
        AppState {
            config: Arc::new(cfg),
            auth,
            chat,
            tasks,
            delegation,
            devices,
        }
    }

    #[tokio::test]
    async fn health_live_returns_ok() {
        let app = build_router(test_state(false));
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn health_ready_distinguishes_unconfigured_db() {
        let app_unready = build_router(test_state(false));
        let res_unready = app_unready
            .oneshot(
                Request::builder()
                    .uri("/health/ready")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_unready.status(), StatusCode::SERVICE_UNAVAILABLE);

        let app_ready = build_router(test_state(true));
        let res_ready = app_ready
            .oneshot(
                Request::builder()
                    .uri("/health/ready")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_ready.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn protected_routes_require_auth_and_support_session_flow() {
        let state = test_state(true);

        let unauth = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/me")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let login_res = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"secret":"test-bootstrap-secret","client_type":"desktop"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_res.status(), StatusCode::OK);

        let body = to_bytes(login_res.into_body(), 1024 * 16).await.unwrap();
        let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let token = parsed["access_token"].as_str().unwrap();

        let msg_res = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/messages")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::from(r#"{"content":"Hello Aegis"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(msg_res.status(), StatusCode::CREATED);

        let list_res = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/messages")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);

        // M3: create medium-risk task -> AWAITING_APPROVAL -> approve -> QUEUED -> cancel -> CANCELLED
        let create_task_res = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/tasks")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::from(
                        r#"{
                          "instruction": "Launch approved editor",
                          "idempotency_key": "m3-test-1",
                          "plan": {
                            "schema_version": "1.0",
                            "intent_summary": "Launch approved editor",
                            "target_device_hint": null,
                            "required_capabilities": ["application.launch"],
                            "verification_strategy": "Check window state",
                            "steps": [{
                              "sequence": 0,
                              "name": "Launch editor",
                              "action_type": "application.launch",
                              "arguments": {"app": "notepad"},
                              "expected_outcome": "Editor opens",
                              "risk_hint": "LOW"
                            }]
                          }
                        }"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_task_res.status(), StatusCode::CREATED);
        let task_body = to_bytes(create_task_res.into_body(), 1024 * 32)
            .await
            .unwrap();
        let created: serde_json::Value = serde_json::from_slice(&task_body).unwrap();
        assert_eq!(created["task"]["status"], "AWAITING_APPROVAL");
        let task_id = created["task"]["id"].as_str().unwrap();
        let approval_id = created["approval"]["id"].as_str().unwrap();
        let digest = created["approval"]["action_digest"].as_str().unwrap();

        let approve_res = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/approvals/{approval_id}/approve"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::from(format!(r#"{{"action_digest":"{digest}"}}"#)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(approve_res.status(), StatusCode::OK);

        let cancel_res = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/tasks/{task_id}/cancel"))
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cancel_res.status(), StatusCode::OK);
        let cancel_body = to_bytes(cancel_res.into_body(), 1024 * 16).await.unwrap();
        let cancelled: serde_json::Value = serde_json::from_slice(&cancel_body).unwrap();
        assert_eq!(cancelled["status"], "CANCELLED");

        // M6: End-to-end device pairing + low-risk workspace.health task + independent verification -> COMPLETED
        let pair_start = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/devices/pairing")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::from(r#"{"name":"win-dev","platform":"windows"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pair_start.status(), StatusCode::CREATED);
        let pair_body = to_bytes(pair_start.into_body(), 1024 * 16).await.unwrap();
        let pair_json: serde_json::Value = serde_json::from_slice(&pair_body).unwrap();
        let device_id = pair_json["device"]["id"].as_str().unwrap();
        let challenge = pair_json["pairing_challenge"].as_str().unwrap();

        let pair_complete = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/devices/pairing/complete")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(
                        r#"{{"device_id":"{device_id}","pairing_challenge":"{challenge}","agent_version":"0.1.0","os_version":"Windows 11","capabilities":[{{"capability":"workspace.health","schema_version":"1.0","enabled":true}}]}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pair_complete.status(), StatusCode::OK);

        let e2e_task = build_router(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/tasks")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::from(format!(
                        r#"{{"instruction":"Check workspace health","device_id":"{device_id}","plan":{{"schema_version":"1.0","intent_summary":"Check health","target_device_hint":null,"required_capabilities":["workspace.health"],"verification_strategy":"Verify platform field","steps":[{{"sequence":0,"name":"Health","action_type":"workspace.health","arguments":{{}},"expected_outcome":"Platform reported","risk_hint":"LOW"}}]}}}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(e2e_task.status(), StatusCode::CREATED);
        let e2e_body = to_bytes(e2e_task.into_body(), 1024 * 16).await.unwrap();
        let e2e_json: serde_json::Value = serde_json::from_slice(&e2e_body).unwrap();
        let e2e_task_id = e2e_json["task"]["id"].as_str().unwrap();

        let verify_res = build_router(state)
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/tasks/{e2e_task_id}/verify"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::from(
                        r#"{"action_type":"workspace.health","reported_success":true,"evidence":{"platform":"windows"}}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(verify_res.status(), StatusCode::OK);
        let verify_body = to_bytes(verify_res.into_body(), 1024 * 16).await.unwrap();
        let verified: serde_json::Value = serde_json::from_slice(&verify_body).unwrap();
        assert_eq!(verified["task"]["status"], "COMPLETED");
        assert_eq!(verified["verification"]["outcome"], "PASSED");
    }
}
