globalThis.StudioCopyTools = function(api){
  'use strict';
  const M=StudioCopyModel,$=id=>document.getElementById(id),C='copy-',panel=$(C+'panel'),stage=$('stage'),canvas=$('canvas');
  const svg='http://www.w3.org/2000/svg',keys=['count','spread','duration','stagger'];
  const libraryKey='bas-studio-offline/subtitle-fx/presets@1',libraryFile='subtitle-fx-presets.json',maxLibrary=40,maxFile=128*1024;
  const drafts=new Map();
  let cue=null,draft=null,armed=false,stroke=null,busy=false,folder=null,presets=new Map(),libraryError='';
  let drawn=null,shown=null;
  const button=(id,type,fn)=>api.on(C+id,type,fn);
  const value=(id,v)=>{$(C+id).value=v;};
  const label=(id,text)=>{$(C+id).textContent=text;};
  const snapshot=c=>({x:c.x,y:c.y,start:c.start}),available=()=>api.pluginState()==='enabled';
  const pluginLabels={loading:'正在读取插件',installing:'正在校验插件',missing:'未安装',disabled:'已禁用'};
  const anchor=()=>draft.data.follow?cue:draft.origin;
  const millis=()=>Math.round(draft.data.duration*1000);
  const seconds=ms=>(ms/1000).toFixed(3).replace(/0+$/,'').replace(/\.$/,'');
  function formatTime(ms){return seconds(ms)+' s';}
  function durationOf(c){return (c.end-c.start)/1000;}
  function setData(data){
    draft.data=M.clean(data);draft.route=M.route(draft.data.path);draft.applied=false;
    if(!draft.data.follow)draft.origin=snapshot(cue);
    assignFields();invalidate();update();
  }
  function assignFields(){
    for(const key of keys)value(key,draft.data[key]);
    $(C+'follow').checked=draft.data.follow;value('adhesion',Math.round(draft.data.adhesion*100));
    phaseRows();
  }
  function invalidate(){drawn=null;shown=null;}
  function flag(){draft.applied=false;invalidate();update();}
  function controls(){
    const plugin=api.pluginState(),ready=!!cue&&plugin==='enabled';
    $(C+'toggle').hidden=panel.hidden=!cue;
    $(C+'work').hidden=!ready;$(C+'install').hidden=!cue||plugin!=='missing';$(C+'activate').hidden=!cue||plugin!=='disabled';
    $(C+'install-error').hidden=!cue||plugin!=='missing'||!$(C+'install-error').textContent;
    label('state',!cue?'':!ready?pluginLabels[plugin]:draft.applied?'已应用':api.hasEffect(cue.id)?'待重新生成':'');
    $(C+'generate').disabled=!ready||busy;
    $(C+'clear').disabled=!cue||!api.hasEffect(cue.id)||busy;
  }
  function select(next){
    if(next?.id!==cue?.id){
      finishDrawing();cue=next;draft=next?(drafts.get(next.id)||{data:M.defaults(durationOf(next)),origin:snapshot(next),applied:false}):null;
      if(draft){draft.route=M.route(draft.data.path);drafts.set(next.id,draft);assignFields();}
      invalidate();
    }else cue=next;
    update();
  }
  function reset(){select(null);drafts.clear();panel.open=false;}
  function forget(id){drafts.delete(id);if(cue?.id===id)select(null);}
  function changeCue(next){
    if(cue?.id!==next.id)return select(next);
    if(draft.applied&&['text','color','size','font','bold'].some(k=>cue[k]!==next[k]))draft.applied=false;
    cue=next;update();
  }
  function phaseRows(){
    const host=$(C+'phases');host.replaceChildren();
    for(const [i,[fraction,kind,power]] of draft.data.phases.entries()){
      const row=document.createElement('div');row.className='copy-phase';
      const input=document.createElement('input');input.type='number';input.min='0';input.max=seconds(millis()-1);input.step='0.001';input.value=seconds(Math.round(fraction*millis()));input.disabled=i===0;
      input.setAttribute('aria-label','第 '+(i+1)+' 段起点 / 秒');input.title=input.getAttribute('aria-label');
      const mode=document.createElement('select');mode.setAttribute('aria-label','第 '+(i+1)+' 段效果');
      for(const [key,text] of Object.entries(M.types))mode.add(new Option(text,key));mode.value=kind;
      const strength=document.createElement('input');strength.type='number';strength.min='0';strength.max='100';strength.step='1';strength.value=Math.round(power*100);
      strength.setAttribute('aria-label','第 '+(i+1)+' 段强度 / %');strength.title=strength.getAttribute('aria-label');strength.disabled=kind==='glide';
      const remove=document.createElement('button');remove.type='button';remove.className='sm danger';remove.textContent='×';remove.title='移除这个时间点';remove.setAttribute('aria-label',remove.title);remove.disabled=i===0;
      row.append(input,mode,strength,remove);host.append(row);
      input.addEventListener('change',()=>api.safe(()=>{
        try{
          const t=Math.round(input.valueAsNumber*1000)/millis();
          const phases=draft.data.phases.map((p,j)=>j===i?[t,p[1],p[2]]:p).sort((a,b)=>a[0]-b[0]);
          draft.data=M.clean({...draft.data,phases});flag();jump(t);
        }finally{phaseRows();}
      }));
      mode.addEventListener('change',()=>{draft.data.phases[i][1]=mode.value;strength.disabled=mode.value==='glide';flag();});
      strength.addEventListener('change',()=>{
        const n=strength.valueAsNumber;
        if(strength.validity.valid&&Number.isFinite(n)){draft.data.phases[i][2]=n/100;flag();}
        else strength.value=Math.round(draft.data.phases[i][2]*100);
      });
      remove.addEventListener('click',()=>{draft.data.phases.splice(i,1);phaseRows();flag();});
    }
    $(C+'add-phase').disabled=draft.data.phases.length>=M.maxPhases;
  }
  function marker(name,x,y){
    name.setAttribute('cx',String(x));name.setAttribute('cy',String(y));
  }
  function tick(now=api.time()){
    if(!cue||!panel.open||!available()||!api.editing()){
      $(C+'guide').setAttribute('hidden','');if(armed)finishDrawing();return;
    }
    $(C+'guide').removeAttribute('hidden');
    const a=anchor(),ms=M.clamp(now-a.start,0,millis()),t=ms/millis();
    if(shown!==ms){
      value('time',ms);label('time-value',formatTime(ms));
      const p=M.point(draft.route,t);marker($(C+'playhead'),a.x+p.x,a.y+p.y);shown=ms;
    }
    const points=stroke?.points;
    if(drawn?.route===draft.route&&drawn.x===a.x&&drawn.y===a.y&&drawn.points===points)return;
    const positions=points||draft.data.path.map(([x,y])=>[a.x+x,a.y+y]);
    const line=positions.map(p=>p.join(',')).join(' ');
    $(C+'path-line').setAttribute('points',line);$(C+'path-hit').setAttribute('points',line);
    const marks=$(C+'marks');marks.replaceChildren();
    if(!points)for(const [fraction,kind] of draft.data.phases){
      const p=M.point(draft.route,fraction),dot=document.createElementNS(svg,'circle'),title=document.createElementNS(svg,'title');
      dot.setAttribute('r','.82');marker(dot,a.x+p.x,a.y+p.y);title.textContent=formatTime(Math.round(fraction*millis()))+' · '+M.types[kind];dot.append(title);marks.append(dot);
    }
    $(C+'playhead').style.visibility=points?'hidden':'';
    const p=M.point(draft.route,t);marker($(C+'playhead'),a.x+p.x,a.y+p.y);
    drawn={route:draft.route,x:a.x,y:a.y,points};
  }
  function update(){
    controls();
    if(draft){
      label('adhesion-value',Math.round(draft.data.adhesion*100)+'%');
      $(C+'adhesion').style.setProperty('--p',Math.round(draft.data.adhesion*100)+'%');
      $(C+'time').max=millis();
    }
    tick();
  }
  function jump(t){api.seek(anchor().start+Math.round(t*millis()));}
  function finishDrawing(){
    const id=stroke?.id;stroke=null;armed=false;stage.classList.remove('copy-drawing');
    $(C+'draw').setAttribute('aria-pressed','false');$(C+'draw').classList.remove('picked');
    if(id!==undefined&&canvas.hasPointerCapture(id))canvas.releasePointerCapture(id);
    invalidate();
  }
  function position(e){
    const r=canvas.getBoundingClientRect();
    return [M.clamp((e.clientX-r.left)/r.width*100,0,100),M.clamp((e.clientY-r.top)/r.height*100,0,100)];
  }
  // Drawing takes precedence over caption dragging; an existing line can be clicked to scrub.
  canvas.addEventListener('pointerdown',e=>{
    if(e.button!==0||!cue||!panel.open||!available()||!api.editing())return;
    if(armed){
      if(stroke)return;
      e.preventDefault();e.stopImmediatePropagation();api.pause();stroke={id:e.pointerId,points:[position(e)]};
      canvas.setPointerCapture(e.pointerId);invalidate();tick();
    }else if(e.target.id===C+'path-hit'){
      e.preventDefault();e.stopImmediatePropagation();const [x,y]=position(e),a=anchor();
      jump(M.nearest(draft.route,x-a.x,y-a.y,canvas.clientWidth/Math.max(1,canvas.clientHeight)));
    }
  });
  canvas.addEventListener('pointermove',e=>{
    if(stroke?.id!==e.pointerId)return;
    e.preventDefault();e.stopImmediatePropagation();
    const p=position(e),last=stroke.points.at(-1);
    if(stroke.points.length<600&&Math.hypot(p[0]-last[0],p[1]-last[1])>=.45){stroke.points.push(p);invalidate();tick();}
  });
  canvas.addEventListener('pointerup',e=>{
    if(stroke?.id!==e.pointerId)return;
    e.preventDefault();e.stopImmediatePropagation();
    const points=stroke.points,p=position(e),last=points.at(-1),a=anchor();
    if(Math.hypot(p[0]-last[0],p[1]-last[1])>=.15)points.push(p);
    finishDrawing();
    try{draft.data.path=M.simplify(points.map(([x,y])=>[x-a.x,y-a.y]));draft.route=M.route(draft.data.path);flag();api.status('已更新轨迹');}
    catch(error){tick();api.status(error.message,true);}
  });
  for(const type of ['pointercancel','lostpointercapture'])canvas.addEventListener(type,e=>{if(stroke?.id===e.pointerId){finishDrawing();tick();}});
  canvas.addEventListener('dblclick',e=>{if(armed||e.target.id===C+'path-hit')e.stopImmediatePropagation();});
  window.addEventListener('keydown',e=>{if(e.key==='Escape'&&armed){finishDrawing();tick();}});

  button('toggle','click',()=>{
    api.enter();panel.open=!panel.open;update();
    if(panel.open)panel.scrollIntoView({block:'start'});
  });
  panel.addEventListener('toggle',()=>{if(panel.open&&cue&&!api.editing())api.enter();update();});
  button('activate','click',()=>{api.enable();$(C+'count').focus({preventScroll:true});});
  api.fileInput(C+'plugin-file',512*1024,async ([file])=>{
    label('install-error','');
    try{await api.install(file);if(cue&&panel.open&&available())$(C+'count').focus({preventScroll:true});}
    catch(error){label('install-error',error.message);update();throw error;}
  });
  button('draw','click',()=>{
    if(armed){finishDrawing();tick();return;}
    api.enter();api.pause();armed=true;stage.classList.add('copy-drawing');
    $(C+'draw').setAttribute('aria-pressed','true');$(C+'draw').classList.add('picked');canvas.scrollIntoView({block:'nearest'});tick();
  });
  button('reset-path','click',()=>{finishDrawing();draft.data.path=M.defaults().path;draft.route=M.route(draft.data.path);flag();});
  button('time','input',e=>jump(e.target.valueAsNumber/millis()));
  for(const key of keys)button(key,'change',e=>{
    const input=e.target,old=draft.data[key];
    try{if(!Number.isFinite(input.valueAsNumber)||!input.validity.valid)throw Error('复制参数超出范围');
      draft.data=M.clean({...draft.data,[key]:input.valueAsNumber});if(key==='duration')phaseRows();flag();
    }catch(error){input.value=old;throw error;}
  });
  button('adhesion','input',e=>{draft.data.adhesion=e.target.valueAsNumber/100;flag();});
  button('follow','change',e=>{draft.data.follow=e.target.checked;if(!draft.data.follow)draft.origin=snapshot(cue);flag();});
  button('add-phase','click',()=>{
    const max=millis(),at=M.clamp(Math.round(api.time()-anchor().start),1,max-1),phases=draft.data.phases;
    if(phases.some(p=>Math.round(p[0]*max)===at))throw Error('当前时间已有效果点');
    const combined=[...phases,[at/max,'glide',.5]].sort((a,b)=>a[0]-b[0]);
    draft.data=M.clean({...draft.data,phases:combined});phaseRows();flag();
  });
  button('generate','click',async()=>{
    if(busy||!cue)return;
    const item=draft,data=M.clean(draft.data);
    busy=true;controls();
    try{await api.generate(cue,snapshot(anchor()),data);if(item===draft&&JSON.stringify(item.data)===JSON.stringify(data))item.applied=true;}
    finally{busy=false;update();}
  });
  button('clear','click',()=>{api.remove(cue.id);flag();});

  function nameOf(name){
    if(typeof name!=='string'||!name.trim()||name.trim().length>48||/[\x00-\x1f\x7f]/.test(name))throw Error('请输入有效的预设名称');
    return name.trim();
  }
  function decode(text){
    if(text.length>maxFile)throw Error('预设文件过大');
    const data=JSON.parse(text);
    if(data?.schema!==1||!Array.isArray(data.presets)||data.presets.length>maxLibrary)throw Error('预设文件格式无效');
    const items=new Map();
    for(const row of data.presets){const name=nameOf(row?.name);if(items.has(name))throw Error('预设名称重复');items.set(name,M.clean(row.settings));}
    return items;
  }
  // Compact on disk so even the maximum number of 24-point recipes fits the import limit.
  const stored=items=>JSON.stringify({schema:1,presets:[...items].map(([name,settings])=>({name,settings}))})+'\n';
  function library(choice=''){
    $(C+'presets').replaceChildren(new Option('选择预设',''),...[...presets.keys()].sort((a,b)=>a.localeCompare(b,'zh-CN')).map(s=>new Option(s,s)));
    value('presets',choice);$(C+'delete-preset').disabled=!presets.has(choice);
    label('library-state',folder?'数据目录：'+folder.name:libraryError||'浏览器本地库');
  }
  function remember(items){
    if(items.size>maxLibrary)throw Error('最多保存 40 个预设');
    presets=items;
    try{localStorage.setItem(libraryKey,stored(items));libraryError='';}
    catch{libraryError='浏览器存储不可用';}
  }
  async function persist(items,choice,message){
    if(folder){
      const dir=folder;
      if(items.size>maxLibrary)throw Error('最多保存 40 个预设');
      const file=await dir.getFileHandle(libraryFile,{create:true}),writer=await file.createWritable();
      try{await writer.write(stored(items));await writer.close();}
      catch(error){await writer.abort().catch(()=>{});throw error;}
    }
    remember(items);library(choice);api.status(message+(libraryError&&!folder?'（仅本次会话）':''));
  }
  let writing=false;
  async function storageAction(fn){
    if(writing)return;
    writing=true;
    try{await fn();}finally{writing=false;}
  }
  button('save','click',()=>storageAction(async()=>{
    const name=nameOf($(C+'preset-name').value),items=new Map(presets);items.set(name,M.clean(draft.data));
    await persist(items,name,'已保存预设：'+name);
  }));
  button('presets','change',e=>{
    const name=e.target.value;
    $(C+'delete-preset').disabled=!presets.has(name);
    if(!presets.has(name))return;
    finishDrawing();setData(presets.get(name));value('preset-name',name);api.status('已载入预设：'+name);
  });
  button('delete-preset','click',()=>storageAction(async()=>{
    const items=new Map(presets);items.delete($(C+'presets').value);
    await persist(items,'','已删除预设');value('preset-name','');
  }));
  button('folder','click',()=>storageAction(async()=>{
    if(!globalThis.showDirectoryPicker)throw Error('此浏览器不能连接数据目录，可导出或导入预设');
    let selected;
    try{selected=await showDirectoryPicker({mode:'readwrite',id:'bas-studio-subtitle-fx'});}catch(error){if(error.name==='AbortError')return;throw error;}
    let items=new Map(presets);
    try{
      const file=await (await selected.getFileHandle(libraryFile)).getFile();
      if(file.size>maxFile)throw Error('预设文件过大');
      items=new Map([...items,...decode(await file.text())]);
    }catch(error){if(error.name!=='NotFoundError')throw error;}
    if(items.size>maxLibrary)throw Error('合并后的预设超过 40 个');
    folder=selected;remember(items);library();api.status('已连接数据目录：'+folder.name);
  }));
  button('export','click',()=>{
    const items=presets.size?presets:new Map([['当前预设',M.clean(draft.data)]]);
    api.saveFile(libraryFile,stored(items),'application/json');
  });
  api.fileInput(C+'preset-file',maxFile,([file])=>storageAction(async()=>{
    const loaded=decode(await file.text());await persist(new Map([...presets,...loaded]),'','已导入 '+loaded.size+' 个预设');
  }));
  try{const stored=localStorage.getItem(libraryKey);if(stored)presets=decode(stored);}catch{libraryError='本地预设无法读取';}
  library();
  return {select,changeCue,forget,reset,update,tick};
};
