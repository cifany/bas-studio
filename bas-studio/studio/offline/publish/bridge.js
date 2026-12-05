(() => {
  'use strict';
  // Only the on-demand, sandboxed file document may connect to the publisher.
  const nonce=/^#bas-send-([0-9a-f]{32})$/.exec(location.hash)?.[1];
  if(!nonce||window===parent||location.protocol!=='file:'){
    const policy=document.createElement('meta');policy.httpEquiv='Content-Security-Policy';
    policy.content="connect-src 'none'";document.head.append(policy);
    return;
  }
  document.documentElement.dataset.publishBridge='true';
  const base='http://127.0.0.1:8767';
  const pick=(o,keys)=>Object.fromEntries(keys.flatMap(k=>['string','number','boolean'].includes(typeof o?.[k])?[[k,o[k]]]:[]));
  const job=x=>typeof x==='string'&&/^[\w.-]{1,128}$/.test(x);
  const bv=x=>typeof x==='string'&&/^BV[0-9a-zA-Z]{10}$/.test(x);
  function filter(action,data,key){
    if(action==='ping')return {...pick(data,['gap','dry','running','job','tokenRequired','tokenOk']),user:pick(data.user,['isLogin','mid','uname'])};
    if(action==='resolve'){
      const m=data.manuscript;if(!m)return {};
      return {manuscript:{...pick(m,['bvid','cid','title','duration']),owner:pick(m.owner,['mid','name']),pages:Array.isArray(m.pages)?m.pages.slice(0,10000).map(p=>pick(p,['page','cid','part','duration'])):[]}};
    }
    if(action==='send')return pick(data,['job','existing']);
    if(action==='progress'&&data.progress){
      const p=data.progress;
      return {progress:{...pick(p,['state','dry','count','done','failed','nextIn']),items:Array.isArray(p.items)?p.items.slice(0,2000).map(it=>{
        const item=pick(it,['i','progress','state','visible']);if(it?.error)item.error=message(it.error,key);return item;
      }):[]}};
    }
    return {};
  }
  function message(info,key){
    if(typeof info!=='string')return '';
    return (key?info.split(key).join('[已隐藏]'):info).slice(0,300);
  }
  async function request(action,arg,key){
    const query=v=>encodeURIComponent(v);
    let path,body;
    if(action==='ping')path='/ping';
    else if(action==='resolve'&&bv(arg))path='/resolve?bvid='+query(arg);
    else if(action==='progress'&&job(arg))path='/progress?job='+query(arg);
    else if(action==='stop'&&job(arg)){path='/stop';body={job:arg};}
    else if(action==='send'&&bv(arg?.bvid)&&Number.isSafeInteger(arg.cid)&&arg.cid>0&&Array.isArray(arg.chunks)&&arg.chunks.length){
      path='/send';body={bvid:arg.bvid,cid:arg.cid,chunks:arg.chunks};
    }else return {code:'protocol'};
    const headers={};
    if(typeof key==='string'&&/^[!-~]{1,512}$/.test(key))headers['X-BAS-Token']=key;
    if(body)headers['Content-Type']='application/json';
    let reply;
    try{
      reply=await fetch(base+path,{method:body?'POST':'GET',headers,body:body?JSON.stringify(body):undefined,
        credentials:'omit',cache:'no-store',redirect:'error',referrerPolicy:'no-referrer',signal:AbortSignal.timeout(12000)});
    }catch{return {code:'connection'};}
    let data;
    try{data=await reply.json();}catch{return {code:'protocol',http:reply.status};}
    if(!data||typeof data!=='object')return {code:'protocol',http:reply.status};
    if(reply.status===401&&data.error==='token required')return {code:'key'};
    if(!reply.ok||data.ok===false)return {code:'rejected',http:reply.status,error:message(data.error,key)};
    if(action==='ping'&&(data.helper!=='bas-studio'||data.version!==2))return {code:'protocol'};
    return {result:filter(action,data,key)};
  }
  function connect(e){
    if(e.source!==parent||!['null','file://'].includes(e.origin)||e.data?.bridge!==nonce||!e.ports[0])return;
    window.removeEventListener('message',connect);
    const port=e.ports[0];port.onmessage=async ({data:d})=>{
      if(!Number.isSafeInteger(d?.id))return;
      try{port.postMessage({id:d.id,...await request(d.action,d.arg,d.key)});}
      catch{port.postMessage({id:d.id,code:'protocol'});}
    };
    port.postMessage({ready:true});
  }
  window.addEventListener('message',connect);
})();
