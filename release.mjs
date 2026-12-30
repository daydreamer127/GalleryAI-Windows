import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync,appendFileSync} from 'node:fs';
import assert from 'node:assert/strict';
assert.equal(process.versions.node.split('.')[0],'24');
const target='9e62497f77299b59095ddb03b4bdfc0e21d0a5fc';
const tag='v1.2.0';
const gh=(...args)=>execFileSync('gh',args,{encoding:'utf8'}).trim();
const release=JSON.parse(gh('api','repos/daydreamer127/GalleryAI-Windows/releases/503613584'));
assert.equal(release.target_commitish,target);
assert.equal(release.tag_name,tag);
assert.ok(release.draft);
const zip='GalleryAI-Windows-1.2.0-x64.zip';
writeFileSync(zip,'');
for(let i=0;i<4;i++)appendFileSync(zip,readFileSync('stage/part-0'+i));
const sha=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
const files=[zip,'GalleryAI-Windows-1.2.0-Source.zip','SHA256SUMS.txt'];
const sums=readFileSync('SHA256SUMS.txt','utf8');
for(const f of files.slice(0,2))assert.ok(sums.includes(sha(f)+'  '+f));
for(const f of files){
 const old=release.assets.find(a=>a.name===f);
 if(!old) gh('release','upload',tag,f);
 gh('release','download',tag,'-p',f,'-O','verify.zip','--clobber');
 assert.equal(sha('verify.zip'),sha(f));
 console.log('Verified',f,sha(f));
}
