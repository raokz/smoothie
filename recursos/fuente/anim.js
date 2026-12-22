// GIF, emojis, MP4 y WebM. Cada animación va en su propia página, en paralelo.
const {chromium}=require('playwright'),fs=require('fs'),{promisify}=require('util');const ex=promisify(require('child_process').execFile);
const A='../animaciones/',T='../exploracion/cuadros/',FPS=50,BG='#1C1420';const ff=(...a)=>ex('ffmpeg',['-v','error','-y','-threads','2',...a]);
for(const d of['gif','emoji','video'])fs.mkdirSync(A+d,{recursive:true});
(async()=>{const b=await chromium.launch();
const cap=async(svg,dir,w,h,dur,alpha)=>{fs.mkdirSync(T+dir,{recursive:true});const p=await b.newPage({viewport:{width:w,height:h}});
 await p.setContent(`<body style="margin:0;background:${alpha?'transparent':BG}">`+fs.readFileSync(svg,'utf8').replace(/ width="[\d.]+" height="[\d.]+"/,` width="${w}" height="${h}" style="display:block"`));
 await p.evaluate(()=>{window.an=document.getAnimations();an.forEach(a=>a.pause())});
 for(let i=0;i<Math.round(dur*FPS);i++){await p.evaluate(t=>an.forEach(a=>a.currentTime=t),i*1000/FPS);await p.screenshot({path:`${T}${dir}/${String(i).padStart(4,'0')}.png`,omitBackground:alpha})}await p.close()};
const src=d=>['-framerate',''+FPS,'-i',`${T}${d}/%04d.png`];
const gif=(d,out,fps,s,al,c)=>ff(...src(d),'-filter_complex',`fps=${fps},scale=${s}:flags=lanczos,split[a][b];[a]palettegen=max_colors=${c}:stats_mode=full${al?':reserve_transparent=1':''}[p];[b][p]paletteuse=dither=none${al?':alpha_threshold=128':''}`,'-loop','0',out);
const mp4=['-c:v','libx264','-pix_fmt','yuv420p','-crf','16','-preset','medium','-movflags','+faststart'];
const [w,h]=fs.readFileSync(A+'.introv.svg','utf8').match(/viewBox="\S+ \S+ (\S+) (\S+)"/).slice(1).map(Number),W=1600,H=2*Math.round(W*h/w/2);
await Promise.all([...[['servir',3.4],['workspaces',4.2],['licuadora',2.4],['cargando',2.4]].map(async([n,d])=>{
 await cap(`${A}.${n}-full.svg`,n,1080,1080,d,false);await cap(`${A}svg/smoothie-${n}.svg`,n+'-e',256,256,d,true);
 await Promise.all([gif(n,`${A}gif/smoothie-${n}.gif`,25,'512:-1',false,96),gif(n+'-e',`${A}emoji/smoothie-${n}-128.gif`,d>3?15:20,'128:-1',true,40),ff('-stream_loop','2',...src(n),...mp4,`${A}video/smoothie-${n}.mp4`)])}),
 (async()=>{await cap(A+'.introv.svg','intro',W,H,4.6,true);await Promise.all([ff('-f','lavfi','-i','color=0x1C1420:s=1920x1080:r=50:d=4.6',...src('intro'),'-filter_complex','[0][1]overlay=(W-w)/2:(H-h)/2:shortest=1',...mp4,A+'video/smoothie-intro-1080p.mp4'),
  ff(...src('intro'),'-c:v','libvpx-vp9','-pix_fmt','yuva420p','-crf','20','-b:v','0','-auto-alt-ref','0','-cpu-used','4',A+'video/smoothie-intro-transparente.webm')])})(),
 (async()=>{await cap(A+'.intro-full.svg','introg',960,2*Math.round(960*h/w/2),6.5,false);await gif('introg',A+'gif/smoothie-intro.gif',25,'960:-1',false,96)})()]);
await b.close()})()
