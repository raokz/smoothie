// une subtrazados en un solo contorno: entra [[d,...],...], sale [d,...]
const paper=require('paper/dist/paper-core.js');paper.setup(new paper.Size(2000,1000));
const z=d=>d.replace(/-?\d+\.\d+(e-?\d+)?/g,x=>' '+(+(+x).toFixed(2))).replace(/ +/g,' ').replace(/ ?([,a-zA-Z]) ?/g,'$1').replace(/c0,0 0,0 0,0/g,'').replace(/ -/g,'-');
console.log(JSON.stringify(JSON.parse(require('fs').readFileSync(0,'utf8')).map(l=>{let r=null;for(const d of l){const c=new paper.CompoundPath(d);c.fillRule='nonzero';const u=c.unite();r=r?r.unite(u):u}return z(r.pathData)})));
