"""With the development host running, supply one JPEG and one RAW path."""
import shutil, sys, os
from pathlib import Path
from playwright.sync_api import sync_playwright,expect

with sync_playwright() as pw:
    b=pw.chromium.launch(executable_path=shutil.which('chromium'),args=['--enable-unsafe-swiftshader'])
    for path in sys.argv[1:]:
        p=b.new_page(viewport={'width':1300,'height':850})
        p.set_default_timeout(30000)
        errors=[]
        p.on('pageerror',lambda e:errors.append(str(e)))
        p.goto('http://127.0.0.1:48263')
        p.set_input_files('#files',Path(path))
        p.click('.tile')
        p.click('.inspect summary')
        expect(p.locator('.readout')).to_be_visible()
        p.click('#pin')
        expect(p.locator('.reference')).to_be_visible()
        def sample(selector):
            return p.locator(selector).evaluate("""c=>{let d=c.getContext('2d'),s=0;
              for(let i=1;i<30;i++)s+=d.getImageData(i*c.width/30,i*c.height/30,1,1).data[0]
              return s}""")
        a=sample('.reference')
        before=sample('.surface > canvas')
        p.locator('input[min="-3"]').last.fill('1.5')
        p.wait_for_timeout(400)
        assert a==sample('.reference') and before!=sample('.surface > canvas')
        p.check('#clip')
        p.wait_for_timeout(300)
        print(path,p.inner_text('.readout'))
        assert sample('.mask')>0
        r=p.locator('.proof').bounding_box()
        x,y=r['x']+r['width']/2,r['y']+r['height']/2
        p.mouse.move(x,y)
        p.mouse.down()
        p.mouse.move(x+r['width']*.22,y,steps=8)
        p.mouse.up()
        assert abs(int(p.input_value('#divider'))-72)<=1
        if os.getenv('PROOF_IMAGE'):p.screenshot(path=os.getenv('PROOF_IMAGE'))
        p.locator('.ratios').get_by_text('方形',exact=True).click()
        p.wait_for_timeout(300)
        p.mouse.move(x,y)
        p.mouse.wheel(0,-90)
        p.wait_for_timeout(300)
        r2=p.locator('.proof').bounding_box()
        assert abs(r2['width']-r2['height'])<2
        assert p.locator('.reference').evaluate('c=>c.width===c.height')
        p.click('.master summary')
        def save():
            with p.expect_download(timeout=90000) as out:p.click('#master')
            return out.value.path().read_bytes()
        marked=save()
        p.click('.inspect summary')
        expect(p.locator('.proof')).to_have_count(0)
        assert marked==save()
        assert not errors,errors
        print('Pinned A, drag, crop, zoom, TIFF identical',len(marked))
        p.close()
    b.close()
