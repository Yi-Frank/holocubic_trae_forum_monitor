use crate::config::{CONFIG_FILE_NAME, Config};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

pub const DEVICE_APP_DIR: &str = "/sd/apps/trae_monitor";
pub const GUIDE_FILE_NAME: &str = "guide.json";
pub const DEVICE_REFRESH_SEC: u64 = 60;
pub const DEVICE_STALE_AFTER_SEC: u64 = 180;
pub const DEFAULT_SCROLL_SEC: u32 = 3;
pub const DEFAULT_TIPS_SEC: u32 = 10;
pub const DEFAULT_MAX_ITEMS: u32 = 0;
pub const SCROLL_SEC_RANGE: (u32, u32) = (1, 60);
pub const TIPS_SEC_RANGE: (u32, u32) = (1, 120);
pub const MAX_ITEMS_RANGE: (u32, u32) = (0, 50);
const DEVICE_TIMEOUT: Duration = Duration::from_secs(6);
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(20);
const AUTOSTART_VALUE_NAME: &str = "TRAE社区监控";

pub struct EmbeddedFile {
    pub relative: &'static str,
    pub bytes: &'static [u8],
}

/// 设备应用包在编译期嵌入 exe，避免安装后依赖源码目录。
pub const APP_FILES: &[EmbeddedFile] = &[
    EmbeddedFile {
        relative: "main.lua",
        bytes: include_bytes!("../../../holocubic-app/package/main.lua"),
    },
    EmbeddedFile {
        relative: "app.info",
        bytes: include_bytes!("../../../holocubic-app/package/app.info"),
    },
    EmbeddedFile {
        relative: "info.html",
        bytes: include_bytes!("../../../holocubic-app/package/info.html"),
    },
    EmbeddedFile {
        relative: "main.png",
        bytes: include_bytes!("../../../holocubic-app/package/main.png"),
    },
    EmbeddedFile {
        relative: "config.example.json",
        bytes: include_bytes!("../../../holocubic-app/package/config.example.json"),
    },
    EmbeddedFile {
        relative: "font/zh_cn_12.bin",
        bytes: include_bytes!("../../../holocubic-app/package/font/zh_cn_12.bin"),
    },
    EmbeddedFile {
        relative: "font/zh_cn_16.bin",
        bytes: include_bytes!("../../../holocubic-app/package/font/zh_cn_16.bin"),
    },
    EmbeddedFile {
        relative: "font/OFL-NotoSansCJK.txt",
        bytes: include_bytes!("../../../holocubic-app/package/font/OFL-NotoSansCJK.txt"),
    },
];

pub fn embedded_file(relative: &str) -> Option<&'static EmbeddedFile> {
    APP_FILES.iter().find(|file| file.relative == relative)
}

pub fn app_total_bytes() -> usize {
    APP_FILES.iter().map(|file| file.bytes.len()).sum()
}

pub fn app_plan_files() -> Vec<PlanFile> {
    APP_FILES
        .iter()
        .map(|file| PlanFile {
            name: file.relative.to_string(),
            size: file.bytes.len(),
        })
        .collect()
}

/// 从嵌入的 app.info 读取设备应用版本。
pub fn embedded_app_version() -> String {
    let text = embedded_file("app.info")
        .and_then(|file| std::str::from_utf8(file.bytes).ok())
        .unwrap_or_default();
    text.lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "version").then(|| value.trim().to_string())
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanFile {
    pub name: String,
    pub size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GuidePrefs {
    pub device_host: String,
    pub scroll_sec: u32,
    pub tips_sec: u32,
    pub max_items: u32,
}

impl Default for GuidePrefs {
    fn default() -> Self {
        Self {
            device_host: String::new(),
            scroll_sec: DEFAULT_SCROLL_SEC,
            tips_sec: DEFAULT_TIPS_SEC,
            max_items: DEFAULT_MAX_ITEMS,
        }
    }
}

impl GuidePrefs {
    pub fn normalized(&self) -> Self {
        Self {
            device_host: self.device_host.trim().to_string(),
            scroll_sec: self
                .scroll_sec
                .clamp(SCROLL_SEC_RANGE.0, SCROLL_SEC_RANGE.1),
            tips_sec: self.tips_sec.clamp(TIPS_SEC_RANGE.0, TIPS_SEC_RANGE.1),
            max_items: self.max_items.clamp(MAX_ITEMS_RANGE.0, MAX_ITEMS_RANGE.1),
        }
    }

    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join(GUIDE_FILE_NAME);
        let Ok(content) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&content)
            .map(|prefs| prefs.normalized())
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        let path = data_dir.join(GUIDE_FILE_NAME);
        let content = serde_json::to_string_pretty(&self.normalized())
            .map_err(|error| format!("序列化引导配置失败: {error}"))?;
        std::fs::write(&path, content).map_err(|error| format!("保存引导配置失败: {error}"))
    }
}

