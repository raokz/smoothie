const {chromium}=require('playwright'),http=require('http'),fs=require('fs'),path=require('path');(async()=>{
const srv=http.createServer((q,r)=>{const f='../animaciones'+(q.url==='/'?'/index.html':q.url);if(!fs.existsSync(f)){r.writeHead(404);return r.end()}r.writeHead(200,{'content-type':f.endsWith('.mp3')?'audio/mpeg':'text/html; charset=utf-8'});r.end(fs.readFileSync(f))}).listen(0);
const b=await chromium.launch(),u='http://127.0.0.1:'+srv.address().port+'/';
await Promise.all([[1280,900],[390,844]].map(async([w,h])=>{const p=await b.newPage({viewport:{width:w,height:h}});p.on('pageerror',e=>console.log('ERROR',e.message));await p.goto(u,{waitUntil:'domcontentloaded'});await p.waitForTimeout(700);
await p.click('#oir');await p.waitForTimeout(1500);console.log(w,await p.evaluate(()=>{const s=document.querySelector('#son'),a=document.querySelector('#intro svg').getAnimations({subtree:true})[0];return{audio:s.currentTime,anim:(a.currentTime/1000)%6.5,error:s.error,boton:document.querySelector('#oir').textContent}}));
await p.click('nav button[data-i="1"]');console.log(w,await p.$$eval('nav button',x=>x.map(y=>y.getAttribute('aria-pressed')).join()),'desborde',await p.evaluate(()=>document.documentElement.scrollWidth-innerWidth));await p.waitForTimeout(2500);await p.screenshot({path:`../exploracion/oir-${w}.png`,fullPage:true})}));
await b.close();srv.close()})()
