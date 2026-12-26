//! Endpoint discovery and remote-command tests: a table of injected
//! environments against a fake filesystem. Nothing here reads the real
//! environment, config or runtime dir, and nothing connects.

#[cfg(unix)]
use blood_proto::endpoint::CONTROL_PATH_MAX;
use blood_proto::endpoint::{Endpoint, MAX_SOCKET_PATH, Platform, remote, resolve, session};
use blood_proto::jsonrpc::RpcError;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

/// The filesystem discovery may ask about: which paths are directories, what
/// `config.toml` contains. Everything else is `NotFound`.
#[derive(Default)]
struct Fake {
    dirs: Vec<PathBuf>,
    files: BTreeMap<PathBuf, String>,
}

impl Platform for Fake {
    fn run_user_dir(&self) -> Option<PathBuf> {
        let path = PathBuf::from("/run/user/4242");
        self.dirs.contains(&path).then_some(path)
    }
    fn read_file(&self, path: &Path) -> io::Result<String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }
}

fn mk_env(pairs: &[(&str, &str)]) -> blood_proto::endpoint::Env {
    pairs
        .iter()
        .map(|(k, v)| (OsString::from(k), OsString::from(v)))
        .collect()
}

fn resolve_local(
    env: &blood_proto::endpoint::Env,
    arg: Option<&OsStr>,
    platform: &dyn Platform,
) -> PathBuf {
    match resolve(env, arg, None, platform).unwrap() {
        Endpoint::Local(l) => l.socket,
        Endpoint::Remote(_) | Endpoint::Docker(_) | Endpoint::SshDocker(_) => {
            panic!("expected local")
        }
    }
}

#[test]
fn session_trim_default_and_override() {
    let empty = mk_env(&[]);
    assert_eq!(session(&empty, None).unwrap(), "default");
    assert_eq!(
        session(&mk_env(&[("BC_SESSION", "  ")]), None).unwrap(),
        "default"
    );
    assert_eq!(
        session(&mk_env(&[("BC_SESSION", "work")]), None).unwrap(),
        "work"
    );
    assert_eq!(
        session(&mk_env(&[("BC_SESSION", "smoke ")]), None).unwrap(),
        "smoke",
        "cmd's set keeps the space"
    );
    assert_eq!(
        session(&mk_env(&[("BC_SESSION", "MyTest")]), None).unwrap(),
        "MyTest"
    );
    // --session wins over BC_SESSION.
    assert_eq!(
        session(
            &mk_env(&[("BC_SESSION", "env-session")]),
            Some(OsStr::new("arg-session"))
        )
        .unwrap(),
        "arg-session"
    );
    // Names blood-core cannot use are refused.
    for bad in ["a/b", r"a\b", "a:b", "..", ".", "a\tb", "a.b", "a b"] {
        assert!(session(&empty, Some(OsStr::new(bad))).is_err(), "{bad:?}");
    }
    assert!(session(&empty, Some(OsStr::new(&"a".repeat(41)))).is_err());
}

#[test]
fn hc_socket_wins_over_everything() {
    let platform = Fake {
        dirs: vec![PathBuf::from("/run/user/4242")],
        ..Fake::default()
    };
    let e = mk_env(&[
        ("HOME", "/home/user"),
        ("XDG_RUNTIME_DIR", "/run/user/4242"),
        ("BC_SOCKET", "/tmp/custom.sock"),
    ]);
    assert_eq!(
        resolve_local(&e, None, &platform),
        PathBuf::from("/tmp/custom.sock")
    );
    // An empty BC_SOCKET is ignored, like core.
    let e = mk_env(&[("XDG_RUNTIME_DIR", "/run/user/4242"), ("BC_SOCKET", "")]);
    assert_eq!(
        resolve_local(&e, None, &platform),
        PathBuf::from("/run/user/4242/blood-core/default/core.sock")
    );
}

