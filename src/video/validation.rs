use super::Composition;
use std::{
    collections::VecDeque,
    io::Write,
    process::{Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

pub(super) fn animation(composition: &Composition) -> Result<String, String> {
    static CACHE: Mutex<VecDeque<(Vec<u8>, String)>> = Mutex::new(VecDeque::new());
    static ACTIVE: AtomicUsize = AtomicUsize::new(0);
    let bytes = serde_json::to_vec(composition).map_err(|_| "Invalid video JSON.")?;
    if bytes.len() > 250_000 {
        return Err("Video JSON exceeds 250 KB.".into());
    }
    if let Some((_, animation)) = CACHE.lock().unwrap().iter().find(|(key, _)| key == &bytes) {
        return Ok(animation.clone());
    }
    let mut active = ACTIVE.load(Ordering::Relaxed);
    loop {
        if active >= 8 {
            return Err("Video validation is busy; retry shortly.".into());
        }
        match ACTIVE.compare_exchange_weak(active, active + 1, Ordering::Acquire, Ordering::Relaxed)
        {
            Ok(_) => break,
            Err(current) => active = current,
        }
    }
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) {
            ACTIVE.fetch_sub(1, Ordering::Release);
        }
    }
    let _slot = Slot;
    let mut command = Command::new("node");
    command
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/scripts/video-validate.mjs"
        ))
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for key in ["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    let mut child = command
        .spawn()
        .map_err(|_| "Video validation requires Node and render dependencies.".to_owned())?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let stdout = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut std::io::BufReader::new(stdout), &mut bytes).map(|_| bytes)
    });
    let stderr = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut std::io::BufReader::new(stderr), &mut bytes).map(|_| bytes)
    });
    if child.stdin.take().unwrap().write_all(&bytes).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        let _ = stdout.join();
        let _ = stderr.join();
        return Err("Video validator did not accept the project.".into());
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout.join();
                let _ = stderr.join();
                return Err("Video validation timed out.".into());
            }
        }
    }
    let status = child.wait().map_err(|_| "Video validation failed.")?;
    let stdout = stdout
        .join()
        .map_err(|_| "Video validator output reader failed.")?
        .map_err(|_| "Video validator output could not be read.")?;
    let stderr = stderr
        .join()
        .map_err(|_| "Video validator error reader failed.")?
        .map_err(|_| "Video validator errors could not be read.")?;
    if !status.success() {
        let message = String::from_utf8_lossy(&stderr);
        return Err(format!(
            "Video validation: {}",
            message.chars().take(500).collect::<String>()
        ));
    }
    let value: serde_json::Value =
        serde_json::from_slice(&stdout).map_err(|_| "Invalid video validation result.")?;
    let animation = value["animation"]
        .as_str()
        .ok_or("Missing validated animation.")?
        .to_owned();
    let mut cache = CACHE.lock().unwrap();
    if cache.len() >= 32 {
        cache.pop_front();
    }
    cache.push_back((bytes, animation.clone()));
    Ok(animation)
}
