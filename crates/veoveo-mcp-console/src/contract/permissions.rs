//! Console's OAuth scope and permissions. Their spellings derive from [`crate::SLUG`].
use std::sync::LazyLock;

use veoveo_hub_sdk::registration::{Access, PermissionDefinition, Risk};
use veoveo_types::{PermissionName, ScopeDefinition, ScopeName, Vocabulary};

/// The OAuth scope that names the server's namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConsoleScope {
    Console,
}

impl ConsoleScope {
    pub const ALL: &'static [Self] = &[Self::Console];
}

impl ScopeDefinition for ConsoleScope {
    fn name(self) -> &'static ScopeName {
        static NAME: LazyLock<ScopeName> =
            LazyLock::new(|| ScopeName::parse(crate::SLUG).expect("the slug is a scope token"));
        &NAME
    }
}

/// The server's permissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConsolePermission {
    /// Use the console's tools; the Hub decides each call for the caller.
    Use,
    /// Explore the installation's logs in VictoriaLogs.
    LogsRead,
    /// Browse audit records through the Hub.
    AuditRead,
    ActorsRead,
    TasksRead,
    UsageRead,
    OverviewRead,
}

impl Vocabulary for ConsolePermission {
    const ALL: &'static [Self] = &[
        Self::Use,
        Self::LogsRead,
        Self::AuditRead,
        Self::ActorsRead,
        Self::TasksRead,
        Self::UsageRead,
        Self::OverviewRead,
    ];
    const NAME: &'static str = "ConsolePermission";

    fn as_str(self) -> &'static str {
        static USE: LazyLock<String> = LazyLock::new(|| format!("{}.use", crate::SLUG));
        static LOGS_READ: LazyLock<String> = LazyLock::new(|| format!("{}.logs.read", crate::SLUG));
        static AUDIT_READ: LazyLock<String> =
            LazyLock::new(|| format!("{}.audit.read", crate::SLUG));
        static ACTORS_READ: LazyLock<String> =
            LazyLock::new(|| format!("{}.actors.read", crate::SLUG));
        static TASKS_READ: LazyLock<String> =
            LazyLock::new(|| format!("{}.tasks.read", crate::SLUG));
        static USAGE_READ: LazyLock<String> =
            LazyLock::new(|| format!("{}.usage.read", crate::SLUG));
        static OVERVIEW_READ: LazyLock<String> =
            LazyLock::new(|| format!("{}.overview.read", crate::SLUG));
        match self {
            Self::Use => USE.as_str(),
            Self::LogsRead => LOGS_READ.as_str(),
            Self::AuditRead => AUDIT_READ.as_str(),
            Self::ActorsRead => ACTORS_READ.as_str(),
            Self::TasksRead => TASKS_READ.as_str(),
            Self::UsageRead => USAGE_READ.as_str(),
            Self::OverviewRead => OVERVIEW_READ.as_str(),
        }
    }
}

impl ConsolePermission {
    /// The permission's wire name, as declared and as granted.
    pub fn name(self) -> PermissionName {
        PermissionName::parse(self.as_str()).expect("declared console permission spelling")
    }
}

impl PermissionDefinition for ConsolePermission {
    fn resource(self) -> &'static str {
        static ACTIVITY: LazyLock<String> = LazyLock::new(|| format!("{}.activity", crate::SLUG));
        static LOGS: LazyLock<String> = LazyLock::new(|| format!("{}.logs", crate::SLUG));
        static AUDIT: LazyLock<String> = LazyLock::new(|| format!("{}.audit", crate::SLUG));
        static ACTORS: LazyLock<String> = LazyLock::new(|| format!("{}.actors", crate::SLUG));
        static TASKS: LazyLock<String> = LazyLock::new(|| format!("{}.tasks", crate::SLUG));
        static USAGE: LazyLock<String> = LazyLock::new(|| format!("{}.usage", crate::SLUG));
        static OVERVIEW: LazyLock<String> = LazyLock::new(|| format!("{}.overview", crate::SLUG));
        match self {
            Self::Use => ACTIVITY.as_str(),
            Self::LogsRead => LOGS.as_str(),
            Self::AuditRead => AUDIT.as_str(),
            Self::ActorsRead => ACTORS.as_str(),
            Self::TasksRead => TASKS.as_str(),
            Self::UsageRead => USAGE.as_str(),
            Self::OverviewRead => OVERVIEW.as_str(),
        }
    }

    /// The tools change the caller's selection and watches.
    fn access(self) -> Access {
        match self {
            Self::Use => Access::Write,
            Self::LogsRead
            | Self::AuditRead
            | Self::ActorsRead
            | Self::TasksRead
            | Self::UsageRead
            | Self::OverviewRead => Access::Read,
        }
    }

    fn risks(self) -> &'static [Risk] {
        match self {
            Self::Use
            | Self::ActorsRead
            | Self::TasksRead
            | Self::UsageRead
            | Self::OverviewRead => &[],
            Self::LogsRead | Self::AuditRead => &[Risk::Sensitive, Risk::Administer],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_reads_and_administrative_views_are_distinct() {
        use ConsolePermission::*;
        for view in [ActorsRead, TasksRead, UsageRead, OverviewRead] {
            assert_eq!(view.access(), Access::Read);
            assert!(view.risks().is_empty());
        }
        for view in [AuditRead, LogsRead] {
            assert_eq!(view.risks(), &[Risk::Sensitive, Risk::Administer]);
        }
        assert_eq!(Use.access(), Access::Write);
    }

    #[test]
    fn the_permission_and_scope_derive_from_the_slug() {
        assert_eq!(ConsolePermission::Use.name().as_str(), "console.use");
        assert!(ConsolePermission::Use.name().is_owned_by(&crate::server()));
        assert_eq!(ConsolePermission::Use.resource(), "console.activity");
        assert_eq!(
            ConsolePermission::LogsRead.name().as_str(),
            "console.logs.read"
        );
        assert_eq!(ConsolePermission::LogsRead.resource(), "console.logs");
        assert_eq!(
            ConsolePermission::AuditRead.name().as_str(),
            "console.audit.read"
        );
        assert_eq!(ConsolePermission::AuditRead.resource(), "console.audit");
        assert_eq!(ConsoleScope::Console.name().as_str(), "console");
    }
}
