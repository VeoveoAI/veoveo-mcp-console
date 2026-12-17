//! The Audit App and its three caller-bound Hub reads.
use std::sync::LazyLock;

use veoveo_hub_sdk::{
    apps::{AppHtml, AppUri, UiVisibility},
    calls::ToolCall as _,
    hosting::{AppBuilder, RoutePolicy, RoutesBuilder, ToolError},
};

use super::{ConsoleMcp, caller, refused};
use crate::contract::{
    AuditPartitionsRequest, AuditRecordsRequest, AuditViewRequest, ConsolePermission,
};

pub(super) const URI: &str = "ui://console/audit";
const DOCUMENT: &str = include_str!("../../assets/audit.html");

static APP: LazyLock<AppHtml> = LazyLock::new(|| {
    AppHtml::new(DOCUMENT.replace("/*veoveoApp*/", veoveo_hub_ui::APP_SCRIPT))
        .expect("the Audit App's document")
});

pub(super) fn register(routes: RoutesBuilder<ConsoleMcp>) -> RoutesBuilder<ConsoleMcp> {
    let app = AppUri::parse(URI).expect("the Audit App's address");
    let policy =
        RoutePolicy::permission(ConsolePermission::AuditRead).expect("the Audit permission");
    routes
        .tool::<AuditPartitionsRequest, _, _>(
            "List the audit partitions the current caller can read.",
            policy.clone(),
            |domain, _, context| async move {
                let (client, profile) = caller(&context)?;
                domain
                    .hub
                    .audit_partitions(&client, &profile)
                    .await
                    .map_err(|error| refused(format_args!("reading audit partitions"), error))
            },
        )
        .tool::<AuditViewRequest, _, _>(
            "Open an audit view of a partition and obtain its read receipt.",
            policy.clone(),
            |domain, request, context| async move {
                let (client, profile) = caller(&context)?;
                domain
                    .hub
                    .audit_open_view(&client, &profile, &request.partition)
                    .await
                    .map_err(|error| refused(format_args!("opening the audit view"), error))
            },
        )
        .tool::<AuditRecordsRequest, _, _>(
            "Read one page of audit records through an admitted view.",
            policy.clone(),
            |domain, request, context| async move {
                let (client, profile) = caller(&context)?;
                let (view, query) = request.ledger_query();
                query
                    .validate()
                    .map_err(|error| ToolError::Rejected(error.to_string()))?;
                domain
                    .hub
                    .audit_records(&client, &profile, view, &query)
                    .await
                    .map_err(|error| refused(format_args!("reading audit records"), error))
            },
        )
        .app(
            AppBuilder::new(app.clone(), "audit")
                .title("Audit")
                .description("Browse audit records in the Hub's ledger.")
                .policy(policy)
                .reader(|_: ConsoleMcp, _| async move { Ok(APP.clone()) }),
        )
        .app_tools(
            &app,
            &[
                AuditPartitionsRequest::TOOL,
                AuditViewRequest::TOOL,
                AuditRecordsRequest::TOOL,
            ],
            &[UiVisibility::App],
        )
}
