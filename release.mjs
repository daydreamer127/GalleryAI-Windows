import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {createReadStream,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
console.log(process.version);
assert.equal(process.versions.node.split('.')[0],'24');
const tag='v1.1.0';
const target='1c29b7d43b773f4977b44dafbe7172cd8585410c';
const zip='GalleryAI-Windows-1.1.0-GPUI-JTL-X2D.zip';
const gh=(...args)=>execFileSync('gh',args,{encoding:'utf8'}).trim();
async function digest(path){
  const hash=createHash('sha256');
  for await(const data of createReadStream(path)) hash.update(data);
  return hash.digest('hex');
}
gh('release','download','v1.0.0','-p','GalleryAI-Windows-1.0.0-GPUI-JTL-X2D.zip','-O','base.zip');
assert.equal(await digest('base.zip'),'374776a145369215080b384d17c28392d7d095075ef225647682ae6fb98332ab');
execFileSync('python3',['assemble.py',zip],{stdio:'inherit'});
const files=[zip,zip.replace('GPUI-JTL-X2D','Source'),'SHA256SUMS.txt'];
gh('release','upload',tag,...files);
for(const f of files){
 gh('release','download',tag,'-p',f,'-O','verify.zip','--clobber');
 assert.equal(await digest('verify.zip'),await digest(f));
 console.log('Verified',f);
}