#[test]
fn config_socket_beats_runtime_and_broken_config_falls_back() {
    let dirs = vec![PathBuf::from("/run/user/4242")];
    let config_dir = PathBuf::from("/home/user/.config/blood-core");
    // A valid socket key wins over the runtime dir.
    let platform = Fake {
        dirs: dirs.clone(),
        files: [(
            config_dir.join("config.toml"),
            "socket = \"/var/run/bc.sock\"\n".into(),
        )]
        .into(),
    };
    let e = mk_env(&[
        ("HOME", "/home/user"),
        ("XDG_RUNTIME_DIR", "/run/user/4242"),
    ]);
    assert_eq!(
        resolve_local(&e, None, &platform),
        PathBuf::from("/var/run/bc.sock")
    );
    // Garbage TOML is ignored for endpoint purposes.
    let platform = Fake {
        dirs,
        files: [(config_dir.join("config.toml"), "not [[toml".into())].into(),
    };
    assert_eq!(
        resolve_local(&e, None, &platform),
        PathBuf::from("/run/user/4242/blood-core/default/core.sock")
    );
}

#[test]
fn semantically_invalid_config_drops_the_socket_like_core() {
    let dirs = vec![PathBuf::from("/run/user/4242")];
    let config_dir = PathBuf::from("/home/user/.config/blood-core");
    let e = mk_env(&[
        ("HOME", "/home/user"),
        ("XDG_RUNTIME_DIR", "/run/user/4242"),
    ]);
    let fallback = PathBuf::from("/run/user/4242/blood-core/default/core.sock");
    // A known field with the wrong type fails core's Config::load, so core
    // ignores the socket override too — we must parse the same shape.
    for config in [
        "notes = \"oops\"\nsocket = \"/var/run/bc.sock\"\n",
        "shell = \"nu\"\nsocket = \"/var/run/bc.sock\"\n",
    ] {
        let platform = Fake {
            dirs: dirs.clone(),
            files: [(config_dir.join("config.toml"), config.into())].into(),
        };
        assert_eq!(
            resolve_local(&e, None, &platform),
            fallback,
            "{config:?} must fail validation and drop the socket"
        );
    }
    // blood-core rejects a key it does not know, so the socket override
    // is dropped too.
    let platform = Fake {
        dirs,
        files: [(
            config_dir.join("config.toml"),
            "future_key = true\nsocket = \"/var/run/bc.sock\"\n".into(),
        )]
        .into(),
    };
    assert_eq!(resolve_local(&e, None, &platform), fallback);
}

#[test]
fn runtime_fallbacks_in_order() {
    let home_env = mk_env(&[("HOME", "/home/user")]);
    // 1. XDG_RUNTIME_DIR/blood-core/<session>/core.sock
    let socket = resolve_local(
        &mk_env(&[("XDG_RUNTIME_DIR", "/tmp/xrt"), ("HOME", "/home/user")]),
        None,
        &Fake::default(),
    );
    assert_eq!(
        socket,
        PathBuf::from("/tmp/xrt/blood-core/default/core.sock")
    );
    // 2. The state root under XDG_STATE_HOME when there is no runtime dir.
    let e = mk_env(&[("XDG_STATE_HOME", "/tmp/state"), ("HOME", "/home/user")]);
    assert_eq!(
        resolve_local(&e, None, &Fake::default()),
        PathBuf::from("/tmp/state/blood-core/default/core.sock")
    );
    // 3. HOME/.local/state as the last resort; missing HOME reads as "/"
    assert_eq!(
        resolve_local(&home_env, None, &Fake::default()),
        PathBuf::from("/home/user/.local/state/blood-core/default/core.sock")
    );
    assert_eq!(
        resolve_local(&mk_env(&[]), None, &Fake::default()),
        PathBuf::from("/.local/state/blood-core/default/core.sock")
    );
    // The session name reaches the socket folder.
    assert_eq!(
        resolve_local(
            &mk_env(&[("XDG_RUNTIME_DIR", "/tmp/xrt")]),
            Some(OsStr::new("acme")),
            &Fake::default()
        ),
        PathBuf::from("/tmp/xrt/blood-core/acme/core.sock")
    );
}

