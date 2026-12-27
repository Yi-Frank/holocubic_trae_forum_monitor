mod activities;
mod api;
mod auth;
mod config;
mod deploy;
mod normalize;
mod scheduler;
mod sources;
mod state;
mod store;

use crate::auth::SessionCheck;
use crate::config::{CONFIG_FILE_NAME, Config};
use crate::normalize::{ActivityStats, Alert, CommunityStats, SourceStatus};
use crate::state::{Collector, RequestMetricsView};
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, WindowEvent};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

struct LogGuard(#[allow(dead_code)] Mutex<Option<tracing_appender::non_blocking::WorkerGuard>>);

#[derive(Default)]
struct AppControl {
    quitting: AtomicBool,
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "tray-show", "显示主窗口", true, None::<&str>)?;
    let login_item = MenuItem::with_id(app, "tray-login", "打开社区登录", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "tray-quit", "退出", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show_item, &login_item, &separator, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("TRAE社区监控 · 后台运行中")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray-show" => show_main_window(app),
            "tray-login" => {
                if let Err(error) = auth::ensure_login_window(app, true) {
                    tracing::warn!("从托盘打开登录窗口失败: {error}");
                }
            }
            "tray-quit" => {
                tracing::info!("收到托盘退出请求");
                if let Some(control) = app.try_state::<AppControl>() {
                    control.quitting.store(true, Ordering::SeqCst);
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    tracing::info!("系统托盘已创建");
    Ok(())
}

fn init_logging(data_dir: &Path) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let logs_dir = data_dir.join("logs");
    if let Err(error) = std::fs::create_dir_all(&logs_dir) {
        eprintln!("创建日志目录失败: {error}");
        return None;
    }
    let file_appender = tracing_appender::rolling::daily(&logs_dir, "collector.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("collector_lib=info,warn"));
    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false);
    let stdout_layer = if cfg!(debug_assertions) {
        Some(tracing_subscriber::fmt::layer().with_writer(std::io::stdout))
    } else {
        None
    };
    if let Err(error) = tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(stdout_layer)
        .try_init()
    {
        eprintln!("初始化日志失败: {error}");
    }
    Some(guard)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DashboardHealth {
    status: String,
    last_success_at: Option<String>,
    stale: bool,
    forum_public: String,
    forum_private: String,
    errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DashboardPersonal {
    status: String,
    username: Option<String>,
    trust_level: Option<u64>,
    unread_notifications: Option<u64>,
    unread_private_messages: Option<u64>,
    points: Option<u64>,
    today_points: Option<u64>,
    likes_received: Option<u64>,
    likes_given: Option<u64>,
    post_count: Option<u64>,
    topic_count: Option<u64>,
    days_visited: Option<u64>,
    checked_at: Option<String>,
    alerts: Vec<Alert>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DashboardStatus {
    version: String,
    config_path: String,
    data_dir: String,
    bind: String,
    port: u16,
    lan_enabled: bool,
    token_configured: bool,
    config_error: Option<String>,
    api_error: Option<String>,
    snapshot_ready: bool,
    generated_at: Option<String>,
    community: CommunityStats,
    activities: ActivityStats,
    personal: DashboardPersonal,
    health: DashboardHealth,
    requests: RequestMetricsView,
    device_last_pull_at: Option<String>,
    device_pull_count: u64,
    autostart: bool,
}

fn build_dashboard(collector: &Collector) -> DashboardStatus {
    let api_error = collector.api_error();
    let state = collector.read_state();
    let public_status = state.trackers.aggregate_public();
    let private_status = state.trackers.forum_private.status;
    let health_ok = state.has_public && public_status == SourceStatus::Ok && api_error.is_none();
    let personal = &state.personal;
    DashboardStatus {
        version: env!("CARGO_PKG_VERSION").to_string(),
        config_path: collector
            .data_dir
            .join(CONFIG_FILE_NAME)
            .display()
            .to_string(),
        data_dir: collector.data_dir.display().to_string(),
        bind: collector.config.listen_bind(),
        port: collector.config.port,
        lan_enabled: collector.config.lan_enabled,
        token_configured: collector.config.token_enabled(),
        config_error: collector.config_error.clone(),
        api_error,
        snapshot_ready: state.has_public,
        generated_at: state.generated_at.clone(),
        community: state.stats.clone(),
        activities: state.activities.stats.clone(),
        personal: DashboardPersonal {
            status: personal.status.as_str().to_string(),
            username: personal.username.clone(),
            trust_level: personal.trust_level,
            unread_notifications: personal.unread_notifications,
            unread_private_messages: personal.unread_private_messages,
            points: personal.points,
            today_points: personal.today_points,
            likes_received: personal.likes_received,
            likes_given: personal.likes_given,
            post_count: personal.post_count,
            topic_count: personal.topic_count,
            days_visited: personal.days_visited,
            checked_at: personal.checked_at.clone(),
            alerts: personal.alerts.clone(),
        },
        health: DashboardHealth {
            status: if health_ok { "ok" } else { "degraded" }.to_string(),
            last_success_at: state.generated_at.clone(),
            stale: !state.has_public || public_status != SourceStatus::Ok,
            forum_public: public_status.as_str().to_string(),
            forum_private: private_status.as_str().to_string(),
            errors: state.trackers.errors(true),
        },
        requests: collector.metrics.snapshot(),
        device_last_pull_at: state.device_last_pull_at.clone(),
        device_pull_count: state.device_pull_count,
        autostart: deploy::autostart_enabled(),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DeployStatus {
    app_version: String,
    lan_enabled: bool,
    token_configured: bool,
    port: u16,
    host: String,
    local_ip: Option<String>,
    scroll_sec: u32,
    tips_sec: u32,
    max_items: u32,
    device_last_pull_at: Option<String>,
    device_pull_count: u64,
    autostart: bool,
    app_files: Vec<deploy::PlanFile>,
    app_total_bytes: usize,
}

fn build_deploy_status(collector: &Collector) -> DeployStatus {
    let prefs = deploy::GuidePrefs::load(&collector.data_dir);
    let local_ip = deploy::normalize_host(&prefs.device_host)
        .ok()
        .and_then(|base_url| deploy::local_ip_towards(&base_url));
    let state = collector.read_state();
    DeployStatus {
        app_version: deploy::embedded_app_version(),
        lan_enabled: collector.config.lan_enabled,
        token_configured: collector.config.token_enabled(),
        port: collector.config.port,
        host: prefs.device_host,
        local_ip,
        scroll_sec: prefs.scroll_sec,
        tips_sec: prefs.tips_sec,
        max_items: prefs.max_items,
        device_last_pull_at: state.device_last_pull_at.clone(),
        device_pull_count: state.device_pull_count,
        autostart: deploy::autostart_enabled(),
        app_files: deploy::app_plan_files(),
        app_total_bytes: deploy::app_total_bytes(),
    }
}

#[tauri::command]
async fn open_login_window(app: AppHandle) -> Result<(), String> {
    auth::ensure_login_window_async(&app, true).await?;
    Ok(())
}

#[tauri::command]
async fn check_session(
    app: AppHandle,
    collector: State<'_, Arc<Collector>>,
) -> Result<SessionCheck, String> {
    let outcome = auth::refresh_private_once(&app, collector.inner()).await;
    Ok(outcome.session_check)
}

#[tauri::command]
async fn get_dashboard(collector: State<'_, Arc<Collector>>) -> Result<DashboardStatus, String> {
    Ok(build_dashboard(collector.inner()))
}

#[tauri::command]
async fn get_deploy_status(collector: State<'_, Arc<Collector>>) -> Result<DeployStatus, String> {
    Ok(build_deploy_status(collector.inner()))
}

#[tauri::command]
async fn detect_device(
    collector: State<'_, Arc<Collector>>,
    host: String,
) -> Result<deploy::DeviceProbe, String> {
    let probe = deploy::probe_device(&collector.client, &host).await;
    if probe.reachable {
        let mut prefs = deploy::GuidePrefs::load(&collector.data_dir);
        prefs.device_host = probe.host.clone();
        deploy::save_prefs(&collector.data_dir, &prefs);
    }
    Ok(probe)
}

#[tauri::command]
async fn prepare_push(
    collector: State<'_, Arc<Collector>>,
    host: String,
    scroll_sec: u32,
    tips_sec: u32,
    max_items: u32,
) -> Result<deploy::PushPlan, String> {
    let prefs = deploy::GuidePrefs {
        device_host: host.clone(),
        scroll_sec,
        tips_sec,
        max_items,
    };
    let plan = deploy::plan_push(&collector.client, &collector.config, &host, &prefs).await?;
    let mut stored = deploy::GuidePrefs::load(&collector.data_dir);
    stored.device_host = plan.host.clone();
    stored.scroll_sec = plan.scroll_sec;
    stored.tips_sec = plan.tips_sec;
    stored.max_items = plan.max_items;
    deploy::save_prefs(&collector.data_dir, &stored);
    Ok(plan)
}

#[tauri::command]
async fn push_device_app(
    collector: State<'_, Arc<Collector>>,
    host: String,
    overwrite_config: bool,
    scroll_sec: u32,
    tips_sec: u32,
    max_items: u32,
) -> Result<deploy::PushReport, String> {
    let prefs = deploy::GuidePrefs {
        device_host: host.clone(),
        scroll_sec,
        tips_sec,
        max_items,
    };
    let report = deploy::push_app(
        &collector.client,
        &collector.config,
        &host,
        overwrite_config,
        &prefs,
    )
    .await?;
    let normalized = prefs.normalized();
    let mut stored = deploy::GuidePrefs::load(&collector.data_dir);
    stored.device_host = report.host.clone();
    stored.scroll_sec = normalized.scroll_sec;
    stored.tips_sec = normalized.tips_sec;
    stored.max_items = normalized.max_items;
    deploy::save_prefs(&collector.data_dir, &stored);
    Ok(report)
}

#[tauri::command]
async fn enable_lan_mode(
    collector: State<'_, Arc<Collector>>,
) -> Result<deploy::LanEnableResult, String> {
    deploy::enable_lan_mode(&collector.data_dir)
}

#[tauri::command]
async fn restart_collector(app: AppHandle) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| format!("获取程序路径失败: {error}"))?;
    deploy::spawn_relaunch(&exe)?;
    let app_for_exit = app.clone();
    tauri::async_runtime::spawn(async move {
        // 留出时间让前端收到命令返回值，再退出旧实例。
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        if let Some(control) = app_for_exit.try_state::<AppControl>() {
            control.quitting.store(true, Ordering::SeqCst);
        }
        app_for_exit.exit(0);
    });
    Ok(())
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    deploy::set_autostart(enabled)?;
    Ok(deploy::autostart_enabled())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let log_guard = init_logging(&data_dir);
            app.manage(LogGuard(Mutex::new(log_guard)));
            app.manage(AppControl::default());

            if let Some(window) = app.get_webview_window("main") {
                let app_for_close = app.handle().clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        let quitting = app_for_close
                            .try_state::<AppControl>()
                            .map(|control| control.quitting.load(Ordering::SeqCst))
                            .unwrap_or(false);
                        if !quitting {
                            api.prevent_close();
                            if let Some(window) = app_for_close.get_webview_window("main") {
                                let _ = window.hide();
                            }
                        }
                    }
                });
            }

            if let Err(error) = setup_tray(app) {
                tracing::error!("创建系统托盘失败: {error}");
            }

            let (config, config_error) = match Config::load_or_create(&data_dir) {
                Ok(config) => (config, None),
                Err(error) => {
                    let message = error.to_string();
                    tracing::error!("加载配置失败，使用默认仅本机配置: {message}");
                    (Config::default(), Some(message))
                }
            };

            tracing::info!(
                data_dir = %data_dir.display(),
                bind = %config.listen_bind(),
                port = config.port,
                lan_enabled = config.lan_enabled,
                token_configured = config.token_enabled(),
                "采集器启动"
            );

            let collector = Collector::new(config.clone(), data_dir.clone(), config_error)
                .map_err(std::io::Error::other)?;

            let bind = config.listen_bind();
            let addr = format!("{bind}:{}", config.port);
            match std::net::TcpListener::bind(&addr) {
                Ok(listener) => {
                    if let Err(error) = listener.set_nonblocking(true) {
                        let message = format!("设置 HTTP 监听非阻塞失败: {error}");
                        tracing::error!("{message}");
                        collector.set_api_error(Some(message));
                    } else {
                        let collector_api = collector.clone();
                        let listen_addr = addr.clone();
                        tauri::async_runtime::spawn(async move {
                            match tokio::net::TcpListener::from_std(listener) {
                                Ok(listener) => {
                                    tracing::info!(addr = %listen_addr, "本地 HTTP API 已监听");
                                    api::serve(listener, collector_api).await;
                                }
                                Err(error) => {
                                    let message = format!("初始化本地 HTTP 监听失败: {error}");
                                    tracing::error!("{message}");
                                    collector_api.set_api_error(Some(message));
                                }
                            }
                        });
                    }
                }
                Err(error) => {
                    let message = format!("监听 {addr} 失败: {error}");
                    tracing::error!("{message}");
                    collector.set_api_error(Some(message));
                }
            }

            app.manage(collector.clone());
            tauri::async_runtime::spawn(scheduler::run_public_loop(collector.clone()));
            tauri::async_runtime::spawn(scheduler::run_activity_loop(collector.clone()));
            tauri::async_runtime::spawn(scheduler::run_cleanup_loop(collector.clone()));
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(scheduler::run_private_loop(handle, collector.clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_login_window,
            check_session,
            get_dashboard,
            get_deploy_status,
            detect_device,
            prepare_push,
            push_device_app,
            enable_lan_mode,
            restart_collector,
            set_autostart
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
