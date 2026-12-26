// Derived from herdr-core crates/blood-core/src/{paths,config,machines}.rs and
// platform/unix.rs at ec8adcdf (Apache-2.0).
//
//! Where a core's endpoint comes from. Pure resolution from explicitly given
//! environment values, a session override and a [`Platform`] view of the
//! filesystem: nothing here connects, creates a directory or starts a core.

mod control_tag;
mod docker;
mod docker_context;
mod ssh_docker;

pub use docker::{Docker, docker, is_valid_context};
pub use docker_context::docker_context;
pub use ssh_docker::{CoreDrift, CorePin, CorePinError, SshDocker, ssh_docker};

use crate::jsonrpc::RpcError;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

/// The environment discovery sees: variable name to value. Production code
/// fills it with [`env_snapshot`]; tests build a map by hand so nothing in a
/// test mutates or depends on the process environment.
pub type Env = BTreeMap<OsString, OsString>;

/// This process's environment as an [`Env`].
pub fn env_snapshot() -> Env {
    std::env::vars_os().collect()
}

fn get<'e>(env: &'e Env, name: &str) -> Option<&'e OsStr> {
    env.get(OsStr::new(name)).map(OsString::as_os_str)
}

/// What of the outside world resolution is allowed to look at. Implementations
/// answer questions only; [`Sys`] is the real one, tests use a fake.
pub trait Platform {
    /// The per-user runtime directory — `/run/user/<uid>` — when it is a
    /// directory. `None` on systems without one (and always off Windows).
    /// The uid comes from the system call, never from a shell variable.
    fn run_user_dir(&self) -> Option<PathBuf>;
    /// Reads a file to text; `NotFound` when it does not exist.
    fn read_file(&self, path: &Path) -> io::Result<String>;
}

/// The real filesystem and uid.
pub struct Sys;

impl Platform for Sys {
    fn run_user_dir(&self) -> Option<PathBuf> {
        #[cfg(unix)]
        {
            // Logins without XDG_RUNTIME_DIR (some ssh setups) must still
            // find the core — the same fallback core uses.
            let path = PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() }));
            path.is_dir().then_some(path)
        }
        #[cfg(not(unix))]
        None
    }

    fn read_file(&self, path: &Path) -> io::Result<String> {
        std::fs::read_to_string(path)
    }
}

/// The longest Unix socket path: `sockaddr_un.sun_path` minus the NUL —
/// 107 on Linux, 103 on macOS. Other systems have no Unix socket bound.
#[cfg(unix)]
pub const MAX_SOCKET_PATH: usize = {
    let addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    addr.sun_path.len() - 1
};
#[cfg(not(unix))]
pub const MAX_SOCKET_PATH: usize = usize::MAX;

/// Hex digits in a holder's socket name; the longest path the holder needs.
pub const HOLDER_ID: usize = 8;

/// The session name goes into folder and socket names. A `--session`
/// argument wins over `BC_SESSION`; spaces around the name are dropped
/// (cmd's `set X=a & ...` keeps the one before `&`); empty means `default`.
/// The rules match blood-core: at most 40 letters, digits, `-` or `_`.
pub fn session(env: &Env, argument: Option<&OsStr>) -> Result<String, RpcError> {
    let raw = argument
        .or_else(|| get(env, "BC_SESSION"))
        .and_then(|v| v.to_str());
    let name = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default");
    if name.len() > 40 {
        return Err(RpcError::new(
            -32000,
            "usage",
            format!(
                "session name {name:?} is too long: {} letters, and 40 are allowed",
                name.len()
            ),
            "use a shorter session name",
        ));
    }
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(RpcError::new(
            -32000,
            "usage",
            format!("session name {name:?} can't be a folder name"),
            "use letters, digits, - _",
        ));
    }
    Ok(name.into())
}

