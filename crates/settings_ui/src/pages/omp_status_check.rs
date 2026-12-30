//! Readiness checks for the omp agents and Strata (T057 state display, T066 / R-OMP-3).
//!
//! Standard library only, so the logic can be tested with `rustc --test` without building the editor.
//! Read-only by design (R-OMP-5): the only things touched are `Path::exists` and one `GET /v1/models`
//! to Strata's own endpoint. Nothing is started, stopped, written or killed, and no file of omp or
//! Strata is opened.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The model name the launcher's preset serves; the same test T052 uses to tell Strata from another program.
pub(crate) const STRATA_MODEL: &str = "qwen4-35b-a3b-ultra";
/// Strata's endpoint on this machine (the launcher's port; read-only here, FR-032).
pub(crate) const STRATA_ADDR: &str = "127.0.0.1:8080";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Readiness {
    Ready,
    Attention,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StatusLine {
    pub name: String,
    pub readiness: Readiness,
    pub detail: String,
}

/// What answered on Strata's port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PortState {
    /// Nothing listens (connection refused or no answer in time).
    Free,
    /// `/v1/models` answered 200 and names the expected model.
    Strata,
    /// Something answered that is not Strata; carries the HTTP status and, when present, the Basic realm.
    OtherProgram {
        status: String,
        realm: Option<String>,
    },
}

/// Classifies the raw HTTP reply to `GET /v1/models`. `None` means no reply at all.
pub(crate) fn classify_port_reply(reply: Option<&str>) -> PortState {
    let Some(reply) = reply.filter(|reply| !reply.trim().is_empty()) else {
        return PortState::Free;
    };
    let status_line = reply.lines().next().unwrap_or("").trim().to_string();
    let status_ok = status_line.split_whitespace().nth(1) == Some("200");
    if status_ok && reply.contains(STRATA_MODEL) {
        return PortState::Strata;
    }
    let realm = reply
        .lines()
        .find(|line| line.to_ascii_lowercase().starts_with("www-authenticate:"))
        .and_then(|line| {
            let start = line.find("realm=\"")? + "realm=\"".len();
            let rest = &line[start..];
            Some(rest[..rest.find('"')?].to_string())
        });
    PortState::OtherProgram {
        status: status_line,
        realm,
    }
}

/// One short `GET /v1/models`. Returns the raw reply, or `None` when nothing listens or nothing answers.
pub(crate) fn probe_port(addr: &SocketAddr) -> Option<String> {
    let mut stream = TcpStream::connect_timeout(addr, Duration::from_millis(800)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    stream
        .write_all(b"GET /v1/models HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut buffer = Vec::new();
    let _ = stream.take(64 * 1024).read_to_end(&mut buffer);
    if buffer.is_empty() {
        // Something accepted the connection but sent nothing: not Strata, and not free either.
        return Some(String::from("(connected, no reply)"));
    }
    Some(String::from_utf8_lossy(&buffer).into_owned())
}

/// One line per omp agent entry.
pub(crate) fn check_agent(name: &str, command: Option<&Path>) -> StatusLine {
    match command {
        None => StatusLine {
            name: name.to_string(),
            readiness: Readiness::Missing,
            detail: "no entry in settings; press Set up on the welcome page".to_string(),
        },
        Some(path) if path.exists() => StatusLine {
            name: name.to_string(),
            readiness: Readiness::Ready,
            detail: format!("found {}", path.display()),
        },
        Some(path) => StatusLine {
            name: name.to_string(),
            readiness: Readiness::Missing,
            detail: format!(
                "{} not found; fix the \"command\" of this entry in settings.json",
                path.display()
            ),
        },
    }
}

/// The line for Strata, from the install check and the port state.
pub(crate) fn check_strata(strata_cmd: Option<&Path>, port: &PortState) -> StatusLine {
    let name = "Strata".to_string();
    match port {
        PortState::Strata => StatusLine {
            name,
            readiness: Readiness::Ready,
            detail: format!("running on {STRATA_ADDR} ({STRATA_MODEL} listed)"),
        },
        PortState::OtherProgram { status, realm } => StatusLine {
            name,
            readiness: Readiness::Attention,
            detail: format!(
                "port 8080 is held by another program ({}{}); Strata cannot start until it is closed or moved",
                status,
                realm
                    .as_ref()
                    .map(|realm| format!(", realm \"{realm}\""))
                    .unwrap_or_default()
            ),
        },
        PortState::Free => match strata_cmd {
            Some(path) if path.exists() => StatusLine {
                name,
                readiness: Readiness::Ready,
                detail: "installed, not running; it starts with the first omp (Strata) thread"
                    .to_string(),
            },
            Some(path) => StatusLine {
                name,
                readiness: Readiness::Missing,
                detail: format!(
                    "{} not found; install Strata (github.com/Niko1221/Strata, docs/INSTALL.md)",
                    path.display()
                ),
            },
            None => StatusLine {
                name,
                readiness: Readiness::Missing,
                detail: "LOCALAPPDATA is not set, so Strata's install cannot be found".to_string(),
            },
        },
    }
}

/// Where the launcher finds Strata's command line tool (read only; same path as the watchdog uses).
pub(crate) fn strata_command_path() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(
        PathBuf::from(local)
            .join("Strata")
            .join("terminal")
            .join("current")
            .join("bin")
            .join("strata.cmd"),
    )
}

/// The preset the launcher's watchdog starts (read from `Strata-Watchdog.ps1`; changing it needs the owner's go-ahead, FR-032).
pub(crate) const LAUNCHER_PRESET: &str = "qwen4-dual";

/// Where Strata keeps its saved presets (read only).
pub(crate) fn preset_path(name: &str) -> Option<PathBuf> {
    let roaming = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(roaming)
            .join("Strata")
            .join("launch-presets")
            .join(format!("{name}.json")),
    )
}

