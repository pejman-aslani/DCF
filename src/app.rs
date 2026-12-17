use crate::config::{AppConfig, HostProfile};
use crate::docker::backup::{self, BackupReport, RestoreReport};
use crate::docker::audit::{self, AuditEntry, ContainerSnapshot, ExportFormat, FileChange};
use crate::docker::devtools::{self, ComposeAction};
use crate::docker::client::{DockerConnection, EngineSummary};
use crate::docker::clone::{self, ClonePreview};
use crate::docker::containers::{self, ContainerDetail, ContainerInfo, ContainerOp};
use crate::docker::events::{self, EngineEvent, EventStreamState};
use crate::docker::exec::{self, ExecEvent};
use crate::docker::images::{self, ImageInfo, PullEvent};
use crate::docker::projects::{self, BuildEvent, ProjectLanguage};
use crate::docker::logs::{self, LogEvent, LogFilter, LogSettings, LogTail, TaggedLogEvent};
use crate::docker::networks::{self, ConnectSpec, NetworkInfo, NetworkSpec};
use crate::docker::stats::{self, ContainerSample};
use crate::docker::volumes::{self, VolumeInfo};
use crate::theme;
use crate::ui::charts::format_bytes;
use crate::ui::containers::{StatusFilter, ViewMode,ContainerSort};
use crate::ui::audit::AuditState;
use crate::ui::devtools::DevToolsState;
use crate::ui::images::ImagesState;
use crate::ui::modals::backup::{BackupMode, BackupState};
use crate::ui::modals::clone::CloneState;
use crate::ui::modals::connect::{ConnectModalState, EndpointKind};
use crate::ui::modals::detail::{
    DetailState, DetailTab, ExecLineKind, TERMINAL_SCROLL_ID,
};
use crate::ui::modals::logs::{LogsState, SCROLL_ID};
use crate::ui::projects::{ProjectsState, SourceEditorState};
use crate::ui::networks::NetworksState;
use crate::ui::volumes::VolumesState;
use crate::ui::{dashboard, sidebar, ConnectionState, NavSection};
use bollard::Docker;
use iced::keyboard;
use iced::widget::scrollable::{self, AbsoluteOffset};
use iced::widget::{container, row, stack};
use iced::{Element, Length, Subscription, Task, Theme};
use std::collections::{HashMap,HashSet};
use std::path::PathBuf;
use std::time::Duration;

/// Number of samples retained per container for the live charts (~60 seconds).
const HISTORY_LEN: usize = 60;
/// Upper bound of log lines kept in memory for the live viewer.
const MAX_LOG_LINES: usize = 5000;

#[derive(Debug, Clone, Default)]
pub struct StatsHistory {
    pub last: Option<ContainerSample>,
    pub cpu: Vec<f32>,
    pub mem: Vec<f32>,
    pub net: Vec<f32>,
}

impl StatsHistory {
    fn push(&mut self, sample: ContainerSample) {
        self.cpu.push(sample.cpu_percent);
        self.mem.push(sample.mem_percent);
        self.net.push(sample.net_total_bps() as f32);

        for series in [&mut self.cpu, &mut self.mem, &mut self.net] {
            if series.len() > HISTORY_LEN {
                series.remove(0);
            }
        }

        self.last = Some(sample);
    }
}

pub struct DockForgeApp {
    config: AppConfig,
    conn_state: ConnectionState,
    connection: Option<DockerConnection>,
    summary: Option<EngineSummary>,
    active_section: NavSection,
    connect_modal: Option<ConnectModalState>,

    containers: Vec<ContainerInfo>,
    containers_loading: bool,
    containers_error: Option<String>,
    container_search: String,
    container_filter: StatusFilter,
    container_view: ViewMode,
    container_sort:ContainerSort,
    group_containers:bool,

    stats: HashMap<String, StatsHistory>,
    /// Bumped whenever the stats streams must be re-established (restarts,
    /// reconnects, engine events that may have killed an HTTP/2 stream).
    stats_epoch: u64,
    pending_ops: HashMap<String, ContainerOp>,
    op_error: Option<String>,
    confirm_remove: Option<String>,

    detail: Option<DetailState>,
    logs: Option<LogsState>,
    clone_modal: Option<CloneState>,
    backup_modal: Option<BackupState>,

    images: ImagesState,
    volumes: VolumesState,
    networks: NetworksState,
    projects: ProjectsState,
    project_build: Option<ProjectBuildRequest>,
    watch_target: Option<WatchTarget>,
    watch_fingerprint: Option<u64>,
    host_metrics: Option<crate::host_monitor::HostMetrics>,
    host_cpu_previous: Option<(u64,u64)>,
    audit: AuditState,
    audit_snapshots: HashMap<String,ContainerSnapshot>,
    devtools: DevToolsState,
    selected_containers: HashSet<String>,
    bulk_container_group: String,
    container_import_path: String,
    container_import_open: bool,
    container_notice: Option<String>,
    settings_backup_dir: String,
    settings_notice: Option<String>,
}

#[derive(Clone)]
struct ProjectBuildRequest { path: PathBuf, dockerfile: String, tag: String, args: HashMap<String,String>, args_text: String, name: String, replace_id: Option<String> }
#[derive(Clone)]
struct WatchTarget { id:String, path:PathBuf }

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(NavSection),
    SelectHost(String),
    ReconnectActiveHost,
    HostConnected(Result<(DockerConnection, EngineSummary), String>),

    RefreshContainers,
    ContainersLoaded(Result<Vec<ContainerInfo>, String>),
    SummaryLoaded(Result<EngineSummary, String>),
    ContainerAction {
        id: String,
        op: ContainerOp,
    },
    ContainerActionFinished {
        id: String,
        op: ContainerOp,
        result: Result<(), String>,
    },
    ContainerSelectionToggled(String), SelectVisibleContainers(Vec<String>), BulkContainerAction(ContainerOp), BulkExportContainers, BulkContainersExported(Result<String,String>), ContainerImportPathChanged(String), ImportContainerArchive, ContainerArchiveImported(Result<String,String>), ToggleContainerImport, ManageContainerNetworks(String), ChangeContainerPorts(String),
    EngineEvent(EngineEvent),
    StatsSample(ContainerSample),
    ContainerSearchChanged(String),
    ContainerFilterChanged(StatusFilter),
    ContainerViewChanged(ViewMode),
    ContainerSortChanged(ContainerSort), ContainerGroupingToggled,
    RequestRemove(String),
    ConfirmRemove(String),
    CancelRemove,
    DismissOpError,

    OpenDetail(String),
    DetailLoaded {
        id: String,
        result: Result<ContainerDetail, String>,
    },
    CloseDetail,
    DetailRestartKindChanged(containers::RestartPolicyKind),
    DetailRetryCountChanged(String),
    ApplyRestartPolicy,
    RestartPolicySaved {
        id: String,
        result: Result<(), String>,
    },

    OpenLogs(String),
    CloseLogs,
    LogEvent(TaggedLogEvent),
    LogFilterChanged(LogFilter),
    LogTailChanged(LogTail),
    LogTimestampsToggled(bool),
    LogPauseToggled,
    LogSearchChanged(String),
    LogClear,
    ExportLogs,
    LogsExported(Result<String, String>),

    OpenClone(String),
    ClonePreviewLoaded {
        id: String,
        result: Result<ClonePreview, String>,
    },
    CloseClone,
    CloneNameChanged(String),
    CloneSnapshotToggled(bool),
    CloneStartToggled(bool),
    CloneReplicasChanged(String), CloneGroupChanged(String), CloneEnvChanged(String), CloneVolumesChanged(String), CloneFastSwapToggled(bool),
    ClonePortChanged {
        index: usize,
        value: String,
    },
    SubmitClone,
    CloneFinished {
        name: String,
        result: Result<Vec<clone::CloneOutcome>, String>,
    },

    OpenBackup(String),
    CloseBackup,
    BackupModeChanged(BackupMode),
    BackupIncludeVolumesToggled(bool),
    BackupDestinationChanged(String),
    SubmitBackup,
    BackupFinished(Result<BackupReport, String>),
    RestorePathChanged(String),
    SubmitRestore,
    RestoreFinished(Result<RestoreReport, String>),

    RefreshImages,
    ImagesLoaded(Result<Vec<ImageInfo>, String>),
    ImagePullInputChanged(String),
    PullImage,
    ImagePullEvent(PullEvent),
    QuickService(String),
    ServiceImageChanged(String), ServiceNameChanged(String), ServicePortChanged(String), ServiceEnvChanged(String), ServiceVolumesChanged(String), ServiceCommandChanged(String), LaunchService,
    RegistryUsernameChanged(String),
    RegistryPasswordChanged(String),
    RegistryServerChanged(String),
    PruneImages,
    RunImage(String),
    RemoveImage(String),
    ImageActionFinished(Result<String, String>),

    RefreshVolumes,
    VolumesLoaded(Result<Vec<VolumeInfo>, String>),
    VolumeNameChanged(String),
    VolumeDriverChanged(String),
    CreateVolume,
    RemoveVolume(String),
    BackupVolume(String),
    PruneVolumes,
    VolumeActionFinished(Result<String, String>),

    RefreshNetworks,
    NetworksLoaded(Result<Vec<NetworkInfo>, String>),
    NetworkNameChanged(String),
    NetworkDriverChanged(String),
    NetworkSubnetChanged(String),
    NetworkGatewayChanged(String),
    NetworkIpRangeChanged(String),
    NetworkIpv6Toggled(bool),
    NetworkInternalToggled(bool),
    NetworkAttachableToggled(bool),
    CreateNetwork,
    RemoveNetwork(String),
    PruneNetworks,
    SelectNetwork(String),
    ConnectContainerChanged(String),
    ConnectIpChanged(String),
    ConnectAliasChanged(String),
    ConnectToNetwork(String),
    DisconnectFromNetwork {
        network_id: String,
        container: String,
    },
    NetworkActionFinished(Result<String, String>),

    DetailTabChanged(DetailTab),
    ExecInputChanged(String),
    SubmitExec,
    ExecEvent(ExecEvent),
    ExecHistoryPrev,
    ExecHistoryNext,

    OpenConnectModal,
    CloseConnectModal,
    ConnectKindChanged(EndpointKind),
    ConnectNameChanged(String),
    ConnectSocketChanged(String),
    ConnectTcpUrlChanged(String),
    ConnectCaChanged(String),
    ConnectCertChanged(String),
    ConnectKeyChanged(String),
    ConnectSshUserChanged(String),
    ConnectSshHostChanged(String),
    ConnectSshPortChanged(String),
    ConnectSshKeyChanged(String),
    ConnectSshRemoteSocketChanged(String),
    SubmitConnectModal,
    ProjectPathChanged(String), ProjectDockerfileChanged(String), ProjectNameChanged(String),
    ProjectImageChanged(String), ProjectBuildArgsChanged(String), ProjectPortsChanged(String),
    ProjectVolumesChanged(String), ProjectEnvChanged(String), ProjectWatchToggled,
    DetectProject, BuildProject, ProjectBuildEvent(BuildEvent), ProjectCreated(Result<String,String>),
    RebuildProgram(String), ProgramSpecLoaded(Result<projects::ProgramSpec,String>), ProjectRebuilt(Result<String,String>),
    OpenSourceEditor { id:String, name:String }, CloseSourceEditor,
    SourcePathChanged(String), SourceDockerfileChanged(String), SourceImageChanged(String), SourceBuildArgsChanged(String),
    SaveSourceBinding, ClearSourceBinding, UpgradeContainer(String),
    WatchTick, WatchFingerprintLoaded { id:String, result:Result<u64,String> },
    HostMonitorTick, HostMonitorLoaded(Result<crate::host_monitor::HostMetrics,String>), AnimationTick,
    SetLanguage(crate::config::Language), SetTheme(crate::config::ThemeVariant),
    SettingsBackupDirChanged(String), SaveSettingsBackupDir,
    ToggleHostAutoReconnect(String), RemoveHost(String),
    FontLoaded(Result<(),iced::font::Error>),
    RefreshAudit, AuditLoaded(Result<Vec<AuditEntry>,String>), AuditSnapshotsLoaded(Vec<(String,String,ContainerSnapshot)>),
    InspectContainerDiff { id:String, name:String }, ContainerDiffLoaded { name:String, result:Result<Vec<FileChange>,String> },
    ExportAudit(ExportFormat), AuditExported(Result<String,String>),
    DevProjectDirChanged(String), EnvTextChanged(String), EnvFilePathChanged(String), EnvProfileNameChanged(String), ToggleEnvMask,
    SaveEnvProfile, LoadEnvProfile(String), ImportEnvFile, EnvImported(Result<String,String>), ExportEnvFile, EnvExported(Result<String,String>),
    ComposeAction(ComposeAction), ComposeFinished(Result<String,String>), RefreshDiskUsage, DiskUsageLoaded(Result<String,String>), PruneDockerDisk, DiskPruneFinished(Result<String,String>), SuggestServicePort, OpenServiceInBrowser,
    ContainerGroupChanged { id:String, value:String }, SaveContainerGroup(String), BulkContainerGroupChanged(String), BulkAssignContainerGroup,
}

