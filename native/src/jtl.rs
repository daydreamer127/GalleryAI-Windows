// Local, non-interactive Jiangtherapee-to-Leica worker (see jtl/README.md).
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn check_bundle(root: &Path, mode: &str) -> io::Result<()> {
    let mut files = vec![
        "media/python.exe",
        "media/python312.dll",
        "jtl-core/worker.py",
        "jtl-core/core/engine.py",
        "jtl-core/core/assets/bayer.onnx",
        "jtl-core/core/assets/jtl-libraw-win.dll",
        "jtl-core/core/assets/rt_highlights.dll",
        "jtl-core/core/assets/jtl-darkroom-win.dll",
        "jtl-core/core/assets/m9/cal.bin",
        "jtl-core/core/assets/m9/plane.bin",
        "jtl-core/core/assets/m9/observer.npz",
        "jtl-core/core/assets/m9/look-body.bin",
        "jtl-core/core/assets/vivid/model.json",
        "jtl-core/core/assets/vivid/paired.bin",
        "jtl-core/core/assets/vivid/tile.onnx",
        "jtl-core/core/assets/vivid/landscape.onnx",
        "jtl-core/core/assets/vivid/portrait.onnx",
        "jtl-core/core/assets/vivid/portrait_control.onnx",
        "jtl-core/core/assets/vivid/landscape_control.onnx",
        "jtl-core/packages/onnxruntime/capi/onnxruntime.dll",
    ];
    match mode {
        "vivid" => {}
        "m9" | "m10r" => files.push("jtl-core/core/assets/jtl-spectral-raw-win.dll"),
        _ => return Err(io::Error::other("未知 JTL 模式")),
    }
    if mode == "m10r" {
        files.extend([
            "jtl-core/core/assets/m10r/M10R_cc.npz",
            "jtl-core/core/assets/m10r/M10R_color.npz",
            "jtl-core/core/assets/m10r/M10R-meter.exe",
            "jtl-core/core/assets/m10r/unicorn.dll",
        ]);
    }
    for name in files {
        if !root
            .join(name)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
        {
            return Err(io::Error::other(format!(
                "JTL 缺少 {name}，请检查内置算法与模型"
            )));
        }
    }
    if !fs::read_to_string(root.join("jtl-core/worker.py"))?.contains("--serve") {
        return Err(io::Error::other(
            "JTL 组件版本过旧，请同步更新 jtl-core/worker.py",
        ));
    }
    Ok(())
}

pub fn check(mode: &str) -> io::Result<()> {
    check_bundle(&std::env::current_exe()?.with_file_name(""), mode)
}

