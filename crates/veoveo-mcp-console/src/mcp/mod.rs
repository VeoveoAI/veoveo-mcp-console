//! One typed route table binds the tools, their outputs, discovery and permissions.
//! Each tool calls the Hub for its caller, at the profile the caller came through, and
//! reports the Hub's answer; a refusal is the tool's error. `logs` reads the log store
//! for the sandbox the Hub's status names.
mod app;
mod audit;
pub mod computer;
mod declarations;
pub mod hub;
pub mod logs;
mod operational;
mod requirements;
mod setup;

use std::{sync::LazyLock, time::Duration};

use rmcp::{RoleServer, service::RequestContext};
use veoveo_hub_sdk::{
    HubProfileId,
    client::HubClient,
    hosting::{ClientContext, DomainServer, RoutePolicy, Routes, ToolError, hub_identity},
    server_contract::McpServerSetup,
};

use crate::contract::{
    ComputerRequest, ComputerStatus, ConsolePermission, CreateGroupRequest,
    CreateRepositoryRequest, DEFAULT_LOG_LINES, DeleteGroupRequest, FactoryRequest, FactoryState,
    Group, Groups, GroupsRequest, InstanceStatus, Logs, LogsRequest, MAX_LOG_LINES, Repository,
    RepositoryAccess, RepositoryAccessRequest, SelectRequest, Selection, SetGroupMemberRequest,
    ShareRepositoryRequest, StatusRequest, WatchRequest, Watching,
};
pub use declarations::{REGISTRATION, registration};
pub use hub::Hub;
pub use logs::LogStore;
pub use requirements::AUTHORIZATION;
pub use setup::ConsoleContract;
use setup::SERVER_SETUP;

pub fn force_setup() {
    LazyLock::force(&SERVER_SETUP);
    LazyLock::force(&app::APP);
}

/// The console's tools over the Hub and the log store.
#[derive(Clone)]
pub struct ConsoleMcp {
    hub: Hub,
    logs: LogStore,
}

impl ConsoleMcp {
    pub fn new(hub: Hub, logs: LogStore) -> Self {
        Self { hub, logs }
    }