/// `config.toml` as blood-core validates it: a flat table of known keys at
/// the types it expects. A known key with the wrong type or an unknown key
/// fails the whole parse — so the `socket` override is ignored exactly when
/// core's `Config::read` would fail — while a missing or unreadable file
/// means no socket.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct ConfigFile {
    /// Executable and arguments for new shells.
    shell: Option<Vec<String>>,
    /// The core's detach key.
    detach_key: Option<String>,
    /// Seconds a `wait` runs before it checks in.
    wait_timeout: Option<f64>,
    /// `<bc>` notes and parent-agent notes, on or off.
    notes: Option<bool>,
    /// Quiet seconds before a note goes in.
    notes_quiet: Option<f64>,
    /// Size of a terminal nobody is typing in, `COLSxROWS`.
    headless: Option<String>,
    /// Scrollback kept per live terminal, in MB.
    history_mb: Option<f64>,
    /// Where the core listens; `BC_SOCKET` wins over this.
    socket: Option<String>,
    /// Seconds for machine answer/redial timeouts.
    machine_timeout: Option<f64>,
    /// Whether a kept terminal shows the lost screen above its new shell.
    restore_screen: Option<bool>,
    /// Seconds a half-typed message holds up another message.
    draft_wait: Option<f64>,
    /// Whether the core starts as a user service.
    service: Option<bool>,
}

impl ConfigFile {
    /// The same checks blood-core applies before it accepts a settings file.
    fn valid(&self) -> bool {
        let number = |n: Option<f64>| {
            n.is_none_or(|v| v.is_finite() && (0.0..=1_000_000_000.0).contains(&v))
        };
        let positive =
            |n: Option<f64>| n.is_none_or(|v| v.is_finite() && v > 0.0 && v <= 1_000_000_000.0);
        let shell_ok = self
            .shell
            .as_ref()
            .is_none_or(|shell| shell.first().is_some_and(|first| !first.is_empty()));
        let detach_ok = self
            .detach_key
            .as_ref()
            .is_none_or(|key| valid_detach_key(key));
        let headless_ok = self
            .headless
            .as_ref()
            .is_none_or(|size| valid_headless(size));
        let socket_ok = self.socket.as_ref().is_none_or(|s| s.starts_with('/'));
        shell_ok
            && detach_ok
            && headless_ok
            && socket_ok
            && number(self.wait_timeout)
            && number(self.notes_quiet)
            && number(self.history_mb)
            && number(self.draft_wait)
            && positive(self.machine_timeout)
    }
}

/// blood-core accepts `ctrl+` plus a letter or `@ \ ] ^ _`.
fn valid_detach_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    let Some(ch) = lower.strip_prefix("ctrl+") else {
        return false;
    };
    let mut chars = ch.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some(c), None) if c.is_ascii_lowercase() || matches!(c, '@' | '\\' | ']' | '^' | '_')
    )
}

/// blood-core accepts `COLSxROWS` with both sides between 1 and 4096.
fn valid_headless(size: &str) -> bool {
    let Some((cols, rows)) = size.split_once('x') else {
        return false;
    };
    let parse = |s: &str| s.parse::<u16>().ok().filter(|v| (1..=4096).contains(v));
    parse(cols).is_some() && parse(rows).is_some()
}

/// A local core's endpoint: the socket to dial and the paths that chose it.
#[derive(Debug, Clone, PartialEq)]
pub struct Local {
    /// The session this core serves.
    pub session: String,
    /// The client socket, from `BC_SOCKET`, the `socket` config key or the
    /// runtime directory.
    pub socket: PathBuf,
    /// The holder socket beside it; the length check covers its longest name.
    pub holder_socket: PathBuf,
    /// The session state directory.
    pub state: PathBuf,
    /// The config file discovery read.
    pub config: PathBuf,
}

/// A remote core reached over ssh: a validated target and the fixed remote
/// command `bc connect [--session <name>]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    /// The ssh target as the user wrote it (`host`, `user@host`, `ssh://…`,
    /// `[v6]`); passed to ssh as a single argument.
    pub target: String,
    /// The session to reach on that machine.
    pub session: String,
}

