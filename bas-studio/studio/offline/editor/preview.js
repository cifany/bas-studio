globalThis.StudioPreview = function(container,onError){
  const bas=new BasDanmaku({container,containerSize:[960,540],timeSyncFunc:()=>0});
  bas.workerDisabled=true;bas.visibleStatus=true;bas.paused=true;bas.init();
  const slots=new Map(),failed=new WeakSet(),root=bas.wrap;
  // The renderer inserts strings into its generated DOM. Keep BAS text literal.
  const escape=s=>s.replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c])).replace(/ /g,'&nbsp;');
  function compile(segment){
    if(segment.dm)return segment.dm;
    let dm,error;
    bas.parse({danmaku:{stime:0,text:segment.bas},success:v=>dm=v,error:v=>error=v});
    if(!dm?.defs?.length||dm.defs.length!==segment.parsed.count)throw Error('渲染器不接受此 BAS：'+(error?.message||error||'对象数不一致'));
    const clean=a=>{if(!a)return;delete a.target;for(const k of ['content','text'])if(typeof a[k]==='string' && /[<>"']/.test(a[k])){
      // The parser already encodes normal BAS text; also handle literal markup conservatively.
      if(!/^(?:[^<]|<br>)*$/.test(a[k]))a[k]=escape(a[k]);
    }};
    for(const x of dm.defs)clean(x.attrs);
    for(const set of dm.sets){clean(set.attrs);for(const x of set.items||[])clean(x.attrs);}
    bas.pretreatDanmaku(dm,true);segment.dm=dm;return dm;
  }
  function mount(s){
    const dm=compile(s),slot=document.createElement('div');slot.style.position='absolute';slot.style.inset='0';
    slot.className='bas-segment';slot.dataset.start=String(s.atMs);
    if(s.cueId!==undefined)slot.dataset.cue=String(s.cueId);
    if(s.copyId!==undefined)slot.dataset.copy=String(s.copyId);
    for(const event of ['animationend','webkitAnimationEnd'])slot.addEventListener(event,e=>e.stopPropagation(),true);
    root.append(slot);bas.wrap=slot;
    try{bas.drawDanmaku(dm);}catch(e){slot.remove();throw e;}finally{bas.wrap=root;}
    const items=[];
    for(const def of dm.defs){
      const el=slot.querySelector('.bas-danmaku-item--'+CSS.escape(def.name));if(!el)continue;
      const inner=el.querySelector('.bas-danmaku-item-inner'),delays=(el.style.animationDelay||'0s').split(',').map(parseFloat);
      const tracks=(dm.def2set[def.name]||[]).filter(row=>row.valueEnd&&['content','text','fontSize'].some(k=>Object.hasOwn(row.valueEnd,k))).sort((a,b)=>a.delay-b.delay);
      items.push({el,inner,delays,tracks,initial:inner?.innerHTML,font:inner?.style.fontSize,transform:inner?.style.transform,life:(s.parsed.objectMs?.get(def.name)??s.parsed.durationMs)/1000});
    }
    return {slot,items};
  }
  const clear=()=>{for(const {slot} of slots.values())slot.remove();slots.clear();};
  let previous=[],time=0,selection=null,shifts=null;
  function tick(segments,now,selected=null,translation=null){
    previous=segments;time=now;selection=selected;shifts=translation;
    const live=new Set(segments.filter(s=>now>=s.atMs&&now<s.atMs+s.parsed.durationMs));
    for(const [s,x] of slots)if(!live.has(s)){x.slot.remove();slots.delete(s);}
    for(const s of live){
      if(failed.has(s))continue;
      try{
        if(!slots.has(s))slots.set(s,mount(s));
        const mounted=slots.get(s);
        mounted.slot.classList.toggle('selected',s.cueId===selected);
        const shift=translation?.get(s)||'';
        if(mounted.shift!==shift){mounted.slot.style.translate=shift;mounted.shift=shift;}
        const dt=(now-s.atMs)/1000;
        for(const x of mounted.items){
          x.el.style.display=dt>=x.life?'none':'';
          x.el.style.animationDelay=x.delays.map(d=>(d-dt).toFixed(3)+'s').join(',');
          x.el.style.animationFillMode='forwards';x.el.style.animationPlayState='paused';
          let content=x.initial,font=null;
          for(const t of x.tracks){if(t.delay+t.duration>dt+.0001)continue;
            if(Object.hasOwn(t.valueEnd,'content'))content=t.valueEnd.content;
            else if(Object.hasOwn(t.valueEnd,'text'))content=t.valueEnd.text;
            if(Object.hasOwn(t.valueEnd,'fontSize'))font=t.valueEnd.fontSize;
          }
          if(x.inner&&content!==x.lastContent&&typeof content==='string'){x.inner.innerHTML=content;x.lastContent=content;}
          if(x.inner&&font!==x.lastFont){
            const f=font?.numType==='percent'?font.value*root.offsetWidth/100:font?.value??font;
            x.inner.style.fontSize=Number.isFinite(f)?Math.max(12,f)+'px':x.font;
            x.inner.style.transform=Number.isFinite(f)&&f<12?`scale(${f/12})`:x.transform;x.lastFont=font;
          }
        }
      }catch(e){failed.add(s);onError(e);}
    }
  }
  const resize=new ResizeObserver(()=>{clear();tick(previous,time,selection,shifts);});resize.observe(container);
  return {compile,tick};
};
