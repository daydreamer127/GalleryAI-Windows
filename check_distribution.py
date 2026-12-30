"""Fail closed on known local-only engine and camera inputs. Not a license grant."""
from pathlib import Path
import sys

LOCAL = ("film/runtime", "optics", "jtl-core", "film/data", "bundled", "film/src", "local-only.txt")
EXTS = {".jar",".class",".gacal",".bin",".cube",".dcp",".apk",".np3",".lut"}


def audit(folder):
    root = Path(folder)
    required = ("GuangyuPhoto.exe","LICENSE","NOTICE.md","film/raw.exe","film/raw-source.zip",
                "licenses/LibRaw-LGPL.txt","licenses/LibRaw-copyright.txt",
                "licenses/IJG.txt","licenses/zlib.txt")
    issues = [f"Missing {name}" for name in required if not (root/name).is_file()]
    for path in root.rglob("*"):
        key = path.relative_to(root).as_posix().lower()
        if path.is_symlink() or getattr(path,"is_junction",lambda:False)():
            issues.append(f"Link {key}")
        elif (any(key.startswith(p+"/") or key==p for p in LOCAL)
              or path.suffix.lower() in EXTS or path.name.lower() in {"java.exe","javaw.exe","jvm.dll"}):
            issues.append(f"Local-only {key}")
    return issues


if __name__=="__main__":
    problems = audit(sys.argv[1])
    if problems:
        raise SystemExit("\n".join(problems[:20]))
    print("No known local-only paths detected. Review all other dependencies before distribution.")