/// 规范化设备地址为 `http://host[:port]`；只允许 IP/主机名与端口，避免任意 URL 注入。
pub fn normalize_host(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("请填写 HoloCubic 设备地址".to_string());
    }
    let candidate = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    };
    let Some(rest) = candidate.strip_prefix("http://") else {
        return Err("设备地址仅支持 http://".to_string());
    };
    let rest = rest.trim_end_matches('/');
    if rest.is_empty()
        || rest.contains('/')
        || rest.contains('@')
        || rest.contains('?')
        || rest.contains('#')
    {
        return Err("设备地址格式应为 IP 或 IP:端口，例如 192.168.1.20".to_string());
    }
    if !rest
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | ':' | '[' | ']'))
    {
        return Err("设备地址包含非法字符".to_string());
    }
    Ok(format!("http://{rest}"))
}

/// 通过 UDP connect 选择到达设备网卡的本机地址（不发送数据包）。
pub fn local_ip_towards(base_url: &str) -> Option<String> {
    let rest = base_url.strip_prefix("http://")?;
    let host = rest.split('/').next()?;
    let hostname = if host.starts_with('[') {
        host.split(']').next()?.trim_start_matches('[').to_string()
    } else {
        host.split(':').next()?.to_string()
    };
    if hostname.is_empty() {
        return None;
    }
    let target = if hostname.contains(':') {
        format!("[{hostname}]:9")
    } else {
        format!("{hostname}:9")
    };
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect(target).ok()?;
    match socket.local_addr().ok()? {
        std::net::SocketAddr::V4(addr) if !addr.ip().is_loopback() => Some(addr.ip().to_string()),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProbe {
    pub host: String,
    pub base_url: String,
    pub reachable: bool,
    pub app_installed: bool,
    pub app_outdated: bool,
    pub app_size: Option<u64>,
    pub config_exists: bool,
    pub config_size: Option<u64>,
    pub message: String,
}

fn device_net_error(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "连接设备超时".to_string()
    } else if error.is_connect() {
        "无法连接设备，请检查地址与网络".to_string()
    } else {
        format!("设备请求失败: {error}")
    }
}

async fn stat_path(
    client: &reqwest::Client,
    base_url: &str,
    path: &str,
) -> Result<Option<u64>, String> {
    let url = format!("{base_url}/api/system/fs/stat?path={path}");
    let response = client
        .get(&url)
        .timeout(DEVICE_TIMEOUT)
        .send()
        .await
        .map_err(|error| device_net_error(&error))?;
    let status = response.status();
    let body = response
        .bytes()
        .await
        .map_err(|error| device_net_error(&error))?;
    if status.as_u16() == 404 {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(format!("设备返回 HTTP {}", status.as_u16()));
    }
    let value: Value =
        serde_json::from_slice(&body).map_err(|_| "设备响应不是合法 JSON".to_string())?;
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Ok(None);
    }
    Ok(value.pointer("/entry/size").and_then(Value::as_u64))
}

