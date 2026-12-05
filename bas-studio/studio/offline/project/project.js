globalThis.StudioProject = (() => {
  'use strict';
  const B=StudioBAS,Z=StudioZip,VERSION='1.0.0', MAX_TIME=86400000;
  const fail=m=>{throw Error(m);};
  const int=(n,min=0,max=MAX_TIME)=>Number.isSafeInteger(n)&&n>=min&&n<=max;
  const fields=(o,keys)=>o&&Object.getPrototypeOf(o)===Object.prototype&&Object.keys(o).length===keys.length&&keys.every(k=>Object.hasOwn(o,k));
  const str=(x,max=240)=>typeof x==='string'&&x.length<=max&&!/[\x00-\x1f\x7f]/.test(x);
  const ver=x=>typeof x==='string'&&/^\d{1,4}\.\d{1,4}\.\d{1,4}$/.test(x);
  const digest=x=>typeof x==='string'&&/^[0-9a-f]{64}$/.test(x);
  const id=x=>typeof x==='string'&&/^[a-z][a-z0-9-]{0,47}$/.test(x);
  const iso=x=>typeof x==='string'&&/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{1,3})?(?:Z|[+-]\d\d:\d\d)$/.test(x)&&Number.isFinite(Date.parse(x));
  const params=x=>x&&Object.getPrototypeOf(x)===Object.prototype&&Object.keys(x).length<=70&&Object.entries(x).every(([k,v])=>/^[a-z][a-zA-Z0-9]{0,39}$/.test(k)&&!/token|cookie|credential|password|secret|sessdata|biliJct|authorization/i.test(k)&&(typeof v==='boolean'||typeof v==='number'&&Number.isFinite(v)||typeof v==='string'&&v.length<=8192&&!v.includes('\0')));
  const mat=x=>fields(x,['ref','name','size','sha256'])&&str(x.ref,60)&&!!x.ref&&str(x.name,255)&&!!x.name&&int(x.size,0,2**43)&&(x.sha256===null||digest(x.sha256));
  const matArray=x=>Array.isArray(x)&&x.length<=2000&&x.every(mat)&&new Set(x.map(v=>v.ref)).size===x.length;
  const plugin=x=>fields(x,['id','version','params','materials','seed','playAtMs'])&&id(x.id)&&ver(x.version)&&params(x.params)&&matArray(x.materials)&&int(x.seed,0,0xffffffff)&&int(x.playAtMs);
  function validateMeta(o){
    if(!fields(o,['schema','video','generatedAt','editorVersion','plugins','materials','randomSeed','tier'])||o.schema!==1||
      !fields(o.video,['id','part','title'])||!str(o.video.id,120)||!str(o.video.title)||!o.video.title.trim()||!int(o.video.part,1,10000)||
      !iso(o.generatedAt)||!ver(o.editorVersion)||!Array.isArray(o.plugins)||o.plugins.length>2000||!o.plugins.every(plugin)||!matArray(o.materials)||
      !int(o.randomSeed,0,0xffffffff)||!Object.hasOwn(B.tiers,o.tier))fail('project.json 字段无效');
    return o;
  }
  function safeName(name){
    const clean=String(name).normalize('NFC').replace(/[<>:"/\\|?*\x00-\x1f\u007f]/g,'_').trim().replace(/[. ]+$/g,'');
    const sliced=[...clean].slice(0,65).join('').replace(/[. ]+$/g,'')||'未命名视频';
    return /^(?:con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])(?:\.|$)/i.test(sliced)?'_'+sliced:sliced;
  }
  function folder(meta){return meta.generatedAt.replace(/[:]/g,'-').replace('T','_')+' '+safeName(meta.video.title);}
  async function material(file,ref){
    if(!(file instanceof Blob))fail('无效本地素材');
    return {ref,name:safeName(file.name),size:file.size,sha256:file.size<=32*1024*1024?await Z.sha(await file.arrayBuffer()):null};
  }
  function splitUnits(units,tier){
    const out=[];
    for(const u of units){
      if(!int(u.atMs))fail('项目播放时刻无效');
      const p=B.parse(u.bas),over=B.limits(p,tier),bucket=u.keepSeparate?Symbol():null;
      if(!over.length){out.push({...u,parsed:p,bucket});continue;}
      const groups=new Map();
      if(u.split)for(const [name,root] of p.roots){if(!groups.has(root))groups.set(root,[]);groups.get(root).push(name);}
      if(groups.size<=1)fail(`不可拆组「${u.label||p.defs.keys().next().value}」超预算：${over.join('、')}`);
      for(const [root,names] of groups){
        const bas=B.serialize([{parsed:p,names}]),parsed=B.parse(bas),issues=B.limits(parsed,tier);
        if(issues.length)fail(`不可拆组「${u.label||'BAS'} / ${root}」超预算：${issues.join('、')}`);
        out.push({...u,bas,parsed,bucket});
      }
    }
    return out;
  }
  function pack(units,tier){
    if(!Object.hasOwn(B.tiers,tier))fail('未知 BAS 预算档');
    const inputs=splitUnits(units,tier).sort((a,b)=>a.atMs-b.atMs),result=[];
    let batch=[],bas='',parsed,at=-1,bucket=null;
    const push=()=>{if(batch.length){result.push({atMs:at,bas,parsed});batch=[];}};
    for(const u of inputs){
      if(at!==u.atMs||bucket!==u.bucket)push();
      if(batch.length&&parsed.count+u.parsed.count>B.tiers[tier][0])push();
      if(batch.length){
        const joined=B.serialize([...batch,u]);
        const p={count:parsed.count+u.parsed.count,bytes:B.bytes(joined),durationMs:Math.max(parsed.durationMs,u.parsed.durationMs)};
        if(!B.limits(p,tier).length){batch.push(u);bas=joined;parsed=p;continue;}
        push();
      }
      at=u.atMs;bucket=u.bucket;batch=[u];bas=u.bas;parsed=u.parsed;
    }
    push();
    if(result.length>2000)fail('项目超过 2000 段');
    return result;
  }
  const filename=i=>`bas/${String(i).padStart(3,'0')}.bas`;
  const json=x=>JSON.stringify(x,null,2)+'\n';
  async function exportZip(meta,segments){
    validateMeta(meta);if(!segments.length||segments.length>2000)fail('没有可导出的 BAS 段，或段数超限');
    const root=folder(meta),files=new Map(),entries=[];
    for(const [index,s] of segments.entries()){
      if(!int(s.atMs))fail('BAS 播放时刻无效');
      const parsed=B.parse(s.bas),issues=B.limits(parsed,meta.tier);if(issues.length)fail(`第 ${index+1} 段超限：`+issues.join('、'));
      const path=filename(index+1);
      entries.push({sendOrder:index+1,playAtMs:s.atMs,path,utf8Bytes:parsed.bytes,objectCount:parsed.count,durationMs:parsed.durationMs,sha256:await Z.sha(s.bas),status:'pending'});
      files.set(`${root}/${path}`,s.bas);
    }
    const plan={schema:1,entries};files.set(`${root}/project.json`,json(meta));files.set(`${root}/publish-plan.json`,json(plan));
    return {root,plan,bytes:Z.write(files)};
  }
  const importZip=async buffer=>readProject(await Z.read(buffer));
  async function importFolder(selected){
    const files=new Map(),names=new Set();let total=0;
    for(const file of selected){
      const path=file.webkitRelativePath||'',tail=path.slice(path.indexOf('/')+1),key=path.normalize('NFC').toLowerCase();
      if(!Z.validPath(path)||names.has(key)||! /^(?:project\.json|publish-plan\.json|bas\/[0-9]{3,4}\.bas)$/.test(tail)||!path.includes('/'))fail('项目目录含未声明文件或路径无效：'+file.name);
      if((total+=file.size)>Z.MAX||files.size>=2002)fail('项目目录超过离线容量限制');
      files.set(path,file);names.add(key);
    }
    return readProject(files);
  }
  async function readProject(files){
    const roots=new Set([...files.keys()].map(k=>k.split('/')[0]));if(roots.size!==1)fail('项目需要一个根目录');
    const root=[...roots][0];
    const read=async (path,max)=>{
      const value=files.get(`${root}/${path}`);if(!value||(value.size??value.length)>max)return null;
      return value instanceof Uint8Array?value:new Uint8Array(await value.arrayBuffer());
    };
    const fromJSON=async path=>{
      const bytes=await read(path,4*1024*1024);if(!bytes)fail('缺少或无效的 '+path);
      try{return JSON.parse(Z.str(bytes));}catch{fail('无效 JSON：'+path);}
    };
    const meta=validateMeta(await fromJSON('project.json')),plan=await fromJSON('publish-plan.json');
    if(!fields(plan,['schema','entries'])||plan.schema!==1||!Array.isArray(plan.entries)||!plan.entries.length||plan.entries.length>2000||files.size!==plan.entries.length+2)fail('发送计划无效或包含未声明文件');
    const order=new Map(),names=new Set();
    for(const e of plan.entries){
      if(!fields(e,['sendOrder','playAtMs','path','utf8Bytes','objectCount','durationMs','sha256','status'])||!int(e.sendOrder,1,plan.entries.length)||order.has(e.sendOrder)||!int(e.playAtMs)||
        typeof e.path!=='string'||!/^bas\/[0-9]{3,4}\.bas$/.test(e.path)||names.has(e.path)||!digest(e.sha256)||e.status!=='pending')fail('发送计划条目无效');
      const data=await read(e.path,B.tiers[meta.tier][1]);if(!data||data.length!==e.utf8Bytes||await Z.sha(data)!==e.sha256)fail('BAS 字节数或 SHA-256 不匹配：'+e.path);
      const bas=Z.str(data),parsed=B.parse(bas);
      if(parsed.count!==e.objectCount||parsed.durationMs!==e.durationMs||B.limits(parsed,meta.tier).length)fail('BAS 对象、时长或预算不匹配：'+e.path);
      names.add(e.path);order.set(e.sendOrder,{atMs:e.playAtMs,bas,parsed});
    }
    return {root,meta,plan,segments:[...order.entries()].sort((a,b)=>a[0]-b[0]).map(([,s])=>s)};
  }
  return Object.freeze({VERSION,MAX_TIME,fields,int,id,ver,params,digest,safeName,material,pack,validateMeta,exportZip,importZip,importFolder});
})();
