function subtitleCopies(p,seed){
  const M=StudioCopyModel,{path,phases,follow,adhesion,spread,count,stagger,duration}=M.clean(p);
  const lines=p.text.split(/\r?\n/).map(s=>s.trim()).filter(Boolean);
  if(!lines.length||lines.length>8)throw Error('请输入 1–8 行复制字幕');
  const full=Fx.ms(duration),line=M.route(path),phaseAngle=Fx.rng(seed)()*Math.PI*2;
  const stiffness=12+138*adhesion*adhesion,omega=Math.sqrt(stiffness),damping=.64+.29*adhesion;
  const decay=omega*damping,frequency=omega*Math.sqrt(1-damping*damping);
  const keys=new Set([full,...line.pieces.map(s=>Math.round(s.to/line.length*full))]);
  // Preserve every time marker and sample each short effect before filling the remaining budget.
  for(const [i,[start,kind,power]] of phases.entries()){
    const end=phases[i+1]?.[0]??1,parts=kind==='glide'||!power?1:5;
    for(let j=0;j<parts;j++)keys.add(Math.round((start+(end-start)*j/parts)*full));
  }
  const samples=Math.min(32,Math.max(10,Math.ceil(full/95)));
  for(let i=1;i<samples&&keys.size<58;i++)keys.add(Math.round(i/samples*full));
  const keyframes=[...keys].sort((a,b)=>a-b);

  function offset(t,phase){
    let i=phases.length-1;
    while(phases[i][0]>t)i--;
    const [start,kind,power]=phases[i],u=(t-start)/((phases[i+1]?.[0]??1)-start),edge=Math.sin(Math.PI*u);
    const amp=(4+spread*.48)*power;
    if(kind==='gravity')return [0,-4*amp*u*(1-u),0];
    if(kind==='spring')return [0,amp*edge*Math.exp(-2.8*u)*Math.sin(6*Math.PI*u+phase),6*edge*Math.sin(6*Math.PI*u+phase)*power];
    if(kind==='wave'){
      const normal=M.point(line,t),n=amp*edge*Math.sin(4*Math.PI*u+phase);
      return [-normal.ty*n,normal.tx*n,7*edge*Math.cos(4*Math.PI*u+phase)*power];
    }
    if(kind==='orbit')return [amp*edge*Math.cos(4*Math.PI*u+phase),amp*.66*edge*Math.sin(4*Math.PI*u+phase),10*edge*Math.sin(4*Math.PI*u+phase)*power];
    return [0,0,0];
  }
  // Closed-form step of q'' + 2ζωq' + ω²(q - target) = 0 with a held target.
  function pursue(axis,target,dt){
    const q=axis.x-target,v=axis.v,w=frequency,b=(v+decay*q)/w;
    const s=Math.sin(w*dt),c=Math.cos(w*dt),e=Math.exp(-decay*dt),f=q*c+b*s;
    axis.x=target+e*f;axis.v=e*(w*(b*c-q*s)-decay*f);
  }
  const result=[];
  for(let i=0;i<count;i++){
    const a=phaseAngle+i*Math.PI*(3-Math.sqrt(5));
    const radius=spread*(.54+.46*Math.sqrt((i+1)/count))*(1-.74*adhesion);
    const dx=radius*Math.cos(a),dy=.72*radius*Math.sin(a);
    const delay=Math.min(Fx.ms(stagger*i),Math.floor(full*.65)),life=full-delay;
    function target(t){
      const u=t/full,q=M.point(line,u),[ox,oy,rotateZ]=offset(u,a);
      return {x:p.x+q.x+dx+ox,y:p.y+q.y+dy+oy,rotateZ};
    }
    const alpha=t=>.8-.48*Math.max(0,((t-delay)/life-.68)/.32);
    const initial=target(delay),x={x:initial.x,v:0},y={x:initial.y,v:0};
    const steps=[];let t=delay;
    for(const key of keyframes){
      if(key<=delay)continue;
      while(t<key){
        const step=Math.min(16,key-t),q=target(t+step*.5);pursue(x,q.x,step/1000);pursue(y,q.y,step/1000);t+=step;
      }
      steps.push([(key-delay)/1000,{x:x.x,y:y.x,rotateZ:target(key).rotateZ,alpha:alpha(key)}]);
    }
    for(const [j,glyph] of lines.entries()){
      const dy=(j-(lines.length-1)/2)*p.size*1.95;
      const row={glyph,x:initial.x,y:initial.y+dy,size:p.size,col:p.color,bold:p.bold?1:0,fontFamily:p.font,alpha:alpha(delay),angle:initial.rotateZ,life:life/1000,
        steps:dy?steps.map(([s,v])=>[s,{...v,y:v.y+dy}]):steps};
      result.push(Fx.unit([row],follow?'跟随复制':'固定复制',delay));
    }
  }
  return result;
}

function generate({params:p,seed}){
  if(p.mode==='copies')return subtitleCopies(p,seed);
  const glyphs=[...p.text.replace(/\s+/g,'')];if(!glyphs.length)throw Error('请输入字幕');
  const color=['#ff86a7','#ffab6f','#ffe483','#a9eb85','#76dbe2','#9da8ff','#ff9bcc'],rng=Fx.rng(seed),life=p.duration;
  if(p.mode==='hero'){
    const rows=[0,1,2].map(i=>{
      const wait=i*.09,end=life-wait;
      return {glyph:p.text,x:p.x,y:p.y,size:p.size*(1.28-i*.12),col:[p.color,'#8ee8ff','#ff9ecb'][i],bold:1,strokeWidth:i?1.3:2.4,strokeColor:p.color,alpha:[1,.36,.18][i],wait,life:end,
        steps:Array.from({length:10},(_,n)=>{const u=(n+1)/10,t=u*Math.PI*2-i*.85;return [u*end,{x:p.x+13*Math.sin(t),y:p.y+3.2*Math.cos(t),rotateZ:4*Math.cos(t)}];})};
    });
    return [Fx.unit(rows,'重音主体与两道残影')];
  }
  const size=Math.min(p.size,80/glyphs.length);
  const rows=glyphs.map((glyph,i)=>{
    const x=p.x+(i-(glyphs.length-1)/2)*size,y=p.y,wait=Math.min(.1,life*.3/glyphs.length)*i,end=life-wait,dx=(rng()-.2)*70,dy=(rng()-.7)*54,rz=(rng()-.4)*660;
    return {glyph,x,y,size,col:p.mode==='wind'?p.color:color[i%color.length],wait,life:end,rx:p.mode==='flip3d'?-90:0,
      steps:Array.from({length:8},(_,j)=>{const u=(j+1)/8,t=u*Math.PI*3-i*.65,v=Math.max(0,(u-.4)/.6);let a;
        if(p.mode==='wind')a={x:x+dx*v*v,y:y+dy*v,rotateZ:rz*v};
        else if(p.mode==='wave')a={x,y:y+4.2*Math.sin(t),rotateZ:5*Math.cos(t),color:color[(i+j)%color.length]};
        else if(p.mode==='flip3d')a={x,y:y+2*(1-u),rotateX:-90+u*450,rotateY:180*(1-u),color:color[(i+j)%color.length]};
        else a={x,y:y+3.2*(1-u),color:color[(i+j)%color.length]};
        return [u*end,a];})};
  });
  return Fx.groups(rows,'字幕预设');
}
