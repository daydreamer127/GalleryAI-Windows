"""Exercise the compiled local server in a temporary Chromium profile. Pass a standard JPEG."""
import sys,shutil
from pathlib import Path
from playwright.sync_api import sync_playwright,expect
from PIL import Image
with sync_playwright() as pw:
 browser=pw.chromium.launch(executable_path=shutil.which('chromium'))
 p=browser.new_page()
 errors=[]
 p.on('pageerror',lambda e:errors.append(str(e)))
 p.set_default_timeout(90000)
 p.goto('http://127.0.0.1:48263')
 p.set_input_files('#files',Path(sys.argv[1]))
 p.click('.tile')
 p.click('.film > summary')
 def apply():
  p.click('#develop')
  expect(p.locator('#develop')).to_be_enabled(timeout=90000)
  assert not p.locator('.film [role=alert]').count(),p.locator('.film [role=alert]').all_inner_texts()
  expect(p.get_by_text('关闭显影',exact=True)).to_be_visible()
 for engine in ['arri_logc3','leica_llog','jtl']:
  p.select_option('#film-engine',engine)
  apply()
  print(engine,'rendered',flush=True)
  if engine=='leica_llog':
   p.select_option('#film-style','teal')
   expect(p.locator('.missing')).to_contain_text('teal.bin')
   test=b'LUT_3D_SIZE 2\n'+b'\n'.join(f'{r} {g} {b}'.encode() for b in (0,1) for g in (0,1) for r in (0,1))
   p.set_input_files('#llog-files',dict(name='llog_teal_33.cube',mimeType='text/plain',buffer=test))
   expect(p.locator('.film')).to_contain_text('已导入 1')
   apply()
   print('L-Log import verified',flush=True)
  if engine=='jtl':
   with p.expect_download() as saved:p.get_by_text('导出 JTL 全图 TIFF').click()
   im=Image.open(saved.value.path())
   assert im.format=='TIFF' and im.tag_v2[258]==(16,16,16)
   print('16-bit TIFF',im.size,flush=True)
   p.select_option('#film-style','m9')
   apply()
   print('JTL M9 rendered',flush=True)
 print('UI errors',errors)
 assert not errors
 browser.close()
