// hoja de contactos: node hoja.js <svg> <dur> <n> <out> [ancho]
const {chromium}=require('playwright'),fs=require('fs');const [,,f,D,N,out,w=200]=process.argv;(async()=>{const b=await chromium.launch();const p=await b.newPage({viewport:{width:1640,height:200}});
const s=fs.readFileSync(f,'utf8').replace(/ width="[\d.]+" height="[\d.]+"/,` width="${w}"`);
await p.setContent('<style>body{margin:8px;background:#777;font:12px sans-serif}div{display:inline-block;margin:2px}</style>'+Array.from({length:+N},(_,i)=>`<div data-t="${i*D/N}">${s}<br>${(i*D/N).toFixed(2)}</div>`).join(''));
await p.evaluate(()=>document.getAnimations().forEach(a=>{a.pause();a.currentTime=+a.effect.target.closest('[data-t]').dataset.t*1000}));await p.screenshot({path:out,fullPage:true});await b.close()})()