impl DockForgeApp {
    pub fn new() -> (Self, Task<Message>) {
        let config = AppConfig::load();
        crate::locale::set_language(config.language);
        theme::set_variant(config.theme);
        let active = config.active_host().cloned();
        let settings_backup_dir = config
            .backup_dir
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| backup::default_backup_dir().display().to_string());
        let app = Self {
            config,
            conn_state: ConnectionState::Connecting,
            connection: None,
            summary: None,
            active_section: NavSection::Dashboard,
            connect_modal: None,
            containers: Vec::new(),
            containers_loading: false,
            containers_error: None,
            container_search: String::new(),
            container_filter: StatusFilter::All,
            container_view: ViewMode::Table,
            container_sort:ContainerSort::Name,
            group_containers:true,
            stats: HashMap::new(),
            stats_epoch: 0,
            pending_ops: HashMap::new(),
            op_error: None,
            confirm_remove: None,
            detail: None,
            logs: None,
            clone_modal: None,
            backup_modal: None,
            images: ImagesState::default(),
            volumes: VolumesState::default(),
            networks: NetworksState::default(),
            projects: ProjectsState::default(),
            project_build: None,
            watch_target: None,
            watch_fingerprint: None,
            host_metrics: None,
            host_cpu_previous: None,
            audit: AuditState::default(),
            audit_snapshots: HashMap::new(),
            devtools:DevToolsState::default(),
            selected_containers:HashSet::new(),
            bulk_container_group:String::new(),
            container_import_path:String::new(),
            container_import_open:false,
            container_notice:None,
            settings_backup_dir,
            settings_notice:None,
        };
        let connect = match active {
            Some(host) => connect_task(host),
            None => Task::none(),
        };
        let font=iced::font::load(include_bytes!("../assets/fonts/NotoSansArabic-Regular.ttf").as_slice()).map(Message::FontLoaded);
        let task=Task::batch([connect,font]);
        (app, task)
    }

    pub fn title(&self) -> String {
        let host_name = self
            .config
            .active_host()
            .map(|h| h.name.as_str())
            .unwrap_or("No Host");
        format!("DockForge — {host_name}")
    }

    pub fn theme(&self) -> Theme {
        theme::dark_theme()
    }

    /// True while any view is showing an animated indicator, so the animation
    /// clock only runs when it is actually needed.
    fn needs_animation(&self) -> bool {
        self.containers_loading
            || self.images.loading
            || self.images.pulling
            || self.volumes.loading
            || self.volumes.busy
            || self.networks.loading
            || self.networks.busy
            || self.projects.building
            || self.devtools.busy
            || self.audit.loading
            || self.audit.diff_loading
            || self.detail.as_ref().is_some_and(|detail| detail.loading || detail.saving_policy)
            || self.clone_modal.as_ref().is_some_and(|clone| clone.loading || clone.busy)
            || self
                .backup_modal
                .as_ref()
                .is_some_and(|backup| backup.busy || backup.restore_busy)
            || !self.pending_ops.is_empty()
            || matches!(self.conn_state, ConnectionState::Connecting | ConnectionState::Reconnecting(_))
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions=vec![iced::time::every(Duration::from_secs(3)).map(|_|Message::HostMonitorTick)];
        if self.needs_animation() { subscriptions.push(iced::time::every(Duration::from_millis(40)).map(|_|Message::AnimationTick)); }
        if self.watch_target.is_some() { subscriptions.push(iced::time::every(Duration::from_secs(5)).map(|_|Message::WatchTick)); }
        let Some(connection) = &self.connection else {
            return Subscription::batch(subscriptions);
        };

        let host_id = self.config.active_host_id.clone();
        let auto_reconnect = self.config.active_host().is_some_and(|host| host.auto_reconnect);
        let docker = connection.docker.clone();

        subscriptions.push(Subscription::run_with_id(
            ("events", host_id.clone(), auto_reconnect),
            events::stream(docker.clone(), auto_reconnect),
        )
        .map(Message::EngineEvent));

        let stats_ids = self.active_container_ids();
        if !stats_ids.is_empty() {
            subscriptions.push(
                Subscription::run_with_id(
                    ("stats", host_id.clone(), self.stats_epoch, stats_ids.clone()),
                    stats::stream(docker.clone(), stats_ids),
                )
                .map(Message::StatsSample),
            );
        }

        if let Some(image) = &self.images.pull_target {
            subscriptions.push(
                Subscription::run_with_id(
                    ("images-pull", host_id.clone(), self.images.pull_epoch),
                    images::pull(docker.clone(), image.clone(), if self.images.registry_username.is_empty() && self.images.registry_password.is_empty() && self.images.registry_server.is_empty() { None } else { Some(bollard::auth::DockerCredentials { username: (!self.images.registry_username.is_empty()).then(||self.images.registry_username.clone()), password: (!self.images.registry_password.is_empty()).then(||self.images.registry_password.clone()), serveraddress: (!self.images.registry_server.is_empty()).then(||self.images.registry_server.clone()), ..Default::default() }) }),
                )
                .map(Message::ImagePullEvent),
            );
        }

        if let Some(build) = &self.project_build {
            subscriptions.push(Subscription::run_with_id(
                ("project-build", host_id.clone(), build.path.display().to_string(), build.tag.clone()),
                projects::build_stream(docker.clone(), build.path.clone(), build.dockerfile.clone(), build.tag.clone(), build.args.clone()),
            ).map(Message::ProjectBuildEvent));
        }

        if let Some(detail) = &self.detail {
            if let Some(command) = &detail.exec.active_command {
                subscriptions.push(
                    Subscription::run_with_id(
                        (
                            "exec",
                            host_id.clone(),
                            detail.container_id.clone(),
                            detail.exec.epoch,
                        ),
                        exec::run(
                            docker.clone(),
                            detail.container_id.clone(),
                            command.clone(),
                        ),
                    )
                    .map(Message::ExecEvent),
                );
            }

            if detail.tab == DetailTab::Terminal {
                subscriptions.push(keyboard::on_key_press(|key, _modifiers| match key {
                    keyboard::Key::Named(keyboard::key::Named::ArrowUp) => {
                        Some(Message::ExecHistoryPrev)
                    }
                    keyboard::Key::Named(keyboard::key::Named::ArrowDown) => {
                        Some(Message::ExecHistoryNext)
                    }
                    _ => None,
                }));
            }
        }

        if let Some(logs_state) = &self.logs {
            let container_id = logs_state.container_id.clone();
            let settings = LogSettings {
                tail: logs_state.tail,
                timestamps: logs_state.timestamps,
            };
            let sub_id = format!(
                "logs:{}:{}:{}:{}",
                host_id,
                container_id,
                settings.tail.label(),
                settings.timestamps
            );
            subscriptions.push(
                Subscription::run_with_id(
                    sub_id,
                    logs::stream(docker, container_id, settings),
                )
                .map(Message::LogEvent),
            );
        }

        Subscription::batch(subscriptions)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WatchTick=>{let Some(target)=self.watch_target.clone()else{return Task::none()};if self.projects.building{return Task::none()}let id=target.id;let path=target.path;Task::perform(async move{let result=tokio::task::spawn_blocking(move||projects::fingerprint(&path)).await.map_err(|e|e.to_string()).and_then(|r|r);(id,result)},|(id,result)|Message::WatchFingerprintLoaded{id,result})}
            Message::WatchFingerprintLoaded{id,result}=>{if self.watch_target.as_ref().map(|target|target.id.as_str())!=Some(id.as_str()){return Task::none()}match result{Ok(fingerprint)=>{let changed=self.watch_fingerprint.is_some_and(|previous|previous!=fingerprint);self.watch_fingerprint=Some(fingerprint);if changed&&!self.projects.building{if let Some(target)=self.watch_target.as_ref(){self.projects.path=target.path.to_string_lossy().into_owned();self.projects.rebuild_id=Some(id);self.projects.notice=Some("Source files changed; rebuilding the watched PROGRAM container…".into());return self.update(Message::BuildProject)}}},Err(error)=>self.projects.error=Some(format!("Watch mode: {error}"))}Task::none()}
            Message::HostMonitorTick => Task::perform(async { tokio::task::spawn_blocking(crate::host_monitor::sample).await.map_err(|e|e.to_string()) }, Message::HostMonitorLoaded),
            Message::AnimationTick=>{crate::ui::components::tick_anim();Task::none()}
            Message::SetLanguage(language)=>{self.config.language=language;crate::locale::set_language(language);self.settings_notice=Some("Language preference saved.".into());let _=self.config.save();Task::none()}
            Message::SetTheme(variant)=>{self.config.theme=variant;theme::set_variant(variant);self.settings_notice=Some("Appearance theme saved.".into());let _=self.config.save();Task::none()}
            Message::SettingsBackupDirChanged(value)=>{self.settings_backup_dir=value;self.settings_notice=None;Task::none()}
            Message::SaveSettingsBackupDir=>{
                let trimmed=self.settings_backup_dir.trim().to_string();
                if trimmed.is_empty(){self.config.backup_dir=None;self.settings_backup_dir=backup::default_backup_dir().display().to_string();self.settings_notice=Some("Using the default backup directory.".into());}
                else{self.config.backup_dir=Some(trimmed);self.settings_notice=Some("Backup directory saved.".into());}
                let _=self.config.save();Task::none()
            }
            Message::ToggleHostAutoReconnect(id)=>{
                if let Some(host)=self.config.hosts.iter_mut().find(|host|host.id==id){host.auto_reconnect=!host.auto_reconnect;}
                let _=self.config.save();Task::none()
            }
            Message::RemoveHost(id)=>{
                if self.config.hosts.len()<=1||self.config.active_host_id==id{self.settings_notice=Some("The active host cannot be removed.".into());return Task::none();}
                self.config.hosts.retain(|host|host.id!=id);
                self.settings_notice=Some("Host removed.".into());
                let _=self.config.save();Task::none()
            }
            Message::ContainerSortChanged(sort)=>{self.container_sort=sort;Task::none()}
            Message::ContainerGroupingToggled=>{self.group_containers=!self.group_containers;Task::none()}
            Message::FontLoaded(_)=>Task::none(),
            Message::DevProjectDirChanged(value)=>{self.devtools.project_dir=value;Task::none()}
            Message::EnvTextChanged(value)=>{self.devtools.env_text=value;Task::none()}
            Message::EnvFilePathChanged(value)=>{self.devtools.env_file=value;Task::none()}
            Message::EnvProfileNameChanged(value)=>{self.devtools.profile_name=value;Task::none()}
            Message::ToggleEnvMask=>{self.devtools.mask_env=!self.devtools.mask_env;Task::none()}
            Message::SaveEnvProfile=>{let name=self.devtools.profile_name.trim();if name.is_empty(){self.devtools.error=Some("Enter an environment profile name.".into())}else{self.devtools.env_profiles.insert(name.into(),self.devtools.env_text.clone());self.devtools.notice=Some(format!("Saved {name} profile for this session."));self.devtools.error=None;}Task::none()}
            Message::LoadEnvProfile(name)=>{if let Some(value)=self.devtools.env_profiles.get(&name){self.devtools.env_text=value.clone();self.devtools.profile_name=name;self.devtools.notice=Some("Environment profile loaded.".into());self.devtools.error=None;}else{self.devtools.error=Some(format!("No {name} profile has been saved in this session."));}Task::none()}
            Message::ImportEnvFile=>{let path=PathBuf::from(self.devtools.env_file.trim());if path.as_os_str().is_empty(){self.devtools.error=Some("Enter a .env file path to import.".into());Task::none()}else{Task::perform(async move{tokio::fs::read_to_string(&path).await.map_err(|e|format!("Could not read .env file: {e}"))},Message::EnvImported)}}
            Message::EnvImported(result)=>{match result{Ok(content)=>{self.devtools.env_text=devtools::format_env(&devtools::parse_env(&content));self.devtools.error=None;self.devtools.notice=Some("Environment file imported.".into())},Err(error)=>self.devtools.error=Some(error)}Task::none()}
            Message::ExportEnvFile=>{let path=PathBuf::from(self.devtools.env_file.trim());if path.as_os_str().is_empty(){self.devtools.error=Some("Enter a .env file path to export.".into());return Task::none()}let content=devtools::format_env(&devtools::parse_env(&self.devtools.env_text));Task::perform(async move{tokio::fs::write(&path,content).await.map_err(|e|format!("Could not write .env file: {e}"))?;Ok(path.display().to_string())},Message::EnvExported)}
            Message::EnvExported(result)=>{match result{Ok(path)=>self.devtools.notice=Some(format!(".env saved to {path}")),Err(error)=>self.devtools.error=Some(error)}Task::none()}
            Message::ComposeAction(action)=>{let Some(host)=self.config.active_host().cloned()else{return Task::none()};let dir=self.devtools.project_dir.clone();self.devtools.busy=true;self.devtools.error=None;Task::perform(async move{devtools::compose(host,dir,action).await},Message::ComposeFinished)}
            Message::ComposeFinished(result)=>{self.devtools.busy=false;match result{Ok(output)=>{self.devtools.compose_output=output;self.devtools.error=None},Err(error)=>self.devtools.error=Some(error)}Task::none()}
            Message::RefreshDiskUsage=>{let Some(docker)=self.docker()else{return Task::none()};Task::perform(async move{let usage=docker.df().await.map_err(|e|format!("Docker disk report failed: {e}"))?;let images=usage.images.unwrap_or_default();let containers=usage.containers.unwrap_or_default();let volumes=usage.volumes.unwrap_or_default();let cache=usage.build_cache.unwrap_or_default();let image_bytes:i64=images.iter().map(|i|i.size).sum();let container_bytes:i64=containers.iter().map(|c|c.size_root_fs.unwrap_or(0)).sum();let volume_bytes:i64=volumes.iter().filter_map(|v|v.usage_data.as_ref().map(|u|u.size)).sum();let cache_bytes:i64=cache.iter().map(|v|v.size.unwrap_or(0)).sum();Ok(format!("Images: {} ({}); containers writable layers: {} ({}); volumes: {} ({}); build cache: {} ({}).",images.len(),format_bytes(image_bytes.max(0) as u64),containers.len(),format_bytes(container_bytes.max(0) as u64),volumes.len(),format_bytes(volume_bytes.max(0) as u64),cache.len(),format_bytes(cache_bytes.max(0) as u64)) )},Message::DiskUsageLoaded)}
            Message::DiskUsageLoaded(result)=>{match result{Ok(summary)=>{self.devtools.disk_summary=summary;self.devtools.error=None},Err(error)=>self.devtools.error=Some(error)}Task::none()}
            Message::PruneDockerDisk=>{let Some(docker)=self.docker()else{return Task::none()};let Some(host)=self.config.active_host().cloned()else{return Task::none()};self.devtools.busy=true;Task::perform(async move{let (images,image_bytes)=images::prune(&docker).await?;let (volumes,volume_bytes)=volumes::prune(&docker).await?;let build=devtools::prune_build_cache(host).await.unwrap_or_else(|e|format!("Build cache prune unavailable: {e}"));Ok(format!("Removed {images} dangling images ({}), {volumes} unused volumes ({}). {build}",format_bytes(image_bytes.max(0) as u64),format_bytes(volume_bytes.max(0) as u64)))},Message::DiskPruneFinished)}
            Message::DiskPruneFinished(result)=>{self.devtools.busy=false;match result{Ok(summary)=>{self.devtools.notice=Some(summary);self.devtools.error=None;return self.update(Message::RefreshDiskUsage)},Err(error)=>self.devtools.error=Some(error)}Task::none()}
            Message::SuggestServicePort=>{let Some(endpoint)=self.config.active_host().map(|host|&host.endpoint)else{return Task::none()};if !matches!(endpoint,crate::config::DockerEndpoint::LocalSocket{..}){self.images.notice=Some("Port suggestions can only probe this machine; the active Docker host is remote.".into());return Task::none()}let udp=self.images.service_kind=="asterisk";let port=if udp{std::net::UdpSocket::bind(("127.0.0.1",0)).ok().and_then(|socket|socket.local_addr().ok()).map(|address|address.port())}else{std::net::TcpListener::bind(("127.0.0.1",0)).ok().and_then(|listener|listener.local_addr().ok()).map(|address|address.port())};if let Some(port)=port{self.images.service_port=port.to_string();self.images.notice=Some(format!("Suggested locally available {} port {port}; Docker will validate it when starting the container.",if udp{"UDP"}else{"TCP"}));}Task::none()}
            Message::OpenServiceInBrowser=>{if !matches!(self.config.active_host().map(|host|&host.endpoint),Some(crate::config::DockerEndpoint::LocalSocket{..})){self.images.error=Some("Browser shortcuts are available only for a local Docker host.".into());return Task::none()}let Ok(port)=self.images.service_port.parse::<u16>()else{self.images.error=Some("Choose a valid published port first.".into());return Task::none()};Task::perform(async move{open_url_in_browser(format!("http://127.0.0.1:{port}")).await},Message::ImageActionFinished)}
            Message::HostMonitorLoaded(Ok(mut sample)) => {
                if let Some((previous_total,previous_idle))=self.host_cpu_previous {
                    let total=sample.cpu_total.saturating_sub(previous_total); let idle=sample.cpu_idle.saturating_sub(previous_idle);
                    sample.cpu_percent=if total==0 {0.0} else {100.0*(total.saturating_sub(idle) as f32)/(total as f32)};
                }
                self.host_cpu_previous=Some((sample.cpu_total,sample.cpu_idle)); self.host_metrics=Some(sample); Task::none()
            }
            Message::HostMonitorLoaded(Err(_)) => Task::none(),
            Message::RefreshAudit => self.load_audit(),
            Message::AuditLoaded(result) => { self.audit.loading=false; match result {Ok(entries)=>{self.audit.entries=entries;self.audit.error=None;},Err(error)=>self.audit.error=Some(error)} Task::none() }
            Message::AuditSnapshotsLoaded(snapshots) => {
                for (id,name,snapshot) in snapshots {
                    let key=format!("{}:{name}",self.config.active_host_id);
                    if let Some(previous)=self.audit_snapshots.insert(key,snapshot.clone()) {
                        for change in audit::snapshot_changes(&previous,&snapshot) {self.record_audit(&id,&name,"configuration",&change);}
                    }
                }
                Task::none()
            }
            Message::InspectContainerDiff{id,name} => {
                let Some(docker)=self.docker() else{return Task::none()};
                self.audit.diff_loading=true;self.audit.diff_name=name.clone();self.audit.changes.clear();self.audit.error=None;
                Task::perform(async move {docker.container_changes(&id).await.map_err(|e|format!("Could not inspect container filesystem changes: {e}")).map(|changes|changes.unwrap_or_default().into_iter().map(|item|FileChange{path:item.path,kind:match item.kind{bollard::models::ChangeType::_0=>"Modified",bollard::models::ChangeType::_1=>"Added",bollard::models::ChangeType::_2=>"Deleted"}.into()}).collect())},move |result|Message::ContainerDiffLoaded{name:name.clone(),result})
            }
            Message::ContainerDiffLoaded{name,result} => {self.audit.diff_loading=false;self.audit.diff_name=name;match result {Ok(changes)=>{self.audit.changes=changes;self.audit.error=None},Err(error)=>self.audit.error=Some(error)} Task::none()}
            Message::ExportAudit(format) => {
                let mut entries=self.audit.entries.clone();
                if !self.audit.diff_name.is_empty() {
                    let id=self.containers.iter().find(|item|item.name==self.audit.diff_name).map(|item|item.id.clone()).unwrap_or_default();
                    for change in &self.audit.changes {entries.push(audit::make_entry(&self.config.active_host_id,&id,&self.audit.diff_name,"filesystem diff",&format!("{}: {}",change.kind,change.path)));}
                }
                let path=audit::report_path(&self.config.active_host_id,format);let shown=path.clone();
                Task::perform(async move {if let Some(parent)=path.parent(){tokio::fs::create_dir_all(parent).await.map_err(|e|format!("Could not create report directory: {e}"))?;}tokio::fs::write(&path,audit::export(&entries,format)).await.map_err(|e|format!("Could not write audit report: {e}"))?;Ok(shown.display().to_string())},Message::AuditExported)
            }
            Message::AuditExported(result) => {match result {Ok(path)=>{self.audit.notice=Some(format!("Audit report saved to {path}"));self.audit.error=None},Err(error)=>self.audit.error=Some(error)} Task::none()}
            Message::Navigate(section) => {
                self.active_section = section;
                match section {
                    NavSection::Images => self.refresh_images(),
                    NavSection::Volumes => self.refresh_volumes(),
                    NavSection::Networks => self.refresh_networks(),
                    NavSection::Projects => Task::none(),
                    NavSection::Audit => self.load_audit(),
                    NavSection::Developer => Task::none(),
                    NavSection::Settings => Task::none(),
                    _ => Task::none(),
                }
            }
            Message::SelectHost(id) => {
                self.config.active_host_id = id;
                let _ = self.config.save();
                self.reset_engine_state();
                self.conn_state = ConnectionState::Connecting;
                if let Some(host) = self.config.active_host().cloned() {
                    connect_task(host)
                } else {
                    Task::none()
                }
            }
            Message::ReconnectActiveHost => {
                self.conn_state = ConnectionState::Connecting;
                self.connection = None;
                if let Some(host) = self.config.active_host().cloned() {
                    connect_task(host)
                } else {
                    Task::none()
                }
            }
            Message::HostConnected(Ok((conn, summary))) => {
                self.connection = Some(conn);
                self.summary = Some(summary);
                self.conn_state = ConnectionState::Connected;
                self.containers_loading = true;
                self.containers_error = None;
                self.stats_epoch = 0;
                self.images.loading = true;
                self.volumes.loading = true;
                self.networks.loading = true;
                Task::batch([
                    self.refresh_containers(),
                    self.refresh_images(),
                    self.refresh_volumes(),
                    self.refresh_networks(),
                ])
            }
            Message::HostConnected(Err(err)) => {
                self.connection = None;
                self.summary = None;
                self.containers_loading = false;
                self.conn_state = ConnectionState::Disconnected(err);
                Task::none()
            }
            Message::RefreshContainers => {
                self.containers_loading = self.containers.is_empty();
                self.refresh()
            }
            Message::ContainersLoaded(Ok(containers)) => {
                let snapshot_targets=containers.iter().map(|c|(c.id.clone(),c.name.clone())).collect::<Vec<_>>();
                let mut containers=containers;
                for item in &mut containers {
                    item.group=self.config.container_groups.get(&format!("{}:{}",self.config.active_host_id,item.id)).cloned().or_else(||item.group.clone());
                    if let Some(binding)=self.config.source_bindings.get(&format!("{}:{}",self.config.active_host_id,item.name)) {
                        item.source_path=Some(binding.path.clone());
                        item.source_dockerfile=Some(binding.dockerfile.clone());
                        item.source_build_args=Some(binding.build_args.clone());
                        item.source_image=Some(binding.image.clone());
                    }
                }
                let keep: std::collections::HashSet<String> =
                    containers.iter().map(|c| c.id.clone()).collect();
                self.stats.retain(|id, _| keep.contains(id));
                self.containers = containers;
                self.containers_loading = false;
                self.containers_error = None;
                self.conn_state = ConnectionState::Connected;
                if let Some(docker)=self.docker(){Task::perform(async move{audit::snapshot_containers(&docker,snapshot_targets).await},Message::AuditSnapshotsLoaded)}else{Task::none()}
            }
            Message::ContainerGroupChanged { id, value } => { if let Some(item)=self.containers.iter_mut().find(|c|c.id==id) { item.group=if value.trim().is_empty(){None}else{Some(value)}; } Task::none() }
            Message::SaveContainerGroup(id) => { let key=format!("{}:{}",self.config.active_host_id,id); if let Some(group)=self.containers.iter().find(|c|c.id==id).and_then(|c|c.group.clone()) { self.config.container_groups.insert(key,group); } else { self.config.container_groups.remove(&key); } let _=self.config.save(); Task::none() }
            Message::BulkContainerGroupChanged(value)=>{self.bulk_container_group=value;Task::none()}
            Message::BulkAssignContainerGroup => { let group=self.bulk_container_group.trim().to_string(); let ids=self.selected_containers.iter().cloned().collect::<Vec<_>>(); for id in &ids { if let Some(item)=self.containers.iter_mut().find(|c|c.id==*id) { item.group=if group.is_empty(){None}else{Some(group.clone())}; } let key=format!("{}:{}",self.config.active_host_id,id); if group.is_empty(){self.config.container_groups.remove(&key);}else{self.config.container_groups.insert(key,group.clone());} } let _=self.config.save(); self.container_notice=Some(if group.is_empty(){format!("Cleared group for {} container(s).",ids.len())}else{format!("Assigned {} container(s) to group ‘{}’.",ids.len(),group)}); self.bulk_container_group.clear(); Task::none() }
            Message::ContainersLoaded(Err(err)) => {
                self.containers_loading = false;
                self.containers_error = Some(err);
                Task::none()
            }
            Message::SummaryLoaded(Ok(summary)) => {
                self.summary = Some(summary);
                Task::none()
            }
            Message::SummaryLoaded(Err(_)) => Task::none(),
            Message::ContainerAction { id, op } => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                self.pending_ops.insert(id.clone(), op);
                self.op_error = None;

                let action_id = id.clone();
                Task::perform(
                    async move { containers::perform(&docker, &id, op).await },
                    move |result| Message::ContainerActionFinished {
                        id: action_id.clone(),
                        op,
                        result,
                    },
                )
            }
            Message::ContainerSelectionToggled(id)=>{if !self.selected_containers.remove(&id){self.selected_containers.insert(id);}Task::none()}
            Message::SelectVisibleContainers(ids)=>{if ids.iter().all(|id|self.selected_containers.contains(id)){for id in ids{self.selected_containers.remove(&id);}}else{self.selected_containers.extend(ids);}Task::none()}
            Message::BulkContainerAction(op)=>{let ids:Vec<_>=self.selected_containers.iter().cloned().collect();if ids.is_empty(){self.container_notice=Some("Select one or more containers first.".into());return Task::none()}Task::batch(ids.into_iter().map(|id|self.update(Message::ContainerAction{id,op})))}
            Message::BulkExportContainers=>{let Some(docker)=self.docker()else{return Task::none()};let ids:Vec<_>=self.selected_containers.iter().cloned().collect();if ids.is_empty(){self.container_notice=Some("Select one or more containers to export.".into());return Task::none()}let destination=self.backup_directory();Task::perform(async move{tokio::fs::create_dir_all(&destination).await.map_err(|e|format!("Could not create export folder: {e}"))?;let mut paths=Vec::new();for id in ids{let report=backup::full_backup(&docker,&id,true,&destination).await?;paths.push(report.path.display().to_string());}Ok(format!("Exported {} container archive(s): {}",paths.len(),paths.join(", ")))},Message::BulkContainersExported)}
            Message::BulkContainersExported(result)=>{match result{Ok(message)=>{self.container_notice=Some(message);self.op_error=None},Err(error)=>self.op_error=Some(error)}Task::none()}
            Message::ContainerImportPathChanged(path)=>{self.container_import_path=path;Task::none()}
            Message::ToggleContainerImport=>{self.container_import_open=!self.container_import_open;Task::none()}
            Message::ImportContainerArchive=>{let Some(docker)=self.docker()else{return Task::none()};let path=PathBuf::from(self.container_import_path.trim());if !path.is_file(){self.container_notice=Some("Choose an existing .dockforge.tar.gz backup archive.".into());return Task::none()}self.container_notice=Some("Importing archive…".into());Task::perform(async move{backup::restore(&docker,&path).await.map(|report|format!("Imported {} as {} ({})",path.file_name().unwrap_or_default().to_string_lossy(),report.name,report.container_id.chars().take(12).collect::<String>()))},Message::ContainerArchiveImported)}
            Message::ContainerArchiveImported(result)=>{match result{Ok(message)=>{self.container_notice=Some(message);self.container_import_path.clear();Task::batch([self.refresh(),self.refresh_containers()])},Err(error)=>{self.container_notice=Some(error);Task::none()}}}
            Message::ManageContainerNetworks(id)=>{self.networks.connect_container=id;self.active_section=NavSection::Networks;Task::batch([self.refresh_networks(),Task::none()])}
            Message::ChangeContainerPorts(id)=>{let name=self.container_name(&id);let task=self.open_clone(id,name);if let Some(state)=&mut self.clone_modal{state.fast_swap=true;state.replicas="1".into();}task}
            Message::ContainerActionFinished { id, op, result } => {
                self.pending_ops.remove(&id);
                if let Err(err) = &result {
                    self.op_error = Some(err.clone());
                }
                if result.is_ok() { let name=self.container_name(&id); self.record_audit(&id,&name,"operation",&format!("Container {} requested",op.verb().to_lowercase())); }
                if matches!(
                    op,
                    ContainerOp::Start | ContainerOp::Stop | ContainerOp::Shutdown | ContainerOp::Restart | ContainerOp::Remove
                ) {
                    self.stats_epoch = self.stats_epoch.wrapping_add(1);
                }
                self.refresh()
            }
            Message::EngineEvent(EngineEvent::Container(event)) => {
                self.record_audit(&event.id,&event.name,"lifecycle",&format!("Docker event: {}",event.action));
                if matches!(
                    event.action.as_str(),
                    "start" | "restart" | "stop" | "die" | "kill" | "destroy"
                ) {
                    self.stats_epoch = self.stats_epoch.wrapping_add(1);
                }
                self.refresh()
            }
            Message::EngineEvent(EngineEvent::Status(state)) => match state {
                EventStreamState::Connected => {
                    if self.conn_state != ConnectionState::Connected {
                        self.conn_state = ConnectionState::Connected;
                        self.stats_epoch = self.stats_epoch.wrapping_add(1);
                        return self.refresh();
                    }
                    Task::none()
                }
                EventStreamState::Reconnecting { attempt, .. } => {
                    if self.connection.is_some() {
                        self.conn_state = ConnectionState::Reconnecting(attempt);
                    }
                    Task::none()
                }
                EventStreamState::Failed(err) => {
                    self.conn_state = ConnectionState::Disconnected(err);
                    Task::none()
                }
            },
            Message::StatsSample(sample) => {
                self.stats
                    .entry(sample.id.clone())
                    .or_default()
                    .push(sample);
                Task::none()
            }
            Message::ContainerSearchChanged(value) => {
                self.container_search = value;
                Task::none()
            }
            Message::ContainerFilterChanged(filter) => {
                self.container_filter = filter;
                Task::none()
            }
            Message::ContainerViewChanged(view) => {
                self.container_view = view;
                Task::none()
            }
            Message::RequestRemove(id) => {
                self.confirm_remove = Some(id);
                Task::none()
            }
            Message::ConfirmRemove(id) => {
                self.confirm_remove = None;
                self.update(Message::ContainerAction {
                    id,
                    op: ContainerOp::Remove,
                })
            }
            Message::CancelRemove => {
                self.confirm_remove = None;
                Task::none()
            }
            Message::DismissOpError => {
                self.op_error = None;
                Task::none()
            }
            Message::OpenDetail(id) => {
                let name = self.container_name(&id);
                self.open_detail(id, name)
            }
            Message::DetailLoaded { id, result } => {
                if let Some(state) = &mut self.detail
                    && state.container_id == id
                {
                    state.loading = false;
                    match result {
                        Ok(detail) => state.apply(detail),
                        Err(err) => state.error = Some(err),
                    }
                }
                Task::none()
            }
            Message::CloseDetail => {
                self.detail = None;
                Task::none()
            }
            Message::DetailRestartKindChanged(kind) => {
                if let Some(state) = &mut self.detail {
                    state.restart_kind = kind;
                }
                Task::none()
            }
            Message::DetailRetryCountChanged(value) => {
                if let Some(state) = &mut self.detail {
                    state.retry_count = value.chars().filter(|c| c.is_ascii_digit()).collect();
                }
                Task::none()
            }
            Message::ApplyRestartPolicy => {
                let Some(state) = &self.detail else {
                    return Task::none();
                };
                if state.saving_policy {
                    return Task::none();
                }
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                let id = state.container_id.clone();
                let kind = state.restart_kind;
                let retry = state.retry_count.trim().parse::<i64>().unwrap_or(0).max(0);
                if let Some(state) = &mut self.detail {
                    state.saving_policy = true;
                    state.error = None;
                }
                let message_id = id.clone();
                Task::perform(
                    async move { containers::update_restart_policy(&docker, &id, kind, retry).await },
                    move |result| Message::RestartPolicySaved {
                        id: message_id.clone(),
                        result,
                    },
                )
            }
            Message::RestartPolicySaved { id, result } => {
                let ok = result.is_ok();
                if let Some(state) = &mut self.detail
                    && state.container_id == id
                {
                    state.saving_policy = false;
                    if let Err(err) = result {
                        state.error = Some(err);
                    }
                }
                if ok {
                    Task::batch([self.reload_detail(id), self.refresh()])
                } else {
                    Task::none()
                }
            }
            Message::OpenLogs(id) => {
                let name = self.container_name(&id);
                self.logs = Some(LogsState::new(id, name));
                Task::none()
            }
            Message::CloseLogs => {
                self.logs = None;
                Task::none()
            }
            Message::LogEvent(tagged) => {
                let TaggedLogEvent { id, event } = tagged;
                let Some(state) = &mut self.logs else {
                    return Task::none();
                };
                if state.container_id != id {
                    return Task::none();
                }

                match event {
                    LogEvent::Lines(lines) => {
                        if state.paused || state.ended {
                            return Task::none();
                        }
                        state.lines.extend(lines);
                        let excess = state.lines.len().saturating_sub(MAX_LOG_LINES);
                        if excess > 0 {
                            state.lines.drain(0..excess);
                        }
                        self.scroll_logs()
                    }
                    LogEvent::Error(err) => {
                        state.error = Some(err);
                        state.ended = true;
                        Task::none()
                    }
                    LogEvent::Ended => {
                        state.ended = true;
                        Task::none()
                    }
                }
            }
            Message::LogFilterChanged(filter) => {
                if let Some(state) = &mut self.logs {
                    state.filter = filter;
                }
                Task::none()
            }
            Message::LogTailChanged(tail) => {
                if let Some(state) = &mut self.logs {
                    state.tail = tail;
                    state.lines.clear();
                    state.error = None;
                    state.ended = false;
                }
                Task::none()
            }
            Message::LogTimestampsToggled(enabled) => {
                if let Some(state) = &mut self.logs {
                    state.timestamps = enabled;
                    state.lines.clear();
                    state.error = None;
                    state.ended = false;
                }
                Task::none()
            }
            Message::LogPauseToggled => {
                if let Some(state) = &mut self.logs {
                    state.paused = !state.paused;
                    state.saved = None;
                }
                self.scroll_logs()
            }
            Message::LogSearchChanged(value) => {
                if let Some(state) = &mut self.logs {
                    state.search = value;
                }
                Task::none()
            }
            Message::LogClear => {
                if let Some(state) = &mut self.logs {
                    state.lines.clear();
                    state.saved = None;
                    state.error = None;
                }
                Task::none()
            }
            Message::ExportLogs => {
                let Some(state) = &self.logs else {
                    return Task::none();
                };

                let mut content = String::new();
                for line in &state.lines {
                    if let Some(timestamp) = &line.timestamp {
                        content.push_str(timestamp);
                        content.push(' ');
                    }
                    content.push('[');
                    content.push_str(line.source.label());
                    content.push_str("] ");
                    content.push_str(&line.plain);
                    content.push('\n');
                }

                let name = state.container_name.clone();
                Task::perform(write_log_file(name, content, self.backup_directory().join("logs")), Message::LogsExported)
            }
            Message::LogsExported(result) => {
                if let Some(state) = &mut self.logs {
                    match result {
                        Ok(path) => state.saved = Some(format!("Logs saved to {path}")),
                        Err(err) => state.error = Some(err),
                    }
                }
                Task::none()
            }
            Message::OpenClone(id) => {
                let name = self.container_name(&id);
                self.open_clone(id, name)
            }
            Message::ClonePreviewLoaded { id, result } => {
                if let Some(state) = &mut self.clone_modal
                    && state.source_id == id
                {
                    state.loading = false;
                    match result {
                        Ok(preview) => {
                            state.apply_preview(preview);
                            if state.fast_swap { state.replicas="1".into(); for port in &mut state.ports { port.host_port=port.current_host_port.clone().unwrap_or_default(); } }
                            let base = state.name.clone();
                            if self.containers.iter().any(|c| c.name == base) {
                                let mut suffix = 2;
                                let candidate = loop {
                                    let candidate = format!("{base}-{suffix}");
                                    if !self.containers.iter().any(|c| c.name == candidate) {
                                        break candidate;
                                    }
                                    suffix += 1;
                                };
                                state.name = candidate;
                            }
                        }
                        Err(err) => state.error = Some(err),
                    }
                }
                Task::none()
            }
            Message::CloseClone => {
                self.clone_modal = None;
                Task::none()
            }
            Message::CloneNameChanged(value) => {
                if let Some(state) = &mut self.clone_modal {
                    state.name = value;
                    state.error = None;
                }
                Task::none()
            }
            Message::CloneSnapshotToggled(value) => {
                if let Some(state) = &mut self.clone_modal {
                    state.snapshot = value;
                }
                Task::none()
            }
            Message::CloneStartToggled(value) => {
                if let Some(state) = &mut self.clone_modal {
                    state.start_after = value;
                }
                Task::none()
            }
            Message::CloneReplicasChanged(value)=>{if let Some(state)=&mut self.clone_modal {state.replicas=value.chars().filter(|c|c.is_ascii_digit()).collect();} Task::none()}
            Message::CloneGroupChanged(value)=>{if let Some(state)=&mut self.clone_modal {state.group=value;} Task::none()}
            Message::CloneEnvChanged(value)=>{if let Some(state)=&mut self.clone_modal {state.env_overrides=value;} Task::none()}
            Message::CloneVolumesChanged(value)=>{if let Some(state)=&mut self.clone_modal {state.volume_overrides=value;} Task::none()}
            Message::CloneFastSwapToggled(value)=>{if let Some(state)=&mut self.clone_modal {state.fast_swap=value; if value {state.replicas="1".into();} if let Some(preview)=&state.preview {for (draft,port) in state.ports.iter_mut().zip(&preview.ports) {draft.host_port=if value {port.current_host_port.clone().unwrap_or_default()} else {port.suggested_host_port.clone().or_else(||port.current_host_port.clone()).unwrap_or_default()};}}} Task::none()}
            Message::ClonePortChanged { index, value } => {
                if let Some(state) = &mut self.clone_modal
                    && let Some(port) = state.ports.get_mut(index)
                {
                    port.host_port = value.chars().filter(|c| c.is_ascii_digit()).collect();
                }
                Task::none()
            }
            Message::SubmitClone => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                let Some(state) = &mut self.clone_modal else {
                    return Task::none();
                };
                if state.busy {
                    return Task::none();
                }

                let name = state.name.trim().to_string();
                if let Err(err) = clone::validate_name(&name) {
                    state.error = Some(err);
                    return Task::none();
                }

                let request = clone::CloneRequest {
                    source_id: state.source_id.clone(),
                    new_name: name.clone(),
                    snapshot: state.snapshot,
                    start_after: state.start_after,
                    port_overrides: state
                        .ports
                        .iter()
                        .filter(|port| !port.host_port.trim().is_empty())
                        .map(|port| {
                            (
                                port.container_port.clone(),
                                port.host_port.trim().to_string(),
                            )
                        })
                        .collect(),
                    env_overrides:state.env_overrides.split([',','\n']).map(str::trim).filter(|s|!s.is_empty()).map(str::to_string).collect(),
                    volume_overrides:state.volume_overrides.split([',','\n']).map(str::trim).filter(|s|!s.is_empty()).map(str::to_string).collect(),
                    group:(!state.group.trim().is_empty()).then(||state.group.trim().to_string()),
                };
                let fast_swap=state.fast_swap;
                let result_name=if fast_swap {state.source_name.clone()} else {name.clone()};
                let replicas=state.replicas.parse::<usize>().unwrap_or(1).clamp(1,20);
                state.busy = true;
                state.error = None;

                Task::perform(
                    async move { if fast_swap {clone::fast_swap(&docker,&request).await.map(|item|vec![item])} else {clone::clone_multiple(&docker,&request,replicas).await} },
                    move |result| Message::CloneFinished {
                        name: result_name.clone(),
                        result,
                    },
                )
            }
            Message::CloneFinished { name, result } => match result {
                Ok(outcomes) => {
                    self.clone_modal = None;
                    self.stats_epoch = self.stats_epoch.wrapping_add(1);
                    if outcomes.len()==1 { let outcome=outcomes.into_iter().next().unwrap(); let detail_task=self.open_detail(outcome.container_id,name); if let Some(state)=&mut self.detail {state.notice=Some(if let Some(image)=outcome.snapshot_image {format!("Container replaced with snapshot {image}")} else {format!("Container cloned from {}",outcome.image)});} Task::batch([self.refresh(),detail_task]) }
                    else { self.op_error=Some(format!("Created {} containers: {}",outcomes.len(),outcomes.iter().map(|o|o.container_id.chars().take(12).collect::<String>()).collect::<Vec<_>>().join(", "))); self.refresh() }
                }
                Err(err) => {
                    if let Some(state) = &mut self.clone_modal {
                        state.busy = false;
                        state.error = Some(err);
                    }
                    Task::none()
                }
            },
            Message::OpenBackup(id) => {
                let name = self.container_name(&id);
                let destination = self.backup_directory().display().to_string();
                self.backup_modal = Some(BackupState::new(id, name, destination));
                Task::none()
            }
            Message::CloseBackup => {
                self.backup_modal = None;
                Task::none()
            }
            Message::BackupModeChanged(mode) => {
                if let Some(state) = &mut self.backup_modal {
                    state.mode = mode;
                    state.error = None;
                    state.report = None;
                }
                Task::none()
            }
            Message::BackupIncludeVolumesToggled(value) => {
                if let Some(state) = &mut self.backup_modal {
                    state.include_volumes = value;
                }
                Task::none()
            }
            Message::BackupDestinationChanged(value) => {
                if let Some(state) = &mut self.backup_modal {
                    state.destination = value;
                }
                Task::none()
            }
            Message::SubmitBackup => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                let Some(state) = &mut self.backup_modal else {
                    return Task::none();
                };
                if state.busy {
                    return Task::none();
                }

                let id = state.container_id.clone();
                let destination = expand_path(&state.destination);
                let include_volumes = state.include_volumes;
                let mode = state.mode;
                state.busy = true;
                state.error = None;
                state.report = None;

                Task::perform(
                    async move {
                        match mode {
                            BackupMode::Full => {
                                backup::full_backup(&docker, &id, include_volumes, &destination)
                                    .await
                            }
                            BackupMode::Quick => {
                                backup::quick_export(&docker, &id, &destination).await
                            }
                        }
                    },
                    Message::BackupFinished,
                )
            }
            Message::BackupFinished(result) => {
                if let Some(state) = &mut self.backup_modal {
                    state.busy = false;
                    match result {
                        Ok(report) => {
                            state.report = Some(report);
                            state.error = None;
                            state.refresh_archives();
                        }
                        Err(err) => state.error = Some(err),
                    }
                }
                Task::none()
            }
            Message::RestorePathChanged(value) => {
                if let Some(state) = &mut self.backup_modal {
                    state.restore_path = value.clone();
                    state.restore_error = None;
                    state.restore_report = None;
                    state.restore_preview = None;

                    if !value.trim().is_empty() {
                        let archive = expand_path(&value);
                        if archive.exists() {
                            state.restore_preview = Some(match backup::read_manifest(&archive) {
                                Ok(manifest) => format!(
                                    "{} • image {} • created {} • {} volume(s)",
                                    manifest.container_name,
                                    manifest.image_tag,
                                    manifest.created,
                                    manifest.volumes.len()
                                ),
                                Err(err) => format!("Cannot read archive manifest: {err}"),
                            });
                        }
                    }
                }
                Task::none()
            }
            Message::SubmitRestore => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                let Some(state) = &mut self.backup_modal else {
                    return Task::none();
                };
                if state.restore_busy {
                    return Task::none();
                }

                let input = state.restore_path.trim().to_string();
                if input.is_empty() {
                    state.restore_error =
                        Some("Enter the path of a backup archive first.".to_string());
                    return Task::none();
                }

                let archive = expand_path(&input);
                state.restore_busy = true;
                state.restore_error = None;
                state.restore_report = None;

                Task::perform(
                    async move { backup::restore(&docker, &archive).await },
                    Message::RestoreFinished,
                )
            }
            Message::RestoreFinished(result) => match result {
                Ok(report) => {
                    self.backup_modal = None;
                    self.stats_epoch = self.stats_epoch.wrapping_add(1);
                    Task::batch([
                        self.refresh(),
                        self.open_detail(report.container_id, report.name),
                    ])
                }
                Err(err) => {
                    if let Some(state) = &mut self.backup_modal {
                        state.restore_busy = false;
                        state.restore_error = Some(err);
                    }
                    Task::none()
                }
            },
            Message::RefreshImages => {
                self.images.loading = self.images.images.is_empty();
                self.refresh_images()
            }
            Message::ImagesLoaded(result) => {
                self.images.loading = false;
                match result {
                    Ok(images) => {
                        self.images.images = images;
                        self.images.error = None;
                    }
                    Err(err) => self.images.error = Some(err),
                }
                Task::none()
            }
            Message::ImagePullInputChanged(value) => {
                self.images.pull_input = value;
                Task::none()
            }
            Message::RegistryUsernameChanged(value) => { self.images.registry_username=value; Task::none() }
            Message::RegistryPasswordChanged(value) => { self.images.registry_password=value; Task::none() }
            Message::RegistryServerChanged(value) => { self.images.registry_server=value; Task::none() }
            Message::PullImage => {
                if self.images.pulling {
                    return Task::none();
                }
                let image = self.images.pull_input.trim().to_string();
                if image.is_empty() {
                    self.images.error = Some("Enter an image reference to pull.".to_string());
                    return Task::none();
                }
                self.images.pulling = true;
                self.images.error = None;
                self.images.notice = None;
                self.images.pull_status = format!("Pulling {image}…");
                self.images.pull_target = Some(image);
                self.images.pull_epoch = self.images.pull_epoch.wrapping_add(1);
                Task::none()
            }
            Message::QuickService(kind) => { let (image,name,port)=match kind.as_str(){"postgres"=>("postgres:17-alpine","dockforge-postgres","5432"),"mysql"=>("mysql:8.4","dockforge-mysql","3306"),"mariadb"=>("mariadb:11","dockforge-mariadb","3306"),"redis"=>("redis:7-alpine","dockforge-redis","6379"),"mongo"=>("mongo:8","dockforge-mongo","27017"),"nginx"=>("nginx:alpine","dockforge-nginx","8080"),"caddy"=>("caddy:alpine","dockforge-caddy","8080"),"traefik"=>("traefik:v3.3","dockforge-traefik","8080"),"asterisk"=>("andrius/asterisk:20","dockforge-asterisk","5060"),_=>return Task::none()}; self.images.service_kind=kind.clone();self.images.service_image=image.into();self.images.service_name=name.into();self.images.service_port=port.into();self.images.service_env=String::new();self.images.service_volumes=match kind.as_str(){"postgres"=>"dockforge-postgres-data:/var/lib/postgresql/data","mysql"=>"dockforge-mysql-data:/var/lib/mysql","mariadb"=>"dockforge-mariadb-data:/var/lib/mysql","mongo"=>"dockforge-mongo-data:/data/db","redis"=>"dockforge-redis-data:/data","caddy"=>"dockforge-caddy-data:/data,dockforge-caddy-config:/config","asterisk"=>"dockforge-asterisk-config:/etc/asterisk",_=>""}.into();self.images.service_command=if kind=="traefik"{"--providers.docker=true,--providers.docker.exposedbydefault=false,--entrypoints.web.address=:80".into()}else{String::new()};Task::none() }
            Message::ServiceImageChanged(v)=>{self.images.service_image=v;Task::none()}
            Message::ServiceNameChanged(v)=>{self.images.service_name=v;Task::none()}
            Message::ServicePortChanged(v)=>{self.images.service_port=v.chars().filter(|c|c.is_ascii_digit()).collect();Task::none()}
            Message::ServiceEnvChanged(v)=>{self.images.service_env=v;Task::none()}
            Message::ServiceVolumesChanged(v)=>{self.images.service_volumes=v;Task::none()}
            Message::ServiceCommandChanged(v)=>{self.images.service_command=v;Task::none()}
            Message::LaunchService=>{let Some(docker)=self.docker()else{return Task::none()};if self.images.service_image.trim().is_empty()||self.images.service_name.trim().is_empty(){self.images.error=Some("Choose a service template and enter an image and container name.".into());return Task::none()}let kind=self.images.service_kind.clone();let image=self.images.service_image.clone();let name=self.images.service_name.clone();let port=self.images.service_port.clone();if !port.is_empty() && !matches!(port.parse::<u16>(),Ok(1..=65535)){self.images.error=Some("Host port must be between 1 and 65535, or empty for an unpublished service.".into());return Task::none()}if !port.is_empty() && matches!(self.config.active_host().map(|host|&host.endpoint),Some(crate::config::DockerEndpoint::LocalSocket{..})) && !local_port_available(port.parse().unwrap_or(0),kind=="asterisk"){let suggestion=suggest_local_port(kind=="asterisk");if let Some(suggested)=suggestion{self.images.service_port=suggested.to_string();self.images.error=Some(format!("Port {port} is occupied. Suggested free port {suggested}; review it and try again."));}else{self.images.error=Some(format!("Port {port} appears occupied."));}return Task::none()}let env=self.images.service_env.clone();let volumes=self.images.service_volumes.clone();let command=self.images.service_command.clone();self.images.error=None;self.images.notice=Some(format!("Building {} service…",self.images.service_kind));Task::perform(async move{images::launch_service(&docker,&kind,&image,&name,&port,&env,&volumes,&command).await},Message::ImageActionFinished)}
            Message::ImagePullEvent(event) => {
                match event {
                    PullEvent::Progress { status, progress } => {
                        self.images.pull_status = if progress.is_empty() {
                            status
                        } else {
                            format!("{status} {progress}")
                        };
                    }
                    PullEvent::Done => {
                        self.images.pulling = false;
                        self.images.pull_target = None;
                        self.images.registry_password.clear();
                        self.images.pull_input.clear();
                        self.images.pull_status = String::new();
                        self.images.notice = Some("Image pulled successfully.".to_string());
                        return Task::batch([self.refresh_images(), self.refresh()]);
                    }
                    PullEvent::Error(err) => {
                        self.images.pulling = false;
                        self.images.pull_target = None;
                        self.images.registry_password.clear();
                        self.images.pull_status = String::new();
                        self.images.error = Some(err);
                    }
                }
                Task::none()
            }
            Message::PruneImages => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                Task::perform(async move { images::prune(&docker).await }, |result| {
                    Message::ImageActionFinished(result.map(|(count, bytes)| {
                        format!(
                            "Pruned {count} image(s), reclaimed {}.",
                            format_bytes(bytes.max(0) as u64)
                        )
                    }))
                })
            }
            Message::RunImage(reference) => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                self.images.notice = None;
                self.images.error = None;
                let name = reference.clone();
                Task::perform(async move { images::run(&docker, &name).await }, move |result| {
                    Message::ImageActionFinished(result.map(|id| {
                        format!(
                            "Started container {} from {reference}.",
                            &id[..id.len().min(12)]
                        )
                    }))
                })
            }
            Message::RemoveImage(reference) => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                self.images.notice = None;
                self.images.error = None;
                Task::perform(
                    async move { images::remove(&docker, &reference, false).await },
                    |result| {
                    Message::ImageActionFinished(
                        result.map(|_| "Image removed.".to_string()),
                    )
                })
            }
            Message::ImageActionFinished(result) => match result {
                Ok(notice) => {
                    self.images.notice = Some(notice);
                    self.images.error = None;
                    self.refresh_images()
                }
                Err(err) => {
                    self.images.error = Some(err);
                    self.images.notice = None;
                    Task::none()
                }
            },

            Message::RefreshVolumes => {
                self.volumes.loading = self.volumes.volumes.is_empty();
                self.refresh_volumes()
            }
            Message::VolumesLoaded(result) => {
                self.volumes.loading = false;
                match result {
                    Ok(volumes) => {
                        self.volumes.volumes = volumes;
                        self.volumes.error = None;
                    }
                    Err(err) => self.volumes.error = Some(err),
                }
                Task::none()
            }
            Message::VolumeNameChanged(value) => {
                self.volumes.new_name = value;
                Task::none()
            }
            Message::VolumeDriverChanged(value) => {
                self.volumes.new_driver = value;
                Task::none()
            }
            Message::CreateVolume => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                if self.volumes.busy {
                    return Task::none();
                }
                let name = self.volumes.new_name.trim().to_string();
                if name.is_empty() {
                    self.volumes.error = Some("Enter a volume name.".to_string());
                    return Task::none();
                }
                let driver = self.volumes.new_driver.trim().to_string();
                self.volumes.busy = true;
                self.volumes.error = None;
                self.volumes.notice = None;
                self.volumes.new_name.clear();
                Task::perform(
                    async move {
                        volumes::create(&docker, &name, &driver)
                            .await
                            .map(|_| format!("Volume '{name}' created."))
                    },
                    Message::VolumeActionFinished,
                )
            }
            Message::RemoveVolume(name) => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                self.volumes.error = None;
                self.volumes.notice = None;
                Task::perform(
                    async move {
                        volumes::remove(&docker, &name, false)
                            .await
                            .map(|_| format!("Volume '{name}' removed."))
                    },
                    Message::VolumeActionFinished,
                )
            }
            Message::BackupVolume(name) => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                self.volumes.error = None;
                self.volumes.notice = Some(format!("Archiving volume '{name}'…"));
                let destination = self.backup_directory();
                Task::perform(
                    async move {
                        volumes::backup(&docker, &name, &destination)
                            .await
                            .map(|path| format!("Volume archive saved to {}", path.display()))
                    },
                    Message::VolumeActionFinished,
                )
            }
            Message::PruneVolumes => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                self.volumes.error = None;
                Task::perform(async move { volumes::prune(&docker).await }, |result| {
                    Message::VolumeActionFinished(result.map(|(count, bytes)| {
                        format!(
                            "Pruned {count} volume(s), reclaimed {}.",
                            format_bytes(bytes.max(0) as u64)
                        )
                    }))
                })
            }
            Message::VolumeActionFinished(result) => {
                self.volumes.busy = false;
                match result {
                    Ok(notice) => {
                        self.volumes.notice = Some(notice);
                        self.volumes.error = None;
                        self.refresh_volumes()
                    }
                    Err(err) => {
                        self.volumes.error = Some(err);
                        Task::none()
                    }
                }
            }

            Message::RefreshNetworks => {
                self.networks.loading = self.networks.networks.is_empty();
                self.refresh_networks()
            }
            Message::NetworksLoaded(result) => {
                self.networks.loading = false;
                match result {
                    Ok(networks) => {
                        self.networks.networks = networks;
                        self.networks.error = None;
                    }
                    Err(err) => self.networks.error = Some(err),
                }
                Task::none()
            }
            Message::NetworkNameChanged(value) => {
                self.networks.name = value;
                Task::none()
            }
            Message::NetworkDriverChanged(value) => {
                self.networks.driver = value;
                Task::none()
            }
            Message::NetworkSubnetChanged(value) => {
                self.networks.subnet = value;
                Task::none()
            }
            Message::NetworkGatewayChanged(value) => {
                self.networks.gateway = value;
                Task::none()
            }
            Message::NetworkIpRangeChanged(value) => {
                self.networks.ip_range = value;
                Task::none()
            }
            Message::NetworkIpv6Toggled(value) => {
                self.networks.ipv6 = value;
                Task::none()
            }
            Message::NetworkInternalToggled(value) => {
                self.networks.internal = value;
                Task::none()
            }
            Message::NetworkAttachableToggled(value) => {
                self.networks.attachable = value;
                Task::none()
            }
            Message::CreateNetwork => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                if self.networks.busy {
                    return Task::none();
                }
                let spec = NetworkSpec {
                    name: self.networks.name.trim().to_string(),
                    driver: self.networks.driver_or_default().to_string(),
                    subnet: self.networks.subnet.trim().to_string(),
                    gateway: self.networks.gateway.trim().to_string(),
                    ip_range: self.networks.ip_range.trim().to_string(),
                    ipv6: self.networks.ipv6,
                    internal: self.networks.internal,
                    attachable: self.networks.attachable,
                };
                if spec.name.is_empty() {
                    self.networks.error = Some("Network name is required.".to_string());
                    return Task::none();
                }
                self.networks.busy = true;
                self.networks.error = None;
                self.networks.notice = None;
                Task::perform(
                    async move {
                        networks::create(&docker, &spec)
                            .await
                            .map(|id| format!("Network created ({}).", &id[..id.len().min(12)]))
                    },
                    Message::NetworkActionFinished,
                )
            }
            Message::RemoveNetwork(id) => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                self.networks.error = None;
                self.networks.notice = None;
                Task::perform(
                    async move {
                        networks::remove(&docker, &id)
                            .await
                            .map(|_| "Network removed.".to_string())
                    },
                    Message::NetworkActionFinished,
                )
            }
            Message::PruneNetworks => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                self.networks.error = None;
                Task::perform(async move { networks::prune(&docker).await }, |result| {
                    Message::NetworkActionFinished(
                        result.map(|count| format!("Pruned {count} network(s).")),
                    )
                })
            }
            Message::SelectNetwork(id) => {
                if self.networks.selected.as_deref() == Some(id.as_str()) {
                    self.networks.selected = None;
                } else {
                    self.networks.selected = Some(id);
                    self.networks.reset_connect_form();
                }
                Task::none()
            }
            Message::ConnectContainerChanged(value) => {
                self.networks.connect_container = value;
                Task::none()
            }
            Message::ConnectIpChanged(value) => {
                self.networks.connect_ip = value;
                Task::none()
            }
            Message::ConnectAliasChanged(value) => {
                self.networks.connect_alias = value;
                Task::none()
            }
            Message::ConnectToNetwork(network_id) => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                let spec = ConnectSpec {
                    network_id,
                    container: self.networks.connect_container.trim().to_string(),
                    ipv4: self.networks.connect_ip.trim().to_string(),
                    aliases: self.networks.connect_alias.trim().to_string(),
                };
                if spec.container.is_empty() {
                    self.networks.error =
                        Some("Enter a container name or ID to connect.".to_string());
                    return Task::none();
                }
                self.networks.error = None;
                self.networks.notice = None;
                Task::perform(
                    async move {
                        networks::connect(&docker, &spec)
                            .await
                            .map(|_| format!("Connected {}.", spec.container))
                    },
                    Message::NetworkActionFinished,
                )
            }
            Message::DisconnectFromNetwork {
                network_id,
                container,
            } => {
                let Some(docker) = self.docker() else {
                    return Task::none();
                };
                self.networks.error = None;
                self.networks.notice = None;
                let name = container.clone();
                Task::perform(
                    async move {
                        networks::disconnect(&docker, &network_id, &container, false)
                            .await
                            .map(|_| format!("Disconnected {name}."))
                    },
                    Message::NetworkActionFinished,
                )
            }
            Message::NetworkActionFinished(result) => {
                self.networks.busy = false;
                match result {
                    Ok(notice) => {
                        self.networks.notice = Some(notice);
                        self.networks.error = None;
                        self.networks.reset_connect_form();
                        self.refresh_networks()
                    }
                    Err(err) => {
                        self.networks.error = Some(err);
                        Task::none()
                    }
                }
            }

            Message::DetailTabChanged(tab) => {
                if let Some(state) = &mut self.detail {
                    state.tab = tab;
                }
                Task::none()
            }
            Message::ExecInputChanged(value) => {
                if let Some(state) = &mut self.detail {
                    state.exec.input = value;
                }
                Task::none()
            }
            Message::SubmitExec => {
                let Some(state) = &mut self.detail else {
                    return Task::none();
                };
                if state.exec.running {
                    return Task::none();
                }
                let command = state.exec.input.trim().to_string();
                if command.is_empty() {
                    return Task::none();
                }
                state.exec.input.clear();
                if state.exec.history.last() != Some(&command) {
                    state.exec.history.push(command.clone());
                }
                state.exec.history_pos = None;
                state.exec.exit_code = None;
                state.exec.error = None;
                state.exec.push_line(ExecLineKind::Command, format!("$ {command}"));
                state.exec.running = true;
                state.exec.active_command = Some(command);
                state.exec.epoch = state.exec.epoch.wrapping_add(1);
                self.scroll_terminal()
            }
            Message::ExecEvent(event) => {
                let Some(state) = &mut self.detail else {
                    return Task::none();
                };
                match event {
                    ExecEvent::Output(chunk) => {
                        if !chunk.is_empty() {
                            state.exec.push_line(ExecLineKind::Output, chunk);
                        }
                    }
                    ExecEvent::Finished { exit_code } => {
                        state.exec.finish(exit_code);
                    }
                    ExecEvent::Error(err) => {
                        state.exec.running = false;
                        state.exec.active_command = None;
                        state.exec.error = Some(err.clone());
                        state.exec.push_line(ExecLineKind::Error, err);
                    }
                }
                self.scroll_terminal()
            }
            Message::ExecHistoryPrev => {
                if let Some(state) = &mut self.detail {
                    let history = &state.exec.history;
                    if !history.is_empty() {
                        let pos = match state.exec.history_pos {
                            None => history.len() - 1,
                            Some(0) => 0,
                            Some(index) => index - 1,
                        };
                        state.exec.history_pos = Some(pos);
                        state.exec.input = history[pos].clone();
                    }
                }
                Task::none()
            }
            Message::ExecHistoryNext => {
                if let Some(state) = &mut self.detail {
                    let history_len = state.exec.history.len();
                    match state.exec.history_pos {
                        Some(index) if index + 1 < history_len => {
                            state.exec.history_pos = Some(index + 1);
                            state.exec.input = state.exec.history[index + 1].clone();
                        }
                        Some(_) => {
                            state.exec.history_pos = None;
                            state.exec.input.clear();
                        }
                        None => {}
                    }
                }
                Task::none()
            }

            Message::OpenConnectModal => {
                self.connect_modal = Some(ConnectModalState::default());
                Task::none()
            }
            Message::CloseConnectModal => {
                self.connect_modal = None;
                Task::none()
            }
            Message::ConnectKindChanged(kind) => {
                if let Some(m) = &mut self.connect_modal {
                    m.kind = kind;
                    m.error = None;
                }
                Task::none()
            }
            Message::ConnectNameChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.name = v;
                }
                Task::none()
            }
            Message::ConnectSocketChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.socket_path = v;
                }
                Task::none()
            }
            Message::ConnectTcpUrlChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.tcp_url = v;
                }
                Task::none()
            }
            Message::ConnectCaChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.ca_path = v;
                }
                Task::none()
            }
            Message::ConnectCertChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.cert_path = v;
                }
                Task::none()
            }
            Message::ConnectKeyChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.key_path = v;
                }
                Task::none()
            }
            Message::ConnectSshUserChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.ssh_user = v;
                }
                Task::none()
            }
            Message::ConnectSshHostChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.ssh_host = v;
                }
                Task::none()
            }
            Message::ConnectSshPortChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.ssh_port = v;
                }
                Task::none()
            }
            Message::ConnectSshKeyChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.ssh_key = v;
                }
                Task::none()
            }
            Message::ConnectSshRemoteSocketChanged(v) => {
                if let Some(m) = &mut self.connect_modal {
                    m.ssh_remote_socket = v;
                }
                Task::none()
            }
            Message::SubmitConnectModal => {
                let Some(modal) = &mut self.connect_modal else {
                    return Task::none();
                };
                match modal.build_profile() {
                    Ok(profile) => {
                        let id = profile.id.clone();
                        self.config.hosts.push(profile.clone());
                        self.config.active_host_id = id;
                        let _ = self.config.save();
                        self.connect_modal = None;
                        self.reset_engine_state();
                        self.conn_state = ConnectionState::Connecting;
                        connect_task(profile)
                    }
                    Err(e) => {
                        modal.error = Some(e);
                        Task::none()
                    }
                }
            }
            Message::OpenSourceEditor { id, name } => {
                let existing = self
                    .containers
                    .iter()
                    .find(|container| container.id == id)
                    .and_then(|container| projects::resolve_source(container, &self.config.source_bindings, &self.config.active_host_id));
                let default_image = projects::default_image(&name);
                self.projects.source_editor = Some(SourceEditorState {
                    container_id: id,
                    container_name: name,
                    path: existing.as_ref().map(|binding| binding.path.clone()).unwrap_or_default(),
                    dockerfile: existing.as_ref().map(|binding| binding.dockerfile.clone()).unwrap_or_else(|| "Dockerfile".into()),
                    image: existing
                        .as_ref()
                        .map(|binding| binding.image.clone())
                        .filter(|value| !value.trim().is_empty())
                        .unwrap_or(default_image),
                    build_args: existing.map(|binding| binding.build_args).unwrap_or_default(),
                });
                self.projects.error = None;
                self.active_section = NavSection::Projects;
                Task::none()
            }
            Message::CloseSourceEditor => { self.projects.source_editor = None; Task::none() }
            Message::SourcePathChanged(value) => {
                if let Some(editor) = &mut self.projects.source_editor { editor.path = value; }
                Task::none()
            }
            Message::SourceDockerfileChanged(value) => {
                if let Some(editor) = &mut self.projects.source_editor { editor.dockerfile = value; }
                Task::none()
            }
            Message::SourceImageChanged(value) => {
                if let Some(editor) = &mut self.projects.source_editor { editor.image = value; }
                Task::none()
            }
            Message::SourceBuildArgsChanged(value) => {
                if let Some(editor) = &mut self.projects.source_editor { editor.build_args = value; }
                Task::none()
            }
            Message::SaveSourceBinding => {
                let Some(editor) = self.projects.source_editor.clone() else { return Task::none(); };
                let path_text = editor.path.trim().to_string();
                if path_text.is_empty() {
                    self.projects.error = Some("Enter the project directory to link.".into());
                    return Task::none();
                }
                let path = expand_path(&path_text);
                if !path.is_dir() {
                    self.projects.error = Some(format!("Project directory not found: {}", path.display()));
                    return Task::none();
                }
                let (language, detected) = projects::detect_project(&path);
                let dockerfile = if editor.dockerfile.trim().is_empty() { detected } else { editor.dockerfile.trim().to_string() };
                if language == ProjectLanguage::Unknown && !path.join(&dockerfile).is_file() {
                    self.projects.error = Some("No Dockerfile found in the selected project directory.".into());
                    return Task::none();
                }
                if let Err(error) = projects::ensure_dockerfile(&path, &dockerfile, language) {
                    self.projects.error = Some(error);
                    return Task::none();
                }
                let image = if editor.image.trim().is_empty() {
                    projects::default_image(&editor.container_name)
                } else {
                    editor.image.trim().to_string()
                };
                let binding = crate::config::SourceBinding {
                    path: path_text,
                    dockerfile,
                    build_args: editor.build_args.trim().to_string(),
                    image: image.clone(),
                };
                let key = format!("{}:{}", self.config.active_host_id, editor.container_name);
                self.config.source_bindings.insert(key, binding.clone());
                let _ = self.config.save();
                if let Some(container) = self.containers.iter_mut().find(|container| container.id == editor.container_id) {
                    container.source_path = Some(binding.path);
                    container.source_dockerfile = Some(binding.dockerfile);
                    container.source_build_args = Some(binding.build_args);
                    container.source_image = Some(binding.image);
                }
                self.projects.error = None;
                self.projects.notice = Some(format!("Source linked to {}. Press Upgrade to rebuild and replace the container.", editor.container_name));
                self.projects.source_editor = None;
                Task::none()
            }
            Message::ClearSourceBinding => {
                let Some(editor) = self.projects.source_editor.clone() else { return Task::none(); };
                let key = format!("{}:{}", self.config.active_host_id, editor.container_name);
                self.config.source_bindings.remove(&key);
                let _ = self.config.save();
                self.projects.error = None;
                self.projects.notice = Some(format!("Source link removed from {}.", editor.container_name));
                self.projects.source_editor = None;
                self.refresh_containers()
            }
            Message::UpgradeContainer(id) => {
                if self.projects.building {
                    self.container_notice = Some("Another source build is already running. Wait for it to finish.".into());
                    return Task::none();
                }
                if self.pending_ops.contains_key(&id) {
                    self.container_notice = Some("Wait for the current container operation to finish before upgrading.".into());
                    return Task::none();
                }
                let Some(container) = self.containers.iter().find(|container| container.id == id).cloned() else {
                    self.container_notice = Some("The selected container no longer exists.".into());
                    return Task::none();
                };
                if self.docker().is_none() {
                    self.container_notice = Some("Connect to a Docker host before upgrading.".into());
                    return Task::none();
                }
                let Some(binding) = projects::resolve_source(&container, &self.config.source_bindings, &self.config.active_host_id) else {
                    let task = self.update(Message::OpenSourceEditor { id: container.id.clone(), name: container.name.clone() });
                    self.projects.error = Some(format!("Link a project source directory for {} before upgrading.", container.name));
                    return task;
                };
                let path = expand_path(&binding.path);
                if !path.is_dir() {
                    let task = self.update(Message::OpenSourceEditor { id: container.id.clone(), name: container.name.clone() });
                    self.projects.error = Some(format!("The linked project directory no longer exists: {}", path.display()));
                    return task;
                }
                let (language, detected) = projects::detect_project(&path);
                let dockerfile = if binding.dockerfile.trim().is_empty() { detected } else { binding.dockerfile.trim().to_string() };
                if language == ProjectLanguage::Unknown && !path.join(&dockerfile).is_file() {
                    let task = self.update(Message::OpenSourceEditor { id: container.id.clone(), name: container.name.clone() });
                    self.projects.error = Some("No Dockerfile found in the linked project directory.".into());
                    return task;
                }
                if let Err(error) = projects::ensure_dockerfile(&path, &dockerfile, language) {
                    self.projects.error = Some(error);
                    return Task::none();
                }
                let args_text = binding.build_args.trim().to_string();
                let args = projects::parse_lines(&args_text)
                    .into_iter()
                    .filter_map(|line| line.split_once('=').map(|(key, value)| (key.trim().to_string(), value.trim().to_string())))
                    .collect();
                let tag = if binding.image.trim().is_empty() {
                    projects::default_image(&container.name)
                } else {
                    binding.image.trim().to_string()
                };
                self.projects.language = Some(language);
                self.projects.building = true;
                self.projects.logs.clear();
                self.projects.error = None;
                self.projects.notice = None;
                self.projects.upgrading_id = Some(container.id.clone());
                self.projects.upgrading_name = Some(container.name.clone());
                self.container_notice = Some(format!("Upgrading {} from source…", container.name));
                self.project_build = Some(ProjectBuildRequest {
                    path: path.clone(),
                    dockerfile,
                    tag,
                    args,
                    args_text,
                    name: container.name,
                    replace_id: Some(container.id),
                });
                Task::none()
            }
            Message::ProjectPathChanged(v) => { self.projects.path=v; self.projects.error=None; Task::none() }
            Message::ProjectDockerfileChanged(v) => { self.projects.dockerfile=v; Task::none() }
            Message::ProjectNameChanged(v) => { self.projects.name=v; Task::none() }
            Message::ProjectImageChanged(v) => { self.projects.image=v; Task::none() }
            Message::ProjectBuildArgsChanged(v) => { self.projects.build_args=v; Task::none() }
            Message::ProjectPortsChanged(v) => { self.projects.ports=v; Task::none() }
            Message::ProjectVolumesChanged(v) => { self.projects.volumes=v; Task::none() }
            Message::ProjectEnvChanged(v) => { self.projects.env=v; Task::none() }
            Message::ProjectWatchToggled => { self.projects.watch=!self.projects.watch; Task::none() }
            Message::DetectProject => {
                let path=expand_path(&self.projects.path);
                if !path.is_dir() { self.projects.error=Some("Choose an existing project directory on the machine running DockForge.".into()); }
                else { let (language,dockerfile)=projects::detect_project(&path); self.projects.language=Some(language); self.projects.dockerfile=dockerfile; self.projects.error=if language==ProjectLanguage::Unknown { Some("Could not identify this project. Add a Dockerfile or select a supported project type.".into()) } else { None }; }
                Task::none()
            }
            Message::BuildProject => {
                let Some(docker)=self.docker() else { self.projects.error=Some("Connect to a Docker host before building.".into()); return Task::none(); };
                let path=expand_path(&self.projects.path);
                let name=self.projects.name.trim().to_string();
                let tag=self.projects.image.trim().to_string();
                if name.is_empty() || tag.is_empty() { self.projects.error=Some("Enter both a container name and an image tag.".into()); return Task::none(); }
                let (language, detected)=projects::detect_project(&path);
                let dockerfile=if self.projects.dockerfile.trim().is_empty() { detected } else { self.projects.dockerfile.trim().to_string() };
                if language==ProjectLanguage::Unknown && !path.join(&dockerfile).is_file() { self.projects.error=Some("No Dockerfile found. Add one to the project directory.".into()); return Task::none(); }
                if let Err(e)=projects::ensure_dockerfile(&path,&dockerfile,language) { self.projects.error=Some(e); return Task::none(); }
                let args=projects::parse_lines(&self.projects.build_args).into_iter().filter_map(|line| line.split_once('=').map(|(k,v)|(k.trim().to_string(),v.trim().to_string()))).collect();
                self.projects.language=Some(language); self.projects.building=true; self.projects.logs.clear(); self.projects.error=None; self.projects.notice=None;
                let replace_id=self.projects.rebuild_id.clone();
                let args_text=self.projects.build_args.clone();
                self.project_build=Some(ProjectBuildRequest { path:path.clone(), dockerfile, tag:tag.clone(), args, args_text, name, replace_id });
                let _=docker;
                Task::none()
            }
            Message::ProjectBuildEvent(event) => match event {
                BuildEvent::Log(line) => { self.projects.logs.push(line); if self.projects.logs.len()>500 { self.projects.logs.remove(0); } Task::none() }
                BuildEvent::Error(err) => {
                    self.project_build=None;
                    self.projects.building=false;
                    if let Some(name)=self.projects.upgrading_name.take() {
                        self.projects.upgrading_id=None;
                        self.container_notice=Some(format!("Upgrade of {name} failed: {err}"));
                    }
                    self.projects.error=Some(err);
                    Task::none()
                }
                BuildEvent::Done(image) => {
                    let Some(build)=self.project_build.take() else { self.projects.building=false; return Task::none(); };
                    let Some(docker)=self.docker() else {
                        self.projects.building=false;
                        self.projects.upgrading_id=None;
                        if let Some(name)=self.projects.upgrading_name.take() {
                            self.container_notice=Some(format!("Upgrade of {name} failed: Docker connection was lost."));
                        }
                        self.projects.error=Some("Docker connection was lost.".into());
                        return Task::none();
                    };
                    if let Some(old_id)=build.replace_id {
                        let path=build.path.display().to_string();
                        let dockerfile=build.dockerfile.clone();
                        let args=build.args_text.clone();
                        return Task::perform(async move { projects::recreate_program(&docker,&old_id,&image,&path,&dockerfile,&args).await },Message::ProjectRebuilt);
                    }
                    let ports=self.projects.ports.clone(); let volumes=self.projects.volumes.clone(); let env=self.projects.env.clone(); let args=build.args_text.clone(); let watch=self.projects.watch;
                    Task::perform(async move { projects::create_program(&docker,&image,&build.name,&build.path,&build.dockerfile,&args,watch,&ports,&volumes,&env).await },Message::ProjectCreated)
                }
            },
            Message::RebuildProgram(id) => { let Some(docker)=self.docker() else {return Task::none()}; Task::perform(async move { projects::program_spec(&docker,&id).await },Message::ProgramSpecLoaded) }
            Message::ProgramSpecLoaded(result) => match result {
                Ok(spec) => { self.projects.path=spec.path.clone(); self.projects.dockerfile=spec.dockerfile; self.projects.build_args=spec.args; self.projects.name=spec.name; self.projects.image=if spec.image.is_empty(){format!("dockforge/program-{}:latest",&spec.id[..spec.id.len().min(12)])}else{spec.image}; self.projects.rebuild_id=Some(spec.id.clone());self.projects.watch=spec.watch;self.watch_target=if spec.watch&&!spec.path.is_empty(){Some(WatchTarget{id:spec.id,path:expand_path(&spec.path)})}else{None};self.watch_fingerprint=None; self.projects.notice=Some("Project loaded. Review settings, then press Build & Run to rebuild and replace the PROGRAM container.".into()); self.active_section=NavSection::Projects; self.projects.language=Some(projects::detect_project(&expand_path(&self.projects.path)).0); Task::none() }
                Err(e) => { self.projects.error=Some(e); Task::none() }
            },
            Message::ProjectCreated(result) | Message::ProjectRebuilt(result) => {
                self.projects.building=false;
                let upgrading_id=self.projects.upgrading_id.take();
                let upgrading_name=self.projects.upgrading_name.take();
                match result {
                    Ok(id) => {
                        if upgrading_name.is_some() {
                            self.container_notice=Some(format!("{} upgraded from source and is running ({:.12}).",upgrading_name.as_deref().unwrap_or("Container"),id));
                            self.projects.notice=Some(format!("{} was rebuilt from source and replaced in place.",upgrading_name.as_deref().unwrap_or("The container")));
                            let watched_path=upgrading_id.as_deref().and_then(|old_id|self.watch_target.as_ref().filter(|target|target.id==old_id).map(|target|target.path.clone()));
                            if let Some(path)=watched_path { self.watch_target=Some(WatchTarget{id:id.clone(),path}); self.watch_fingerprint=None; }
                        } else {
                            self.projects.rebuild_id=None;
                            self.projects.notice=Some(format!("PROGRAM container is running ({:.12}).",id));
                            self.watch_target=if self.projects.watch{Some(WatchTarget{id:id.clone(),path:expand_path(&self.projects.path)})}else{None};
                            self.watch_fingerprint=None;
                        }
                        self.projects.error=None;
                        self.refresh()
                    }
                    Err(e) => {
                        if let Some(name)=upgrading_name { self.container_notice=Some(format!("Upgrade of {name} failed: {e}")); }
                        self.projects.error=Some(e);
                        Task::none()
                    }
                }
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let side = sidebar::view(
            &self.config.hosts,
            &self.config.active_host_id,
            &self.conn_state,
            self.active_section,
            self.summary.as_ref(),
        );
        let main_area: Element<'_, Message> = match self.active_section {
            NavSection::Dashboard => dashboard::view(
                self.config.active_host(),
                &self.conn_state,
                self.summary.as_ref(),
                &self.containers,
                self.host_metrics.as_ref(),
            ),
            NavSection::Containers => crate::ui::containers::view(
                &self.containers,
                &self.container_search,
                self.container_filter,
                self.container_view,
                self.container_sort,
                self.group_containers,
                &self.stats,
                &self.pending_ops,
                &self.selected_containers,
                &self.bulk_container_group,
                &self.container_import_path,
                self.container_import_open,
                self.container_notice.as_deref(),
                self.containers_loading,
                self.containers_error
                    .as_deref()
                    .or(self.op_error.as_deref()),
                self.projects.upgrading_id.as_deref(),
            ),
            NavSection::Images => crate::ui::images::view(&self.images),
            NavSection::Volumes => crate::ui::volumes::view(&self.volumes),
            NavSection::Networks => crate::ui::networks::view(&self.networks, &self.containers),
            NavSection::Projects => crate::ui::projects::view(
                &self.projects,
                &self.containers,
                &self.config.source_bindings,
                &self.config.active_host_id,
            ),
            NavSection::Audit => crate::ui::audit::view(&self.audit,&self.containers),
            NavSection::Developer => crate::ui::devtools::view(&self.devtools),
            NavSection::Settings => crate::ui::settings::view(
                &self.config,
                &self.settings_backup_dir,
                self.settings_notice.as_deref(),
            ),
        };

        let main_area=container(main_area).width(Length::Fill).height(Length::Fill);
        let mut element: Element<'_, Message> = if crate::locale::is_rtl(){row![main_area,side].width(Length::Fill).height(Length::Fill).into()}else{row![side,main_area].width(Length::Fill).height(Length::Fill).into()};

        if let Some(modal) = &self.connect_modal {
            element = stack![element, crate::ui::modals::connect::view(modal)].into();
        }

        if let Some(detail) = &self.detail {
            element = stack![element, crate::ui::modals::detail::view(detail)].into();
        }

        if let Some(logs) = &self.logs {
            element = stack![element, crate::ui::modals::logs::view(logs)].into();
        }

        if let Some(clone) = &self.clone_modal {
            element = stack![element, crate::ui::modals::clone::view(clone)].into();
        }

        if let Some(backup) = &self.backup_modal {
            element = stack![element, crate::ui::modals::backup::view(backup)].into();
        }

        if let Some(id) = &self.confirm_remove {
            let name = self
                .containers
                .iter()
                .find(|c| &c.id == id)
                .map(|c| c.name.as_str())
                .unwrap_or("this container");
            element = stack![element, crate::ui::modals::confirm::view(id, name)].into();
        }

        element
    }

    /// Resolves the configured backup/export directory, falling back to the
    /// platform default when unset.
    fn backup_directory(&self) -> PathBuf {
        self.config
            .backup_dir
            .as_ref()
            .filter(|value| !value.trim().is_empty())
            .map(|value| expand_path(value))
            .unwrap_or_else(backup::default_backup_dir)
    }

    fn docker(&self) -> Option<Docker> {
        self.connection.as_ref().map(|c| c.docker.clone())
    }

    fn container_name(&self, id: &str) -> String {
        self.containers
            .iter()
            .find(|container| container.id == id)
            .map(|container| container.name.clone())
            .unwrap_or_else(|| id[..id.len().min(12)].to_string())
    }

    fn open_detail(&mut self, id: String, name: String) -> Task<Message> {
        let Some(docker) = self.docker() else {
            return Task::none();
        };

        self.detail = Some(DetailState::new(id.clone(), name));
        let message_id = id.clone();
        Task::perform(
            async move { containers::inspect(&docker, &id).await },
            move |result| Message::DetailLoaded {
                id: message_id.clone(),
                result,
            },
        )
    }

    fn reload_detail(&self, id: String) -> Task<Message> {
        let Some(docker) = self.docker() else {
            return Task::none();
        };

        let message_id = id.clone();
        Task::perform(
            async move { containers::inspect(&docker, &id).await },
            move |result| Message::DetailLoaded {
                id: message_id.clone(),
                result,
            },
        )
    }

    fn open_clone(&mut self, id: String, name: String) -> Task<Message> {
        let Some(docker) = self.docker() else {
            return Task::none();
        };

        self.clone_modal = Some(CloneState::new(id.clone(), name));
        let message_id = id.clone();
        Task::perform(
            async move { clone::preview(&docker, &id).await },
            move |result| Message::ClonePreviewLoaded {
                id: message_id.clone(),
                result,
            },
        )
    }

    fn scroll_logs(&self) -> Task<Message> {
        match &self.logs {
            Some(state) if !state.paused => scrollable::scroll_to(
                scrollable::Id::new(SCROLL_ID),
                AbsoluteOffset { x: 0.0, y: f32::MAX },
            ),
            _ => Task::none(),
        }
    }

    fn active_container_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .containers
            .iter()
            .filter(|c| c.state.is_active())
            .map(|c| c.id.clone())
            .collect();
        ids.sort();
        ids
    }

    fn reset_engine_state(&mut self) {
        self.connection = None;
        self.summary = None;
        self.containers.clear();
        self.containers_loading = false;
        self.containers_error = None;
        self.stats.clear();
        self.pending_ops.clear();
        self.op_error = None;
        self.confirm_remove = None;
        self.detail = None;
        self.logs = None;
        self.clone_modal = None;
        self.backup_modal = None;
        self.images = ImagesState::default();
        self.volumes = VolumesState::default();
        self.networks = NetworksState::default();
        self.audit=AuditState::default();
        self.audit_snapshots.clear();
        self.host_metrics = None;
        self.host_cpu_previous = None;
        self.stats_epoch = 0;
    }

    fn load_audit(&mut self) -> Task<Message> {
        self.audit.loading=true; self.audit.error=None;
        let host=self.config.active_host_id.clone();
        Task::perform(async move{audit::load(&host)},Message::AuditLoaded)
    }

    fn record_audit(&mut self,id:&str,name:&str,category:&str,summary:&str) {
        if id.is_empty(){return;}
        let entry=audit::make_entry(&self.config.active_host_id,id,name,category,summary);
        if let Err(error)=audit::append(&entry){self.audit.error=Some(error);}
        self.audit.entries.push(entry);
        if self.audit.entries.len()>5000 {self.audit.entries.remove(0);}
    }

    fn refresh_images(&self) -> Task<Message> {
        match self.docker() {
            Some(docker) => Task::perform(async move { images::list(&docker).await }, Message::ImagesLoaded),
            None => Task::none(),
        }
    }

    fn refresh_volumes(&self) -> Task<Message> {
        match self.docker() {
            Some(docker) => Task::perform(async move { volumes::list(&docker).await }, Message::VolumesLoaded),
            None => Task::none(),
        }
    }

    fn refresh_networks(&self) -> Task<Message> {
        match self.docker() {
            Some(docker) => Task::perform(async move { networks::list(&docker).await }, Message::NetworksLoaded),
            None => Task::none(),
        }
    }

    fn scroll_terminal(&self) -> Task<Message> {
        scrollable::scroll_to(
            scrollable::Id::new(TERMINAL_SCROLL_ID),
            AbsoluteOffset { x: 0.0, y: f32::MAX },
        )
    }

    fn refresh_containers(&self) -> Task<Message> {
        match self.docker() {
            Some(docker) => containers_task(docker),
            None => Task::none(),
        }
    }

    fn refresh(&self) -> Task<Message> {
        match self.docker() {
            Some(docker) => {
                Task::batch([containers_task(docker.clone()), summary_task(docker)])
            }
            None => Task::none(),
        }
    }
}

