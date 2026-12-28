// Jiangtherapee-to-Leica 1.3.4, app.py / render_pair.py public batch modes.
// Inputs are anonymous copies. No user paths, commands, or arbitrary flags.
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const EXE: &str = "Jiangtherapee-to-Leica-1.3.4-Windows-x64.exe";

fn check_bundle(root: &std::path::Path, mode: &str) -> io::Result<()> {
    let resource = match mode {
        "m9" => "assets/m9/cal.bin",
        "m10r" => "assets/m10r/M10R-meter.exe",
        "vivid" => "assets/vivid/model.json",
        _ => return Err(io::Error::other("未知 JTL 模式")),
    };
    for name in [
        EXE,
        "_internal/python310.dll",
        "_internal/base_library.zip",
        "_internal/PySide6/Qt6Core.dll",
        &format!("_internal/{resource}"),
    ] {
        if !root
            .join(name)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
        {
            return Err(io::Error::other(format!(
                "JTL 缺少或无法读取 {name}，请完整解压到短路径并检查隔离记录"
            )));
        }
    }
    Ok(())
}

pub fn check(mode: &str) -> io::Result<()> {
    check_bundle(&std::env::current_exe()?.with_file_name("JTL-1.3.4"), mode)
}

fn output_matches(path: &std::path::Path, want: &str) -> bool {
    path.extension()
        .and_then(|x| x.to_str())
        .is_some_and(|ext| {
            ext.eq_ignore_ascii_case(want)
                || (want == "tif" && ext.eq_ignore_ascii_case("tiff"))
                || (want == "jpg" && ext.eq_ignore_ascii_case("jpeg"))
        })
}

pub fn render(path: &std::path::Path, spec: &str) -> io::Result<Vec<u8>> {
    let invalid = || io::Error::other("不支持的 JTL 模式或文件类型");
    let mut fields = spec.split('/');
    let flag = match fields.next() {
        Some("vivid") => "--render-pair",
        Some("m9") => "--render-m9",
        Some("m10r") => "--render-m10r",
        _ => return Err(invalid()),
    };
    let ext = fields.next().ok_or_else(invalid)?;
    if !matches!(
        ext,
        "jpg"
            | "jpeg"
            | "png"
            | "bmp"
            | "webp"
            | "tif"
            | "tiff"
            | "heic"
            | "heif"
            | "dng"
            | "cr2"
            | "cr3"
            | "nef"
            | "arw"
            | "raf"
            | "rw2"
            | "orf"
            | "srw"
            | "pef"
            | "nrw"
            | "iiq"
            | "3fr"
            | "raw"
            | "rwl"
            | "sr2"
            | "dcr"
            | "kdc"
            | "mos"
            | "mrw"
            | "erf"
            | "x3f"
            | "hif"
    ) {
        return Err(invalid());
    }
    let want = match fields.next() {
        Some("jpg") => "jpg",
        Some("tif") => "tif",
        _ => return Err(invalid()),
    };
    if fields.next().is_some() {
        return Err(invalid());
    }
    let root = std::env::current_exe()?.with_file_name("JTL-1.3.4");
    check_bundle(&root, spec.split('/').next().unwrap())?;
    let exe = root.join(EXE);
    let work = tempfile::Builder::new().prefix("gallery-jtl-").tempdir()?;
    let input = work.path().join(format!("photo.{ext}"));
    let out = work.path().join("result");
    fs::create_dir(&out)?;
    // No fixed file-size cut-off for high resolution TIFFs. Keep original names out of JTL.
    let len = fs::metadata(path)?.len();
    if len == 0 || io::copy(&mut fs::File::open(path)?, &mut fs::File::create(&input)?)? != len {
        return Err(io::Error::other("JTL 输入为空或复制不完整"));
    }
    let mut log = tempfile::tempfile()?;
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .current_dir(root)
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .env_remove("QT_PLUGIN_PATH")
        .env_remove("QT_QPA_PLATFORM_PLUGIN_PATH")
        .env("PYINSTALLER_RESET_ENVIRONMENT", "1")
        .env("PYTHONUTF8", "1")
        .arg(flag)
        .arg(&input)
        .arg(&out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log.try_clone()?)
        .spawn()
        .map_err(|e| io::Error::other(format!("JTL 无法启动 · {e}")))?;
    let start = Instant::now();
    let status = loop {
        if let Err(err) = crate::job::check() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(err);
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(900) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("JTL 显影超时"));
        }
        std::thread::sleep(Duration::from_millis(100))
    };
    if !status.success() {
        let offset = log.metadata()?.len().saturating_sub(4096);
        log.seek(SeekFrom::Start(offset))?;
        let mut buf = Vec::new();
        log.take(4096).read_to_end(&mut buf)?;
        let text = String::from_utf8_lossy(&buf);
        let reason = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(
            match status.code().map(|x| x as u32) {
                Some(0xc0000135) => "找不到运行库，请检查完整解压及 VC++ x64 运行库",
                Some(0xc000001d) => "当前 CPU 不支持运行所需指令",
                _ => "请检查输入格式、可用内存和 JTL 运行库",
            },
        );
        return Err(io::Error::other(format!(
            "JTL {status} · {}",
            reason.chars().take(200).collect::<String>()
        )));
    }
    for file in fs::read_dir(out)? {
        let file = file?;
        if file.file_type()?.is_file()
            && output_matches(&file.path(), want)
            && file.metadata()?.len() > 0
        {
            return fs::read(file.path());
        }
    }
    Err(io::Error::other("JTL 未生成成片"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_names() {
        for n in ["result.TIFF", "x.tif", "x.Tif"] {
            assert!(output_matches(n.as_ref(), "tif"));
        }
        assert!(!output_matches("x.JPG".as_ref(), "tif"));
    }
    #[test]
    fn missing_runtime_has_actionable_error() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join(EXE), b"stub")?;
        let err = check_bundle(dir.path(), "vivid").unwrap_err();
        assert!(err.to_string().contains("python310.dll"));
        Ok(())
    }
    #[test]
    fn reject_invalid_mode_before_launch() {
        assert_eq!(
            render("x".as_ref(), "unknown/jpg/tif").unwrap_err().kind(),
            io::ErrorKind::Other
        );
    }
}