/// Where this client can reach a core.
#[derive(Debug, Clone, PartialEq)]
pub enum Endpoint {
    /// A socket on this machine.
    Local(Local),
    /// `ssh <target> bc connect …`.
    Remote(Remote),
    /// `docker exec -i [-u <user>] <container> bc connect …`.
    Docker(Docker),
    /// `ssh <target> "docker exec -i [-u <user>] <container> bc connect …"`.
    SshDocker(SshDocker),
}

impl Endpoint {
    /// Whether this endpoint connects to a remote/container core rather than a
    /// local Unix socket.
    pub fn is_remote(&self) -> bool {
        matches!(self, Self::Remote(_) | Self::Docker(_) | Self::SshDocker(_))
    }

    /// Canonical remote target string for preference keys and `{machine}`
    /// substitution (`None` for local endpoints).
    pub fn remote_target(&self) -> Option<String> {
        match self {
            Self::Local(_) => None,
            Self::Remote(remote) => Some(remote.target.clone()),
            Self::Docker(docker) => Some(docker.display_target()),
            Self::SshDocker(sd) => Some(sd.display_target()),
        }
    }

    /// Transport kind label recorded in privacy-redacted diagnostics.
    pub fn diag_transport(&self) -> &'static str {
        match self {
            Self::Local(_) => "local",
            Self::Remote(_) => "remote",
            Self::Docker(_) => "docker",
            Self::SshDocker(_) => "ssh+docker",
        }
    }

    /// Shared in-negotiation `hello.core.id` pin for endpoints that track
    /// core identity across streams (`ssh+docker://`).
    pub fn core_pin(&self) -> Option<&CorePin> {
        match self {
            Self::SshDocker(sd) => Some(sd.core_pin()),
            Self::Local(_) | Self::Remote(_) | Self::Docker(_) => None,
        }
    }
}

/// The endpoint for a `--session`/`--remote` choice over `env`. A remote
/// target ignores every local socket rule (the session name still applies).
pub fn resolve(
    env: &Env,
    argument: Option<&OsStr>,
    remote_target: Option<&str>,
    platform: &dyn Platform,
) -> Result<Endpoint, RpcError> {
    let session = session(env, argument)?;
    match remote_target {
        Some(target) if target.starts_with("ssh+docker://") => {
            ssh_docker(target, &session).map(Endpoint::SshDocker)
        }
        Some(target) if target.starts_with("docker://") => {
            let context = docker_context(env, platform)?;
            Ok(Endpoint::Docker(Docker {
                context,
                ..docker(target, &session)?
            }))
        }
        Some(target) => remote(target, &session).map(Endpoint::Remote),
        None => local(env, &session, platform).map(Endpoint::Local),
    }
}

