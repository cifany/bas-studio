function generate({params:p}){
  if(!p.text.trim())throw Error('请输入轨道文字');
  const rgb=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16));
  const c0=rgb(p.color),c1=rgb(p.endColor);
  const mix=u=>'#'+c0.map((v,i)=>Math.round(v+(c1[i]-v)*u).toString(16).padStart(2,'0')).join('');
  const point=u=>{
    const t=u*2*Math.PI*p.cycles;let x=p.x,y=p.y,rz=0;
    switch(p.mode){
      case 'sine':x+=p.dx*(2*u-1);y+=p.dy*Math.sin(t);rz=Math.cos(t)*8;break;
      case 'spiral':x+=p.dx*Math.cos(t)*u;y+=p.dy*Math.sin(t)*u;rz=18*Math.sin(t);break;
      case 'bounce':x+=p.dx*(2*u-1);y-=p.dy*Math.abs(Math.sin(t/2))*(1-.55*u);rz=10*Math.sin(t);break;
      case 'bezier':{const k=1-u;x+=3*k*k*u*p.ctrlX+3*k*u*u*p.ctrlX2+u*u*u*p.dx;y+=3*k*k*u*p.ctrlY+3*k*u*u*p.ctrlY2+u*u*u*p.dy;break;}
      case 'flip3d':return {x,y,rotateZ:0,rotateX:u*360,rotateY:u*180};
      case 'linear':x+=p.dx*u;y+=p.dy*u;rz=p.rotation*u;break;
      case 'rotate':rz=u*p.rotation;break;
    }
    return {x,y,rotateZ:rz};
  };
  const a=point(0),count=Math.round(p.steps);
  const o={glyph:p.text.trim(),x:a.x,y:a.y,angle:a.rotateZ,rx:a.rotateX||0,ry:a.rotateY||0,col:p.color,size:p.size,life:p.duration,
    steps:Array.from({length:count},(_,i)=>{const u=(i+1)/count;return [u*p.duration,{...point(u),...(p.gradient||p.mode==='gradient'?{color:mix(u)}:{})}];})};
  return [Fx.unit([o],'运动轨道')];
}