/// The value after `"key":` up to the next comma or closing brace, trimmed (no JSON library needed for flat numbers).
fn flat_value<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let marker = format!("\"{key}\"");
    let start = json.find(&marker)? + marker.len();
    let rest = json[start..].trim_start().strip_prefix(':')?.trim_start();
    let end = rest.find([',', '}', '\n']).unwrap_or(rest.len());
    Some(rest[..end].trim())
}

/// "port 8080, context 131072, GPU roles 0=helper 1=main" from a saved preset file's text; `None` when it is not readable.
pub(crate) fn preset_summary(json: &str) -> Option<String> {
    let port = flat_value(json, "port")?;
    let context = flat_value(json, "context")?;
    // `"gpu_roles"` is an object when roles are set and `null` (or absent) for a one-card preset;
    // the next `{` in the file must not be taken for it then.
    let roles_value = json
        .find("\"gpu_roles\"")
        .and_then(|start| {
            json[start + "\"gpu_roles\"".len()..]
                .trim_start()
                .strip_prefix(':')
        })
        .map(str::trim_start);
    let roles: Vec<String> = match roles_value.and_then(|value| value.strip_prefix('{')) {
        Some(rest) => rest[..rest.find('}')?]
            .split(',')
            .filter_map(|pair| {
                let (card, role) = pair.split_once(':')?;
                Some(format!(
                    "{}={}",
                    card.trim().trim_matches('"'),
                    role.trim().trim_matches('"')
                ))
            })
            .collect(),
        None => Vec::new(),
    };
    Some(format!(
        "port {port}, context {context}, GPU roles {}",
        if roles.is_empty() {
            "none".to_string()
        } else {
            roles.join(" ")
        }
    ))
}

/// One read-only line about the preset the launcher uses.
pub(crate) fn check_preset() -> StatusLine {
    let name = format!("Preset {LAUNCHER_PRESET}");
    let text = preset_path(LAUNCHER_PRESET).and_then(|path| std::fs::read_to_string(path).ok());
    match text.as_deref().and_then(preset_summary) {
        Some(summary) => StatusLine {
            name,
            readiness: Readiness::Ready,
            detail: format!("{summary} (read only; the launcher chooses it)"),
        },
        None => StatusLine {
            name,
            readiness: Readiness::Attention,
            detail: "the saved preset file could not be read".to_string(),
        },
    }
}

