"""For Linux cross-builds only. GPUI normally looks for HLSL under the build machine's Cargo directory in debug builds."""
from pathlib import Path
import sys,shutil
src=Path(sys.argv[1])
dst=Path(__file__).parent/'gpui-local'
shutil.copytree(src,dst,dirs_exist_ok=True)
p=dst/'src/platform/windows/directx_renderer.rs'
s=p.read_text()
a=s.index('let shader_path = std::path::PathBuf::from(env!')
b=s.index('let entry_point',a)
p.write_text(s[:a]+'''let shader_path = std::env::current_exe()?.with_file_name("shaders").join(shader_name);
            '''+s[b:])