    /// The instance's status is the access check: the Hub answers it only for a
    /// caller with a grant on the repository, or on a runner's linked repository, and it
    /// names the sandbox to read.
    async fn logs(
        &self,
        request: LogsRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<Logs, ToolError> {
        let (client, profile) = caller(&context)?;
        let what = || match &request.link {
            None => format!(
                "logs of `{}` branch `{}`",
                request.repository, request.branch
            ),
            Some(link) => format!(
                "logs of `{}` branch `{}` link `{link}`",
                request.repository, request.branch
            ),
        };
        let status = self
            .hub
            .status(
                &client,
                &profile,
                &request.repository,
                &request.branch,
                request.link.as_deref(),
                Duration::ZERO,
            )
            .await
            .map_err(|error| refused(format_args!("{}", what()), error))?;
        let limit = request
            .limit
            .unwrap_or(DEFAULT_LOG_LINES)
            .clamp(1, MAX_LOG_LINES);
        // Without a sandbox there is no output to read.
        let Some(sandbox_id) = status.sandbox_id else {
            return Ok(Logs {
                sandbox_name: status.sandbox_name,
                sandbox_id: None,
                lines: Vec::new(),
                truncated: false,
            });
        };
        let read = self
            .logs
            .read(
                &sandbox_id,
                request.since,
                usize::try_from(limit).unwrap_or(usize::MAX),
            )
            .await
            .map_err(|error| refused(format_args!("{}", what()), error))?;
        Ok(Logs {
            sandbox_name: status.sandbox_name,
            sandbox_id: Some(sandbox_id),
            lines: read.lines,
            truncated: read.truncated,
        })
    }

    async fn status(
        &self,
        request: StatusRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<InstanceStatus, ToolError> {
        let (client, profile) = caller(&context)?;
        let wait = Duration::from_secs(request.wait.unwrap_or_default().into());
        self.hub
            .status(
                &client,
                &profile,
                &request.repository,
                &request.branch,
                request.link.as_deref(),
                wait,
            )
            .await
            .map_err(|error| match &request.link {
                None => refused(
                    format_args!(
                        "status of `{}` branch `{}`",
                        request.repository, request.branch
                    ),
                    error,
                ),
                Some(link) => refused(
                    format_args!(
                        "status of `{}` branch `{}` link `{link}`",
                        request.repository, request.branch
                    ),
                    error,
                ),
            })
    }

    async fn factory(
        &self,
        request: FactoryRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<FactoryState, ToolError> {
        let (client, profile) = caller(&context)?;
        self.hub
            .factory(&client, &profile, request.scope.unwrap_or_default())
            .await
            .map_err(|error| refused(format_args!("reading the factory"), error))
    }

    async fn select(
        &self,
        request: SelectRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<Selection, ToolError> {
        let (client, profile) = caller(&context)?;
        self.hub
            .select(
                &client,
                &profile,
                &request.server,
                request.branch.as_deref(),
            )
            .await
            .map_err(|error| refused(format_args!("selection of `{}`", request.server), error))?;
        Ok(Selection {
            server: request.server,
            branch: request.branch,
        })
    }

    async fn watch(
        &self,
        request: WatchRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<Watching, ToolError> {
        let (client, profile) = caller(&context)?;
        self.hub
            .watch(&client, &profile, &request.repository)
            .await
            .map_err(|error| refused(format_args!("watch of `{}`", request.repository), error))?;
        Ok(Watching {
            repository: request.repository,
        })
    }

    async fn create_repository(
        &self,
        request: CreateRepositoryRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<Repository, ToolError> {
        let (client, _) = caller(&context)?;
        self.hub
            .create_repository(&client, &request.name, request.id.as_deref())
            .await
            .map_err(|error| {
                refused(
                    format_args!("creation of repository `{}`", request.name),
                    error,
                )
            })
    }

    async fn repository_access(
        &self,
        request: RepositoryAccessRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<RepositoryAccess, ToolError> {
        let (client, _) = caller(&context)?;
        self.hub
            .repository_access(&client, &request.repository)
            .await
            .map_err(|error| {
                refused(
                    format_args!("access to repository `{}`", request.repository),
                    error,
                )
            })
    }

    async fn share_repository(
        &self,
        request: ShareRepositoryRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<RepositoryAccess, ToolError> {
        let (client, _) = caller(&context)?;
        self.hub
            .share_repository(
                &client,
                &request.repository,
                request.person.as_deref(),
                request.group.as_deref(),
                request.access,
            )
            .await
            .map_err(|error| {
                refused(
                    format_args!("sharing of repository `{}`", request.repository),
                    error,
                )
            })
    }

    async fn groups(
        &self,
        _: GroupsRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<Groups, ToolError> {
        let (client, _) = caller(&context)?;
        self.hub
            .groups(&client)
            .await
            .map_err(|error| refused(format_args!("your groups"), error))
    }

    async fn create_group(
        &self,
        request: CreateGroupRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<Group, ToolError> {
        let (client, _) = caller(&context)?;
        self.hub
            .create_group(&client, &request.name)
            .await
            .map_err(|error| refused(format_args!("creation of group `{}`", request.name), error))
    }

    async fn set_group_member(
        &self,
        request: SetGroupMemberRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<Group, ToolError> {
        let (client, _) = caller(&context)?;
        self.hub
            .set_group_member(&client, &request.group, &request.person, request.role)
            .await
            .map_err(|error| {
                refused(
                    format_args!(
                        "membership of `{}` in group `{}`",
                        request.person, request.group
                    ),
                    error,
                )
            })
    }

    async fn delete_group(
        &self,
        request: DeleteGroupRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<Groups, ToolError> {
        let (client, _) = caller(&context)?;
        self.hub
            .delete_group(&client, &request.group)
            .await
            .map_err(|error| refused(format_args!("deletion of group `{}`", request.group), error))
    }
}

impl ConsoleMcp {
    /// The caller's Computer, or its restart, which the Hub answers before it begins.
    async fn computer(
        &self,
        request: ComputerRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<ComputerStatus, ToolError> {
        let (client, _) = caller(&context)?;
        if request.restart {
            self.hub
                .restart_computer(&client)
                .await
                .map_err(|error| refused(format_args!("restart of your Computer"), error))
        } else {
            self.hub
                .computer(&client)
                .await
                .map_err(|error| refused(format_args!("status of your Computer"), error))
        }
    }
}

/// The calls for this request's caller and the profile it came through.
fn caller(context: &RequestContext<RoleServer>) -> Result<(HubClient, HubProfileId), ToolError> {
    let identity = hub_identity(context)?;
    Ok((context.client()?, identity.profile))
}

/// A tool error naming what the Hub refused and why.
fn refused(what: std::fmt::Arguments<'_>, error: impl std::fmt::Display) -> ToolError {
    ToolError::Rejected(format!("{what}: {error}"))
}

fn policy() -> RoutePolicy {
    RoutePolicy::permission(ConsolePermission::Use).expect("the console permission")
}

static ROUTES: LazyLock<Routes<ConsoleMcp>> = LazyLock::new(|| {
    let routes = Routes::<ConsoleMcp>::builder(policy())
        .tool::<FactoryRequest, _, _>(
            "The factory in one read: each Lore repository with its server, branches, links, \
             instances and their revisions, data environments and who owns it, the branches \
             that should serve and do not and why, and which branch serves you each server. \
             `scope` is `own`, what your grants reach, or `tenant`, the whole factory, which \
             the Hub answers only to an administrator.",
            policy(),
            |domain, request, context| async move { domain.factory(request, context).await },
        )
        .tool::<StatusRequest, _, _>(
            "Why a branch of a repository serves or does not: the revision the Hub applied \
             and the one serving, the sandbox's phase, exit code, restart count and \
             conditions, the Hub's last failure, any warning, and the providers the branch \
             requested that its repository is not granted. With `link`, the runner of that \
             link of the branch instead: also its linked repository, the tracked branch's \
             ID and name, the linked revision applied beside the branch's, who the Hub \
             watches the linked repository as, and why the link could not run; it is \
             ready when its serving revision names the applied one. With `wait`, answers \
             as soon as the applied revision serves or fails, after at most 60 seconds. \
             After a push, call it with `wait`; on failure, read `logs`.",
            policy(),
            |domain, request, context| async move { domain.status(request, context).await },
        )
        .tool::<LogsRequest, _, _>(
            "An instance's output and OpenShell's network denials for it: the Lore sync, \
             the build and the server, with standard output and error marked. Returns the \
             latest `limit` lines (200, at most 1000), oldest first, across restarts; \
             `since` starts them at a time, such as your push. With `link`, the output of \
             that link's runner instead.",
            policy(),
            |domain, request, context| async move { domain.logs(request, context).await },
        )
        .tool::<SelectRequest, _, _>(
            "Serve yourself `server` from the instance of `branch` in every chat, or from \
             the base branch when `branch` is null. Your tool list changes with it.",
            policy(),
            |domain, request, context| async move { domain.select(request, context).await },
        )
        .tool::<WatchRequest, _, _>(
            "Have the Hub watch a repository as you, so every branch with an executable \
             `openshell/run` is built and served when someone pushes it.",
            policy(),
            |domain, request, context| async move { domain.watch(request, context).await },
        )
        .tool::<ComputerRequest, _, _>(
            computer::UNKNOWN,
            policy(),
            |domain, request, context| async move { domain.computer(request, context).await },
        )
        .tool::<CreateRepositoryRequest, _, _>(
            "Create a Lore repository that you own, and get its `id` and the `remote` to \
             clone. Your Computers can push to it once this answers; share it with
             `share_repository`; `watch` it to have \
             the Hub serve its branches. If the Hub answers that it created the \
             repository but did not register it, call again with the same `name` and \
             the `id` it named.",
            policy(),
            |domain, request, context| async move {
                domain.create_repository(request, context).await
            },
        )
        .tool::<RepositoryAccessRequest, _, _>(
            "Who may reach a repository: each person, by email and name, and each group, \
             with `reader` (clone and pull, no push), `member` (also push to unprotected \
             branches) or `owner` (a member who also shares it, protects its branches and \
             deletes it), and the Lore actions each holds.",
            policy(),
            |domain, request, context| async move {
                domain.repository_access(request, context).await
            },
        )
        .tool::<ShareRepositoryRequest, _, _>(
            "Share a repository you own with a person, by the email they sign in with, or \
             with a group, by its name: `reader` lets them clone and pull but not push, \
             `member` also lets them push to unprotected branches, `owner` also lets them \
             share it, protect its branches and delete it, and `none` removes their access. \
             Their Computers reach it within five minutes. Answers who may reach it now.",
            policy(),
            |domain, request, context| async move {
                domain.share_repository(request, context).await
            },
        )
        .tool::<GroupsRequest, _, _>(
            "The groups you belong to, each with its members and their roles.",
            policy(),
            |domain, request, context| async move { domain.groups(request, context).await },
        )
        .tool::<CreateGroupRequest, _, _>(
            "Create a group that you own, to share repositories with several people at \
             once. Add people with `set_group_member`.",
            policy(),
            |domain, request, context| async move { domain.create_group(request, context).await },
        )
        .tool::<SetGroupMemberRequest, _, _>(
            "Add a person to a group you own, by the email they sign in with, as `member` \
             or `owner` (who also manages members), or remove them with `none`. A member \
             reaches every repository shared with the group within five minutes.",
            policy(),
            |domain, request, context| async move {
                domain.set_group_member(request, context).await
            },
        )
        .tool::<DeleteGroupRequest, _, _>(
            "Delete a group you own. Its members lose what was shared with it: its \
             repositories within five minutes, and every grant naming its `id`, such as an \
             artifact's. Refused while the group is the one owner of a repository; make \
             someone else an owner of it first. Answers the groups you belong to now.",
            policy(),
            |domain, request, context| async move { domain.delete_group(request, context).await },
        )
        .calls_hub()
        .descriptions(computer::DESCRIPTIONS.clone());
    operational::register(audit::register(app::register(routes))).build()
});

impl DomainServer for ConsoleMcp {
    type Contract = ConsoleContract;
    fn setup() -> &'static McpServerSetup<ConsoleContract> {
        &SERVER_SETUP
    }
    fn routes() -> &'static Routes<Self> {
        &ROUTES
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_setup_and_documents_admit() {
        std::sync::LazyLock::force(&super::SERVER_SETUP);
        assert!(super::setup::SERVER_DOCS.agent_manual().is_some());
    }

    #[test]
    fn the_routes_declare_calls_to_the_hub_and_no_uses() {
        let authorization = super::ROUTES.authorization();
        assert!(authorization.calls_hub);
        assert!(authorization.uses.is_empty());
        assert_eq!(
            authorization
                .permissions
                .iter()
                .map(|permission| permission.permission.as_str())
                .collect::<Vec<_>>(),
            [
                "console.actors.read",
                "console.audit.read",
                "console.logs.read",
                "console.overview.read",
                "console.tasks.read",
                "console.usage.read",
                "console.use"
            ]
        );
    }
}
