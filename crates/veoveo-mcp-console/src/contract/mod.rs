//! The server's public types. Consumers select `default-features = false,
//! features = ["contract"]`, which builds without a runtime dependency.
use veoveo_hub_sdk::calls::ProviderContract;
use veoveo_types::ServerSlug;

mod audit;
mod computer;
mod factory;
mod logs;
mod operational;
mod permissions;
mod repository;
mod selection;
mod sharing;
mod status;

pub use audit::{
    AuditEntry, AuditPage, AuditPartitions, AuditPartitionsRequest, AuditRecords,
    AuditRecordsRequest, AuditView, AuditViewRequest,
};
pub use computer::{
    ComputerRequest, ComputerStatus, ComputerVersion, ImageChange, NetworkRule, Restart,
    RestartFailure, Updated, WhatsNew,
};
pub use factory::{
    FactoryAccess, FactoryBranch, FactoryBranchState, FactoryDatabase, FactoryInstance,
    FactoryInstanceDetail, FactoryLinkFailure, FactoryPerson, FactoryRepository, FactoryRequest,
    FactoryRoute, FactoryScope, FactorySelection, FactoryState,
};
pub use logs::{
    DEFAULT_LOG_LINES, LogLine, LogSource, Logs, LogsRequest, MAX_LOG_LINE_BYTES, MAX_LOG_LINES,
};
pub use operational::*;
pub use permissions::{ConsolePermission, ConsoleScope};
pub use repository::{CreateRepositoryRequest, Repository};
pub use selection::{SelectRequest, Selection, WatchRequest, Watching};
pub use sharing::{
    AccessEntry, AccessLevel, CreateGroupRequest, DeleteGroupRequest, Group, GroupName, GroupRole,
    Groups, GroupsRequest, Member, MemberRole, Person, RepositoryAccess, RepositoryAccessRequest,
    SetGroupMemberRequest, ShareAccess, ShareRepositoryRequest, Subject,
};
pub use status::{
    Condition, Failure, InstanceStatus, Phase, PrepareFailure, RunnerFailure, RunnerStatus,
    SandboxStatus, Stage, StatusRequest, TrackedBranch, WatchStatus,
};

/// The console as the provider of its tools.
pub struct ConsoleProvider;

impl ProviderContract for ConsoleProvider {
    fn slug() -> ServerSlug {
        crate::server()
    }
}
