//! Lab-only Cline adapter, isolated from the original project's OpenAI provider.
use crate::{
    api::{AiProvider, ProviderError, ProviderResponse, scene_instructions},
    config::AiConfig,
};
use async_trait::async_trait;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    fs::{DirBuilder, OpenOptions},
    io,
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{io::AsyncWriteExt, process::Command, sync::Semaphore};

pub struct ClineProvider;
struct PrivateInput {
    directory: PathBuf,
    job_directory: PathBuf,
}
impl Drop for PrivateInput {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
        let _ = std::fs::remove_dir_all(&self.job_directory);
    }
}

pub(crate) fn create_private_directory(path: &std::path::Path) -> io::Result<()> {
    #[cfg(unix)]
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    #[cfg(not(unix))]
    let builder = DirBuilder::new();
    builder.create(path)?;
    #[cfg(windows)]
    if let Err(error) = restrict_windows_acl(path) {
        let _ = std::fs::remove_dir(path);
        return Err(error);
    }
    Ok(())
}

pub(crate) fn protect_private_directory(path: &std::path::Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return create_private_directory(path);
        }
        Err(error) => return Err(error),
        Ok(metadata) if !metadata.is_dir() || metadata.file_type().is_symlink() => {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Private lab path is not a regular directory",
            ));
        }
        Ok(_) => {}
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(windows)]
    restrict_windows_acl(path)?;
    Ok(())
}

#[cfg(windows)]
fn restrict_windows_acl(path: &std::path::Path) -> io::Result<()> {
    let sid = current_windows_sid()?;
    let permission = format!("*{sid}:(OI)(CI)F");
    let status = std::process::Command::new("icacls.exe")
        .arg(path)
        .args(["/inheritance:r", "/grant:r"])
        .arg(permission)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Could not restrict private lab directory permissions",
        ))
    }
}

#[cfg(windows)]
fn current_windows_sid() -> io::Result<&'static str> {
    static USER_SID: OnceLock<Option<String>> = OnceLock::new();
    USER_SID
        .get_or_init(|| {
            let output = std::process::Command::new("whoami.exe")
                .args(["/user", "/fo", "csv", "/nh"])
                .output()
                .ok()?;
            if !output.status.success() {
                return None;
            }
            let text = String::from_utf8(output.stdout).ok()?;
            let sid = text
                .trim()
                .lines()
                .last()?
                .rsplit(',')
                .next()?
                .trim()
                .trim_matches('"');
            (sid.starts_with("S-1-")
                && sid
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || byte == b'-' || byte == b'S'))
            .then(|| sid.to_owned())
        })
        .as_deref()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Could not determine the current Windows account",
            )
        })
}

fn create_private_file(path: &std::path::Path) -> io::Result<std::fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    options.open(path)
}