#[test]
fn holder_socket_and_path_length() {
    // Holder sits beside the chosen socket: `/core.sock` maps to
    // `holder.sock` in the same folder, other `.sock` paths keep a prefix.
    let platform = Fake::default();
    let e = mk_env(&[("BC_SOCKET", "/tmp/s.sock")]);
    let Endpoint::Local(l) = resolve(&e, None, None, &platform).unwrap() else {
        panic!("expected local");
    };
    assert_eq!(l.holder_socket, PathBuf::from("/tmp/s.holder.sock"));
    let e = mk_env(&[("BC_SOCKET", "/tmp/x/core.sock")]);
    let Endpoint::Local(l) = resolve(&e, None, None, &platform).unwrap() else {
        panic!("expected local");
    };
    assert_eq!(l.holder_socket, PathBuf::from("/tmp/x/holder.sock"));
    // A path that leaves no room for the staged bind fails as usage.
    let long_socket = format!("/tmp/{}.sock", "a".repeat(MAX_SOCKET_PATH));
    let e = mk_env(&[("BC_SOCKET", long_socket.as_str())]);
    let err = resolve(&e, None, None, &platform).unwrap_err();
    assert_eq!(err.kind(), Some("usage"));
}

#[cfg(unix)]
#[test]
fn non_utf8_env_values_are_preserved() {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let mut env = mk_env(&[]);
    env.insert(
        OsString::from("BC_SOCKET"),
        OsString::from_vec(b"/tmp/bad\xff.sock".to_vec()),
    );
    let Endpoint::Local(l) = resolve(&env, None, None, &Fake::default()).unwrap() else {
        panic!("expected local");
    };
    assert_eq!(l.socket.as_os_str().as_bytes(), b"/tmp/bad\xff.sock");
}

#[test]
fn remote_target_validation() {
    for good in [
        "host-b",
        "alice@host-b",
        "alice@host-b:2222",
        "ssh://alice@host-b:2222",
        "[2001:db8::1]",
        "alice@[2001:db8::1]",
        "my-alias",
    ] {
        assert!(remote(good, "default").is_ok(), "{good:?}");
    }
    for bad in [
        "",
        "-oProxyCommand=evil",
        "-J jump",
        "two words",
        "tab\ttarget",
        "new\nline",
    ] {
        assert!(remote(bad, "default").is_err(), "{bad:?}");
    }
    // A remote endpoint skips all local rules.
    let e = mk_env(&[
        ("BC_SOCKET", "/tmp/ignored.sock"),
        ("XDG_RUNTIME_DIR", "/tmp/ignored"),
    ]);
    let Endpoint::Remote(r) = resolve(&e, None, Some("host-b"), &Fake::default()).unwrap() else {
        panic!("expected remote");
    };
    assert_eq!(r.target, "host-b");
}

#[test]
fn remote_line_and_quoting() {
    // The normalized session always reaches the remote command, so a remote
    // BC_SESSION can never silently pick a different core.
    assert_eq!(
        remote("host-b", "default").unwrap().line(),
        "bc connect --session 'default'"
    );
    assert_eq!(
        remote("host-b", "work").unwrap().line(),
        "bc connect --session 'work'"
    );
    assert_eq!(
        remote("host-b", "my work").unwrap().line(),
        "bc connect --session 'my work'",
        "spaces stay inside one quoted word"
    );
    assert_eq!(
        remote("host-b", "o'clock").unwrap().line(),
        r"bc connect --session 'o'\''clock'",
        "an apostrophe is closed, escaped, reopened"
    );
    assert_eq!(
        remote("host-b", "a$(id)").unwrap().line(),
        "bc connect --session 'a$(id)'",
        "metacharacters stay literal inside quotes"
    );
}

#[test]
fn explicit_default_session_survives_remote_resolution() {
    // An explicit `--session default` must pin the remote session too:
    // the remote environment is outside this layer's control.
    for arg in ["default"].into_iter().map(Some).chain([None]) {
        let Endpoint::Remote(r) = resolve(
            &mk_env(&[]),
            arg.map(OsStr::new),
            Some("host-b"),
            &Fake::default(),
        )
        .unwrap() else {
            panic!("expected remote");
        };
        assert_eq!(r.line(), "bc connect --session 'default'");
    }
}

#[test]
fn remote_argv_is_batch_piped_and_unshellable() {
    // No usable control directory: each open stays its own login.
    let argv = remote("alice@host-b", "work").unwrap().argv(None);
    let argv: Vec<&OsStr> = argv.iter().map(OsString::as_os_str).collect();
    assert_eq!(
        argv,
        [
            OsStr::new("-T"),
            OsStr::new("-o"),
            OsStr::new("BatchMode=yes"),
            OsStr::new("-o"),
            OsStr::new("ConnectTimeout=10"),
            OsStr::new("-o"),
            OsStr::new("ServerAliveInterval=15"),
            OsStr::new("-o"),
            OsStr::new("ServerAliveCountMax=4"),
            OsStr::new("alice@host-b"),
            OsStr::new("bc connect --session 'work'"),
        ]
    );
    // The remote line is one argument; no local shell ever sees it.
}

