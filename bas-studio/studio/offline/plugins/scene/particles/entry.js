// Layered trajectories and gust model from BAS Studio.
const clamp=Fx.clamp;
const PT_THEMES={
  snow:{far:'·•',mid:'❅❆',near:'❄❅',colors:['#d8ecff','#ffffff','#a8dcff']},
  sakura:{far:'·•',mid:'❀❁',near:'✿❀',colors:['#ffd6e8','#ff9ecb','#ffb3d1']},
  stardust:{far:'·•',mid:'✧✦',near:'✦★',colors:['#d9c8ff','#ffe066','#8ee8ff']}
};
function ptPrng(seed){
  let a=(Math.floor(+seed)||2026)>>>0;
  return function(){
    a=(a+0x6D2B79F5)>>>0;
    let t=Math.imul(a^(a>>>15),1|a);
    t=(t+Math.imul(t^(t>>>7),61|t))^t;
    return ((t^(t>>>14))>>>0)/4294967296;
  };
}
function ptEvalTrajectory(p,o,steps=7){
  const kfs=[];
  for(let k=0;k<=steps;k++){
    const t=o.dur*k/steps;
    let x,y,rz;
    if(p.isSub){
      const tg=o.gustOn?o.gustAt:(o.dur*0.45);
      if(t<=tg){
        const shiver=(t>Math.max(0,tg-0.5))?Math.sin(t*32+p.phase)*0.6:0;
        x=p.x0+shiver; y=p.y0; rz=shiver*3;
      }else{
        const dt=t-tg, accel=1+0.28*dt;
        x=p.x0+(o.windX*p.wMul*accel)*dt+Math.sin(dt*p.freq+p.phase)*o.sway*0.65;
        y=p.y0+(o.windY*p.wMul+o.grav*0.22*dt)*dt+Math.cos(dt*p.freq+p.phase)*2.2;
        rz=p.rot0+dt*p.vrot*2.4;
      }
    }else{
      const dtG=(o.gustOn && t>o.gustAt)?(t-o.gustAt):0;
      const gx=dtG>0?(o.windX*p.lMul*(1+0.2*dtG)*dtG):0;
      const gy=dtG>0?(o.windY*p.lMul*dtG):0;
      x=p.x0+p.vx*t+Math.sin(t*p.freq+p.phase)*(o.sway*p.lMul)+gx;
      y=p.y0+(o.grav*p.lMul)*t+gy;
      rz=p.rot0+p.vrot*t+(dtG>0?dtG*85*p.lMul:0);
    }
    kfs.push({t:+t.toFixed(2),x:clamp(+x.toFixed(2),-25,125),y:clamp(+y.toFixed(2),-25,125),rz:+rz.toFixed(1)});
  }
  return kfs;
}

function generate({params:p,seed}){
  const theme=PT_THEMES[p.theme],rand=ptPrng(seed||2026), color=theme.colors;
  const o={dur:p.duration,sway:p.sway,grav:p.gravity,windX:p.windX,windY:p.windY,gustOn:p.gust||!!p.text.trim(),gustAt:clamp(p.gustAt,0,p.duration-.1)};
  const rows=[];
  const add=(particle,glyph,size,col,alpha,wait=0)=>{
    const keys=ptEvalTrajectory(particle,{...o,dur:o.dur-wait}),a=keys[0];
    rows.push({glyph,x:a.x,y:a.y,angle:a.rz,size,col,alpha,wait,life:o.dur-wait,steps:keys.slice(1).map(k=>[k.t,{x:k.x,y:k.y,rotateZ:k.rz}])});
  };
  for(let i=0;i<Math.round(p.count);i++){
    const u=rand(),layer=u<.42?0:u<.78?1:2,lMul=[.55,.95,1.42][layer],glyphs=[...(p[['far','mid','near'][layer]].trim()||theme[['far','mid','near'][layer]])];
    const particle={lMul,x0:4+rand()*92,y0:-4+rand()*68,vx:(rand()-.5)*4*lMul,freq:1.4+rand()*2.2,phase:rand()*Math.PI*2,rot0:(rand()-.5)*50,vrot:(rand()-.5)*55*lMul};
    add(particle,glyphs[Math.floor(rand()*glyphs.length)],([1.2,2.1,3.2][layer]+rand()*.7),color[layer],([.38,.65,.86][layer]+rand()*.12),rand()*Math.min(.6,o.dur*.18));
  }
  const text=[...p.text.trim().replace(/\s+/g,'')];let x=p.x-text.length*p.size/2;
  for(const glyph of text){add({isSub:true,wMul:.82+rand()*.55,x0:x+p.size/2,y0:p.y,freq:2+rand()*2,phase:rand()*6.283,rot0:0,vrot:(rand()-.35)*95},glyph,p.size,p.color,.98);x+=p.size;}
  return Fx.groups(rows, '分层粒子');
}