fn new_input_id() -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "{}-{timestamp}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    )
}
#[cfg(test)]
mod input_cleanup_tests {
    #[test]
    fn recognizes_group_balance_error_without_reflecting_provider_text() {
        assert_eq!(
            super::provider_error_code(
                "insufficient dedicated balance for this group (private details)"
            ),
            Some("insufficient_group_balance")
        );
        assert_eq!(
            super::provider_error_code("unknown error containing private details"),
            None
        );
    }
    #[test]
    fn private_input_is_removed_for_legacy_and_slot_requests() {
        fn fail(
            directory: std::path::PathBuf,
            job_directory: std::path::PathBuf,
        ) -> Result<(), ()> {
            let _guard = super::PrivateInput {
                directory,
                job_directory,
            };
            Err(())
        }
        let dir = tempfile::tempdir().unwrap();
        for request in ["legacy", "slot"] {
            let private_dir = dir.path().join(request);
            std::fs::create_dir(&private_dir).unwrap();
            let path = private_dir.join("task.json");
            std::fs::write(&path, "private-test-credential").unwrap();
            let config = private_dir.join("cline-config/data/settings");
            std::fs::create_dir_all(&config).unwrap();
            std::fs::write(config.join("providers.json"), "private-test-credential").unwrap();
            let job_dir = dir.path().join(format!("{request}-job"));
            std::fs::create_dir(&job_dir).unwrap();
            std::fs::write(job_dir.join("AGENTS.md"), "private prompt").unwrap();
            std::fs::write(job_dir.join("cline.log"), "private diagnostic").unwrap();
            assert!(fail(private_dir.clone(), job_dir.clone()).is_err());
            assert!(!path.exists());
            assert!(!private_dir.exists());
            assert!(!job_dir.join("AGENTS.md").exists());
            assert!(!job_dir.join("cline.log").exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn private_input_and_credential_files_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let private_dir = dir.path().join("private");
        super::create_private_directory(&private_dir).unwrap();
        let path = private_dir.join("task.json");
        drop(super::create_private_file(&path).unwrap());
        assert_eq!(
            std::fs::metadata(&private_dir)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[cfg(windows)]
    #[test]
    fn private_input_directory_acl_is_limited_to_the_current_account() {
        let dir = tempfile::tempdir().unwrap();
        let private_dir = dir.path().join("private");
        super::create_private_directory(&private_dir).unwrap();
        let acl_file = dir.path().join("acl.txt");
        let output = std::process::Command::new("icacls.exe")
            .arg(&private_dir)
            .arg("/save")
            .arg(&acl_file)
            .output()
            .unwrap();
        assert!(output.status.success());
        let acl_bytes = std::fs::read(acl_file).unwrap();
        let acl_wide: Vec<u16> = acl_bytes
            .chunks_exact(2)
            .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
            .collect();
        let acl = String::from_utf16(&acl_wide).unwrap();
        assert!(acl.contains(super::current_windows_sid().unwrap()), "{acl}");
    }
}
fn provider_error_code(diagnostic: &str) -> Option<&'static str> {
    if diagnostic
        .to_ascii_lowercase()
        .contains("insufficient dedicated balance for this group")
    {
        Some("insufficient_group_balance")
    } else {
        None
    }
}
tokio::task_local! {
    pub(crate) static REQUEST_ID: String;
}
pub async fn progress() -> Result<axum::Json<serde_json::Value>, axum::http::StatusCode> {
    if std::env::var("XINGCHI_CLINE_ENABLED").as_deref() != Ok("1") && !crate::pipeline::enabled() {
        return Err(axum::http::StatusCode::NOT_FOUND);
    }
    let path = if crate::pipeline::enabled() {
        ".lab-runtime/pipeline-progress.json"
    } else {
        ".lab-runtime/progress.json"
    };
    let raw = tokio::fs::read(path)
        .await
        .map_err(|_| axum::http::StatusCode::NOT_FOUND)?;
    let value =
        serde_json::from_slice(&raw).map_err(|_| axum::http::StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(axum::Json(value))
}
fn slot() -> Arc<Semaphore> {
    static SLOT: OnceLock<Arc<Semaphore>> = OnceLock::new();
    SLOT.get_or_init(|| Arc::new(Semaphore::new(1))).clone()
}
#[async_trait]
impl AiProvider for ClineProvider {
    async fn analyze(
        &self,
        config: &AiConfig,
        problem: &str,
    ) -> Result<ProviderResponse, ProviderError> {
        complete(config, scene_instructions(), problem).await
    }
}

pub(crate) async fn complete(
    config: &AiConfig,
    instructions: &str,
    problem: &str,
) -> Result<ProviderResponse, ProviderError> {
    complete_slot(config, instructions, problem, None).await
}
pub(crate) async fn complete_slot(
    config: &AiConfig,
    instructions: &str,
    problem: &str,
    effort: Option<&str>,
) -> Result<ProviderResponse, ProviderError> {
    let _permit = slot()
        .acquire_owned()
        .await
        .map_err(|_| ProviderError::Request("Cline worker unavailable".into()))?;
    let input_root = std::path::Path::new(".lab-runtime/inputs");
    std::fs::create_dir_all(input_root)
        .map_err(|_| ProviderError::Request("Cannot create lab input folder".into()))?;
    let (id, input_dir) = loop {
        let id = new_input_id();
        let input_dir = input_root.join(&id);
        match create_private_directory(&input_dir) {
            Ok(()) => break (id, input_dir),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => {
                return Err(ProviderError::Request(
                    "Cannot create lab input folder".into(),
                ));
            }
        }
    };
    let job_directory = std::path::Path::new(".lab-runtime/jobs").join(&id);
    let _private_input = PrivateInput {
        directory: input_dir.clone(),
        job_directory: job_directory.clone(),
    };
    std::fs::create_dir_all(job_directory.parent().unwrap())
        .map_err(|_| ProviderError::Request("Cannot create lab job folder".into()))?;
    create_private_directory(&job_directory)
        .map_err(|_| ProviderError::Request("Cannot create lab job folder".into()))?;
    let path = input_dir.join("task.json");
    let system = format!(
        "{}\nReturn the complete JSON object as your final answer. Do not use tools or read/write any files. Do not return a summary of JSON; return the JSON itself.",
        instructions
    );
    let request_id = REQUEST_ID.try_with(Clone::clone).unwrap_or_default();
    let provider = effort.map(|effort|serde_json::json!({"XINGCHI_BASE_URL":config.base_url,"XINGCHI_API_KEY":config.api_key,"XINGCHI_MODEL":config.model,"XINGCHI_TIMEOUT_SECONDS":config.timeout_seconds.to_string(),"XINGCHI_REASONING_EFFORT":if effort.is_empty(){"none"}else{effort}}));
    let input = serde_json::json!({"system":system,"prompt":problem,"timeout":config.timeout_seconds.min(600),"requestId":request_id,"provider":provider,"jobId":id});
    let mut file = tokio::fs::File::from_std(
        create_private_file(&path)
            .map_err(|_| ProviderError::Request("Cannot write lab task".into()))?,
    );
    file.write_all(input.to_string().as_bytes())
        .await
        .map_err(|_| ProviderError::Request("Cannot write lab task".into()))?;
    file.flush()
        .await
        .map_err(|_| ProviderError::Request("Cannot flush lab task".into()))?;
    drop(file);
    let mut command = Command::new("node");
    command.arg("lab/bridge.mjs").arg(&path).kill_on_drop(false);
    command.env_clear();
    for name in [
        "PATH",
        "PATHEXT",
        "SYSTEMROOT",
        "WINDIR",
        "COMSPEC",
        "TEMP",
        "TMP",
        "HOME",
        "USERPROFILE",
        "HOMEDRIVE",
        "HOMEPATH",
        "LOCALAPPDATA",
        "APPDATA",
        "LANG",
        "LC_ALL",
    ] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    #[cfg(unix)]
    command.process_group(0);
    let child = command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|_| ProviderError::Request("Cannot start isolated Cline worker".into()))?;
    let mut tree = crate::process_tree::ProcessTree::new(child.id());
    let wait = child.wait_with_output();
    tokio::pin!(wait);
    let result = tokio::time::timeout(
        Duration::from_secs(config.timeout_seconds.min(600) + 30),
        &mut wait,
    )
    .await;
    let output = match result {
        Ok(Ok(output)) => {
            #[cfg(windows)]
            // The worker and its awaited Cline child have exited; do not taskkill a recycled PID.
            tree.disarm();
            output
        }
        Ok(Err(_)) => return Err(ProviderError::Request("Cline worker failed".into())),
        Err(_) => {
            return Err(ProviderError::Timeout);
        }
    };
    if !output.status.success() {
        let mut diagnostic = String::from_utf8_lossy(&output.stderr).into_owned();
        if let Some(key) = config.api_key.as_deref().filter(|key| !key.is_empty()) {
            diagnostic = diagnostic.replace(key, "[REDACTED]");
        }
        let timed_out =
            diagnostic.contains("run timed out") || diagnostic.contains("Cline timed out");
        let provider_code = provider_error_code(&diagnostic);
        if timed_out {
            return Err(ProviderError::Timeout);
        }
        if let Some(code) = provider_code {
            return Err(ProviderError::Request(code.into()));
        }
        return Err(ProviderError::Request(
            "Cline/Xingchi request failed; inspect .lab-runtime job diagnostics".into(),
        ));
    }
    if output.stdout.len() > 400_000 {
        return Err(ProviderError::ResponseTooLarge);
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| ProviderError::Request("Invalid worker envelope".into()))?;
    let content = value
        .get("content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ProviderError::Request("No final Cline JSON".into()))?;
    Ok(ProviderResponse {
        model: config.model.clone(),
        content: content.to_owned(),
    })
}
