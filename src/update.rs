use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use cargo_packager_updater::semver::Version;
use gpui::component::{
    ActiveTheme as _, Disableable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    label::Label,
    v_flex,
};
use gpui::{
    App, AppContext as _, Bounds, Context, DisplayId, FocusHandle, Global, IntoElement, KeyDownEvent, Render, TitlebarOptions,
    Window, WindowBounds, WindowOptions, prelude::*, px, size,
};
use serde::Deserialize;

use crate::notify;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const NOTES_LINES: usize = 12;
const UPDATER_ENDPOINT: &str = "https://github.com/crwgrant/ursa/releases/latest/download/latest.json";
const UPDATER_PUBKEY: &str = concat!(
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEU3NzA3ODAyMzE3MzVGQkYK",
    "UldTL1gzTXhBbmh3NXdVVDMrMGJ4UkxuZDJ3bWdrRVUzQTdHZnlQRGtSODRBYUZ3aHJsOTMxdWsK",
);

#[derive(Default)]
struct UpdateUi {
    in_progress: bool,
    window: Option<gpui::AnyWindowHandle>,
}

impl Global for UpdateUi {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub html_url: String,
    pub notes: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    UpToDate {
        current: String,
    },
    Available {
        current: String,
        release: Release,
        installable: bool,
    },
    Ahead {
        current: String,
        latest: String,
    },
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
}

#[derive(Deserialize)]
struct LatestManifest {
    #[serde(default)]
    platforms: HashMap<String, serde_json::Value>,
}

pub fn check(cx: &mut App) {
    if cx.default_global::<UpdateUi>().in_progress {
        notify::show(cx, "Already checking for updates");
        return;
    }
    cx.default_global::<UpdateUi>().in_progress = true;
    notify::show(cx, "Checking for updates…");

    let current = CURRENT_VERSION.to_string();
    let repo = match github_repo(REPOSITORY) {
        Some(repo) => repo.to_string(),
        None => {
            cx.default_global::<UpdateUi>().in_progress = false;
            notify::show(cx, "Couldn't determine the GitHub repository");
            return;
        }
    };
    let packaged = running_packaged();

    cx.spawn(async move |cx| {
        let result = cx
            .background_executor()
            .spawn(async move { check_latest(&repo, &current, packaged) })
            .await;
        let _ = cx.update(|cx| {
            cx.default_global::<UpdateUi>().in_progress = false;
            match result {
                Ok(CheckOutcome::UpToDate { current }) => {
                    notify::show(cx, format!("Ursa {current} is up to date"));
                }
                Ok(CheckOutcome::Ahead { current, latest }) => {
                    notify::show(cx, format!("Ursa {current} is newer than the latest release ({latest})"));
                }
                Ok(CheckOutcome::Available {
                    current,
                    release,
                    installable,
                }) => {
                    open_available(current, release, installable, cx);
                }
                Err(error) => notify::show(cx, error),
            }
        });
    })
    .detach();
}

fn open_available(current: String, release: Release, installable: bool, cx: &mut App) {
    if let Some(handle) = cx.try_global::<UpdateUi>().and_then(|ui| ui.window) {
        if crate::activate_window(handle, cx) {
            return;
        }
    }

    let display_id = crate::host_display_id(cx);
    match gpui::open_window(available_window_options(cx, display_id), cx, |window, cx| {
        cx.new(|cx| UpdatePage::new(current, release, installable, window, cx))
    }) {
        Ok((handle, _)) => {
            crate::on_aux_window_close(handle, cx, |cx| {
                if cx.has_global::<UpdateUi>() {
                    cx.global_mut::<UpdateUi>().window = None;
                }
            });
            cx.default_global::<UpdateUi>().window = Some(handle);
        }
        Err(error) => notify::show(cx, format!("Couldn't open update window: {error}")),
    }
}

struct UpdatePage {
    focus: FocusHandle,
    current: String,
    release: Release,
    installable: bool,
    installing: bool,
}