struct Worker {
    child: std::process::Child,
    input: std::process::ChildStdin,
    output: std::process::ChildStdout,
    log: fs::File,
    last: Instant,
    _dir: tempfile::TempDir,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn read_frame(reader: &mut impl Read) -> io::Result<image::DynamicImage> {
    let mut header = [0u8; 12];
    reader.read_exact(&mut header)?;
    let width = u32::from_le_bytes(header[4..8].try_into().unwrap());
    let height = u32::from_le_bytes(header[8..12].try_into().unwrap());
    if &header[..4] == b"ERR2" && width <= 4096 {
        let mut msg = vec![0; width as usize];
        reader.read_exact(&mut msg)?;
        return Err(io::Error::other(format!(
            "JTL · {}",
            String::from_utf8_lossy(&msg)
        )));
    }
    let pixels = u64::from(width) * u64::from(height);
    if &header[..4] != b"RGB2" || !(1..=110_000_000).contains(&pixels) {
        return Err(io::Error::other("JTL 帧头无效，请同步更新 jtl-core"));
    }
    let mut data = Vec::<u16>::new();
    let len = pixels as usize * 3;
    data.try_reserve_exact(len).map_err(io::Error::other)?;
    data.resize(len, 0);
    reader.read_exact(bytemuck::cast_slice_mut(&mut data))?;
    #[cfg(target_endian = "big")]
    data.iter_mut().for_each(|v| *v = u16::from_le(*v));
    let rgb = image::ImageBuffer::from_raw(width, height, data)
        .ok_or_else(|| io::Error::other("JTL 图像尺寸异常"))?;
    Ok(image::DynamicImage::ImageRgb16(rgb))
}

impl Worker {
    fn start(root: &Path) -> io::Result<Self> {
        let work = tempfile::Builder::new().prefix("gallery-jtl-").tempdir()?;
        let log = tempfile::tempfile()?;
        let mut cmd = Command::new(root.join("media/python.exe"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .current_dir(work.path())
            .env("TEMP", work.path())
            .env("TMP", work.path())
            .env("TMPDIR", work.path())
            .args(["-I", "-B", "-X", "utf8"])
            .arg(root.join("jtl-core/worker.py"))
            .arg("--serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log.try_clone()?)
            .spawn()
            .map_err(|e| io::Error::other(format!("JTL 无法启动 · {e}")))?;
        Ok(Self {
            input: child.stdin.take().unwrap(),
            output: child.stdout.take().unwrap(),
            child,
            log,
            last: Instant::now(),
            _dir: work,
        })
    }

    fn exchange(&mut self, json: &[u8]) -> io::Result<image::DynamicImage> {
        let start = Instant::now();
        self.log.set_len(0)?;
        self.log.seek(SeekFrom::Start(0))?;
        let input = &mut self.input;
        let output = &mut self.output;
        let child = &mut self.child;
        let result = std::thread::scope(|scope| {
            let transfer = scope.spawn(move || {
                input.write_all(json)?;
                input.write_all(b"\n")?;
                input.flush()?;
                read_frame(output)
            });
            while !transfer.is_finished() {
                if let Err(reason) = crate::job::check().and_then(|_| {
                    if start.elapsed() >= Duration::from_secs(900) {
                        Err(io::Error::new(io::ErrorKind::TimedOut, "JTL 显影超时"))
                    } else {
                        Ok(())
                    }
                }) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(reason);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            transfer
                .join()
                .map_err(|_| io::Error::other("JTL 数据传输中断"))?
        });
        self.last = Instant::now();
        if result.as_ref().is_err_and(|e| {
            matches!(
                e.kind(),
                io::ErrorKind::BrokenPipe | io::ErrorKind::UnexpectedEof
            )
        }) {
            let _ = self.child.kill();
            let status = self.child.wait()?;
            let offset = self.log.metadata()?.len().saturating_sub(4096);
            self.log.seek(SeekFrom::Start(offset))?;
            let mut buf = Vec::new();
            (&mut self.log).take(4096).read_to_end(&mut buf)?;
            let text = String::from_utf8_lossy(&buf);
            let reason =
                text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(
                    match status.code().map(|x| x as u32) {
                        Some(0xc0000135) => "找不到运行库，请检查完整解压及 VC++ x64 运行库",
                        Some(0xc000001d) => "当前 CPU 不支持运行所需指令",
                        _ => "请检查输入格式、可用内存和 JTL 运行库",
                    },
                );
            return Err(io::Error::other(format!(
                "JTL {status} · {}",
                reason.chars().take(220).collect::<String>()
            )));
        }
        result
    }
}

pub fn render(
    path: &Path,
    mode: &str,
    preview: bool,
    settings: &crate::controls::Settings,
) -> io::Result<image::DynamicImage> {
    use std::sync::{Mutex, Once};
    static WORKER: Mutex<Option<Worker>> = Mutex::new(None);
    static REAPER: Once = Once::new();
    crate::job::check()?;
    let root = std::env::current_exe()?.with_file_name("");
    check_bundle(&root, mode)?;
    let req = serde_json::json!({"path":std::path::absolute(path)?,"mode":mode,
        "operation":if preview{"preview"}else{"export"},"settings":settings.0});
    let json = serde_json::to_vec(&req)?;
    if json.len() >= 65536 {
        return Err(io::Error::other("JTL 参数过长"));
    }
    REAPER.call_once(|| {
        std::thread::spawn(|| {
            loop {
                std::thread::sleep(Duration::from_secs(10));
                if let Ok(mut slot) = WORKER.try_lock()
                    && slot
                        .as_ref()
                        .is_some_and(|p| p.last.elapsed() >= Duration::from_secs(120))
                {
                    slot.take();
                }
            }
        });
    });
    let mut slot = WORKER
        .lock()
        .map_err(|_| io::Error::other("JTL 会话异常"))?;
    crate::job::check()?;
    if slot
        .as_mut()
        .is_some_and(|w| !matches!(w.child.try_wait(), Ok(None)))
    {
        slot.take();
    }
    if slot.is_none() {
        *slot = Some(Worker::start(&root)?);
    }
    let result = slot.as_mut().unwrap().exchange(&json);
    if result.is_err() {
        slot.take();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_runtime_has_actionable_error() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let err = check_bundle(dir.path(), "vivid").unwrap_err();
        assert!(err.to_string().contains("media/python.exe"));
        assert!(
            check_bundle(dir.path(), "unknown")
                .unwrap_err()
                .to_string()
                .contains("未知")
        );
        Ok(())
    }
}

#[test]
fn rgb16_transport() {
    let data = b"RGB2\x01\0\0\0\x01\0\0\0\x34\x12\0\0\xff\xff";
    let frame = read_frame(&mut &data[..]).unwrap();
    assert_eq!(frame.as_rgb16().unwrap().as_raw(), &[0x1234, 0, 65535]);
    assert!(read_frame(&mut &data[..17]).is_err());
    assert!(read_frame(&mut &b"RGB2\xff\xff\xff\xff\x01\0\0\0"[..]).is_err());
    let err = read_frame(&mut &b"ERR2\x03\0\0\0\0\0\0\0bad"[..]).unwrap_err();
    assert!(err.to_string().contains("bad"));
}
