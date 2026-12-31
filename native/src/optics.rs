// SPDX-License-Identifier: GPL-3.0-or-later
// Local RGB16 filter client. No interpreter or engine code linked into GPUI.
use std::{
    io::{self, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Mutex,
};

fn directory() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("optics"))
}
pub fn available() -> bool {
    cfg!(windows)
        && directory().is_ok_and(|p| {
            [
                "filter.py",
                "render.py",
                "calibration.py",
                "pipeline.py",
                "profiles.py",
                "parameters.json",
                "runtime/python.exe",
                "runtime/python312.dll",
                "upstream/anycam/cli.py",
            ]
            .iter()
            .all(|f| p.join(f).is_file())
        })
}

struct Filter(Child, Option<u64>, bool);
impl Drop for Filter {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Filter {
    fn start() -> io::Result<Self> {
        let dir = directory()?;
        let mut cmd = Command::new(dir.join("runtime/python.exe"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        // Older portable installs accept only complete RGB1 packets.
        let supports_drafts =
            std::fs::read_to_string(dir.join("filter.py")).is_ok_and(|s| s.contains("draft_id"));
        cmd.current_dir(dir)
            .args(["-I", "-B", "-u", "filter.py"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map(|child| Self(child, None, supports_drafts))
    }
    fn exchange(
        &mut self,
        meta: &[u8],
        rgb: &[u8],
        size: usize,
    ) -> io::Result<Result<Vec<u8>, String>> {
        let input = self.0.stdin.as_mut().unwrap();
        input.write_all(b"RGB1")?;
        input.write_all(&(meta.len() as u32).to_le_bytes())?;
        input.write_all(&(rgb.len() as u64).to_le_bytes())?;
        input.write_all(meta)?;
        input.write_all(rgb)?;
        input.flush()?;
        let output = self.0.stdout.as_mut().unwrap();
        let mut header = [0; 12];
        output.read_exact(&mut header)?;
        let n = u64::from_le_bytes(header[4..].try_into().unwrap());
        if matches!(&header[..4], b"ERR1" | b"DRF1") && n <= 4096 {
            let mut message = vec![0; n as usize];
            output.read_exact(&mut message)?;
            let message = String::from_utf8_lossy(&message).into_owned();
            if &header[..4] == b"DRF1" {
                return Ok(Err(message));
            }
            return Err(io::Error::other(message));
        }
        if &header[..4] != b"RGB1" || n != size as u64 {
            return Err(io::Error::other("显影返回格式或长度错误"));
        }
        let mut result = Vec::new();
        result
            .try_reserve_exact(size)
            .map_err(|_| io::Error::other("显影输出内存不足"))?;
        result.resize(size, 0u8);
        output.read_exact(&mut result)?;
        Ok(Ok(result))
    }
}

pub fn run(req: &serde_json::Value, rgb: &[u8], map_len: usize) -> io::Result<Vec<u8>> {
    static SESSION: Mutex<Option<Filter>> = Mutex::new(None);
    let meta = serde_json::to_vec(req)?;
    if meta.len() > 1048576 || rgb.len() > 660000000 || map_len > 82500000 {
        return Err(io::Error::other("显影输入过大"));
    }
    let mut session = SESSION
        .lock()
        .map_err(|_| io::Error::other("显影会话异常"))?;
    if session
        .as_mut()
        .is_some_and(|f| !matches!(f.0.try_wait(), Ok(None)))
    {
        session.take();
    }
    if session.is_none() {
        *session = Some(Filter::start()?);
    }
    crate::job::check()?;
    let filter = session.as_mut().unwrap();
    let id = req.get("draft_id").and_then(|v| v.as_u64());
    let payload = if filter.2 && id.is_some() && id == filter.1 {
        &[][..]
    } else {
        rgb
    };
    let result = filter.exchange(&meta, payload, rgb.len() + map_len);
    if id.is_some() && result.is_ok() {
        filter.1 = id;
    }
    if result.is_err() {
        session.take();
    }
    result?.map_err(io::Error::other)
}

// Keep startup and rendering independent of network availability.
pub fn prepare_resources() {
    if !available() {
        return;
    }
    std::thread::spawn(|| {
        let Ok(dir) = directory() else { return };
        let mut cmd = Command::new(dir.join("runtime/python.exe"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let _ = cmd
            .current_dir(dir)
            .args(["-I", "-B", "-X", "utf8", "vendor_assets.py"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}