impl UpdatePage {
    fn new(current: String, release: Release, installable: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            focus,
            current,
            release,
            installable,
            installing: false,
        }
    }

    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && !self.installing {
            window.remove_window();
            cx.stop_propagation();
        }
    }

    fn close_window(&mut self, window: &mut Window, _cx: &mut Context<Self>) {
        if !self.installing {
            window.remove_window();
        }
    }

    fn start_install(&mut self, cx: &mut Context<Self>) {
        if self.installing || !self.installable {
            return;
        }
        self.installing = true;
        cx.notify();
        crate::save_workspace_windows(cx);
        notify::show(cx, "Installing update…");
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async { install_update() }).await;
            match result {
                Ok(()) => {
                    relaunch_updated_app();
                    let _ = cx.update(|cx| cx.quit());
                }
                Err(error) => {
                    let _ = this.update(cx, |this, cx| {
                        this.installing = false;
                        notify::show(cx, error);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }
}

fn available_window_options(cx: &App, display_id: Option<DisplayId>) -> WindowOptions {
    let bounds = Bounds::centered(display_id, size(px(440.0), px(360.0)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Update Available".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        focus: true,
        show: true,
        kind: gpui::WindowKind::Normal,
        is_movable: true,
        display_id,
        window_min_size: Some(size(px(400.0), px(300.0))),
        window_background: gpui::WindowBackgroundAppearance::Opaque,
        app_id: Some(crate::APP_ID.into()),
        is_resizable: true,
        is_minimizable: true,
        window_decorations: None,
        tabbing_identifier: Some("Ursa Update".into()),
        ..Default::default()
    }
}

impl Render for UpdatePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let version = display_version(&self.release.tag);
        let installable = self.installable;
        let installing = self.installing;
        v_flex()
            .id("update-available")
            .track_focus(&self.focus)
            .size_full()
            .gap_3()
            .px_6()
            .py_5()
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_key_down(cx.listener(|this, event, window, cx| this.handle_key(event, window, cx)))
            .on_action(cx.listener(|this, _: &crate::CloseTab, window, cx| this.close_window(window, cx)))
            .child(Label::new(format!("Ursa {version} is available")).text_lg())
            .child(
                Label::new(format!("You have {current}.", current = self.current))
                    .text_sm()
                    .text_color(theme.muted_foreground),
            )
            .child(
                Label::new(self.release.notes.clone())
                    .text_sm()
                    .text_color(theme.muted_foreground),
            )
            .child({
                let url = self.release.html_url.clone();
                h_flex()
                    .gap_2()
                    .mt_2()
                    .when(installable, |row| {
                        row.child(
                            Button::new("install-update")
                                .primary()
                                .disabled(installing)
                                .label(if installing { "Installing…" } else { "Install and Restart" })
                                .on_click(cx.listener(|this, _, _, cx| this.start_install(cx))),
                        )
                    })
                    .child(
                        Button::new("open-release")
                            .when(installable, |button| button.secondary())
                            .when(!installable, |button| button.primary())
                            .disabled(installing)
                            .label("Open Release")
                            .on_click(move |_, _, cx| cx.open_url(&url)),
                    )
                    .child(
                        Button::new("later")
                            .secondary()
                            .disabled(installing)
                            .label("Later")
                            .on_click(|_, window, _| window.remove_window()),
                    )
            })
    }
}

fn check_latest(repo: &str, current: &str, packaged: bool) -> Result<CheckOutcome, String> {
    let release = fetch_latest(repo)?;
    let mut checked = outcome(current, release).ok_or_else(|| "Couldn't compare versions".to_string())?;
    if let CheckOutcome::Available { installable, .. } = &mut checked {
        *installable = packaged && updater_platform().is_some_and(|platform| latest_json_has_platform(platform));
    }
    Ok(checked)
}

fn fetch_latest(repo: &str) -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let response = github_agent()
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(github_error)?;
    let parsed = response
        .into_json::<GithubRelease>()
        .map_err(|error| format!("Couldn't read GitHub response: {error}"))?;
    Ok(release_from_github(parsed))
}

fn github_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(REQUEST_TIMEOUT)
        .user_agent(&format!("Ursa/{CURRENT_VERSION} (+{REPOSITORY})"))
        .build()
}

fn github_error(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(404, _) => "No GitHub releases found".into(),
        ureq::Error::Status(403, _) => "GitHub rate limit; try again later".into(),
        ureq::Error::Status(code, _) => format!("GitHub returned {code}"),
        ureq::Error::Transport(error) => format!("Couldn't reach GitHub: {error}"),
    }
}

fn release_from_github(release: GithubRelease) -> Release {
    Release {
        notes: preview_notes(release.body.as_deref().unwrap_or("")),
        tag: release.tag_name,
        html_url: release.html_url,
    }
}

