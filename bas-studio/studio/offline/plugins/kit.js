// Bundled with verified plugin entries, not with the editor.
const Fx=(()=>{
  const clamp=(x,a,b)=>Math.min(b,Math.max(a,x));
  const n=x=>{if(!Number.isFinite(x))throw Error('效果含无效数值');return String(Math.round(x*1000)/1000);};
  const ms=x=>Math.round(x*1000);
  const esc=x=>String(x).replace(/["\\\x00-\x1f\u2028\u2029]/g,c=>c==='"'?'“':c==='\\'?'＼':' ');
  const color=x=>{const c=String(x).replace(/^#/,'');if(!/^[a-f0-9]{6}$/i.test(c))throw Error('颜色无效');return '0x'+c;};
  const rng=seed=>{let s=(seed>>>0)||1;return()=>{s^=s<<13;s^=s>>>17;s^=s<<5;return (s>>>0)/4294967296;};};
  const fields=o=>Object.entries(o).map(([k,v])=>`${k} = ${v}`).join(' ');
  const attrs=o=>Object.fromEntries(Object.entries(o).map(([k,v])=>[k,
    ['content','fontFamily','parent'].includes(k)?'"'+esc(v)+'"':['x','y','fontSize','width','height'].includes(k)?n(v)+'%':
    ['color','strokeColor'].includes(k)?color(v):n(v)]));
  function bas(objects){
    const definitions=[],sets=[];
    if(!objects.length)throw Error('效果未产生任何对象');
    for(const [i,o] of objects.entries()){
      const name=o.name||'a'+(i+1),{glyph,x=50,y=50,size=3,alpha=1,dx=0,dy=0,life=4,angle=0,rx=0,ry=0,col='#ffffff',wait=0,fontFamily='Noto Sans CJK SC',anchorX=.5,anchorY=.5}=o;
      const def={content:glyph||'　',x,y,fontSize:size,alpha:wait>0?0:alpha,rotateZ:angle,rotateX:rx,rotateY:ry,color:col,anchorX,anchorY,fontFamily};
      for(const k of ['bold','strokeWidth','strokeColor','parent','width','height'])if(o[k]!==undefined)def[k]=o[k];
      const fa={...attrs(def),duration:Math.max(1,ms(wait+life))+'ms'};
      definitions.push(`def text ${name} { ${fields(fa)} }`);
      let chain=0,elapsed=0;
      const set=(v,t)=>{if(t<0)throw Error('动画时序无效');sets.push(`${chain++?'then ':''}set ${name} { ${fields(attrs(v))} } ${t}ms`);elapsed+=t;};
      const delay=ms(wait),duration=Math.max(1,ms(life));
      if(delay>0){set({},delay);set({alpha},0);}
      let key=0;
      for(const [t,v] of o.steps||[]){const next=clamp(ms(t),key,duration);if(next>key){set(v,next-key);key=next;}}
      if((dx||dy)&&!o.steps){set({x:x+dx,y:y+dy},duration);key=duration;}
      if(elapsed<delay+duration)set({},delay+duration-elapsed);
    }
    return [...definitions,...sets].join('\n')+'\n';
  }
  const unit=(objects,label,offsetMs=0)=>({offsetMs,bas:bas(objects),label});
  function groups(objects,label,offsetMs=0,batch=1){return Array.from({length:Math.ceil(objects.length/batch)},(_,i)=>unit(objects.slice(i*batch,i*batch+batch),label,offsetMs));}
  return {clamp,n,ms,esc,color,rng,bas,unit,groups};
})();