#[cfg(unix)]
#[test]
fn remote_argv_shares_one_login_under_a_control_dir() {
    let dir = PathBuf::from("/run/user/4242/blood-tui-ssh");
    let argv = remote("alice@host-b", "work").unwrap().argv(Some(&dir));
    let argv: Vec<&OsStr> = argv.iter().map(OsString::as_os_str).collect();
    assert_eq!(
        argv,
        [
            OsStr::new("-T"),
            OsStr::new("-o"),
            OsStr::new("BatchMode=yes"),
            OsStr::new("-o"),
            OsStr::new("ConnectTimeout=10"),
            OsStr::new("-o"),
            OsStr::new("ServerAliveInterval=15"),
            OsStr::new("-o"),
            OsStr::new("ServerAliveCountMax=4"),
            OsStr::new("-o"),
            OsStr::new("ControlMaster=auto"),
            OsStr::new("-o"),
            OsStr::new("ControlPath=/run/user/4242/blood-tui-ssh/%C"),
            OsStr::new("-o"),
            OsStr::new("ControlPersist=600"),
            OsStr::new("alice@host-b"),
            OsStr::new("bc connect --session 'work'"),
        ]
    );
}

#[cfg(unix)]
#[test]
fn remote_argv_drops_control_options_for_an_unusable_or_long_dir() {
    use std::os::unix::ffi::OsStrExt;

    assert_eq!(CONTROL_PATH_MAX, MAX_SOCKET_PATH - 17);

    let no_control = |argv: Vec<OsString>| {
        assert!(
            argv.iter()
                .all(|a| !a.to_string_lossy().starts_with("Control")),
            "{argv:?}"
        );
    };
    let r = remote("host-b", "default").unwrap();
    // An unusable dir comes in as None: every open is its own login.
    no_control(r.argv(None));
    // `dir/%C` must fit `CONTROL_PATH_MAX` (`MAX_SOCKET_PATH - 17`):
    // %C expands to a 40-byte hash, so `max_dir = CONTROL_PATH_MAX - 1 - 40`.
    let max_dir = CONTROL_PATH_MAX - 1 - 40;
    let fits = PathBuf::from(format!("/{}", "d".repeat(max_dir - 1)));
    assert_eq!(fits.as_os_str().as_bytes().len(), max_dir);
    let argv = r.argv(Some(&fits));
    assert!(
        argv.iter()
            .any(|a| a.to_string_lossy().starts_with("ControlPath=")),
        "{argv:?}"
    );
    let too_long = PathBuf::from(format!("/{}", "d".repeat(max_dir)));
    assert_eq!(too_long.as_os_str().as_bytes().len(), max_dir + 1);
    no_control(r.argv(Some(&too_long)));

    // Unsafe or non-absolute control directories omit all blood-tui control options.
    let unsafe_dirs = [
        "",
        "rel/dir",
        "./rel",
        "~/hc-ctrl",
        "/tmp/my dir",
        "/tmp/my\tdir",
        "/tmp/my\ndir",
        "/tmp/my\u{00A0}dir",
        "/tmp/a'b",
        "/tmp/a\"b",
        "/tmp/rt%C",
        "/tmp/100%",
        "/tmp/${HOME}",
        "/tmp/$foo",
        "/tmp/ctrl\x07dir",
        "/tmp/ctrl\x7fdir",
    ];
    for bad in unsafe_dirs {
        no_control(r.argv(Some(Path::new(bad))));
    }
    let non_utf8 = Path::new(OsStr::from_bytes(b"/tmp/bad\xffdir"));
    no_control(r.argv(Some(non_utf8)));
}

#[test]
fn resolve_errors_keep_kind_and_hint() {
    let e = mk_env(&[]);
    let err: RpcError = resolve(&e, Some(OsStr::new("a/b")), None, &Fake::default()).unwrap_err();
    assert_eq!(err.kind(), Some("usage"));
    assert!(!err.hint().unwrap_or_default().is_empty());
}