fn latest_json_has_platform(platform: &str) -> bool {
    let response = match github_agent().get(UPDATER_ENDPOINT).call() {
        Ok(response) => response,
        Err(_) => return false,
    };
    let Ok(manifest) = response.into_json::<LatestManifest>() else {
        return false;
    };
    manifest.platforms.contains_key(platform)
}

fn updater_config() -> cargo_packager_updater::Config {
    cargo_packager_updater::Config {
        endpoints: vec![UPDATER_ENDPOINT.parse().expect("updater endpoint")],
        pubkey: UPDATER_PUBKEY.into(),
        ..Default::default()
    }
}

fn install_update() -> Result<(), String> {
    let version = Version::parse(CURRENT_VERSION).map_err(|error| format!("Couldn't parse version: {error}"))?;
    let updater = cargo_packager_updater::UpdaterBuilder::new(version, updater_config())
        .timeout(REQUEST_TIMEOUT)
        .header("User-Agent", format!("Ursa/{CURRENT_VERSION} (+{REPOSITORY})"))
        .map_err(|error| format!("Couldn't configure updater: {error}"))?
        .build()
        .map_err(|error| format!("Couldn't configure updater: {error}"))?;
    let update = updater
        .check()
        .map_err(|error| format!("Couldn't check for update: {error}"))?
        .ok_or_else(|| "No installable update for this platform".to_string())?;
    update
        .download_and_install()
        .map_err(|error| format!("Couldn't install update: {error}"))
}

fn relaunch_updated_app() {
    #[cfg(target_os = "macos")]
    if let Some(app) = macos_app_bundle() {
        let _ = std::process::Command::new("open").arg("-n").arg(app).spawn();
    }
    #[cfg(target_os = "linux")]
    if let Some(path) = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
    {
        let _ = std::process::Command::new(path).spawn();
    }
    std::process::exit(0);
}

#[cfg(target_os = "macos")]
fn macos_app_bundle() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|exe| packaged_app_bundle(&exe))
}

pub fn github_repo(repository: &str) -> Option<&str> {
    let repository = repository.trim().trim_end_matches('/');
    let path = repository
        .strip_prefix("https://github.com/")
        .or_else(|| repository.strip_prefix("http://github.com/"))?;
    let mut parts = path.split('/');
    let owner = parts.next()?;
    let name = parts.next()?;
    if owner.is_empty() || name.is_empty() || parts.next().is_some() {
        return None;
    }
    let start = repository.len() - path.len();
    Some(&repository[start..start + owner.len() + 1 + name.len()])
}

pub fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let raw = raw.trim().trim_start_matches('v').trim_start_matches('V');
    if raw.is_empty() {
        return None;
    }
    let mut parts = raw.split('.');
    let major = numeric_prefix(parts.next()?)?;
    let minor = numeric_prefix(parts.next()?)?;
    let patch = parts.next().map_or(Some(0), numeric_prefix)?;
    Some((major, minor, patch))
}

fn numeric_prefix(part: &str) -> Option<u64> {
    let digits: String = part.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    if digits.is_empty() { None } else { digits.parse().ok() }
}

pub fn outcome(current: &str, release: Release) -> Option<CheckOutcome> {
    let current_ver = parse_version(current)?;
    let latest_ver = parse_version(&release.tag)?;
    Some(match current_ver.cmp(&latest_ver) {
        Ordering::Equal => CheckOutcome::UpToDate {
            current: current.to_string(),
        },
        Ordering::Greater => CheckOutcome::Ahead {
            current: current.to_string(),
            latest: display_version(&release.tag),
        },
        Ordering::Less => CheckOutcome::Available {
            current: current.to_string(),
            release,
            installable: false,
        },
    })
}

fn display_version(tag: &str) -> String {
    tag.trim().trim_start_matches('v').trim_start_matches('V').to_string()
}

fn preview_notes(body: &str) -> String {
    let body = body.replace('\r', "");
    let mut lines = Vec::new();
    for line in body.lines() {
        let line = line.trim_end();
        if lines.is_empty() && line.is_empty() {
            continue;
        }
        if lines.len() == NOTES_LINES {
            lines.push("…".to_string());
            break;
        }
        lines.push(line.to_string());
    }
    if lines.is_empty() {
        "No release notes.".into()
    } else {
        lines.join("\n")
    }
}

fn running_packaged() -> bool {
    if cfg!(target_os = "linux") {
        return std::env::var_os("APPIMAGE").is_some_and(|value| !value.is_empty());
    }
    std::env::current_exe().ok().is_some_and(|exe| looks_packaged(&exe))
}

