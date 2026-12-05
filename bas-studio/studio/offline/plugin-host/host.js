globalThis.StudioPlugins = (()=>{
  'use strict';
  const Z=StudioZip,P=StudioProject,B=StudioBAS,API='1.0.0',KEY='bas-studio-offline/plugins@1';
  const MAX=512*1024, MAX_MATERIAL=24*1024*1024, own=Object.hasOwn;
  const registry=globalThis.STUDIO_RELEASE;
  const installed=new Map(),settings=new Map(),active=new Map();
  const cmp=(a,b)=>{const x=a.split('.').map(Number),y=b.split('.').map(Number);return x[0]-y[0]||x[1]-y[1]||x[2]-y[2];};
  const known=id=>own(registry,id)?registry[id]:null;
  const isPlain=x=>x&&Object.getPrototypeOf(x)===Object.prototype;
  const category={math:'数学',scene:'场景与粒子',media:'媒体与字幕'};
  const list=()=>[...installed.values()].map(x=>({decl:x.decl,enabled:x.enabled}));
  function clean(decl,input){
    if(!isPlain(input)||!P.params(input))throw Error('插件参数格式错误');
    const out={};
    for(const k of Object.keys(input))if(!decl.fields.some(f=>f.key===k&&f.type!=='file'))throw Error('未知插件参数：'+k);
    for(const f of decl.fields){
      if(f.type==='file')continue;
      const v=own(input,f.key)?input[f.key]:f.default;
      const ok=f.type==='number'?typeof v==='number'&&Number.isFinite(v)&&v>=f.min&&v<=f.max:
        f.type==='boolean'?typeof v==='boolean':f.type==='select'?typeof v==='string'&&f.options.some(([k])=>v===k):
        f.type==='color'?typeof v==='string'&&/^#[0-9a-f]{6}$/i.test(v):typeof v==='string'&&v.length<=(f.maxLength||8192)&&!v.includes('\0');
      if(!ok)throw Error(`${f.label}：参数无效或越界`);
      out[f.key]=v;
    }
    return out;
  }
  const getSettings=id=>clean(known(id).decl,settings.get(id)||{});
  const setSettings=(id,input)=>{if(!installed.has(id))throw Error('插件尚未安装'); const v=clean(known(id).decl,input);settings.set(id,v);persist();};
  const base64=bytes=>{let s='';for(let i=0;i<bytes.length;i+=8192)s+=String.fromCharCode(...bytes.subarray(i,i+8192));return btoa(s);};
  function config(){
    return {schema:1,installed:[...installed.values()].map(x=>({id:x.decl.id,version:x.decl.version,enabled:x.enabled})),settings:[...settings].map(([id,params])=>({id,version:known(id).decl.version,params}))};
  }
  function persist(){
    try{localStorage.setItem(KEY,JSON.stringify({config:config(),packages:[...installed.values()].map(x=>base64(x.bytes))}));return true;}
    catch{return false;}
  }
  async function check(input){
    const bytes=Z.binary(input), files=await Z.read(bytes,{maxBytes:MAX,maxFiles:2});
    if(files.size!==2||!files.has('plugin.json')||!files.has('entry.js'))throw Error('插件 ZIP 缺少声明或统一入口');
    let proposed;try{proposed=JSON.parse(Z.str(files.get('plugin.json')));}catch{throw Error('插件声明 JSON 损坏');}
    if(!P.fields(proposed,['schema','id','name','category','version','engine','entry','fields'])||proposed.schema!==1||!P.id(proposed.id)||!P.ver(proposed.version)||
       !P.fields(proposed.engine,['min','maxExclusive'])||!P.ver(proposed.engine.min)||!P.ver(proposed.engine.maxExclusive)||proposed.entry!=='entry.js'||!Array.isArray(proposed.fields))throw Error('插件声明无效');
    if(cmp(proposed.engine.min,API)>0||cmp(API,proposed.engine.maxExclusive)>=0)throw Error('插件与宿主 API '+API+' 不兼容');
    const expected=known(proposed.id);
    if(expected&&expected.decl.version!==proposed.version)throw Error('插件版本不匹配：当前编辑器需要 '+expected.decl.name+' '+expected.decl.version+'，所选版本为 '+proposed.version);
    if(!expected||expected.sha256!==await Z.sha(bytes))throw Error('未知或已修改的插件包：'+proposed.id+'；只接受本发行版原包');
    if(JSON.stringify(proposed)!==JSON.stringify(expected.decl))throw Error('插件声明与发行清单不一致');
    const source=Z.str(files.get(proposed.entry));if(!source.trim())throw Error('插件入口为空');
    return {decl:expected.decl,bytes,source,enabled:true};
  }
  async function install(input,expectedId){
    const item=await check(input),id=item.decl.id;
    if(expectedId&&expectedId!==id)throw Error('请选择 '+known(expectedId).decl.name+' 插件包');
    if(installed.has(id))throw Error('插件 ID 已安装：'+id);
    installed.set(id,item);return {item: item.decl, persisted:persist()};
  }
  function stop(id){for(const abort of active.get(id)||[])abort();active.delete(id);}
  function enable(id,on){const p=installed.get(id);if(!p)throw Error('插件未安装');p.enabled=!!on;if(!on)stop(id);return persist();}
  function remove(id,clear=false){if(!installed.has(id))throw Error('插件未安装');stop(id);installed.delete(id);if(clear)settings.delete(id);return persist();}
  function applyConfig(data,save=true){
    if(!P.fields(data,['schema','installed','settings'])||data.schema!==1||!Array.isArray(data.installed)||data.installed.length>64||!Array.isArray(data.settings)||data.settings.length>64)throw Error('总清单/设置格式错误');
    const state=new Map(),values=new Map();
    for(const x of data.installed){
      if(!P.fields(x,['id','version','enabled'])||!P.id(x.id)||!P.ver(x.version)||typeof x.enabled!=='boolean'||state.has(x.id))throw Error('总清单含无效/重复条目');
      state.set(x.id,x);
    }
    for(const x of data.settings){
      if(!P.fields(x,['id','version','params'])||!P.id(x.id)||!P.ver(x.version)||!P.params(x.params)||values.has(x.id))throw Error('设置含无效/重复条目');
      const exp=known(x.id); values.set(x.id,exp?.decl.version===x.version?clean(exp.decl,x.params):null);
    }
    for(const [id,v] of values)if(v)settings.set(id,v);
    const missing=[];
    for(const [id,row] of state){
      const x=installed.get(id);if(!x||x.decl.version!==row.version){missing.push(id);continue;}
      x.enabled=row.enabled;if(!x.enabled)stop(id);
    }
    return {missing,persisted:save?persist():true};
  }
  async function restore(){
    try{
      const raw=localStorage.getItem(KEY);if(!raw)return [];
      const o=JSON.parse(raw);if(!Array.isArray(o.packages)||o.packages.length>64)throw Error('本地插件存档无效');
      const errors=[];
      for(const p of o.packages){
        try{if(typeof p!=='string'||p.length>MAX*2)throw Error('插件存档大小无效');const x=await check(Uint8Array.from(atob(p),c=>c.charCodeAt(0)));if(installed.has(x.decl.id))throw Error('插件存档 ID 重复');x.enabled=false;installed.set(x.decl.id,x);}
        catch(e){errors.push(e.message);}
      }
      applyConfig(o.config,false);return errors;
    }catch(e){return [e.message];}
  }
  const workerTail=`
self.onmessage = async ({data}) => {
  try { self.postMessage({ok:true,result:await generate(data)}); }
  catch (error) { self.postMessage({ok:false,error:String(error && error.message || error).slice(0,400)}); }
};`;
  async function run(id,input,files,seed){
    const item=installed.get(id);if(!item?.enabled)throw Error('插件未启用');
    const params=clean(item.decl,input);
    if(!P.int(seed,0,0xffffffff))throw Error('随机种子无效');
    for(const f of item.decl.fields.filter(f=>f.type==='file')){
      if(f.required&&!files[f.key])throw Error('请选择素材：'+f.label);
    }
    for(const [k,file] of Object.entries(files)){
      if(!(file instanceof File)||!item.decl.fields.some(f=>f.key===k&&f.type==='file')||file.size>MAX_MATERIAL)throw Error('本地素材无效或超过 24 MiB');
    }
    const materials=await Promise.all(Object.entries(files).map(([ref,file])=>P.material(file,ref)));
    if(installed.get(id)!==item||!item.enabled)throw Error('插件已停用');
    const result=await new Promise((resolve,reject)=>{
      const url=URL.createObjectURL(new Blob(['"use strict";\n',item.source,'\n',workerTail],{type:'text/javascript'}));
      let worker;
      try{worker=new Worker(url);}catch(e){URL.revokeObjectURL(url);reject(e);return;}
      const jobs=active.get(id)||new Set();active.set(id,jobs);
      function complete(fn,value){clearTimeout(timer);worker.terminate();URL.revokeObjectURL(url);jobs.delete(abort);fn(value);}
      const abort=()=>complete(reject,Error('插件已停用或卸载'));
      const timer=setTimeout(()=>complete(reject,Error('插件生成超时')),20000);jobs.add(abort);
      worker.onerror=e=>{e.preventDefault();complete(reject,Error('插件入口执行失败：'+(e.message||'脚本不可用')));};
      worker.onmessage=({data})=>data?.ok===true?complete(resolve,data.result):complete(reject,Error(data?.error||'生成失败'));
      worker.postMessage({params,files,seed});
    });
    if(!Array.isArray(result)||!result.length||result.length>10000)throw Error('插件没有返回可用 BAS 单元');
    let size=0;
    for(const row of result){
      if(!isPlain(row)||!P.int(row.offsetMs)||typeof row.bas!=='string'||(size+=B.bytes(row.bas))>16*1024*1024||Object.keys(row).some(k=>!['offsetMs','bas','label'].includes(k))||row.label!==undefined&&(typeof row.label!=='string'||row.label.length>120))throw Error('插件返回的 BAS 单元无效');
      B.parse(row.bas);
    }
    return {result,params,materials,version:item.decl.version,seed};
  }
  return Object.freeze({category,restore,list,getSettings,setSettings,config,applyConfig,install,enable,remove,run,persist});
})();
