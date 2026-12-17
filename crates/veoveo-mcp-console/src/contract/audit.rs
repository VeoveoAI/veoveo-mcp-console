//! The Audit App's read contracts. The Hub owns the ledger and all partition decisions.
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use veoveo_audit_contract::{
    AuditClass, AuditCursor, AuditOrder, AuditOutcome, AuditPartition, AuditQuery, AuditReason,
    AuditRecordId, AuditRequestId, AuditTarget, AuditTraceId, AuditVia, AuditViewSession,
};
use veoveo_hub_sdk::{SingleOutput, tool};
use veoveo_types::PrincipalId;

use super::ConsoleProvider;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[tool(provider = ConsoleProvider, output = AuditPartitions, name = "audit_partitions")]
pub struct AuditPartitionsRequest {}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, SingleOutput)]
#[serde(deny_unknown_fields)]
pub struct AuditPartitions {
    pub partitions: Vec<AuditPartition>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[tool(provider = ConsoleProvider, output = AuditView, name = "audit_open_view")]
pub struct AuditViewRequest {
    pub partition: AuditPartition,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, SingleOutput)]
#[serde(deny_unknown_fields)]
pub struct AuditView {
    pub view: AuditViewSession,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[tool(provider = ConsoleProvider, output = AuditRecords, name = "audit_records")]
pub struct AuditRecordsRequest {
    pub partition: AuditPartition,
    /// The Hub's receipt for the view of this partition, as the current caller.
    pub view: AuditRecordId,
    pub cursor: Option<AuditCursor>,
    pub from: DateTime<Utc>,
    pub until: DateTime<Utc>,
    pub class: Option<AuditClass>,
    pub actor: Option<PrincipalId>,
    pub target: Option<AuditTarget>,
    pub outcome: Option<AuditOutcome>,
    pub trace: Option<AuditTraceId>,
}

impl AuditRecordsRequest {
    pub fn ledger_query(self) -> (AuditRecordId, AuditQuery) {
        let mut query = AuditQuery::new(self.partition);
        query.order = AuditOrder::NewestFirst;
        query.limit = 50;
        query.cursor = self.cursor;
        query.from = Some(self.from);
        query.until = Some(self.until);
        query.class = self.class;
        query.actor = self.actor;
        query.target = self.target;
        query.outcome = self.outcome;
        query.trace = self.trace;
        (self.view, query)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, SingleOutput)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AuditRecords {
    Page { page: AuditPage },
    ViewExpired,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuditPage {
    pub records: Vec<AuditEntry>,
    pub next: Option<AuditCursor>,
}

/// The Hub's summary projection with details already validated by the ledger's live registry.
/// Console treats each class owner's declared detail as data for display.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditEntry {
    pub id: AuditRecordId,
    pub occurred_at: DateTime<Utc>,
    pub actor: Option<PrincipalId>,
    pub class: AuditClass,
    pub detail: serde_json::Map<String, serde_json::Value>,
    pub target: Option<AuditTarget>,
    pub via: Option<AuditVia>,
    pub outcome: AuditOutcome,
    pub reason: Option<AuditReason>,
    pub source_ip: Option<std::net::IpAddr>,
    pub trace_id: AuditTraceId,
    pub request_id: AuditRequestId,
}
