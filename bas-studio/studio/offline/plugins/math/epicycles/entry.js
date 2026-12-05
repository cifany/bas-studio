// Fourier samples, relative angles and parent layout from BAS Studio.
const n2=Fx.n,pct=x=>Fx.n(x)+'%';
const EP_SHAPES={
  heart:u=>{const t=u*Math.PI*2;return [16*Math.pow(Math.sin(t),3),13*Math.cos(t)-5*Math.cos(2*t)-2*Math.cos(3*t)-Math.cos(4*t)];},
  star:u=>{const t=u*Math.PI*2,a=t-Math.PI/2,m=t%(Math.PI*2/5),r=Math.cos(Math.PI/5)/Math.cos(m-Math.PI/5);return [Math.cos(a)*r,Math.sin(a)*r];},
  butterfly:u=>{const t=u*Math.PI*2;const r=Math.exp(Math.cos(t))-2*Math.cos(4*t)-Math.pow(Math.sin(t/12),5);return [Math.sin(t)*r,Math.cos(t)*r];},
  infinity:u=>{const t=u*Math.PI*2;return [Math.cos(t)/(1+Math.sin(t)*Math.sin(t)),Math.sin(t)*Math.cos(t)/(1+Math.sin(t)*Math.sin(t))];},
  square:u=>{const t=u*Math.PI*2,c=Math.cos(t),s=Math.sin(t),p=4;return [Math.sign(c)*Math.pow(Math.abs(c),2/p),Math.sign(s)*Math.pow(Math.abs(s),2/p)];},
  lissajous:u=>{const t=u*Math.PI*2;return [Math.sin(3*t),Math.sin(2*t)];},
  rose:u=>{const t=u*Math.PI*2,r=Math.cos(5*t);return [Math.cos(t)*r,Math.sin(t)*r];}
};
function epSample(shape,n=192){
  const f=EP_SHAPES[shape]||EP_SHAPES.heart,pts=[];
  for(let i=0;i<n;i++){const [x,y]=f(i/n);pts.push([x,y]);}
  return pts;
}
function epFourier(pts,terms,maxK=24){
  const N=pts.length,all=[];
  let dcx=0,dcy=0;
  for(let n=0;n<N;n++){dcx+=pts[n][0];dcy+=pts[n][1];}
  dcx/=N;dcy/=N;
  for(let k=1;k<=maxK;k++){
    let re=0,im=0;
    for(let n=0;n<N;n++){
      const a=2*Math.PI*k*n/N,cos=Math.cos(a),sin=Math.sin(a);
      re+=pts[n][0]*cos+pts[n][1]*sin;
      im+=pts[n][1]*cos-pts[n][0]*sin;
    }
    re/=N;im/=N;
    const amp=Math.hypot(re,im);
    if(amp>1e-9) all.push({k,amp,phase:Math.atan2(im,re)});
  }
  all.sort((a,b)=>b.amp-a.amp);
  const dc=Math.hypot(dcx,dcy),hasDC=dc>Math.max(1e-9,(all[0]?.amp||0)*0.02);
  const picked=all.slice(0,Math.max(1,hasDC?terms-1:terms)).sort((a,b)=>a.k-b.k);
  const out=[];
  if(hasDC) out.push({k:0,amp:dc,phase:Math.atan2(dcy,dcx)});
  for(const c of picked) out.push(c);
  return out;
}
function epCascade(o){
  const pts=epSample(o.shape,192),coef=epFourier(pts,o.terms),maxR=coef.reduce((s,c)=>s+c.amp,0)||1;
  const radii=coef.map(c=>c.amp/maxR*o.size);
  return {coef,radii};
}
/* 级联画笔的绝对笔尖位置：Σ r_i·(cos(k_iθ+φ_i), sin(k_iθ+φ_i)) */
function epTip(coef,radii,theta){
  let x=0,y=0;
  for(let i=0;i<coef.length;i++){
    const a=coef[i].k*theta+coef[i].phase;
    x+=radii[i]*Math.cos(a);y+=radii[i]*Math.sin(a);
  }
  return [x,y];
}
function epBuildBas(o){
  const {coef,radii}=epCascade(o);
  const maxTerms=8;
  const terms=Math.min(coef.length,maxTerms);
  const usedCoef=coef.slice(0,terms),usedRadii=radii.slice(0,terms);
  const dots=Math.round(o.dots);
  const lines=[],chains=[],dur=n2(o.dur),turn=360;
  const fs=r=>n2(Math.max(0.05,2*r/0.92));
  const DEG=180/Math.PI;
  let prevK=0,prevPhase=0;
  for(let i=0;i<terms;i++){
    const name='r'+(i+1),parent=i?' parent = "r'+i+'"':'';
    const x=i?'x = 46% y = 0%':'x = 50% y = 50%';
    /* 子层继承父层旋转：自身只写「世界角 - 父世界角」的增量 */
    const init=(usedCoef[i].phase-prevPhase)*DEG;
    const dK=usedCoef[i].k-prevK;
    lines.push('def text '+name+' { content = "◯" fontSize = '+fs(usedRadii[i])+'% '+x+' anchorX = 0.5 anchorY = 0.5 color = 0x'+o.color+' alpha = '+(i?'0.55':'0.4')+' rotateZ = '+n2(init)+parent+' duration = '+dur+'s }');
    chains.push('set '+name+' {} 0.02s\nthen set '+name+' { rotateZ = '+n2(init+dK*turn)+' } '+dur+'s\nthen set '+name+' {} 0.2s');
    prevK=usedCoef[i].k;prevPhase=usedCoef[i].phase;
  }
  const pen='r'+terms;
  lines.push('def text p1 { content = "●" fontSize = '+fs(Math.max(0.6,o.size*0.035))+'% x = 46% y = 0% anchorX = 0.5 anchorY = 0.5 color = 0x'+o.color+' alpha = 1 parent = "'+pen+'" duration = '+dur+'s }');
  const samples=[];
  for(let s=0;s<=dots;s++) samples.push(epTip(usedCoef,usedRadii,s/dots*Math.PI*2));
  for(let s=0;s<dots;s++){
    const [x,y]=samples[s],t0=s/dots*o.dur;
    lines.push('def text d'+(s+1)+' { content = "◆" fontSize = '+n2(Math.max(0.28,o.size*0.022))+'% x = '+pct(50+x)+' y = '+pct(50+y*(16/9))+' anchorX = 0.5 anchorY = 0.5 color = 0x'+o.color+' alpha = 0 duration = '+n2(o.dur-t0+0.3)+'s }');
    chains.push('set d'+(s+1)+' {} '+n2(t0)+'s\nthen set d'+(s+1)+' { alpha = 0.9 } 0.04s\nthen set d'+(s+1)+' {} '+n2(Math.max(0.05,o.dur-t0))+'s');
  }
  const text=lines.join('\n')+'\n'+chains.join('\n')+'\n';
  return {text,objects:terms+dots+1,dur:o.dur,coef:usedCoef,radii:usedRadii,terms,dots};
}

function generate({params:p}){
  const out=epBuildBas({shape:p.shape,terms:Math.round(p.terms),dots:Math.round(p.dots),size:p.size,dur:p.duration,color:p.color.slice(1)});
  if(!out.terms)throw Error('轮廓没有有效谐波');
  return [{offsetMs:0,bas:out.text,label:'傅里叶本轮级联与笔迹'}];
}
