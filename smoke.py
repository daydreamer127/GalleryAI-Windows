"""After npm run build, run with Python + Playwright + Chromium + Pillow.
Optional command arguments: portrait JPEG, RAW file, Ultra HDR JPEG, video.
"""
import sys, os, shutil, tempfile, threading
from pathlib import Path
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from PIL import Image, ImageDraw, ImageFont
from playwright.sync_api import sync_playwright, expect

root=Path(__file__).resolve().parent
policy=(root/'policy.txt').read_text().strip()
class Handler(SimpleHTTPRequestHandler):
    def __init__(self,*args,**kwargs):
        super().__init__(*args,directory=str(root/'dist'),**kwargs)
    def log_message(self,*args): pass
    def end_headers(self):
        self.send_header('Content-Security-Policy',policy.replace('wasm-unsafe-eval','unsafe-eval') if self.path in ('/runtime/worker.js','/runtime/hdr.js') else policy)
        super().end_headers()
server=ThreadingHTTPServer(('127.0.0.1',0),Handler)
threading.Thread(target=server.serve_forever,daemon=True).start()
with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
    folder=Path(tmp)
    img=Image.new('RGB',(600,400),(20,70,180))
    ImageDraw.Draw(img).text((100,150),'GALLERY',fill='white',font=ImageFont.truetype('DejaVuSans.ttf',70))
    font=Path('/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc')
    if font.exists():
        ImageDraw.Draw(img).text((126,24),'智能相册',fill='white',font=ImageFont.truetype(str(font),54,index=2))
    img.save(folder/'蓝色.png')
    browser=pw.chromium.launch(executable_path=shutil.which('chromium'))
    p=browser.new_page(viewport={'width':1200,'height':780})
    errors=[]
    p.on('pageerror',lambda e: errors.append(str(e)))
    p.on('console',lambda m: print(m.type,m.text[:250],flush=True) if m.type in ['error','warning'] else None)
    p.set_default_timeout(7000)
    p.goto(os.getenv('GALLERY_TEST_HOST') or 'http://127.0.0.1:'+str(server.server_port))
    if os.getenv('SCREENSHOT'):p.screenshot(path=os.environ['SCREENSHOT'])
    p.set_input_files('#folder',folder)
    p.fill('input[type=search]','蓝色')
    p.click('.tile .star')
    p.click('.tile')
    p.wait_for_selector('canvas')
    expect(p.locator('.proposals button')).to_have_count(3)
    p.locator('.ratios').get_by_text('方形',exact=True).click()
    cube=folder/'invert.cube'
    cube.write_text('LUT_3D_SIZE 2\n'+'\n'.join(f'{r} {g} {b}' for b in [1,0] for g in [1,0] for r in [1,0]))
    p.set_input_files('#cube',cube)
    expect(p.locator('.tools select.grow').last).to_have_value('invert.cube')
    with p.expect_download() as download:
        p.click('#save')
    result=Image.open(download.value.path())
    print('LUT',result.size,result.getpixel((10,10)),flush=True)
    assert result.size==(400,400)
    assert all(abs(a-b)<4 for a,b in zip(result.getpixel((10,10)),(235,185,75)))
    p.click('.film > summary')
    expect(p.locator('#develop')).to_be_disabled()
    expect(p.locator('.film')).to_contain_text('未导入时仅可使用 JTL')
    p.select_option('#film-engine','jtl')
    if not os.getenv('GALLERY_TEST_HOST'):
        expect(p.locator('#develop')).to_be_enabled()
    p.select_option('#film-engine','fotufilm')
    p.click('.film > summary')
    profiles=list((root.parent/'app/src/main/assets/dcp').glob('*.dcp'))
    if profiles:
        p.set_input_files('#dcp',profiles)
        expect(p.locator('#develop')).to_be_enabled()
        expect(p.locator('#profiles option')).to_have_count(len(profiles)+1)
        expect(p.locator('.tools')).to_contain_text('Adobe Standard')
        with p.expect_download() as changed:
            p.click('#save')
        assert Image.open(changed.value.path()).getpixel((10,10))!=result.getpixel((10,10))
    if profiles and os.getenv('GALLERY_TEST_HOST'):
        p.click('.film > summary')
        p.click('#develop')
        expect(p.get_by_text('关闭显影',exact=True)).to_be_visible(timeout=45000)
        with p.expect_download(timeout=45000) as film_result:
            p.click('#save')
        developed=Image.open(film_result.value.path())
        print('film',developed.size,developed.getpixel((10,10)))
        assert developed.size==(400,400)
        assert developed.getpixel((10,10))!=result.getpixel((10,10))
        for mode in ['hasselblad_x2d','oppo_x9u_master','leica_m9']:
            p.select_option('#film-engine',mode)
            if mode=='leica_m9':
                p.locator('.film details').first.locator('summary').click()
                p.select_option('#target-dcp',profiles[0].name)
                p.locator('.film select').filter(has=p.locator('option[value=range]')).select_option('range')
            p.click('#develop')
            expect(p.locator('#develop')).to_be_enabled(timeout=40000)
            expect(p.locator('.film [role=alert]')).to_have_count(0)
            p.check('#film-hdr')
            with p.expect_download(timeout=40000) as hdr_result:
                p.click('#save')
            assert hdr_result.value.path().read_bytes().count(b'\xff\xd8\xff')>=2
            print('film HDR',mode,flush=True)
    p.keyboard.press('Escape')
    p.locator('.nav').nth(5).click()
    p.get_by_text('分类并识别文字').click()
    expect(p.locator('.settings')).to_contain_text('本次处理 1 / 1',timeout=45000)
    print(p.inner_text('.settings'),flush=True)
    expect(p.locator('.settings')).to_contain_text('失败 0')
    p.reload()
    p.set_input_files('#folder',folder)
    p.locator('.nav').nth(2).click()
    if font.exists():
        p.fill('input[type=search]','智能')
        expect(p.locator('.tile')).to_have_count(1)
    p.fill('input[type=search]','gallery')
    p.click('.tile')
    expect(p.locator('.editor header')).to_contain_text('400 × 400')
    p.keyboard.press('Escape')
    for i,file in enumerate(sys.argv[1:]):
        p.set_input_files('#files',Path(file))
        p.fill('input[type=search]',Path(file).name)
        p.click('.tile')
        if i==3:
            expect(p.locator('.stage video')).to_have_js_property('readyState',4)
        else:
            p.wait_for_selector('canvas',state='attached',timeout=45000)
            if i==0: expect(p.locator('.tools')).to_contain_text('正脸定位')
            if profiles and i==1 and os.getenv('GALLERY_TEST_HOST'):
                p.click('.film > summary')
                p.select_option('#film-engine','fuji_x100vi' if profiles else 'fotufilm')
                p.click('fieldset details summary')
                p.select_option('#target-dcp',profiles[0].name)
                p.locator('fieldset details select').first.select_option(value='builtin/xiaomi14u_wide.dcp')
                p.click('#develop')
                expect(p.get_by_text('关闭显影',exact=True)).to_be_visible(timeout=45000)
            if i==2: expect(p.locator('.editor header')).to_contain_text('Ultra HDR')
            with p.expect_download(timeout=45000) as download:
                p.click('#save')
            result=Image.open(download.value.path())
            print('export',file,result.size,flush=True)
            if i==2:
                assert download.value.path().read_bytes().count(b'\xff\xd8\xff')>=2
        p.keyboard.press('Escape')
    print('UI errors',errors)
    assert not errors
    browser.close()
server.shutdown()
