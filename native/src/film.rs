// Single-job local renderer. No paths or process arguments come from the web page.
use std::{
    io::{self, Read},
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};
use tiny_http::{Header, Method, Request, Response};

static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static RENDER: std::sync::Mutex<()> = std::sync::Mutex::new(());
struct Slot;
impl Drop for Slot {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::Release);
    }
}

static JVM: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);
fn hide(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}
fn decoder(req: &mut Request, dir: &std::path::Path, mode: &str) -> io::Result<Vec<u8>> {
    if !matches!(mode, "sensor" | "camera" | "auto") {
        return Err(io::Error::other("RAW 模式无效"));
    }
    let mut cmd = Command::new(dir.join(if cfg!(windows) { "raw.exe" } else { "raw" }));
    hide(&mut cmd);
    let mut child = cmd
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let sent = io::copy(req.as_reader(), &mut child.stdin.take().unwrap());
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "LibRaw {:?} · {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(180)
                .collect::<String>()
        )));
    }
    sent?;
    Ok(output.stdout)
}

fn dispatch(
    child: &mut std::process::Child,
    req: &mut Request,
) -> io::Result<Result<Vec<u8>, String>> {
    use std::io::Write;
    let size = req.body_length().unwrap() as u32;
    let pipe = child.stdin.as_mut().unwrap();
    pipe.write_all(&size.to_be_bytes())?;
    if io::copy(req.as_reader(), pipe)? != size as u64 {
        return Err(io::Error::other("显影数据不完整"));
    }
    pipe.flush()?;
    let stream = child.stdout.as_mut().unwrap();
    let mut header = [0; 4];
    stream.read_exact(&mut header)?;
    let n = i32::from_be_bytes(header);
    if !(-4096..=1_020_000_000).contains(&n) || n == 0 {
        return Err(io::Error::other("显影响应异常"));
    }
    let mut data = vec![0u8; n.unsigned_abs() as usize];
    stream.read_exact(&mut data)?;
    if n < 0 {
        return Ok(Err(String::from_utf8_lossy(&data).into_owned()));
    }
    Ok(Ok(data))
}
fn run(req: &mut Request) -> io::Result<Vec<u8>> {
    let dir = std::env::current_exe()?.parent().unwrap().join("film");
    if let Some(header) = req.headers().iter().find(|h| h.field.equiv("X-JTL")) {
        let spec = header.value.as_str().to_owned();
        return crate::jtl::render(req, &spec);
    }
    if let Some(header) = req.headers().iter().find(|h| h.field.equiv("X-Raw")) {
        let mode = header.value.as_str().to_owned();
        return decoder(req, &dir, &mode);
    }
    let mut slot = JVM.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(child) = slot.as_mut() {
        if child.try_wait()?.is_some() {
            *slot = None
        }
    }
    if slot.is_none() {
        #[cfg(windows)]
        let mut cmd = Command::new(dir.join("runtime/bin/java.exe"));
        #[cfg(not(windows))]
        let mut cmd = Command::new("java");
        hide(&mut cmd);
        *slot = Some(
            cmd.current_dir(dir)
                .args([
                    "-Xmx4g",
                    "-Djava.awt.headless=true",
                    "-Dfile.encoding=UTF-8",
                    "-jar",
                    "film.jar",
                    "worker",
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()?,
        );
    }
    let child = slot.as_mut().unwrap();
    match dispatch(child, req) {
        Ok(result) => result.map_err(io::Error::other),
        Err(err) => {
            let _ = child.kill();
            let _ = child.wait();
            *slot = None;
            Err(err)
        }
    }
}
pub fn handle(mut req: Request, host: &str) {
    let matches = |name: &'static str, value: &str| {
        req.headers()
            .iter()
            .any(|h| h.field.equiv(name) && h.value.as_str() == value)
    };
    if req.method() != &Method::Post
        || !matches("Host", host)
        || !matches("Origin", &format!("http://{host}"))
        || !matches("Content-Type", "application/octet-stream")
        || !matches("X-GalleryAI", "film-v1")
        || !matches!(req.body_length(), Some(32..=550_000_000))
    {
        let _ = req.respond(Response::empty(403));
        return;
    }
    let slot = Slot;
    if ACTIVE.fetch_add(1, Ordering::AcqRel) >= 5 {
        let _ =
            req.respond(Response::from_string("请等待上一张照片完成显影").with_status_code(409));
        return;
    }
    std::thread::spawn(move || {
        let _slot = slot;
        let _guard = RENDER.lock().unwrap_or_else(|err| err.into_inner());
        let response = match run(&mut req) {
            Ok(bytes) => Response::from_data(bytes),
            Err(e) => Response::from_string(e.to_string()).with_status_code(422),
        };
        drop(_guard);
        let _ = req.respond(
            response.with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()),
        );
    });
}