/// The local endpoint for `session`, following blood-core's layout:
/// nonempty `BC_SOCKET`, else `socket` in `config.toml`, else
/// `<runtime>/blood-core/<session>/core.sock`, where the runtime root is
/// `XDG_RUNTIME_DIR` and falls back to the state root.
pub fn local(env: &Env, session: &str, platform: &dyn Platform) -> Result<Local, RpcError> {
    let xdg = |var: &str, fallback: PathBuf| {
        get(env, var)
            .filter(|v| !v.is_empty())
            .map_or(fallback, PathBuf::from)
    };
    let home = get(env, "HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let state_home = xdg("XDG_STATE_HOME", home.join(".local/state"));
    let state = state_home.join("blood-core").join(session);
    let config = xdg("XDG_CONFIG_HOME", home.join(".config"))
        .join("blood-core")
        .join("config.toml");

    let chosen = get(env, "BC_SOCKET")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| config_socket(&config, platform));
    let (socket, holder_socket) = match chosen {
        Some(socket) => {
            let holder = beside(&socket, "holder.sock");
            (socket, holder)
        }
        None => {
            let run = get(env, "XDG_RUNTIME_DIR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| state_home.clone());
            let dir = run.join("blood-core").join(session);
            (dir.join("core.sock"), dir.join("holder.sock"))
        }
    };
    // blood-core binds a staged socket inside `<parent>/.bs<8>/s` and keeps
    // `holder.sock` beside the chosen socket; all three must fit.
    let staged = socket.parent().map_or(0, |parent| parent.as_os_str().len()) + 14;
    let longest = staged
        .max(socket.as_os_str().len())
        .max(holder_socket.as_os_str().len());
    if longest > MAX_SOCKET_PATH {
        return Err(RpcError::new(
            -32000,
            "usage",
            format!(
                "the socket path of session {session:?} is too long here: {longest} bytes, and this system allows {MAX_SOCKET_PATH}"
            ),
            "use a shorter session name, or set BC_SOCKET to a shorter path",
        ));
    }
    Ok(Local {
        session: session.into(),
        socket,
        holder_socket,
        state,
        config,
    })
}

/// The file `name` that belongs to the core at `socket`, as blood-core's
/// `session.beside` computes it.
fn beside(socket: &Path, name: &str) -> PathBuf {
    #[cfg(unix)]
    {
        use std::ffi::OsString;
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let bytes = socket.as_os_str().as_bytes();
        let mut out = bytes.to_vec();
        if out.ends_with(b"/core.sock") {
            out.truncate(out.len() - b"core.sock".len());
            out.extend_from_slice(name.as_bytes());
        } else if out.ends_with(b".sock") {
            out.truncate(out.len() - b".sock".len());
            out.push(b'.');
            out.extend_from_slice(name.as_bytes());
        } else {
            out.push(b'.');
            out.extend_from_slice(name.as_bytes());
        }
        PathBuf::from(OsString::from_vec(out))
    }
    #[cfg(not(unix))]
    {
        let text = socket.to_string_lossy();
        let base = if let Some(prefix) = text.strip_suffix("/core.sock") {
            return PathBuf::from(format!("{prefix}/{name}"));
        } else if let Some(prefix) = text.strip_suffix(".sock") {
            format!("{prefix}.{name}")
        } else {
            format!("{text}.{name}")
        };
        PathBuf::from(base)
    }
}

/// The `socket` key from `config.toml`, or `None` on any problem at all —
/// blood-core drops the override when its config file is invalid.
fn config_socket(config: &Path, platform: &dyn Platform) -> Option<PathBuf> {
    let text = platform.read_file(config).ok()?;
    let parsed = toml::from_str::<ConfigFile>(&text).ok()?;
    if !parsed.valid() {
        return None;
    }
    parsed.socket.map(PathBuf::from)
}

/// An ssh target is passed to ssh as one argument: never an option, never
/// two words. `user@host`, `ssh://…`, `[v6]` and alias names are fine; a
/// leading `-` or any whitespace or control character is not.
fn check_target(target: &str) -> Result<(), RpcError> {
    if target.is_empty()
        || target.starts_with('-')
        || target.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(RpcError::new(
            -32000,
            "usage",
            format!("bad ssh target {target:?}"),
            "a host, user@host or ssh alias",
        ));
    }
    Ok(())
}

/// One remote argument as a POSIX shell word: single-quoted, with every `'`
/// closed and reopened (`o'clock` → `'o'\''clock'`). Applied to the session
/// name, the only part of the remote command that varies.
pub(super) fn shell_quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// A remote endpoint for `target`/`session`, or a usage error.
pub fn remote(target: &str, session: &str) -> Result<Remote, RpcError> {
    check_target(target)?;
    Ok(Remote {
        target: target.into(),
        session: session.into(),
    })
}

/// OpenSSH `muxserver_listen` first binds `<ControlPath>.<16-random-chars>`
/// before renaming it into place, consuming 17 extra bytes of `sun_path`.
#[cfg(unix)]
const MUX_TEMP_SUFFIX: usize = 17;

/// The longest expanded Unix `ControlPath` this layer allows:
/// `MAX_SOCKET_PATH - 17` (90 bytes on Linux, 86 on macOS) so OpenSSH's
/// temporary bind path fits inside `sockaddr_un.sun_path`.
#[cfg(unix)]
pub const CONTROL_PATH_MAX: usize = MAX_SOCKET_PATH.saturating_sub(MUX_TEMP_SUFFIX);