async fn ensure_dir(client: &reqwest::Client, base_url: &str, path: &str) -> Result<(), String> {
    let url = format!("{base_url}/api/system/fs/mkdir?path={path}");
    let response = client
        .post(&url)
        .timeout(DEVICE_TIMEOUT)
        .send()
        .await
        .map_err(|error| device_net_error(&error))?;
    let status = response.status();
    let body = response
        .bytes()
        .await
        .map_err(|error| device_net_error(&error))?;
    if !status.is_success() {
        return Err(format!("创建设备目录失败：HTTP {}", status.as_u16()));
    }
    let value: Value =
        serde_json::from_slice(&body).map_err(|_| "设备响应不是合法 JSON".to_string())?;
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        let message = value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Err(format!("创建设备目录失败：{message}"));
    }
    Ok(())
}

async fn upload_file(
    client: &reqwest::Client,
    base_url: &str,
    path: &str,
    bytes: &[u8],
) -> Result<(), String> {
    let url = format!("{base_url}/api/system/fs/upload?path={path}");
    let response = client
        .put(&url)
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .timeout(UPLOAD_TIMEOUT)
        .body(bytes.to_vec())
        .send()
        .await
        .map_err(|error| device_net_error(&error))?;
    let status = response.status();
    let body = response
        .bytes()
        .await
        .map_err(|error| device_net_error(&error))?;
    if !status.is_success() {
        return Err(format!("设备返回 HTTP {}", status.as_u16()));
    }
    let value: Value =
        serde_json::from_slice(&body).map_err(|_| "设备响应不是合法 JSON".to_string())?;
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        let message = value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Err(format!("设备拒绝写入：{message}"));
    }
    Ok(())
}