/// Runs every check. Blocking (at most about 3 seconds); call it off the main thread.
pub(crate) fn check_all(agents: &[(&str, Option<PathBuf>)]) -> Vec<StatusLine> {
    let mut lines: Vec<StatusLine> = agents
        .iter()
        .map(|(name, command)| check_agent(name, command.as_deref()))
        .collect();
    let port = match STRATA_ADDR.parse::<SocketAddr>() {
        Ok(addr) => classify_port_reply(probe_port(&addr).as_deref()),
        Err(_) => PortState::Free,
    };
    lines.push(check_strata(strata_command_path().as_deref(), &port));
    lines.push(check_preset());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_reply_means_free() {
        assert_eq!(classify_port_reply(None), PortState::Free);
        assert_eq!(classify_port_reply(Some("  \n")), PortState::Free);
    }

    #[test]
    fn strata_answer_is_recognised() {
        let reply = "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{\"data\":[{\"id\":\"qwen4-35b-a3b-ultra\"}]}";
        assert_eq!(classify_port_reply(Some(reply)), PortState::Strata);
    }

    #[test]
    fn kodi_401_is_another_program_with_its_realm() {
        let reply = "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"Kodi\"\r\n\r\n";
        assert_eq!(
            classify_port_reply(Some(reply)),
            PortState::OtherProgram {
                status: "HTTP/1.1 401 Unauthorized".to_string(),
                realm: Some("Kodi".to_string())
            }
        );
    }

    #[test]
    fn a_200_without_the_model_is_not_strata() {
        let reply = "HTTP/1.1 200 OK\r\n\r\n<html>web interface</html>";
        assert!(matches!(
            classify_port_reply(Some(reply)),
            PortState::OtherProgram { .. }
        ));
    }

    #[test]
    fn the_model_name_in_an_error_page_is_not_enough() {
        let reply = "HTTP/1.1 404 Not Found\r\n\r\nqwen4-35b-a3b-ultra";
        assert!(matches!(
            classify_port_reply(Some(reply)),
            PortState::OtherProgram { .. }
        ));
    }

    #[test]
    fn a_connection_that_sends_nothing_is_another_program() {
        assert!(matches!(
            classify_port_reply(Some("(connected, no reply)")),
            PortState::OtherProgram { .. }
        ));
    }

    #[test]
    fn missing_entry_and_missing_file_and_found_file() {
        assert_eq!(
            check_agent("omp (Claude)", None).readiness,
            Readiness::Missing
        );
        let bad = PathBuf::from("Z:/definitely/not/here/omp.cmd");
        let line = check_agent("omp (Claude)", Some(&bad));
        assert_eq!(line.readiness, Readiness::Missing);
        assert!(line.detail.contains("not found"));
        let here = std::env::current_exe().unwrap();
        assert_eq!(
            check_agent("omp (Claude)", Some(&here)).readiness,
            Readiness::Ready
        );
    }

    #[test]
    fn preset_summary_reads_the_saved_preset() {
        let json = "{\n  \"context\": 131072,\n  \"gpu_roles\": {\n    \"0\": \"helper\",\n    \"1\": \"main\"\n  },\n  \"port\": 8080,\n  \"parallel\": null\n}";
        assert_eq!(
            preset_summary(json).as_deref(),
            Some("port 8080, context 131072, GPU roles 0=helper 1=main")
        );
        assert_eq!(preset_summary("{}"), None);
    }

    #[test]
    fn a_preset_without_gpu_roles_is_read_and_does_not_borrow_a_later_object() {
        let with_later_object = "{\n  \"context\": 4096,\n  \"gpu_roles\": null,\n  \"port\": 8080,\n  \"zextra\": {\"A\": \"b\"}\n}";
        assert_eq!(
            preset_summary(with_later_object).as_deref(),
            Some("port 8080, context 4096, GPU roles none")
        );
        let null_last = "{\"context\": 4096, \"gpu_roles\": null, \"port\": 8081}";
        assert_eq!(
            preset_summary(null_last).as_deref(),
            Some("port 8081, context 4096, GPU roles none")
        );
        let absent = "{\"context\": 4096, \"port\": 8081}";
        assert_eq!(
            preset_summary(absent).as_deref(),
            Some("port 8081, context 4096, GPU roles none")
        );
    }

    #[test]
    fn strata_states() {
        let here = std::env::current_exe().unwrap();
        let bad = PathBuf::from("Z:/nope/strata.cmd");
        assert_eq!(
            check_strata(Some(&here), &PortState::Strata).readiness,
            Readiness::Ready
        );
        let stopped = check_strata(Some(&here), &PortState::Free);
        assert_eq!(stopped.readiness, Readiness::Ready);
        assert!(stopped.detail.contains("not running"));
        assert_eq!(
            check_strata(Some(&bad), &PortState::Free).readiness,
            Readiness::Missing
        );
        let held = check_strata(
            Some(&here),
            &PortState::OtherProgram {
                status: "HTTP/1.1 401 Unauthorized".into(),
                realm: Some("Kodi".into()),
            },
        );
        assert_eq!(held.readiness, Readiness::Attention);
        assert!(held.detail.contains("held by another program"));
        assert!(held.detail.contains("Kodi"));
    }
}