fn connect_task(host: HostProfile) -> Task<Message> {
    Task::perform(
        async move {
            let conn = DockerConnection::connect(&host).await?;
            let summary = conn.fetch_summary().await?;
            Ok((conn, summary))
        },
        Message::HostConnected,
    )
}

fn containers_task(docker: Docker) -> Task<Message> {
    Task::perform(
        async move { containers::list(&docker).await },
        Message::ContainersLoaded,
    )
}

fn summary_task(docker: Docker) -> Task<Message> {
    Task::perform(
        async move { summary_of(docker).await },
        Message::SummaryLoaded,
    )
}

async fn summary_of(docker: Docker) -> Result<EngineSummary, String> {
    DockerConnection::summary(&docker).await
}

fn local_port_available(port:u16,udp:bool)->bool { if udp {std::net::UdpSocket::bind(("127.0.0.1",port)).is_ok()} else {std::net::TcpListener::bind(("127.0.0.1",port)).is_ok()} }
fn suggest_local_port(udp:bool)->Option<u16>{if udp{std::net::UdpSocket::bind(("127.0.0.1",0)).ok()?.local_addr().ok().map(|a|a.port())}else{std::net::TcpListener::bind(("127.0.0.1",0)).ok()?.local_addr().ok().map(|a|a.port())}}

