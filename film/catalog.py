from pathlib import Path
import subprocess,json
base=Path(__file__).resolve().parent
films={i['id']:i for i in json.loads((base/'data/film/fotufilm/catalog.json').read_text(encoding='utf8'))['films']}
engines={}
filters={'':'无'}
prints={'':'自动'}
for line in subprocess.check_output(['java','-jar','film.jar','catalog'],cwd=base).decode().splitlines():
 k,n,*a=line.split('\t')
 if k=='filter': filters[n]=a[0]
 elif k=='print':prints[n]=n
 else:
  s,label,g=a
  item=films[s] if k=='fotufilm' else dict(id=s,label=label,group=g)
  engines.setdefault(k,dict(name=n,looks=[]))['looks'].append(item)
engines['jtl']=dict(name="Jiangtherapee-to-Leica",looks=[dict(id=i,label=n,group="JTL 1.3.4") for i,n in [('vivid','徕卡生动'),('m9','真 M9'),('m10r','M10-R')]])
cameras=sorted(p.name for p in (base/'data/dcp').glob('*.dcp'))
(base.parent/'src/film.json').write_text(json.dumps(dict(engines=engines,filters=filters,prints=prints,cameras=cameras),ensure_ascii=False,indent=2),encoding='utf8')
