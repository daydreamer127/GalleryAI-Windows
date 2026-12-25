"""Verify a clean install and the preview/export path across stripe boundaries."""
import io, shutil
from PIL import Image
import numpy as np
from playwright.sync_api import sync_playwright, expect

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=shutil.which('chromium'))
    page = browser.new_page()
    page.set_default_timeout(30000)
    errors = []
    page.on("pageerror",lambda e: errors.append(str(e)))
    page.route("**/resources",lambda r:r.fulfill(status=200,content_type="text/plain",body=""))
    page.goto('http://127.0.0.1:48263')
    samples = np.random.default_rng(7).integers(0,256,(1103,2049,3),dtype=np.uint8)
    f = io.BytesIO()
    Image.fromarray(samples).save(f,format="PNG")
    page.set_input_files('#files',dict(name='stripes.png',mimeType='image/png',buffer=f.getvalue()))
    page.click('.tile')
    page.click('.film > summary')
    for engine, missing in [('fotufilm','fotufilm.bin'),('jtl','JTL-1.3.4'),('arri_logc3','display_sdr.bin')]:
        page.select_option('#film-engine',engine)
        expect(page.locator('.missing')).to_contain_text(missing)
        expect(page.locator('#develop')).to_be_disabled()
    page.click('.master summary')
    with page.expect_download() as out:
        page.click('#master')
    path=out.value.path()
    im=Image.open(path)
    assert im.tag_v2[258]==(16,16,16)
    values=np.fromfile(path,dtype='<u2',offset=im.tag_v2[273][0]).reshape(samples.shape)
    delta=abs(np.rint(values/257).astype(int)-samples)
    print('RGB8 roundtrip on 2049 x 1103, max error:',delta.max())
    assert delta.max()==0 and not errors,errors
    browser.close()
