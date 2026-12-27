"""Prepare GPUI for a Linux-to-Windows cross-build with packaged HLSL."""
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

# Cross-compiling cannot run the Windows SDK shader compiler on Linux.
# Select the D3DCompileFromFile path only for the shader loader. Keep Release
# settings elsewhere and request optimized HLSL with no debug instrumentation.
s=p.read_text()
i=s.index("pub(crate) mod shader_resources {")
loader=s[i:].replace("#[cfg(not(debug_assertions))]", "#[cfg(any())]")
loader=loader.replace("#[cfg(debug_assertions)]", "#[cfg(all())]")
loader=loader.replace("D3DCOMPILE_DEBUG, D3DCOMPILE_SKIP_OPTIMIZATION","D3DCOMPILE_OPTIMIZATION_LEVEL3")
loader=loader.replace("D3DCOMPILE_DEBUG | D3DCOMPILE_SKIP_OPTIMIZATION","D3DCOMPILE_OPTIMIZATION_LEVEL3")
assert "D3DCOMPILE_OPTIMIZATION_LEVEL3" in loader
p.write_text(s[:i]+loader)
