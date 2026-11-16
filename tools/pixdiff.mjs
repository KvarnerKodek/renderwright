import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [legacyDir, newDir, outJson] = process.argv.slice(2);
const chrome = process.env.RENDERWRIGHT_CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const names = readdirSync(legacyDir).filter((f) => f.endsWith('.png')).sort();
const page = `<body><script>
const names=${JSON.stringify(names)};
const load=(s)=>new Promise((r)=>{const i=new Image();i.onload=()=>r(i);i.onerror=()=>r(null);i.src=s});
const px=(i)=>{const c=document.createElement('canvas');c.width=i.width;c.height=i.height;const x=c.getContext('2d');x.drawImage(i,0,0);return x.getImageData(0,0,i.width,i.height).data};
(async()=>{const out=[];
for(const n of names){const a=await load('file://${legacyDir}/'+n),b=await load('file://${newDir}/'+n);
if(!a||!b){out.push({n,missing:true});continue}
const w=Math.min(a.width,b.width),h=Math.min(a.height,b.height);
const A=px(a),B=px(b);let sum=0,bad=0;const band=100,bands=[];
for(let y0=0;y0<h;y0+=band){let s=0,c=0;for(let y=y0;y<Math.min(h,y0+band);y++)for(let x=0;x<w;x++){const ia=(y*a.width+x)*4,ib=(y*b.width+x)*4;const d=(Math.abs(A[ia]-B[ib])+Math.abs(A[ia+1]-B[ib+1])+Math.abs(A[ia+2]-B[ib+2]))/3;s+=d;if(d>24)c++;}
const cnt=(Math.min(h,y0+band)-y0)*w;bands.push({y:y0,mean:+(s/cnt).toFixed(2),bad:+(c/cnt).toFixed(4)});sum+=s;bad+=c}
const tot=w*h;out.push({n,lh:a.height,nh:b.height,hratio:+(b.height/a.height).toFixed(3),mean:+(sum/tot).toFixed(2),bad:+(bad/tot).toFixed(4),worst:bands.sort((p,q)=>q.bad-p.bad).slice(0,3)})}
document.title='done';document.body.setAttribute('data-r',JSON.stringify(out));document.body.innerText='R'+JSON.stringify(out)})();
</script></body>`;
const dir = mkdtempSync(join(tmpdir(), 'pix-'));
writeFileSync(join(dir, 'p.html'), page);
const r = spawnSync(chrome, ['--headless=new', '--no-sandbox', '--allow-file-access-from-files', '--virtual-time-budget=60000', `--user-data-dir=${join(dir, 'u')}`, '--dump-dom', `file://${join(dir, 'p.html')}`], { encoding: 'utf8', maxBuffer: 1 << 26 });
const m = r.stdout.match(/data-r="([^"]*)"/);
rmSync(dir, { recursive: true, force: true });
if (!m) { console.error('no result', r.stdout.slice(0, 300), r.stderr.slice(-300)); process.exit(1); }
const json = JSON.parse(m[1].replace(/&quot;/g, '"').replace(/&amp;/g, '&'));
if (outJson) writeFileSync(outJson, JSON.stringify(json, null, 1));
for (const x of json) console.log(x.missing ? `${x.n} MISSING` : `${x.n} h ${x.lh}->${x.nh} (${x.hratio}) mean ${x.mean} bad ${(x.bad * 100).toFixed(1)}% worst ${x.worst.map((w) => `${w.y}:${(w.bad * 100).toFixed(0)}%`).join(' ')}`);
