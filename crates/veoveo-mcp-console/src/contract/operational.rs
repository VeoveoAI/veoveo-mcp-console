//! Closed metadata-only wire projections of the Hub's operational views.
use chrono::{DateTime, NaiveDate, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use veoveo_audit_contract::{AuditRequestId, AuditTraceId};
use veoveo_hub_sdk::registration::{Access, Risk};
use veoveo_hub_sdk::{
    CanonicalTaskId, DeploymentId, HubProfileId, OAuthClientId, PrincipalKind, SingleOutput, tool,
};
use veoveo_types::{GroupId, PermissionName, PrincipalId, RoleId, ServerSlug, Sha256Digest};
use veoveo_usage_contract::{Money, Quantity, UsageKind, UsagePhase};

use super::ConsoleProvider;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OperationalScope {
    #[default]
    Own,
    Tenant,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ActorView {
    #[default]
    Principals,
    Servers,
    Sessions,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[tool(provider = ConsoleProvider, output = ActorsPage, name = "actors")]
pub struct ActorsRequest {
    #[serde(default)]
    pub scope: OperationalScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal: Option<PrincipalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<ServerSlug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<ActorView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActorClient {
    pub client: OAuthClientId,
    pub configured: bool,
    pub sign_in: bool,
    pub current: bool,
    #[serde(default)]
    pub observed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Participation {
    pub server: ServerSlug,
    pub deployment: DeploymentId,
    pub owner: bool,
    pub initiator: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ActorAccess {
    pub own: bool,
    pub roles: Vec<AssignedRole>,
    pub permissions: Option<Vec<ActorPermission>>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssignedRole {
    pub name: RoleId,
    pub source: RoleSource,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(
    deny_unknown_fields,
    rename_all = "camelCase",
    tag = "kind",
    content = "group"
)]
pub enum RoleSource {
    Direct,
    Group(GroupId),
    Tenant,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ActorPermission {
    pub server: ServerSlug,
    pub name: PermissionName,
    pub access: Access,
    pub risks: std::collections::BTreeSet<Risk>,
    pub denied: bool,
    pub granted_by: Vec<RoleId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Actor {
    pub access: Option<ActorAccess>,
    pub principal: PrincipalId,
    pub kind: PrincipalKind,
    pub display_name: String,
    pub signed_in: bool,
    pub recorded: bool,
    pub configured: bool,
    pub clients: Vec<ActorClient>,
    pub deployments: Vec<Participation>,
    pub participation_truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerParticipant {
    pub server: ServerSlug,
    pub deployment: DeploymentId,
    pub tasks: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportedOutcome {
    Succeeded,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportedModel {
    pub provider: String,
    pub id: String,
}

/// Reported metadata, reduced to scoped digests by the Hub inside the trusted host.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentSession {
    pub session: Sha256Digest,
    pub parent: Option<Sha256Digest>,
    pub agent: Option<String>,
    pub model: Option<ReportedModel>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub outcome: Option<ReportedOutcome>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, SingleOutput)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActorsPage {
    pub scope: OperationalScope,
    pub rows: Vec<Actor>,
    #[serde(default)]
    pub servers: Vec<ServerParticipant>,
    #[serde(default)]
    pub sessions: Vec<AgentSession>,
    #[serde(default)]
    pub sessions_truncated: bool,
    #[serde(default)]
    pub view: ActorView,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[tool(provider = ConsoleProvider, output = TasksPage, name = "tasks")]
pub struct TasksRequest {
    #[serde(default)]
    pub scope: OperationalScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal: Option<PrincipalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<ServerSlug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<CanonicalTaskId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<CanonicalTaskId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace: Option<AuditTraceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<Sha256Digest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u16>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InvocationMode {
    Direct,
    Delegated,
    Automated,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    Installation,
    Isolated,
    Unknown,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Queued,
    Running,
    Waiting,
    Succeeded,
    Failed,
    CancelRequested,
    Cancelled,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DetailAvailability {
    Available,
    OpaqueSource,
    UnknownEnvironment,
    Missing,
    Unavailable,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskCoverage {
    RetainedRoutes,
    RetainedObservations,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UsageCoverage {
    InstallationDatabaseOnly,
    DataEnvironmentOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskDetails {
    pub task_type: String,
    pub status: TaskState,
    pub progress: f64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskCost {
    pub phase: UsagePhase,
    pub money: Money,
    pub records: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObservedTask {
    pub task: CanonicalTaskId,
    pub owner: PrincipalId,
    pub owner_kind: PrincipalKind,
    pub initiator: Option<PrincipalId>,
    pub invocation_mode: InvocationMode,
    pub profile: HubProfileId,
    pub server: ServerSlug,
    pub deployment: DeploymentId,
    pub parent: Option<CanonicalTaskId>,
    pub routed_at: DateTime<Utc>,
    pub route_expires_at: DateTime<Utc>,
    pub environment: Environment,
    pub availability: DetailAvailability,
    pub details: Option<TaskDetails>,
    pub cost_available: bool,
    pub cost: Vec<TaskCost>,
    #[serde(default)]
    pub client: Option<OAuthClientId>,
    #[serde(default)]
    pub request_id: Option<AuditRequestId>,
    #[serde(default)]
    pub trace_id: Option<AuditTraceId>,
    #[serde(default)]
    pub reported_session: Option<Sha256Digest>,
    #[serde(default)]
    pub route_retained: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, SingleOutput)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TasksPage {
    pub scope: OperationalScope,
    pub rows: Vec<ObservedTask>,
    pub remaining_count: u64,
    pub next_cursor: Option<String>,
    pub coverage: TaskCoverage,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[tool(provider = ConsoleProvider, output = UsagePage, name = "usage")]
pub struct UsageRequest {
    #[serde(default)]
    pub scope: OperationalScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal: Option<PrincipalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UsageRow {
    pub day: NaiveDate,
    pub principal: PrincipalId,
    pub server: ServerSlug,
    pub kind: UsageKind,
    pub phase: UsagePhase,
    pub quantity: Quantity,
    pub money: Option<Money>,
    pub records: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, SingleOutput)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsagePage {
    pub scope: OperationalScope,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub rows: Vec<UsageRow>,
    pub next_cursor: Option<String>,
    pub coverage: UsageCoverage,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[tool(provider = ConsoleProvider, output = Overview, name = "overview")]
pub struct OverviewRequest {
    #[serde(default)]
    pub scope: OperationalScope,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, SingleOutput)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Overview {
    pub scope: OperationalScope,
    pub retained_task_count: u64,
    pub recent_tasks: Vec<ObservedTask>,
    pub task_coverage: TaskCoverage,
    pub task_page_truncated: bool,
    pub usage_day: NaiveDate,
    pub usage_rows: Vec<UsageRow>,
    pub usage_coverage: UsageCoverage,
    pub usage_page_truncated: bool,
}
