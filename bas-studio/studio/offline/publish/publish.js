globalThis.mountStudioPublishing = function(snapshot){
  'use strict';
  const $=id=>document.getElementById('send-'+id),dialog=$('dialog');
  const err=(message,code)=>Object.assign(Error(message),{code});
  const whole=x=>typeof x==='number'&&Number.isSafeInteger(x)&&x>=0?x:typeof x==='string'&&/^\d{1,15}$/.test(x)?Number(x):null;
  const jobID=x=>typeof x==='string'&&/^[\w.-]{1,128}$/.test(x)?x:null;
  const bounded=(s,max=180)=>typeof s==='string'?s.slice(0,max):'';
  const seconds=ms=>String(ms/1000)+' 秒';
  let channel=null,serial=0,plan=[],account=null,target=null,job=null,progress=null,dry=false,busy=false,uncertain=false,polling=false,timer=null;
  let planError='',prefill=null,lastKnownJob=null;

  function connectBridge(){
    if(channel)return channel;
    channel=new Promise((resolve,reject)=>{
      if(location.protocol!=='file:'){reject(Error('请用浏览器直接打开本地 BAS-Studio.html'));return;}
      const nonce=Array.from(crypto.getRandomValues(new Uint8Array(16)),v=>v.toString(16).padStart(2,'0')).join('');
      const url=new URL(location.href);url.search='';url.hash='bas-send-'+nonce;
      const frame=document.createElement('iframe'),ports=new MessageChannel();
      frame.hidden=true;frame.title='本地发送连接';frame.setAttribute('sandbox','allow-scripts');frame.referrerPolicy='no-referrer';
      const timeout=setTimeout(()=>{ports.port1.close();frame.remove();reject(err('无法打开本地发送连接','connection'));},4500);
      ports.port1.onmessage=({data})=>{if(data?.ready===true){clearTimeout(timeout);resolve(ports.port1);}};
      frame.addEventListener('load',()=>frame.contentWindow.postMessage({bridge:nonce},'*',[ports.port2]),{once:true});
      frame.src=url.href;document.body.append(frame);
    }).catch(e=>{channel=null;throw e;});
    return channel;
  }
  async function rpc(action,arg){
    const port=await connectBridge(),id=++serial,key=$('key').value.trim();
    if(key&&!/^[!-~]{1,512}$/.test(key))throw err('本地助手连接密钥格式有误','key');
    return new Promise((resolve,reject)=>{
      const remove=()=>{clearTimeout(timeout);port.removeEventListener('message',receive);};
      function receive({data:d}){
        if(d?.id!==id)return;
        remove();
        if(d.result){resolve(d.result);return;}
        const message={key:'请输入启动助手时给出的连接密钥',connection:'无法连接本地助手（127.0.0.1:8767）',protocol:'发送助手返回了无法识别的响应'};
        reject(err(d.error||message[d.code]||`助手拒绝了请求（HTTP ${d.http||'未知'}）`,d.code));
      }
      const timeout=setTimeout(()=>{remove();reject(err('等待本地助手超时','connection'));},13500);
      port.addEventListener('message',receive);port.postMessage({id,action,arg,key});
    });
  }
  function notice(s,error=false){$('status').textContent=s;$('status').dataset.error=String(error);}
  const validUser=()=>account?.user.isLogin===true&&Boolean(whole(account.user.mid));
  const runnable=()=>validUser()||Boolean(account?.dry&&whole(account.user.mid));
  const active=()=>Boolean(job&&(!progress||progress.state==='running'));
  function controls(){
    $('connect').disabled=busy;$('resolve').disabled=busy||!runnable()||!!job||uncertain;
    $('start').disabled=busy||!runnable()||!target||!plan.length||active()||uncertain;
    $('video').disabled=$('part').disabled=$('key').disabled=busy;
    $('setup').hidden=!!job;$('run').hidden=!job;
    $('stop').disabled=busy||!active();$('back').hidden=active();
  }
  function showAccount(){
    const line=account?.dry&&!validUser()?'演练模式，不会发布到 B 站':validUser()?`登录账号：${bounded(account.user.uname)||'UID '+whole(account.user.mid)}${account.dry?'（演练模式）':''}`:'尚未登录 B 站';
    $('account').textContent=account?line:'未连接发送助手';
  }
  function targetInput(){
    const value=$('video').value.trim();let id=value,part=whole($('part').value);
    if(/^https?:\/\//i.test(value)){
      const url=new URL(value);
      if(!['www.bilibili.com','bilibili.com','m.bilibili.com'].includes(url.hostname))throw Error('请选择 B 站视频链接或 BV 号');
      id=/^\/video\/(BV[0-9a-zA-Z]{10})\/?$/i.exec(url.pathname)?.[1]||'';
      if(url.searchParams.has('p'))part=whole(url.searchParams.get('p'));
    }
    if(!/^BV[0-9a-zA-Z]{10}$/i.test(id)||!part||part>10000)throw Error('请填写有效的 BV 号和分 P');
    return {bvid:'BV'+id.slice(2),part};
  }
  function selectPage(m,request){
    if(m?.bvid!==request.bvid)throw Error('助手返回的 BV 号与输入不一致');
    const uid=whole(account?.user.mid),owner=whole(m.owner?.mid);
    if(!uid||uid!==owner)throw Error('当前账号不是该稿件的 UP 主，不能发送 BAS');
    const page=m.pages.find((p,index)=>(whole(p.page)||index+1)===request.part);
    const p=page||(!m.pages.length&&request.part===1?m:null);
    const cid=whole(p?.cid),duration=Math.round(Number(p?.duration??(m.pages.length<=1?m.duration:0))*1000);
    if(!cid||!Number.isSafeInteger(duration)||duration<=0)throw Error(`无法解析第 ${request.part} P 的 CID 或时长`);
    const over=plan.find(c=>c.progress>=duration);
    if(over)throw Error(`第 ${over.i} 段播放时刻 ${seconds(over.progress)} 超出本 P 时长 ${seconds(duration)}`);
    return {...request,cid,uid,duration,title:bounded(m.title)||request.bvid,partTitle:bounded(page?.part)};
  }
  function showTarget(){
    $('target').textContent=target?`${target.title} · P${target.part}${target.partTitle?' '+target.partTitle:''} · ${seconds(target.duration)}`:'';
    $('target').hidden=!target;
  }
  async function refresh(){
    const p=await rpc('ping');
    if(p.tokenRequired&&!p.tokenOk)throw err('本地助手需要连接密钥','key');
    account=p;$('gap').textContent=Number.isFinite(p.gap)&&p.gap>=0?` · 间隔 ${p.gap} 秒`:'';
    showAccount();
    const reported=jobID(p.job);
    if(p.running&&!reported)throw err('助手已有发送任务，当前无法取得其编号','protocol');
    if(reported&&(p.running||uncertain&&reported!==lastKnownJob)){
      if(job!==reported){job=reported;progress=null;dry=p.dry===true;}
      uncertain=false;renderProgress();return true;
    }
    if(!uncertain)lastKnownJob=reported;
    return false;
  }
  function disconnected(e){
    account=null;target=null;showAccount();showTarget();
    if(e.code==='key')$('key-row').hidden=false;
  }
  async function guarded(fn){
    if(busy)return;
    busy=true;controls();
    try{await fn();}catch(e){if(e.code==='key'||e.code==='connection')disconnected(e);notice(e.message,true);}
    finally{busy=false;controls();if(active())schedule();}
  }
  async function connect(){
    target=null;showTarget();notice('连接中…');
    if(await refresh()){notice('已连接助手的发送队列');return;}
    if(uncertain){notice('上次请求结果未确认。请先在 B 站或助手核对是否已入队，避免重复发送。',true);return;}
    notice(planError||(!runnable()?'请扫码登录后刷新状态':''),!!planError);
  }
  async function resolve(){
    target=null;showTarget();notice('正在核对稿件…');
    if(!runnable())throw Error('请先扫码登录，再刷新登录状态');
    const input=targetInput(),r=await rpc('resolve',input.bvid);
    target=selectPage(r.manuscript,input);$('video').value=input.bvid;$('part').value=input.part;
    showTarget();notice(planError,!!planError);
  }
  async function send(){
    notice('正在复核登录状态…');
    const expected=target;
    target=null;showTarget();
    if(await refresh()){target=null;showTarget();notice('助手已有发送任务');return;}
    if(!runnable()||whole(account.user.mid)!==expected.uid)throw Error('登录状态已改变，请重新核对稿件');
    const info=await rpc('resolve',expected.bvid),current=selectPage(info.manuscript,expected);
    if(current.cid!==expected.cid||current.duration!==expected.duration)throw Error('稿件分 P 信息已改变，请重新核对');
    dry=account.dry===true;
    let reply;
    try{
      reply=await rpc('send',{bvid:expected.bvid,cid:expected.cid,chunks:plan});
      job=jobID(reply.job);if(!job)throw err('没有收到发送任务编号','protocol');
    }catch(e){
      if(e.code!=='rejected'&&e.code!=='key'){
        uncertain=true;throw Error('无法确认是否已入队。请刷新助手状态，避免重复发送。');
      }
      throw e;
    }
    progress=null;renderProgress();
    notice((dry?'已加入演练队列':'已加入发送队列')+(whole(reply.existing)?'；助手提示此稿件已有发送记录':''));
  }
  function renderProgress(){
    const p=progress,count=whole(p?.count)||plan.length,done=whole(p?.done)||0,failed=whole(p?.failed)||0;
    $('bar').max=Math.max(1,count);$('bar').value=Math.min(count,done+failed);
    const next=Number.isFinite(p?.nextIn)&&p.nextIn>0?` · 下一条 ${Math.ceil(p.nextIn)} 秒`:'';
    const status=!p?'已入队':p.state==='running'?'发送中'+next:p.state==='done'?(failed?'已结束，有失败':'已完成'):'已停止';
    $('progress').textContent=`${dry?'演练 · ':''}${status} · ${done+failed} / ${count}${failed?'（失败 '+failed+'）':''}`;
    $('items').replaceChildren(...(p?.items||[]).map(r=>{
      const li=document.createElement('li'),name=document.createElement('span'),state=document.createElement('span');
      name.textContent=`#${whole(r.i)??'—'} · ${seconds(whole(r.progress)??0)}`;
      const states={pending:'等待',sending:'发送中',ok:dry?'演练通过':'已发送',failed:'失败',stopped:'已停止'};
      const label=r.state==='ok'&&!dry&&r.visible===false?'已提交，暂未显示':states[r.state];
      state.textContent=(Object.hasOwn(states,r.state)?label:'状态未知')+(r.error?' · '+r.error:'');
      li.append(name,state);li.dataset.state=r.state;return li;
    }));
    controls();
  }
  function schedule(delay=900){
    clearTimeout(timer);
    if(!dialog.open||!active()||polling)return;
    timer=setTimeout(async()=>{
      if(!dialog.open||!active())return;
      polling=true;let delay=1500;
      try{
        const reading=job,{progress:p}=await rpc('progress',reading);
        if(job!==reading)return;
        if(!['running','stopped','done'].includes(p?.state))throw err('未取得助手的队列状态','protocol');
        if(typeof p.dry==='boolean')dry=p.dry;
        progress=p;renderProgress();if($('status').dataset.error==='true')notice('');
      }catch(e){if(e.code==='key')disconnected(e);notice(e.message,true);delay=3000;}
      finally{polling=false;schedule(delay);}
    },delay);
  }
  function loadPlan(){
    try{
      const s=snapshot();plan=s.segments.map((x,i)=>({i:i+1,progress:x.atMs,name:'#'+(i+1),text:x.bas}));planError=plan.length?'':'没有可发送的 BAS';
      const key=s.bvid+'|'+s.part;
      if(key!==prefill){$('video').value=s.bvid;$('part').value=s.part;prefill=key;}
    }catch(e){plan=[];planError=e.message;}
    $('count').textContent=String(plan.length);
  }
  $('open').addEventListener('click',()=>{
    if(dialog.open)return;
    if(!job&&!uncertain&&!busy)loadPlan();
    dialog.showModal();controls();
    if(active()){schedule(0);return;}
    if(job){renderProgress();return;}
    guarded(connect);
  });
  $('close').addEventListener('click',()=>dialog.close());
  dialog.addEventListener('close',()=>clearTimeout(timer));
  $('connect').addEventListener('click',()=>guarded(connect));
  $('target-form').addEventListener('submit',e=>{e.preventDefault();guarded(resolve);});
  for(const id of ['video','part'])$(id).addEventListener('input',()=>{target=null;showTarget();controls();});
  $('start').addEventListener('click',()=>{if(!$('start').disabled)guarded(send);});
  $('stop').addEventListener('click',()=>guarded(async()=>{await rpc('stop',job);notice('已请求停止，已发送的条目不受影响');schedule(0);}));
  $('back').addEventListener('click',()=>{job=null;progress=null;target=null;showTarget();loadPlan();controls();notice(planError,!!planError);});
};
