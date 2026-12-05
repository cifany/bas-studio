(() => {
  'use strict';
  const $=id=>document.getElementById(id),B=StudioBAS,P=StudioProject,Z=StudioZip,H=StudioPlugins;
  const video=$('video'),view=StudioPreview($('bas-stage'),e=>status(e.message,true));
  const state={cues:[],raw:[],previewRaw:[],segments:[],runs:[],materials:[],selected:null,output:0,now:0,dirty:false,playing:false,plugin:null,mode:'edit',picture:'overlay'};
  const cuePreview=new WeakMap(),copyEffects=new Map(),palette=['#ffffff','#ff0000','#ff8800','#ffe000','#00ff00','#00ffff','#0088ff','#8800ff','#ff88ff','#000000'];
  let nextId=1,videoURL=null,clockStart=0,raf=0,removeId=null,repeat=null,pluginReady=false,projectEpoch=0,drag=null,pendingVideoSeek=null;
  function status(text,error=false){for(const id of ['status','plugin-status']){$(id).textContent=text;$(id).dataset.error=String(error);}}
  const secs=ms=>String(ms/1000), time=ms=>`${Math.floor(ms/60000)}:${(ms%60000/1000).toFixed(2).padStart(5,'0')}`;
  const num=id=>$(id).valueAsNumber,toMs=x=>Math.round(x*1000),clamp=(n,a,b)=>Math.max(a,Math.min(n,b));
  const put=(id,value)=>{$(id).value=value;};
  function btn(text,fn,title){const b=document.createElement('button');b.type='button';b.className='sm';b.textContent=text;b.onclick=()=>safe(fn);if(title){b.title=title;b.setAttribute('aria-label',title);}return b;}
  async function safe(fn){try{return await fn();}catch(e){status(e?.message||String(e),true);}}
  const on=(id,type,fn)=>$(id).addEventListener(type,e=>safe(()=>fn(e)));
  const show=id=>{if(!$(id).open)$(id).showModal();};
  function pressed(el,on){el.classList.toggle('on',on);el.setAttribute('aria-pressed',String(on));}
  function setPicture(picture){
    state.picture=picture;$('stage').dataset.view=picture;
    for(const el of document.querySelectorAll('.basControls [data-view]'))pressed(el,el.dataset.view===picture);
    drawPreview();
  }
  function tab(which){
    if(which==='plugins'){if(!$('pane-plugins').open)status('本地插件 · 无需登录');show('pane-plugins');return;}
    if($('pane-plugins').open)$('pane-plugins').close();
    state.mode=which==='cues'?'edit':'real';$('stage').dataset.mode=state.mode;
    pressed($('tab-cues'),state.mode==='edit');pressed($('mode-real'),state.mode==='real');
    if(state.picture==='video')setPicture('overlay');else drawPreview();
  }
  function saveFile(name,data,type){
    const url=URL.createObjectURL(new Blob([data],{type})),a=document.createElement('a');a.href=url;a.download=name;document.body.append(a);a.click();a.remove();setTimeout(()=>URL.revokeObjectURL(url),3000);
  }
  function fileInput(input,max,fn){
    on(input,'change',e=>{const files=[...e.target.files];e.target.value='';if(!files.length)return;if(files.some(f=>f.size>max))throw Error('所选文件超过离线容量限制');return fn(files);});
  }
  const copyId='subtitle-fx';
  let copyInstalling=false;
  function copyPluginState(){
    if(!pluginReady)return 'loading';
    if(copyInstalling)return 'installing';
    const item=H.list().find(x=>x.decl.id===copyId);
    return !item?'missing':item.enabled?'enabled':'disabled';
  }
  const copyTools=StudioCopyTools({on,safe,fileInput,saveFile,status,pause,
    time:()=>state.now,seek:ms=>{pause();clock(ms);},enter:()=>tab('cues'),
    editing:()=>state.mode==='edit'&&state.picture!=='video',pluginState:copyPluginState,
    hasEffect:id=>copyEffects.has(id),generate:applyCopies,remove:removeCopies,
    enable:()=>{
      const persisted=H.enable(copyId,true);catalog();
      status('已启用 字幕特效'+(persisted?'':'（本次会话）'));
    },
    install:async file=>{
      if(copyPluginState()!=='missing')return;
      copyInstalling=true;copyTools.update();
      try{
        const {item,persisted}=await H.install(await file.arrayBuffer(),copyId);
        status('已安装 '+item.name+(persisted?'':'（本次会话）'));
      }finally{copyInstalling=false;catalog();}
    }
  });
  function duration(){
    if(Number.isFinite(video.duration)&&videoURL)return Math.round(video.duration*1000)||1;
    return Math.min(P.MAX_TIME,Math.max(30000,state.now,...state.cues.map(c=>Math.max(c.end,copyEffects.has(c.id)?copyEnd(c,copyEffects.get(c.id)):0)),...state.segments.map(s=>s.atMs+s.parsed.durationMs)));
  }
  function drawPreview(){
    copyTools.tick(state.now);
    if(state.picture==='video'){view.tick([],state.now);return;}
    if(state.mode==='real'&&!state.dirty){view.tick(state.segments,state.now);return;}
    // The export snapshot is separate; only compile caption slices that are visible now.
    const live=[...state.previewRaw],shifts=new Map();
    for(const c of state.cues){
      const effect=copyEffects.get(c.id);
      if(effect&&state.now>=copyStart(c,effect)&&state.now<copyEnd(c,effect)){
        const at=copyStart(c,effect),[dx,dy]=copyShift(c,effect);
        if(effect.previewAt!==at){effect.previewAt=at;effect.live=effect.preview.map(s=>({...s,atMs:at+s.atMs,copyId:c.id}));}
        for(const seg of effect.live){live.push(seg);if(dx||dy)shifts.set(seg,dx+'% '+dy+'%');}
      }
      if(state.now<c.start||state.now>=c.end)continue;
      const at=c.start+Math.floor((state.now-c.start)/13000)*13000;
      let entry=cuePreview.get(c);
      if(entry?.at!==at){
        const packed=packRows(cueRows(c,at,Math.min(13000,c.end-at)),'modern');
        entry={at,segments:packed.map(s=>({...s,cueId:c.id}))};cuePreview.set(c,entry);
      }
      live.push(...entry.segments);
    }
    view.tick(live,state.now,state.mode==='edit'?state.selected:null,shifts);
  }
  function clock(ms,fromVideo=false){
    if(!Number.isFinite(ms))return;state.now=clamp(Math.round(ms),0,fromVideo||videoURL?duration():P.MAX_TIME);
    const max=duration();if(!fromVideo&&videoURL&&Number.isFinite(video.duration))video.currentTime=state.now/1000;
    if(document.activeElement!==$('clock'))put('clock',secs(state.now));
    if(Number($('seek').max)!==max/1000)$('seek').max=max/1000;
    put('seek',secs(state.now));$('total').textContent='/ '+time(max);
    $('seek').style.setProperty('--p',`${state.now/max*100}%`);$('playhead').style.left=`${state.now/max*100}%`;
    drawPreview();
  }
  function pause(){state.playing=false;video.pause();cancelAnimationFrame(raf);$('play').textContent='▶';$('play').title='播放';$('play').setAttribute('aria-label','播放');}
  async function play(){
    if(state.playing){pause();return;}
    if(state.now>=duration())clock(0);
    if(videoURL){try{await video.play();}catch{throw Error('视频不可播放；请选择本机支持的格式');}}
    state.playing=true;clockStart=performance.now()-state.now/video.playbackRate;$('play').textContent='❚❚';$('play').title='暂停';$('play').setAttribute('aria-label','暂停');
    const tick=t=>{if(!state.playing)return;const ms=videoURL?Math.round(video.currentTime*1000):Math.round((t-clockStart)*video.playbackRate);clock(Math.min(ms,duration()),true);if(ms>=duration()||video.ended)pause();else raf=requestAnimationFrame(tick);};raf=requestAnimationFrame(tick);
  }
  function summarizeCue(c){
    put('cue-duration',secs(c.end-c.start));put('cue-hex',c.color.slice(1));
    $('cue-pos').textContent=`${time(c.start)} – ${time(c.end)}`;$('cue-name').textContent=c.text;
    for(const b of $('swatches').children)b.classList.toggle('on',b.dataset.color===c.color.toLowerCase());
  }
  function editorCue(c,at=state.now){
    state.selected=c?.id??null;
    const defaults={text:'',start:Math.min(at,P.MAX_TIME-250),end:Math.min(at+3000,P.MAX_TIME),x:50,y:50,size:3.4,color:'#ffffff',font:'Noto Sans CJK SC',bold:true};
    const item={...defaults,...c};
    for(const [k,v] of Object.entries(item))if(k!=='id'&&k!=='bold')put('cue-'+k,['start','end'].includes(k)?secs(v):v);
    $('cue-bold').checked=item.bold;$('cue-save').textContent=c?'应用修改':'添加文字';$('cue-delete').hidden=!c;
    summarizeCue(item);copyTools.select(c||null);
  }
  function selectCue(c,jump=true){pause();editorCue(c);tab('cues');if(jump)clock(c.start);timeline();}
  function addCue(x=50,y=50){
    const start=Math.max(0,Math.min(state.now,duration()-250)),end=Math.min(start+3000,P.MAX_TIME);
    const c={id:nextId++,text:'新字幕',start,end,x,y,size:3.4,color:'#ffffff',font:'Noto Sans CJK SC',bold:true};
    state.cues.push(c);state.cues.sort((a,b)=>a.start-b.start);dirty();selectCue(c);$('cue-text').focus();$('cue-text').select();status('已加一条字幕');
  }
  function timeline(){
    const max=duration(),r=$('ruler'),tracks=$('tracks'),ends=[];r.replaceChildren();tracks.replaceChildren();
    for(let i=0;i<=6;i++){const s=document.createElement('span');s.textContent=time(i*max/6);r.append(s);}
    for(const x of [...state.cues.map(c=>({start:c.start,end:c.end,text:c.text,selected:c.id===state.selected,click:()=>selectCue(c)})),
      ...state.segments.map((s,i)=>({start:s.atMs,end:s.atMs+s.parsed.durationMs,text:'BAS '+(i+1),isBas:true,click:()=>selectOutput(i,true)}))].sort((a,b)=>a.start-b.start||Number(a.isBas||false)-Number(b.isBas||false))){
      if(x.start>=max)continue;
      let lane=ends.findIndex(e=>e<=x.start);if(lane<0)lane=ends.length;ends[lane]=x.end;
      const b=btn('',x.click,`${time(x.start)} · ${x.text.slice(0,120)}`),label=document.createElement('span');label.textContent=x.text;
      b.append(label);b.className='blk'+(x.isBas?' bas':'')+(x.selected?' sel':'');Object.assign(b.style,{top:`${lane*25+2}px`,left:`${x.start/max*100}%`,width:`${clamp((x.end-x.start)/max*100,0.7,100-x.start/max*100)}%`});tracks.append(b);
    }
    tracks.style.minHeight=`${Math.max(56,ends.length*25+2)}px`;
    $('cue-list-panel').hidden=!state.cues.length;
    $('subtitle-count').textContent=state.cues.length?`${state.cues.length} 句`:'未载入字幕';$('subtitle-count').toggleAttribute('data-loaded',!!state.cues.length);
    $('cue-list').replaceChildren(...state.cues.map(c=>{const b=btn(`${secs(c.start)}s  ${c.text.replace(/\n/g,' ')}`,()=>selectCue(c));b.classList.toggle('picked',state.selected===c.id);return b;}));
  }
  function cueRows(c,at,span){
    const lines=c.text.split(/\r?\n/).filter(s=>s.trim());
    return lines.map((line,i)=>({atMs:at,bas:B.cue(line,{...c,fontFamily:c.font,y:c.y+(i-(lines.length-1)/2)*c.size*1.95,durationMs:span}),label:'文字 '+c.id}));
  }
  function cueUnits(){
    const rows=[];
    for(const c of state.cues)for(let at=c.start;at<c.end;at+=13000)rows.push(...cueRows(c,at,Math.min(13000,c.end-at)));
    return rows;
  }
  function packRows(rows,tier){
    const segments=P.pack(rows,tier);
    for(const s of segments){s.parsed=B.parse(s.bas);view.compile(s);}
    return segments;
  }
  function copyStart(c,effect){return effect.params.follow?c.start:effect.origin.start;}
  function copyEnd(c,effect){return copyStart(c,effect)+toMs(effect.params.duration);}
  function copyShift(c,effect){return effect.params.follow?[c.x-effect.origin.x,c.y-effect.origin.y]:[0,0];}
  function translateCopy(unit,dx,dy){
    if(!dx&&!dy)return unit.bas;
    const position=attrs=>{
      const out={...attrs};
      for(const [k,delta] of [['x',dx],['y',dy]])if(delta&&out[k]!==undefined){
        if(!out[k].endsWith('%'))throw Error('复制特效必须使用画布百分比坐标');
        out[k]=Math.round((Number(out[k].slice(0,-1))+delta)*1000)/1000+'%';
      }
      return out;
    };
    const p=unit.parsed,move=o=>({...o,attrs:position(o.attrs)});
    return B.serialize([{parsed:{...p,defs:new Map([...p.defs].map(([id,d])=>[id,move(d)])),sets:p.sets.map(move)}}]);
  }
  function copyUnits(){
    const rows=[];
    for(const c of state.cues){
      const effect=copyEffects.get(c.id);if(!effect)continue;
      const at=copyStart(c,effect),[dx,dy]=copyShift(c,effect);
      for(const row of effect.units)rows.push({atMs:at+row.offsetMs,bas:translateCopy(row,dx,dy),label:row.label});
    }
    return rows;
  }
  function copyRecords(){
    return state.cues.flatMap(c=>{
      const e=copyEffects.get(c.id);if(!e)return [];
      const [dx,dy]=copyShift(c,e),params={...e.params,x:e.params.x+dx,y:e.params.y+dy};
      return [{id:copyId,version:e.version,params,materials:[],seed:e.seed,playAtMs:copyStart(c,e)}];
    });
  }
  const allRuns=()=>[...state.runs,...copyRecords()];
  const make=(raw=state.raw,tier=$('tier').value)=>packRows([...cueUnits(),...copyUnits(),...raw],tier);
  async function applyCopies(c,origin,data){
    const params={...data,mode:'copies',path:JSON.stringify(data.path),phases:JSON.stringify(data.phases),
      text:c.text,x:origin.x,y:origin.y,size:c.size,color:c.color,font:c.font,bold:c.bold};
    if(origin.start+toMs(data.duration)>P.MAX_TIME)throw Error('复制特效超出项目允许的时间范围');
    const seed=7,epoch=projectEpoch,made=await H.run(copyId,params,{},seed);
    const current=state.cues.find(x=>x.id===c.id);
    if(epoch!==projectEpoch||!current)throw Error('原字幕已移除，未应用复制特效');
    if(current!==c)throw Error('原字幕已有改动，请重新生成复制特效');
    const units=made.result.map(row=>({...row,parsed:B.parse(row.bas)}));
    const preview=packRows(units.map(row=>({atMs:row.offsetMs,bas:row.bas,label:row.label})),'modern');
    copyEffects.set(c.id,{origin,params:made.params,version:made.version,seed,units,preview,previewAt:null});
    dirty();renderOutput();
    if(state.selected===c.id){pause();tab('cues');const start=data.follow?c.start:origin.start;
      if(state.now<start||state.now>=start+toMs(data.duration))clock(start);
      else clock(state.now,true);
    }else drawPreview();
    status('已生成 '+data.count+' 个复制字幕');
  }
  function removeCopies(id){
    if(!copyEffects.delete(id))return;
    dirty();renderOutput();clock(state.now,true);status('已移除复制特效');
  }
  function storeRaw(raw,preview=packRows(raw,$('tier').value)){state.raw=raw;state.previewRaw=preview;}
  function replaceSegments(segments,autoSeek=false){
    state.segments=segments;state.dirty=false;state.output=0;
    if(autoSeek&&segments.length&&!segments.some(s=>state.now>=s.atMs&&state.now<s.atMs+s.parsed.durationMs))clock(segments[0].atMs);
    renderOutput();timeline();clock(state.now,true);
  }
  function generate(showOutput=true){
    if(state.dirty)replaceSegments(make(),showOutput);
    if(showOutput){tab('output');status(state.segments.length?`已生成 ${state.segments.length} 段 BAS`:'尚无可生成内容');}
  }
  function selectOutput(i,jump){
    state.output=i;if(jump){const s=state.segments[i];pause();clock(s.atMs+Math.min(200,Math.floor(s.parsed.durationMs/3)));tab('output');}renderOutput();
  }
  function move(i,d){const a=state.segments;const j=i+d;if(j<0||j>=a.length)return;[a[i],a[j]]=[a[j],a[i]];selectOutput(j,false);timeline();status('已调整发送顺序；播放时刻未变');}
  function renderOutput(){
    const a=state.segments;
    $('segment-summary').textContent=state.dirty?'待重新生成':a.length?`${a.length} 段 · 发送顺序`:'未生成';
    $('segment-list').replaceChildren(...a.map((s,i)=>{
      const li=document.createElement('li'),b=btn(`${i+1} · ${secs(s.atMs)}s · ${s.parsed.count} 对象`,()=>selectOutput(i,true),`播放第 ${i+1} 段（${s.parsed.bytes} 字节）`);b.className='label sm'+(i===state.output?' picked':'');
      const up=btn('↑',()=>move(i,-1),'发送顺序上移'),down=btn('↓',()=>move(i,1),'发送顺序下移');up.disabled=state.dirty||!i;down.disabled=state.dirty||i===a.length-1;li.className='card';li.append(b,up,down);return li;
    }));
    $('export-bas').disabled=$('copy-bas').disabled=$('show-source').disabled=!a[state.output]||state.dirty;put('bas-source',a[state.output]?.bas||'');
    const runs=allRuns();$('recorded-effects').hidden=!runs.length;
    $('runs-list').replaceChildren(...runs.map((r,i)=>btn(`${i+1} · ${r.id} ${r.version} · ${secs(r.playAtMs)}s`,()=>prepareRepeat(r),'按记录载入参数')));
  }
  function dirty(){if(!state.dirty){state.dirty=true;renderOutput();}timeline();}
  function readCue(save=false){
    const c={id:state.selected??nextId,text:$('cue-text').value.trim(),start:toMs(num('cue-start')),end:toMs(num('cue-end')),x:num('cue-x'),y:num('cue-y'),size:num('cue-size'),color:$('cue-color').value,font:$('cue-font').value,bold:$('cue-bold').checked};
    if(!c.text||!P.int(c.start)||!P.int(c.end,c.start+1)||![c.x,c.y,c.size].every(Number.isFinite)||c.size<.1||c.size>40||c.x< -100||c.x>200||c.y< -100||c.y>200){if(save)throw Error('请输入有效文字、位置及起止时刻');return;}
    const index=state.cues.findIndex(x=>x.id===c.id),effect=copyEffects.get(c.id);
    if(effect?.params.follow&&copyEnd(c,effect)>P.MAX_TIME){
      put('cue-start',secs(state.cues[index].start));status('跟随的复制特效超出项目允许的时间范围',true);return;
    }
    const updated=index<0||Object.keys(c).some(k=>c[k]!==state.cues[index][k]);
    if(updated){
      if(index<0){state.cues.push(c);nextId++;state.selected=c.id;$('cue-save').textContent='应用修改';$('cue-delete').hidden=false;}else state.cues[index]=c;
      state.cues.sort((a,b)=>a.start-b.start);copyTools.changeCue(c);dirty();
    }
    if(document.activeElement!==$('cue-duration'))put('cue-duration',secs(c.end-c.start));
    if(document.activeElement!==$('cue-hex'))put('cue-hex',c.color.slice(1));
    $('cue-pos').textContent=`${time(c.start)} – ${time(c.end)}`;$('cue-name').textContent=c.text;
    for(const b of $('swatches').children)b.classList.toggle('on',b.dataset.color===c.color.toLowerCase());
    if(state.now<c.start||state.now>=c.end){pause();clock(c.start);}else clock(state.now,true);
    if(save)status('文字已保存');
  }
  function parseSubs(source){
    source=source.replace(/^\ufeff/,'').replace(/\r\n?/g,'\n');
    const ms=s=>{const m=s.trim().match(/^(?:(\d+):)?(\d{1,2}):(\d{2})[.,](\d{1,3})(?:\s|$)/);return m&&+m[2]<60&&+m[3]<60?((+(m[1]||0)*3600+ +m[2]*60+ +m[3])*1000)+Number(m[4].padEnd(3,'0')):NaN;};
    const out=[];function add(a,b,text){const start=ms(a),end=ms(b);text=text.replace(/<[^>]*>|\{[^}]*\}/g,'').trim();if(P.int(start)&&P.int(end,start+1)&&text)out.push({id:nextId++,start,end,text,x:50,y:82,size:3.2,color:'#ffffff',font:'Noto Sans CJK SC',bold:true});}
    if(/^\[Events\]/im.test(source)){
      let events=false,keys=['layer','start','end','style','name','marginl','marginr','marginv','effect','text'];
      for(const line of source.split('\n')){if(/^\[/.test(line))events=/^\[Events\]/i.test(line);if(!events)continue;
        if(/^Format:/i.test(line))keys=line.slice(7).split(',').map(k=>k.trim().toLowerCase());
        if(/^Dialogue:/i.test(line)){const p=line.slice(9).split(',');const si=keys.indexOf('start'),ei=keys.indexOf('end'),ti=keys.indexOf('text');if(si>=0&&ei>=0&&ti===keys.length-1&&p.length>=keys.length)add(p[si],p[ei],p.slice(ti).join(',').replace(/\\[nN]/g,'\n'));}
      }
    }else for(const group of source.split(/\n[ \t]*\n/)){
      const lines=group.split('\n'),i=lines.findIndex(l=>l.includes('-->'));if(i<0)continue;
      const [a,b]=lines[i].split('-->');add(a,b,lines.slice(i+1).join('\n'));
    }
    if(!out.length||out.length>2000)throw Error('没有可导入的字幕，或字幕超过 2000 条');return out;
  }
  function materialSet(ref,data){state.materials=state.materials.filter(x=>x.ref!==ref);if(data)state.materials.push(data);}
  const meta=()=>{
    const plugins=allRuns();
    return P.validateMeta({schema:1,video:{id:$('video-id').value.trim(),part:num('part'),title:$('title').value.trim()||'未命名视频'},generatedAt:new Date().toISOString(),editorVersion:P.VERSION,plugins,materials:state.materials,randomSeed:plugins.at(-1)?.seed??0,tier:$('tier').value});
  };
  function clearVideo(){
    pause();if(videoURL)URL.revokeObjectURL(videoURL);videoURL=null;pendingVideoSeek=null;video.removeAttribute('src');video.load();
    $('canvas').style.removeProperty('--aspect');$('media-name').textContent='未载入视频';$('media-name').removeAttribute('data-loaded');
  }
  function pluginFields(id,params){
    const info=H.list().find(x=>x.decl.id===id&&x.enabled);if(!info)throw Error('请先安装并启用该插件');
    state.plugin=id;$('plugin-title').textContent=info.decl.name+' · '+info.decl.version;
    const data=params||H.getSettings(id);
    $('plugin-fields').replaceChildren(...info.decl.fields.map(f=>{
      const label=document.createElement('label');label.className=f.type==='boolean'?'check':'stack';const text=document.createElement('span');text.textContent=f.label;
      const control=document.createElement(f.type==='textarea'?'textarea':f.type==='select'?'select':'input');control.id='p-'+f.key;control.dataset.kind=f.type;
      if(f.type==='select')for(const [v,t] of f.options){const o=document.createElement('option');o.value=v;o.textContent=t;control.add(o);}
      else if(control.tagName==='INPUT')control.type=f.type==='boolean'?'checkbox':f.type;
      if(f.type==='number'){control.min=f.min;control.max=f.max;control.step=f.step||'any';control.required=true;}
      if(f.type==='file'){control.required=!!f.required;control.accept=f.accept||'';}
      else if(f.type==='boolean')control.checked=data[f.key];
      else{control.value=data[f.key];if(f.maxLength)control.maxLength=f.maxLength;}
      label.append(...(f.type==='boolean'?[control,text]:[text,control]));return label;
    }));
    $('plugin-from-cue').hidden=!info.decl.fields.some(f=>f.key==='text')||!state.selected;
    $('plugin-form').hidden=false;put('plugin-start',secs(state.now));put('plugin-seed',7);tab('plugins');
  }
  function prepareRepeat(r){
    const x=H.list().find(x=>x.decl.id===r.id&&x.enabled&&x.decl.version===r.version);if(!x)throw Error('重新生成需先安装并启用 '+r.id+' '+r.version);
    pluginFields(r.id,r.params);repeat=r;put('plugin-start',secs(r.playAtMs));put('plugin-seed',r.seed);status(r.materials.length?'请选择记录中的原始素材：'+r.materials.map(m=>m.name).join('、'):'已载入记录参数；生成后将新增 BAS');
  }
  function payload(){
    const params={},files={};for(const el of $('plugin-fields').querySelectorAll('input,textarea,select')){
      const key=el.id.slice(2);switch(el.dataset.kind){case 'file':if(el.files.length)files[key]=el.files[0];break;case 'boolean':params[key]=el.checked;break;case 'number':params[key]=el.valueAsNumber;break;default:params[key]=el.value;}
    }
    return {params,files};
  }
  function catalog(){
    const by=H.list();$('plugin-count').textContent=by.length;const dest=$('catalog');dest.replaceChildren();
    if(!by.length){const p=document.createElement('p');p.className='section-empty';p.textContent='暂无已安装插件';dest.append(p);}
    for(const [k,t] of Object.entries(H.category)){
      const rows=by.filter(x=>x.decl.category===k);if(!rows.length)continue;
      const h=document.createElement('h3');h.textContent=t;dest.append(h);
      for(const {decl,enabled} of rows){
        const row=document.createElement('div');row.className='plugin-entry';row.dataset.plugin=decl.id;row.dataset.enabled=String(enabled);
        const n=document.createElement('strong');n.textContent=`${decl.name} · ${decl.version}`;
        const open=btn('参数',()=>{repeat=null;pluginFields(decl.id);});open.disabled=!enabled;
        const toggle=btn(enabled?'禁用':'启用',()=>{const saved=H.enable(decl.id,!enabled);catalog();status((enabled?'已禁用':'已启用')+(saved?'':'（本页生效，浏览器存储不可用）'));});
        const remove=btn('卸载',()=>{removeId=decl.id;$('uninstall-name').textContent=decl.name;$('clear-settings').checked=false;$('uninstall').returnValue='cancel';$('uninstall').showModal();});
        row.append(n,open,toggle,remove);dest.append(row);
      }
    }
    if(!by.some(x=>x.decl.id===state.plugin&&x.enabled)){$('plugin-form').hidden=true;state.plugin=null;repeat=null;}
    copyTools.update();
  }
  on('tab-cues','click',()=>tab('cues'));on('mode-real','click',()=>tab('output'));on('tab-plugins','click',()=>tab('plugins'));
  for(const [id,dialog] of [['open-project-menu','project-menu'],['open-export-menu','project-menu'],['show-source','source-dialog']])on(id,'click',()=>show(dialog));
  for(const [id,dialog] of [['close-plugins','pane-plugins'],['close-project','project-menu'],['close-source','source-dialog']])on(id,'click',()=>$(dialog).close());
  fileInput('video-file',P.MAX_TIME*500,async ([file])=>{
    clearVideo();pendingVideoSeek=state.now;videoURL=URL.createObjectURL(file);video.src=videoURL;
    if($('title').value==='未命名视频')put('title',file.name.replace(/\.[^.]+$/,''));
    $('media-name').textContent=file.name;$('media-name').setAttribute('data-loaded','');status('已选择本地视频');materialSet('video',await P.material(file,'video'));
  });
  video.addEventListener('loadedmetadata',()=>{
    if(video.videoWidth&&video.videoHeight)$('canvas').style.setProperty('--aspect',String(video.videoWidth/video.videoHeight));
    const at=pendingVideoSeek??state.now;pendingVideoSeek=null;timeline();clock(at);
  });
  video.addEventListener('seeked',()=>{if(videoURL)clock(video.currentTime*1000,true);});
  video.addEventListener('ended',pause);video.addEventListener('error',()=>{if(videoURL)status('当前浏览器无法解码所选视频',true);});
  fileInput('subs-file',2*1024*1024,async ([file])=>{
    const result=parseSubs(await file.text()).sort((a,b)=>a.start-b.start),ref='subs-'+nextId;
    materialSet(ref,await P.material(file,ref));state.cues.push(...result);state.cues.sort((a,b)=>a.start-b.start);dirty();
    const first=result[0];
    if(first.start<duration()){selectCue(first);status(`已导入 ${result.length} 条字幕`);}else{editorCue(first);tab('cues');status(`已导入 ${result.length} 条字幕，起始时间超出当前视频`);}
  });
  fileInput('bas-file',1600000,async files=>{
    const atMs=state.now,raw=await Promise.all(files.map(async f=>({bas:await f.text(),atMs,label:P.safeName(f.name),split:true,keepSeparate:true})));
    const base=[...state.raw,...raw],segments=make(base);storeRaw(base);replaceSegments(segments);tab('output');status(`已导入 ${files.length} 个 BAS 文件 · ${time(atMs)}`);
  });
  function openProject(project){
    for(const s of project.segments)view.compile(s);
    if((state.cues.length||state.raw.length)&&!confirm('打开项目将替换当前时间轴。继续？'))return;
    projectEpoch++;clearVideo();state.cues=[];copyEffects.clear();copyTools.reset();state.runs=project.meta.plugins;state.materials=project.meta.materials;repeat=null;
    storeRaw(project.segments.map(s=>({bas:s.bas,atMs:s.atMs,keepSeparate:true,split:true,label:'项目 BAS'})),project.segments);
    put('title',project.meta.video.title);put('video-id',project.meta.video.id);put('part',project.meta.video.part);put('tier',project.meta.tier);
    $('project-menu').close();editorCue(null,project.segments[0].atMs);replaceSegments(project.segments);selectOutput(0,true);status(`已打开项目数据 · ${project.segments.length} 段 BAS`);
  }
  fileInput('project-file',Z.MAX,async ([file])=>openProject(await P.importZip(await file.arrayBuffer())));
  fileInput('project-folder',Z.MAX,async files=>openProject(await P.importFolder(files)));
  fileInput('plugin-file',512*1024,async files=>{
    if(!pluginReady)throw Error('插件管理正在初始化，请稍后重试');
    const messages=[],errors=[];for(const f of files){try{const v=await H.install(await f.arrayBuffer());messages.push(v.item.name+(v.persisted?'':'（本次会话）'));}catch(e){errors.push(f.name+'：'+e.message);}}
    catalog();status([messages.length?'已安装 '+messages.join('、'):'',...errors].filter(Boolean).join(' · '),!!errors.length);
  });
  fileInput('config-file',512*1024,async ([f])=>{
    if(!pluginReady)throw Error('插件管理正在初始化');const {missing,persisted}=H.applyConfig(JSON.parse(await f.text()));catalog();
    if(state.plugin){repeat=null;pluginFields(state.plugin);}status('已导入清单与设置'+(missing.length?'；需单独导入原插件：'+missing.join('、'):'')+(persisted?'':'（本次会话）'));
  });
  on('export-config','click',()=>saveFile('BAS-Studio-插件清单.json',JSON.stringify(H.config(),null,2)+'\n','application/json'));
  on('uninstall','close',e=>{if(e.target.returnValue!=='remove'||!removeId)return;const clear=$('clear-settings').checked;H.remove(removeId,clear);catalog();status(clear?'已卸载并清除设置':'已卸载，已保留设置');removeId=null;});
  on('plugin-from-cue','click',()=>{const c=state.cues.find(v=>v.id===state.selected);if(!c||!$('p-text'))return;put('p-text',c.text);put('plugin-start',secs(c.start));for(const k of ['x','y','size','color'])if($('p-'+k))put('p-'+k,c[k]);});
  on('save-settings','click',()=>{H.setSettings(state.plugin,payload().params);status('设置已保存');});
  on('plugin-form','submit',async e=>{
    e.preventDefault();const id=state.plugin,{params,files}=payload(),seed=num('plugin-seed'),atMs=toMs(num('plugin-start')),r=repeat,epoch=projectEpoch;
    if(!P.int(atMs))throw Error('播放时刻无效');
    $('run-plugin').disabled=true;
    try{
      if(r){
        if(Object.keys(files).length!==r.materials.length)throw Error('请重选原始素材');
        for(const expected of r.materials){if(!files[expected.ref])throw Error('缺素材：'+expected.name);const got=await P.material(files[expected.ref],expected.ref);if(got.size!==expected.size||got.sha256!==expected.sha256)throw Error('素材与原记录不符：'+expected.name);}
      }
      const made=await H.run(id,params,files,seed);if(epoch!==projectEpoch)throw Error('当前项目已切换，已丢弃生成结果');
      const raw=[...state.raw,...made.result.map(x=>({atMs:atMs+x.offsetMs,bas:x.bas,label:x.label||id}))];
      const segments=make(raw);const preview=packRows(raw,$("tier").value);H.setSettings(id,made.params);storeRaw(raw,preview);
      state.runs.push({id,version:made.version,params:made.params,materials:made.materials,seed,playAtMs:atMs});
      replaceSegments(segments);pause();clock(atMs);tab('output');status('已生成特效 · '+made.result.length+' 组');repeat=null;
    }finally{$('run-plugin').disabled=false;}
  });
  on('cue-form','submit',e=>{e.preventDefault();readCue(true);});
  for(const id of ['cue-text','cue-font','cue-size','cue-bold','cue-color','cue-start','cue-end','cue-x','cue-y'])on(id,'input',()=>readCue());
  on('cue-hex','input',e=>{if(/^[0-9a-f]{6}$/i.test(e.target.value)){put('cue-color','#'+e.target.value);readCue();}});
  on('cue-duration','input',()=>{const end=toMs(num('cue-start')+num('cue-duration'));if(P.int(end,toMs(num('cue-start'))+1)){put('cue-end',secs(end));readCue();}});
  for(const [id,key,value] of [['cue-center','x',50],['cue-bottom','y',98]])on(id,'click',()=>{put('cue-'+key,value);readCue();});
  for(const c of palette){const b=btn('',()=>{put('cue-color',c);readCue();},c);b.className='sw';b.dataset.color=c;b.style.backgroundColor=c;$('swatches').append(b);}
  on('add','click',()=>addCue());
  on('cue-delete','click',()=>{const id=state.selected;state.cues=state.cues.filter(c=>c.id!==id);copyEffects.delete(id);copyTools.forget(id);editorCue(null);dirty();renderOutput();clock(state.now,true);status('已删除文字');});
  const cueByTarget=e=>state.cues.find(c=>String(c.id)===e.target.closest?.('[data-cue]')?.dataset.cue);
  const round10=x=>Math.round(x*10)/10;
  on('canvas','pointerdown',e=>{
    if(e.button!==0||state.mode!=='edit'||state.picture==='video'||!e.target.closest?.('.bas-danmaku-item-inner'))return;
    const c=cueByTarget(e);if(!c)return;
    if(c.id!==state.selected)selectCue(c,false);else pause();
    drag={id:e.pointerId,cueId:c.id,originX:e.clientX,originY:e.clientY,x:c.x,y:c.y,moved:false};
  });
  on('canvas','pointermove',e=>{
    if(!drag||e.pointerId!==drag.id||drag.cueId!==state.selected)return;
    const dx=e.clientX-drag.originX,dy=e.clientY-drag.originY;
    if(!drag.moved){if(Math.hypot(dx,dy)<3)return;drag.moved=true;$('canvas').setPointerCapture(e.pointerId);$('stage').classList.add('dragging');}
    const r=$('canvas').getBoundingClientRect();put('cue-x',round10(clamp(drag.x+dx/r.width*100,0,100)));put('cue-y',round10(clamp(drag.y+dy/r.height*100,0,100)));readCue();
  });
  function endDrag(){drag=null;$('stage').classList.remove('dragging');}
  for(const event of ['lostpointercapture','pointercancel'])on('canvas',event,endDrag);
  window.addEventListener('pointerup',endDrag);
  on('canvas','dblclick',e=>{
    if(state.mode!=='edit'||state.picture==='video')return;
    const c=cueByTarget(e);if(c){selectCue(c,false);$('cue-text').focus();$('cue-text').select();return;}
    const r=$('canvas').getBoundingClientRect();addCue(round10((e.clientX-r.left)/r.width*100),round10((e.clientY-r.top)/r.height*100));
  });
  on('generate','click',()=>generate());
  on('tier','change',()=>{dirty();drawPreview();status('预算档已更新');});
  on('clock','change',()=>{pause();clock(toMs(num('clock')));timeline();});
  on('seek','input',()=>{pause();clock(toMs(num('seek')));});
  on('ruler','click',e=>{const r=$('ruler').getBoundingClientRect();pause();clock((e.clientX-r.left)/r.width*duration());});
  on('play','click',play);on('rewind','click',()=>{pause();clock(0);});
  const stepFrame=d=>{pause();clock(state.now+d*33);};
  on('frame-prev','click',()=>stepFrame(-1));on('frame-next','click',()=>stepFrame(1));
  function stepCue(d){
    const idx=state.cues.findIndex(c=>c.id===state.selected);
    const found=state.cues[idx>=0?idx+d:d>0?0:state.cues.length-1];if(found)selectCue(found);
  }
  on('prev-cue','click',()=>stepCue(-1));on('next-cue','click',()=>stepCue(1));
  on('play-rate','change',()=>{if(state.playing&&!videoURL)clockStart=performance.now()-state.now/Number($('play-rate').value);video.playbackRate=Number($('play-rate').value);});
  on('mute','click',()=>{video.muted=!video.muted;pressed($('mute'),video.muted);});
  on('volume','input',()=>{video.volume=num('volume');$('volume').style.setProperty('--p',`${video.volume*100}%`);});
  on('bas-bg','input',()=>{$('stage').style.setProperty('--bas-bg',$('bas-bg').value);});
  on('fullscreen','click',()=>document.fullscreenElement?document.exitFullscreen():$('stage').parentElement.requestFullscreen());
  for(const el of document.querySelectorAll('.basControls [data-view]'))el.addEventListener('click',()=>setPicture(el.dataset.view));
  on('export-bas','click',()=>{const s=state.segments[state.output];if(s)saveFile(String(state.output+1).padStart(3,'0')+'.bas',s.bas,'text/plain;charset=utf-8');});
  on('copy-bas','click',async()=>{const s=state.segments[state.output];if(!s)return;try{await navigator.clipboard.writeText(s.bas);status('已复制本段 BAS');}catch{show('source-dialog');$('bas-source').focus();$('bas-source').select();if(document.execCommand('copy'))status('已复制本段 BAS');else status('已选中本段 BAS');}});
  on('export-project','click',async()=>{generate(false);const x=await P.exportZip(meta(),state.segments);saveFile(x.root+'.zip',x.bytes,'application/zip');$('project-menu').close();status(`已导出项目 · ${x.plan.entries.length} 段待发送 BAS`);});
  mountStudioPublishing(()=>{
    generate(false);
    return {bvid:$('video-id').value.trim(),part:num('part')||1,segments:state.segments};
  });

  editorCue(null);timeline();clock(0);H.restore().then(errors=>{pluginReady=true;catalog();if(errors.length)status('插件存档：'+errors.join('；'),true);});
})();
