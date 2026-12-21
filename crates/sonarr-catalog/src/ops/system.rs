//! Sonarr's status, health, scheduled tasks, updates and process.

use sonarr_core::SonarrClient;
use sonarr_core::models::{
    ApiInfoResource, DiskSpaceResource, HealthResource, SystemResource, SystemRestartResource,
    SystemShutdownResource, TaskId, TaskResource, UpdateResource,
};

use crate::{Operation, Spec};

/// Shows Sonarr's version and runtime.
pub struct Status;

impl Operation for Status {
    type Params = ();
    type Output = SystemResource;
    const SPEC: Spec = spec! {
        cli: ("system", "status", "Show server version and runtime info", shortcut: "status"),
        mcp: (
            "sonarr_get_system_status",
            "Get system status",
            "Get the server's version, OS and runtime. When Sonarr reports its API versions, the result adds `apiInfo` and, when v3 is deprecated, an `apiNotice`"
        ),
        policy: READ,
        view: SYSTEM_STATUS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.system().status().await
    }
}

/// Shows the current and deprecated API versions.
pub struct ApiInfo;

impl Operation for ApiInfo {
    type Params = ();
    type Output = ApiInfoResource;
    const SPEC: Spec = spec! {
        cli: ("system", "api-info", "Show API info (current/deprecated versions)"),
        mcp: (
            "sonarr_get_api_info",
            "Get API info",
            "Show API info (current and deprecated API versions)"
        ),
        policy: READ,
        view: API_INFO,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.system().api_info().await
    }
}

/// Lists the active health-check warnings.
pub struct Health;

impl Operation for Health {
    type Params = ();
    type Output = Vec<HealthResource>;
    const SPEC: Spec = spec! {
        cli: ("system", "health", "Show active health-check warnings"),
        mcp: (
            "sonarr_list_health_checks",
            "List health checks",
            "List active health-check warnings"
        ),
        policy: READ,
        view: HEALTH,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.system().health().await
    }
}

/// Shows free and total space per disk.
pub struct DiskSpace;

impl Operation for DiskSpace {
    type Params = ();
    type Output = Vec<DiskSpaceResource>;
    const SPEC: Spec = spec! {
        cli: ("system", "disk-space", "Show free/total space per root folder"),
        mcp: (
            "sonarr_list_disk_space",
            "List disk space",
            "Show free/total disk space per root"
        ),
        policy: READ,
        view: DISK_SPACE,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.system().disk_space().await
    }
}

/// Restarts Sonarr.
pub struct Restart;

impl Operation for Restart {
    type Params = ();
    type Output = SystemRestartResource;
    const SPEC: Spec = spec! {
        cli: (
            "system",
            "restart",
            "Restart Sonarr. Sonarr answers before it restarts; this does not wait for it to come back"
        ),
        mcp: (
            "sonarr_restart_system",
            "Restart Sonarr",
            "Restart Sonarr. It answers before restarting, so expect requests to fail until it is back"
        ),
        policy: PROCESS_ACTION,
        view: RESTART,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.system().restart().await
    }
}

/// Shuts Sonarr down.
pub struct Shutdown;

impl Operation for Shutdown {
    type Params = ();
    type Output = SystemShutdownResource;
    const SPEC: Spec = spec! {
        cli: ("system", "shutdown", "Shut Sonarr down. Sonarr answers before it stops"),
        mcp: (
            "sonarr_shutdown_system",
            "Shut down Sonarr",
            "Shut Sonarr down. It answers before stopping and stays down until restarted outside Sonarr"
        ),
        policy: PROCESS_ACTION,
        view: SHUTDOWN,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.system().shutdown().await
    }
}

/// Lists the scheduled tasks.
pub struct Tasks;

impl Operation for Tasks {
    type Params = ();
    type Output = Vec<TaskResource>;
    const SPEC: Spec = spec! {
        cli: ("tasks", "list", "List scheduled tasks"),
        mcp: (
            "sonarr_list_tasks",
            "List tasks",
            "List scheduled tasks"
        ),
        policy: READ,
        view: TASKS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.system().tasks().await
    }
}

/// Shows one scheduled task.
pub struct Task;

impl Operation for Task {
    type Params = TaskId;
    type Output = TaskResource;
    const SPEC: Spec = spec! {
        cli: ("tasks", "get", "Show one scheduled task by id"),
        mcp: (
            "sonarr_get_task",
            "Get task",
            "Show one scheduled task by id"
        ),
        policy: READ,
        view: TASKS,
    };

    async fn call(client: &SonarrClient, id: TaskId) -> sonarr_core::Result<Self::Output> {
        client.system().task(id).await
    }
}

/// Lists the available application updates.
pub struct Updates;

impl Operation for Updates {
    type Params = ();
    type Output = Vec<UpdateResource>;
    const SPEC: Spec = spec! {
        cli: ("updates", "list", "List available application updates"),
        mcp: (
            "sonarr_list_updates",
            "List updates",
            "List available application updates"
        ),
        policy: READ,
        view: UPDATES,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.system().updates().await
    }
}