fn expand_path(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if let Some(rest) = trimmed.strip_prefix("~/")
        && let Some(dirs) = directories::UserDirs::new()
    {
        return dirs.home_dir().join(rest);
    }
    PathBuf::from(trimmed)
}

async fn open_url_in_browser(url: String) -> Result<String, String> {
    let mut command = {
        #[cfg(target_os = "windows")]
        {
            let mut cmd = tokio::process::Command::new("cmd");
            cmd.args(["/C", "start", "", &url]);
            cmd
        }
        #[cfg(target_os = "macos")]
        {
            let mut cmd = tokio::process::Command::new("open");
            cmd.arg(&url);
            cmd
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let mut cmd = tokio::process::Command::new("xdg-open");
            cmd.arg(&url);
            cmd
        }
    };
    command
        .spawn()
        .map_err(|e| format!("Could not open browser: {e}"))?;
    Ok(format!("Opened {url}"))
}

async fn write_log_file(name: String, content: String, directory: PathBuf) -> Result<String, String> {
    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(|e| format!("Failed to create log directory: {e}"))?;

    let file_name = format!(
        "{}-{}.log",
        clone::sanitize_repo(&name),
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    );
    let path = directory.join(file_name);
    tokio::fs::write(&path, content)
        .await
        .map_err(|e| format!("Failed to write log file: {e}"))?;

    Ok(path.display().to_string())
}