fn looks_packaged(exe: &Path) -> bool {
    packaged_app_bundle(exe).is_some() || packaged_windows_install(exe)
}

fn packaged_app_bundle(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .find(|path| path.extension().and_then(|ext| ext.to_str()) == Some("app"))
        .map(Path::to_path_buf)
}

fn packaged_windows_install(exe: &Path) -> bool {
    let Some(parent) = exe.parent() else {
        return false;
    };
    if parent.components().any(|component| component.as_os_str() == "target") {
        return false;
    }
    parent.join("ghostty-vt.dll").is_file()
}

pub fn updater_platform() -> Option<&'static str> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        Some("macos-aarch64")
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        Some("macos-x86_64")
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        Some("linux-aarch64")
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        Some("linux-x86_64")
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        Some("windows-aarch64")
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        Some("windows-x86_64")
    }
    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    )))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CheckOutcome, Release, github_repo, looks_packaged, outcome, parse_version, preview_notes, release_from_github,
        updater_platform,
    };
    use std::path::Path;

    fn release(tag: &str) -> Release {
        Release {
            tag: tag.into(),
            html_url: "https://github.com/crwgrant/ursa/releases/tag/1.0.0".into(),
            notes: "notes".into(),
        }
    }

    #[test]
    fn github_repo_strips_the_website_prefix() {
        assert_eq!(github_repo("https://github.com/crwgrant/ursa"), Some("crwgrant/ursa"));
        assert_eq!(github_repo("https://github.com/crwgrant/ursa/"), Some("crwgrant/ursa"));
        assert_eq!(github_repo("https://github.com/crwgrant/ursa/tree/main"), None);
        assert_eq!(github_repo("https://example.com/crwgrant/ursa"), None);
    }

    #[test]
    fn parse_version_strips_v_and_prerelease_suffixes() {
        assert_eq!(parse_version("0.5.0"), Some((0, 5, 0)));
        assert_eq!(parse_version("v0.5.0"), Some((0, 5, 0)));
        assert_eq!(parse_version("V0.4.1"), Some((0, 4, 1)));
        assert_eq!(parse_version("0.6.0-rc.1"), Some((0, 6, 0)));
        assert_eq!(parse_version("not-a-version"), None);
    }

    #[test]
    fn outcome_compares_mixed_tag_styles() {
        assert!(matches!(outcome("0.5.0", release("v0.5.0")), Some(CheckOutcome::UpToDate { .. })));
        assert!(matches!(
            outcome("0.5.0", release("0.5.1")),
            Some(CheckOutcome::Available { installable: false, .. })
        ));
        assert!(matches!(
            outcome("0.6.0", release("0.5.0")),
            Some(CheckOutcome::Ahead { latest, .. }) if latest == "0.5.0"
        ));
    }

    #[test]
    fn preview_notes_skips_blank_leads_and_truncates() {
        assert_eq!(preview_notes("\n\nHello\r\nWorld"), "Hello\nWorld");
        assert_eq!(preview_notes("   "), "No release notes.");
        let long = (0..20).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
        let preview = preview_notes(&long);
        assert!(preview.ends_with("\n…"));
        assert_eq!(preview.lines().count(), 13);
    }

    #[test]
    fn github_json_empty_body_has_placeholder_notes() {
        let release = release_from_github(super::GithubRelease {
            tag_name: "0.5.1".into(),
            html_url: "https://github.com/crwgrant/ursa/releases/tag/0.5.1".into(),
            body: None,
        });
        assert_eq!(release.tag, "0.5.1");
        assert_eq!(release.notes, "No release notes.");
    }

    #[test]
    fn packaged_detection_accepts_app_bundle_and_rejects_cargo_target() {
        assert!(looks_packaged(Path::new("/Applications/Ursa.app/Contents/MacOS/Ursa")));
        assert!(!looks_packaged(Path::new(
            "/Users/christian/projects/rust-libghostty-terminal/target/release/Ursa"
        )));
    }

    #[test]
    fn updater_platform_matches_this_host() {
        let platform = updater_platform().expect("supported host");
        assert!(
            platform.starts_with("macos-") || platform.starts_with("linux-") || platform.starts_with("windows-"),
            "{platform}"
        );
    }

    #[test]
    fn latest_json_script_classifies_artifacts() {
        let status = std::process::Command::new("python3")
            .args(["packaging/latest_json.py", "--self-test"])
            .status()
            .expect("python3");
        assert!(status.success());
    }
}
