# SPDX-License-Identifier: GPL-3.0-or-later
"""Build the independent linear RGB decoder with g++ or LLVM MinGW."""
import os,re,tarfile,zipfile,shutil,sys,subprocess as sp
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
here=Path(__file__).resolve().parent
win=sys.argv[1]=='win'
work=Path(sys.argv[2]).resolve()
out=work/sys.argv[1]
out.mkdir(parents=True,exist_ok=True)
raw,z,j=work/'libraw',work/'zlib',work/'jpeg-9f'
for dest,name in [(raw,'LibRaw-source.zip'),(z,'zlib-source.zip')]:
 if not dest.exists():zipfile.ZipFile(here/name).extractall(dest)
if not j.exists():tarfile.open(here/'jpegsrc.v9f.tar.gz').extractall(work,filter='data')
if not (out/'jconfig.h').exists():shutil.copy(j/('jconfig.vc' if win else 'jconfig.xc'),out/'jconfig.h')
manifest=(raw/'Makefile.dist').read_text()
mapping=dict(re.findall(r'^object/(\w+)\.o:\s*(src/\S+\.cpp)',manifest,re.M))
sources=[raw/mapping[s] for s in re.findall(r'object/(\w+)\.o',manifest.split('LIB_OBJECTS= ')[1].split('\n\n')[0])]
sources += [z/(s+'.c') for s in 'adler32 compress crc32 deflate gzclose gzlib gzread gzwrite infback inffast inflate inftrees trees uncompr zutil'.split()]
sources += [j/s for s in re.findall(r'\w+\.c',(j/'Makefile.am').read_text().split('LIBSOURCES = ')[1].split('\n\n')[0].replace('@MEMORYMGR@','jmemnobs'))]
sources.append(here/'decoder.cpp')
prefix='x86_64-w64-mingw32-' if win else ''
def compile(src):
 cpp=src.suffix=='.cpp'
 obj=out/(src.name+'.o')
 deps=[src,*here.glob('*.h*')] if src.name=='decoder.cpp' else [src]
 if src.name=="decoder.cpp" or not obj.exists() or any(p.stat().st_mtime>obj.stat().st_mtime for p in deps):
  flags=['-O3','-w','-DNDEBUG','-D_USE_MATH_DEFINES','-DLIBRAW_NODLL','-DUSE_ZLIB','-DUSE_JPEG','-DUSE_JPEG8']+['-I'+str(p) for p in (raw,z,out,j)]
  if not win:flags+=['-DHAVE_UNISTD_H']
  if cpp:flags+=['-std=c++17']
  sp.run([prefix+('g++' if cpp else 'gcc'),*flags,'-c',src,'-o',obj],check=True)
 return obj
with ThreadPoolExecutor(3) as pool:objects=list(pool.map(compile,sources))
sp.run([prefix+'g++',*objects,'-s',*(['-static','-lws2_32'] if win else []),'-o',out/('raw.exe' if win else 'raw')],check=True)
