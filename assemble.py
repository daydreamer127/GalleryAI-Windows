import sys,json,zipfile,subprocess
with open('base.zip','rb') as base,open('updates.bin','rb') as changes,open(sys.argv[1],'wb') as out:
 for changed,pos,size in json.load(open('plan.json')):
  src=changes if changed else base
  src.seek(pos)
  out.write(src.read(size))
with zipfile.ZipFile(sys.argv[1]) as z:
 assert len(z.infolist())==1271 and z.testzip() is None
subprocess.run(['sha256sum','-c','SHA256SUMS.txt'],check=True)
