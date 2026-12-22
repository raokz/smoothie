// PNG, PDF e ICO a partir de los SVG del kit, varias páginas a la vez
const {chromium}=require('playwright'),fs=require('fs'),path=require('path');const K=path.resolve('../kit'),X=path.resolve('../exploracion/tmp');
(async()=>{const b=await chromium.launch();const J=[];
const rd=f=>{const s=fs.readFileSync(f,'utf8'),[w,h]=s.match(/viewBox="\S+ \S+ ([\d.]+) ([\d.]+)"/).slice(1).map(Number);return[s,w,h]};
const png=(f,out,W)=>J.push(async()=>{const [s,w,h]=rd(f),H=Math.round(W*h/w),p=await b.newPage({viewport:{width:W,height:H}});await p.setContent(`<body style="margin:0;background:transparent">${s.replace(/width="[^"]+" height="[^"]+"/,`width="${W}" height="${H}" style="display:block"`)}`);await p.screenshot({path:out,omitBackground:true});await p.close()});
const pdf=(f,out,mm)=>J.push(async()=>{const [s,w,h]=rd(f),mh=(mm*h/w).toFixed(2),p=await b.newPage();await p.setContent(`<style>@page{margin:0;size:${mm}mm ${mh}mm}body{margin:0}svg{display:block}</style>${s.replace(/width="[^"]+" height="[^"]+"/,`width="${mm}mm" height="${mh}mm"`)}`);await p.pdf({path:out,width:mm+'mm',height:mh+'mm',printBackground:true,pageRanges:'1'});await p.close()});
const ls=d=>fs.readdirSync(`${K}/${d}`).filter(f=>f.endsWith('.svg')).map(f=>[`${K}/${d}/${f}`,`${K}/${d}/${f.slice(0,-4)}`]);
for(const [f,o] of ls('logo'))png(f,o+'.png',/horizontal|nombre/.test(f)?2000:1024);
for(const [f,o] of ls('readme'))png(f,o+'.png',f.includes('previa')?1280:2560);
for(const [f,o] of ls('impresion'))pdf(f,o+'.pdf',66);
for(const c of['fondo-oscuro','fondo-claro','negro','blanco'])for(const v of['simbolo','vertical']){pdf(`${K}/logo/smoothie-${v}-${c}.svg`,`${K}/impresion/smoothie-remera-${v}-${c}.pdf`,250);png(`${K}/logo/smoothie-${v}-${c}.svg`,`${K}/impresion/smoothie-remera-${v}-${c}.png`,3600)}
const I=K+'/icono/',W=K+'/web/';for(const z of[512,256,128,64])png(I+'smoothie.svg',`${I}smoothie-${z}.png`,z);png(I+'smoothie-48.svg',I+'smoothie-48.png',48);
for(const z of[16,32,48])png(W+'favicon.svg',`${W}favicon-${z}.png`,z);png(X+'/lleno.svg',W+'apple-touch-icon.png',180);png(X+'/maskable.svg',W+'maskable-512.png',512);png(I+'smoothie.svg',W+'icon-192.png',192);png(I+'smoothie.svg',W+'icon-512.png',512);
const n=J.length;await Promise.all([1,2,3,4].map(async()=>{let j;while(j=J.shift())await j()}));
const im=[16,32,48].map(z=>[z,fs.readFileSync(`${W}favicon-${z}.png`)]),h=Buffer.alloc(54);h.writeUInt16LE(1,2);h.writeUInt16LE(3,4);let off=54;
im.forEach(([z,d],i)=>{const o=6+16*i;h[o]=z;h[o+1]=z;h.writeUInt16LE(1,o+4);h.writeUInt16LE(32,o+6);h.writeUInt32LE(d.length,o+8);h.writeUInt32LE(off,o+12);off+=d.length});fs.writeFileSync(W+'favicon.ico',Buffer.concat([h,...im.map(x=>x[1])]));
console.log(n,'archivos');await b.close()})()