/// Whether `dir` is safe to pass verbatim in `-o ControlPath=<dir>/...`
/// without triggering OpenSSH option splitting, quoting errors, `%` token or
/// `${ENV}` variable expansion, or uncontrolled `~` expansion.
#[cfg(unix)]
pub(crate) fn is_safe_control_dir(dir: &Path) -> bool {
    if !dir.is_absolute() {
        return false;
    }
    let Some(s) = dir.to_str() else {
        return false;
    };
    !s.chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '\'' | '"' | '%' | '$'))
}

/// `ControlMaster=auto` + `ControlPath=<dir>/<prefix>%C` + `ControlPersist=600`:
/// the first stream starts a master that every stream to the target
/// rides, and it stays up 10 minutes after the last one ends — without
/// the persist its exit would take the multiplexed streams down with
/// it. Empty off Unix, without a usable safe directory, or when
/// `dir/<prefix>%C` would exceed [`CONTROL_PATH_MAX`].
#[cfg(unix)]
fn control_options(dir: Option<&Path>, prefix: Option<&str>) -> Vec<OsString> {
    use std::os::unix::ffi::OsStrExt;
    /// `%C` expands to this many hash digits in the socket name.
    const HASH: usize = 40;
    let Some(dir) = dir else { return Vec::new() };
    if !is_safe_control_dir(dir) {
        return Vec::new();
    }
    let prefix = prefix.unwrap_or("");
    let expanded = dir
        .as_os_str()
        .as_bytes()
        .len()
        .saturating_add(1)
        .saturating_add(prefix.len())
        .saturating_add(HASH);
    if expanded > CONTROL_PATH_MAX {
        return Vec::new();
    }
    let mut path = OsString::from("ControlPath=");
    path.push(dir.as_os_str());
    path.push("/");
    path.push(prefix);
    path.push("%C");
    vec![
        OsString::from("-o"),
        OsString::from("ControlMaster=auto"),
        OsString::from("-o"),
        path,
        OsString::from("-o"),
        OsString::from("ControlPersist=600"),
    ]
}

#[cfg(not(unix))]
fn control_options(_: Option<&Path>, _: Option<&str>) -> Vec<OsString> {
    Vec::new()
}

/// Common non-interactive ssh options shared by [`Remote`] and `SshDocker`:
/// `-T`, batch mode, connect timeout, keepalives, and optional Unix
/// `ControlMaster=auto` sharing.
pub(super) fn ssh_base_argv(
    control_dir: Option<&Path>,
    control_prefix: Option<&str>,
) -> Vec<OsString> {
    let mut argv = vec![OsString::from("-T")];
    for option in [
        "BatchMode=yes",
        "ConnectTimeout=10",
        "ServerAliveInterval=15",
        "ServerAliveCountMax=4",
    ] {
        argv.push("-o".into());
        argv.push(option.into());
    }
    argv.extend(control_options(control_dir, control_prefix));
    argv
}

impl Remote {
    /// The remote command line ssh executes: `bc connect --session '<name>'`.
    /// The normalized session always goes on the command — including
    /// `default` — so a remote `BC_SESSION` (sent through `SendEnv` or the
    /// login environment) can never silently pick a different core than the
    /// one resolved here.
    pub fn line(&self) -> String {
        format!("bc connect --session {}", shell_quote(&self.session))
    }

    /// The ssh argument vector after the program name. `-T` because the
    /// stream is a pipe, never a terminal; batch mode so ssh fails fast
    /// instead of asking our UI for a password; keepalives so a dead link
    /// closes instead of hanging forever. On Unix a usable `control_dir`
    /// adds the options that share one login per target for 10 minutes
    /// past the last stream (see [`control_options`]). `None` — always
    /// off Unix, for a refused directory or an over-long socket path —
    /// leaves each open its own login; the user's ssh config may still
    /// share it.
    pub fn argv(&self, control_dir: Option<&Path>) -> Vec<OsString> {
        let mut argv = ssh_base_argv(control_dir, None);
        argv.push(self.target.clone().into());
        argv.push(self.line().into());
        argv
    }
}
