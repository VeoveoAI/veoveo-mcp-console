//! The four read-only operational Apps and their independent policies.
use veoveo_hub_sdk::{
    apps::{AppHtml, AppUri, UiVisibility},
    calls::ToolCall as _,
    hosting::{AppBuilder, RoutePolicy, RoutesBuilder},
};

use super::{ConsoleMcp, caller, refused};
use crate::contract::{
    ActorsRequest, ConsolePermission, OverviewRequest, TasksRequest, UsageRequest,
};

#[derive(Clone, Copy)]
pub(super) enum Page {
    Actors,
    Tasks,
    Usage,
    Overview,
}

impl Page {
    pub(super) const ALL: &[Self] = &[Self::Actors, Self::Tasks, Self::Usage, Self::Overview];
    pub(super) fn path(self) -> &'static str {
        match self {
            Self::Actors => "actors",
            Self::Tasks => "tasks",
            Self::Usage => "usage",
            Self::Overview => "overview",
        }
    }
    pub(super) fn uri(self) -> String {
        format!("ui://console/{}", self.path())
    }
    fn title(self) -> &'static str {
        match self {
            Self::Actors => "Actors",
            Self::Tasks => "Tasks",
            Self::Usage => "Usage",
            Self::Overview => "Overview",
        }
    }
    fn description(self) -> &'static str {
        match self {
            Self::Actors => "Explore your roles, permissions, sessions and observed deployments.",
            Self::Tasks => "Inspect observed Task metadata and relationships.",
            Self::Usage => "Explore daily usage by principal, server and kind.",
            Self::Overview => "Review recent Tasks and today's usage.",
        }
    }
    fn permission(self) -> ConsolePermission {
        match self {
            Self::Actors => ConsolePermission::ActorsRead,
            Self::Tasks => ConsolePermission::TasksRead,
            Self::Usage => ConsolePermission::UsageRead,
            Self::Overview => ConsolePermission::OverviewRead,
        }
    }
    fn tool(self) -> &'static str {
        match self {
            Self::Actors => ActorsRequest::TOOL,
            Self::Tasks => TasksRequest::TOOL,
            Self::Usage => UsageRequest::TOOL,
            Self::Overview => OverviewRequest::TOOL,
        }
    }
    fn policy(self) -> RoutePolicy {
        RoutePolicy::permission(self.permission()).expect("the operational read permission")
    }
    fn document(self) -> AppHtml {
        AppHtml::new(
            include_str!("../../assets/operational.html")
                .replace("/*veoveoApp*/", veoveo_hub_ui::APP_SCRIPT)
                .replace("/*operationalPage*/", self.path()),
        )
        .expect("the operational App document")
    }
}

pub(super) fn register(routes: RoutesBuilder<ConsoleMcp>) -> RoutesBuilder<ConsoleMcp> {
    let mut routes = routes
        .tool::<ActorsRequest, _, _>(
            Page::Actors.description(),
            Page::Actors.policy(),
            |domain, request, context| async move {
                let (client, profile) = caller(&context)?;
                domain
                    .hub
                    .operational_read(&client, &profile, Page::Actors, &request)
                    .await
                    .map_err(|error| refused(format_args!("reading actors"), error))
            },
        )
        .tool::<TasksRequest, _, _>(
            Page::Tasks.description(),
            Page::Tasks.policy(),
            |domain, request, context| async move {
                let (client, profile) = caller(&context)?;
                domain
                    .hub
                    .operational_read(&client, &profile, Page::Tasks, &request)
                    .await
                    .map_err(|error| refused(format_args!("reading tasks"), error))
            },
        )
        .tool::<UsageRequest, _, _>(
            Page::Usage.description(),
            Page::Usage.policy(),
            |domain, request, context| async move {
                let (client, profile) = caller(&context)?;
                domain
                    .hub
                    .operational_read(&client, &profile, Page::Usage, &request)
                    .await
                    .map_err(|error| refused(format_args!("reading usage"), error))
            },
        )
        .tool::<OverviewRequest, _, _>(
            Page::Overview.description(),
            Page::Overview.policy(),
            |domain, request, context| async move {
                let (client, profile) = caller(&context)?;
                domain
                    .hub
                    .operational_read(&client, &profile, Page::Overview, &request)
                    .await
                    .map_err(|error| refused(format_args!("reading overview"), error))
            },
        );
    for &page in Page::ALL {
        let app = AppUri::parse(&page.uri()).expect("the operational App address");
        let document = page.document();
        routes = routes
            .app(
                AppBuilder::new(app.clone(), page.path())
                    .title(page.title())
                    .description(page.description())
                    .policy(page.policy())
                    .reader(move |_: ConsoleMcp, _| {
                        let document = document.clone();
                        async move { Ok(document) }
                    }),
            )
            .app_tools(&app, &[page.tool()], &[UiVisibility::App]);
    }
    routes
}