pub async fn probe_device(client: &reqwest::Client, host_input: &str) -> DeviceProbe {
    let normalized = match normalize_host(host_input) {
        Ok(base_url) => base_url,
        Err(message) => {
            return DeviceProbe {
                host: host_input.trim().to_string(),
                base_url: String::new(),
                reachable: false,
                app_installed: false,
                app_outdated: false,
                app_size: None,
                config_exists: false,
                config_size: None,
                message,
            };
        }
    };

    let app_info = match stat_path(client, &normalized, &format!("{DEVICE_APP_DIR}/app.info")).await
    {
        Ok(size) => size,
        Err(message) => {
            return DeviceProbe {
                host: normalized.clone(),
                base_url: normalized,
                reachable: false,
                app_installed: false,
                app_outdated: false,
                app_size: None,
                config_exists: false,
                config_size: None,
                message,
            };
        }
    };
    let config_size = stat_path(
        client,
        &normalized,
        &format!("{DEVICE_APP_DIR}/config.json"),
    )
    .await
    .unwrap_or(None);
    let main_size = stat_path(client, &normalized, &format!("{DEVICE_APP_DIR}/main.lua"))
        .await
        .unwrap_or(None);
    let app_installed = app_info.is_some();
    let expected_main = embedded_file("main.lua")
        .map(|file| file.bytes.len())
        .unwrap_or(0);
    let app_outdated = match main_size {
        Some(size) => size as usize != expected_main,
        None => true,
    };
    let message = if !app_installed {
        "设备可达，尚未安装 TRAE社区监控 应用".to_string()
    } else if app_outdated {
        "设备可达，检测到需要更新的应用文件".to_string()
    } else {
        "设备可达，应用文件已是最新版本".to_string()
    };
    DeviceProbe {
        host: normalized.clone(),
        base_url: normalized,
        reachable: true,
        app_installed,
        app_outdated,
        app_size: app_info,
        config_exists: config_size.is_some(),
        config_size,
        message,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PushPlan {
    pub host: String,
    pub collector_base_url: String,
    pub device: DeviceProbe,
    pub files: Vec<PlanFile>,
    pub total_bytes: usize,
    pub scroll_sec: u32,
    pub tips_sec: u32,
    pub max_items: u32,
}

pub async fn plan_push(
    client: &reqwest::Client,
    config: &Config,
    host_input: &str,
    prefs: &GuidePrefs,
) -> Result<PushPlan, String> {
    let base_url = normalize_host(host_input)?;
    let device = probe_device(client, &base_url).await;
    if !device.reachable {
        return Err(device.message);
    }
    let local_ip = local_ip_towards(&base_url)
        .ok_or_else(|| "无法确定本机局域网地址，请确认电脑与设备在同一局域网".to_string())?;
    let prefs = prefs.normalized();
    Ok(PushPlan {
        host: base_url.clone(),
        collector_base_url: format!("http://{local_ip}:{}", config.port),
        device,
        files: app_plan_files(),
        total_bytes: app_total_bytes(),
        scroll_sec: prefs.scroll_sec,
        tips_sec: prefs.tips_sec,
        max_items: prefs.max_items,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PushReport {
    pub host: String,
    pub uploaded: Vec<String>,
    pub bytes_uploaded: usize,
    pub config_written: bool,
    pub config_kept: bool,
    pub collector_base_url: String,
    pub message: String,
}

pub fn build_device_config(
    collector_base_url: &str,
    device_token: &str,
    prefs: &GuidePrefs,
) -> Vec<u8> {
    let prefs = prefs.normalized();
    let value = serde_json::json!({
        "base_url": collector_base_url,
        "device_token": device_token,
        "refresh_sec": DEVICE_REFRESH_SEC,
        "stale_after_sec": DEVICE_STALE_AFTER_SEC,
        "scroll_sec": prefs.scroll_sec,
        "tips_sec": prefs.tips_sec,
        "max_items": prefs.max_items,
    });
    let mut bytes = serde_json::to_vec_pretty(&value).unwrap_or_default();
    bytes.push(b'\n');
    bytes
}

pub async fn push_app(
    client: &reqwest::Client,
    config: &Config,
    host_input: &str,
    overwrite_config: bool,
    prefs: &GuidePrefs,
) -> Result<PushReport, String> {
    let base_url = normalize_host(host_input)?;
    if !config.lan_enabled || !config.token_enabled() {
        return Err("请先启用局域网模式并生成设备 Token，然后重启采集器".to_string());
    }
    let local_ip = local_ip_towards(&base_url)
        .ok_or_else(|| "无法确定本机局域网地址，请确认电脑与设备在同一局域网".to_string())?;
    let collector_base_url = format!("http://{local_ip}:{}", config.port);

    let device = probe_device(client, &base_url).await;
    if !device.reachable {
        return Err(device.message);
    }

    ensure_dir(client, &base_url, DEVICE_APP_DIR).await?;
    ensure_dir(client, &base_url, &format!("{DEVICE_APP_DIR}/font")).await?;

    let mut uploaded = Vec::new();
    let mut bytes_uploaded = 0usize;
    for file in APP_FILES {
        let path = format!("{DEVICE_APP_DIR}/{}", file.relative);
        upload_file(client, &base_url, &path, file.bytes)
            .await
            .map_err(|error| format!("上传 {} 失败：{error}", file.relative))?;
        uploaded.push(file.relative.to_string());
        bytes_uploaded += file.bytes.len();
    }

    let prefs = prefs.normalized();
    let mut config_written = false;
    let mut config_kept = false;
    if device.config_exists && !overwrite_config {
        config_kept = true;
    } else {
        let config_bytes =
            build_device_config(&collector_base_url, config.effective_token(), &prefs);
        upload_file(
            client,
            &base_url,
            &format!("{DEVICE_APP_DIR}/config.json"),
            &config_bytes,
        )
        .await
        .map_err(|error| format!("写入设备 config.json 失败：{error}"))?;
        uploaded.push("config.json".to_string());
        bytes_uploaded += config_bytes.len();
        config_written = true;
    }

    let message = if config_kept {
        "应用文件已推送；按你的选择保留了设备现有 config.json".to_string()
    } else if config_written {
        "应用文件与设备配置已推送完成".to_string()
    } else {
        "应用文件已推送完成".to_string()
    };
    tracing::info!(
        host = %base_url,
        files = uploaded.len(),
        bytes = bytes_uploaded,
        config_written,
        config_kept,
        "已向 HoloCubic 推送应用包"
    );
    Ok(PushReport {
        host: base_url,
        uploaded,
        bytes_uploaded,
        config_written,
        config_kept,
        collector_base_url,
        message,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanEnableResult {
    pub token_generated: bool,
    pub restart_required: bool,
    pub message: String,
}

fn generate_device_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|error| format!("生成随机 Token 失败: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// 写入 `lan_enabled = true` 并在缺少 Token 时生成 64 位十六进制随机 Token；保留配置中的其他键。
pub fn enable_lan_mode(data_dir: &Path) -> Result<LanEnableResult, String> {
    let path = data_dir.join(CONFIG_FILE_NAME);
    let mut table: toml::Table = if path.exists() {
        let content =
            std::fs::read_to_string(&path).map_err(|error| format!("读取配置失败: {error}"))?;
        content
            .parse::<toml::Table>()
            .map_err(|error| format!("解析配置失败: {error}"))?
    } else {
        toml::Table::new()
    };

    let existing = table
        .get("device_token")
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let token_generated = existing.is_empty();
    let token = if token_generated {
        generate_device_token()?
    } else {
        existing
    };
    table.insert("lan_enabled".to_string(), toml::Value::Boolean(true));
    table.insert("device_token".to_string(), toml::Value::String(token));
    let rendered =
        toml::to_string_pretty(&table).map_err(|error| format!("序列化配置失败: {error}"))?;
    std::fs::write(&path, rendered).map_err(|error| format!("写入配置失败: {error}"))?;

    let message = if token_generated {
        "已生成新的设备 Token 并开启局域网模式，需要重启采集器生效".to_string()
    } else {
        "已开启局域网模式并沿用现有设备 Token，需要重启采集器生效".to_string()
    };
    Ok(LanEnableResult {
        token_generated,
        restart_required: true,
        message,
    })
}

/// 延迟约 2 秒启动新实例，等待当前进程退出并释放单实例锁与端口。
pub fn spawn_relaunch(exe: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let exe_text = exe.display().to_string().replace('"', "");
        // 必须用 raw_arg 原样传递命令行：cmd.exe 不按 MSVC 规则解析转义引号，
        // 使用 args 会导致 `start "" "路径"` 被错误加引号而无法启动新进程。
        std::process::Command::new("cmd")
            .raw_arg(format!(
                "/C ping 127.0.0.1 -n 3 >nul & start \"\" \"{exe_text}\""
            ))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|error| format!("启动新进程失败: {error}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new(exe)
            .spawn()
            .map_err(|error| format!("启动新进程失败: {error}"))?;
        Ok(())
    }
}

#[cfg(windows)]
pub fn autostart_enabled() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run") {
        Ok(run) => run.get_value::<String, _>(AUTOSTART_VALUE_NAME).is_ok(),
        Err(_) => false,
    }
}

#[cfg(not(windows))]
pub fn autostart_enabled() -> bool {
    false
}

#[cfg(windows)]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = hkcu
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .map_err(|error| format!("打开开机自启注册表项失败: {error}"))?;
    if enabled {
        let exe = std::env::current_exe().map_err(|error| format!("获取程序路径失败: {error}"))?;
        let value = format!("\"{}\"", exe.display());
        run.set_value(AUTOSTART_VALUE_NAME, &value)
            .map_err(|error| format!("写入开机自启失败: {error}"))?;
    } else {
        match run.delete_value(AUTOSTART_VALUE_NAME) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("关闭开机自启失败: {error}")),
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn set_autostart(_enabled: bool) -> Result<(), String> {
    Err("v1 仅支持 Windows 开机自启".to_string())
}

/// 保存引导偏好并返回规范化结果。
pub fn save_prefs(data_dir: &Path, prefs: &GuidePrefs) -> GuidePrefs {
    let normalized = prefs.normalized();
    if let Err(error) = normalized.save(data_dir) {
        tracing::warn!("保存引导配置失败: {error}");
    }
    normalized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_device_host() {
        assert_eq!(
            normalize_host("192.168.50.102").unwrap(),
            "http://192.168.50.102"
        );
        assert_eq!(
            normalize_host(" http://192.168.50.102:8080/ ").unwrap(),
            "http://192.168.50.102:8080"
        );
        assert!(normalize_host("").is_err());
        assert!(normalize_host("https://192.168.1.2").is_err());
        assert!(normalize_host("192.168.1.2/path").is_err());
        assert!(normalize_host("user@192.168.1.2").is_err());
        assert!(normalize_host("192.168.1.2?x=1").is_err());
    }

    #[test]
    fn prefs_are_clamped() {
        let prefs = GuidePrefs {
            device_host: " 192.168.1.2 ".to_string(),
            scroll_sec: 0,
            tips_sec: 999,
            max_items: 100,
        }
        .normalized();
        assert_eq!(prefs.device_host, "192.168.1.2");
        assert_eq!(prefs.scroll_sec, SCROLL_SEC_RANGE.0);
        assert_eq!(prefs.tips_sec, TIPS_SEC_RANGE.1);
        assert_eq!(prefs.max_items, MAX_ITEMS_RANGE.1);
    }

    #[test]
    fn prefs_round_trip_through_disk() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(GuidePrefs::load(dir.path()).scroll_sec, DEFAULT_SCROLL_SEC);
        let prefs = GuidePrefs {
            device_host: "http://192.168.50.102".to_string(),
            scroll_sec: 5,
            tips_sec: 20,
            max_items: 8,
        };
        prefs.save(dir.path()).unwrap();
        let loaded = GuidePrefs::load(dir.path());
        assert_eq!(loaded.device_host, "http://192.168.50.102");
        assert_eq!(loaded.scroll_sec, 5);
        assert_eq!(loaded.tips_sec, 20);
        assert_eq!(loaded.max_items, 8);
    }

    #[test]
    fn device_config_contains_expected_fields() {
        let prefs = GuidePrefs {
            scroll_sec: 4,
            tips_sec: 12,
            max_items: 6,
            ..GuidePrefs::default()
        };
        let bytes = build_device_config("http://192.168.50.100:17890", "token-value", &prefs);
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["base_url"], "http://192.168.50.100:17890");
        assert_eq!(value["device_token"], "token-value");
        assert_eq!(value["refresh_sec"], DEVICE_REFRESH_SEC);
        assert_eq!(value["stale_after_sec"], DEVICE_STALE_AFTER_SEC);
        assert_eq!(value["scroll_sec"], 4);
        assert_eq!(value["tips_sec"], 12);
        assert_eq!(value["max_items"], 6);
    }

    #[test]
    fn embedded_app_package_is_complete() {
        assert!(APP_FILES.len() >= 8);
        assert!(embedded_file("main.lua").unwrap().bytes.len() > 1000);
        assert!(embedded_file("font/zh_cn_12.bin").unwrap().bytes.len() > 1000);
        assert!(app_total_bytes() > 500_000);
        assert_eq!(embedded_app_version(), "0.1.0");
    }

    #[test]
    fn enable_lan_mode_writes_token_and_keeps_other_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_FILE_NAME);
        std::fs::write(&path, "port = 18001\nlan_enabled = false\n").unwrap();
        let result = enable_lan_mode(dir.path()).unwrap();
        assert!(result.token_generated);
        assert!(result.restart_required);
        let parsed: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(
            parsed.get("port").and_then(toml::Value::as_integer),
            Some(18001)
        );
        assert_eq!(
            parsed.get("lan_enabled").and_then(toml::Value::as_bool),
            Some(true)
        );
        let token = parsed
            .get("device_token")
            .and_then(toml::Value::as_str)
            .unwrap();
        assert_eq!(token.len(), 64);
        assert!(token.chars().all(|ch| ch.is_ascii_hexdigit()));

        let again = enable_lan_mode(dir.path()).unwrap();
        assert!(!again.token_generated);
        let parsed: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(
            parsed.get("device_token").and_then(toml::Value::as_str),
            Some(token)
        );
    }
}
