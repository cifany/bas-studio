globalThis.StudioBAS = (() => {
  'use strict';
  const tiers = Object.freeze({modern:[512,108000,13000],safe:[384,100000,13000],legacy:[24,7200,13000]});
  const enc = new TextEncoder();
  const bytes = s => enc.encode(s).length;
  const esc = s => String(s).replace(/["\\\x00-\x1f\u2028\u2029]/g,c => c==='"'?'“':c==='\\'?'＼':' ');
  const n = v => Number.isFinite(v) ? String(Math.round(v*1000)/1000) : (()=>{throw Error('BAS 含非有限数值')})();
  const reserved = new Set('set then def text path button parent target duration content color alpha x y fontSize anchorX anchorY rotateZ zIndex viewBox width height d let'.split(' '));
  const strings = new Set(['content','text','fontFamily','parent','d','viewBox']);
  const numerics = new Set('x y width height fontSize alpha anchorX anchorY color rotateX rotateY rotateZ duration bold strokeWidth strokeColor textShadow zIndex scale fillColor fillAlpha borderColor borderAlpha borderWidth'.split(' '));
  const number = /^[+-]?(?:\d+(?:\.\d+)?|\.\d+)%?$/;
  function millis(value) {
    if (!/^(?:\d+(?:\.\d+)?(?:ms|s|m|h))+$/.test(value)) throw Error('无效 BAS 时长：'+value);
    const units={ms:1,s:1000,m:60000,h:3600000};
    const res=[...value.matchAll(/([0-9.]+)(ms|s|m|h)/g)].reduce((z,[,v,u])=>z+Number(v)*units[u],0);
    if(!Number.isFinite(res)||res>86400000) throw Error('BAS 时长无效或过长');
    return res;
  }
  function parse(source) {
    if(typeof source!=='string'||source.length>1600000) throw Error('BAS 文件过大或无效');
    const end=source.length, tokens=/\s+|#[^\r\n]*|\/\/[^\r\n]*|"(?:\\[^\r\n]|[^"\\\r\n])*"|[{}=]|[^\s{}="#]+/gy;
    let cursor=0;
    const next=()=>{
      while(cursor<end){
        tokens.lastIndex=cursor;const m=tokens.exec(source);
        if(!m) throw Error(`BAS 字符串或语法无效（字符 ${cursor+1}）`);
        cursor=tokens.lastIndex;const t=m[0];
        if(!/^\s|^#|^\/\//.test(t)) return t;
      }
      return null;
    };
    const take=next;
    const expect=t=>{if(take()!==t) throw Error(`BAS 语法：预期 ${t}（字符 ${cursor+1}）`);};
    const objname=()=>{const s=take();if(!s||! /^[a-z][a-z0-9]{0,47}$/.test(s)||reserved.has(s)) throw Error('无效 BAS 对象名：'+s);return s;};
    function attrs(def) {
      expect('{'); const a=Object.create(null);
      for(let k=take();k!=='}';k=take()){
        if(!k||(!strings.has(k)&&!numerics.has(k))||k in a||(!def&&['parent','duration','d','viewBox','fontFamily'].includes(k))) throw Error('不支持或重复的 BAS 属性：'+k);
        expect('='); let value=take();
        if(!value) throw Error('BAS 属性缺值：'+k);
        if(strings.has(k)){
          if(value[0]!=='"'||value.length<=2) throw Error('BAS 字符串缺值：'+k);
          const str=value.slice(1,-1);
          if(k==='parent'&&!/^[a-z][a-z0-9]{0,47}$/.test(str)) throw Error('父对象名无效');
          if(k==='d'&&!/^[MmLlHhVvCcSsQqTtAaZzEe0-9., +\-]+$/.test(str)) throw Error('BAS path 命令无效');
          if(k==='viewBox'&&!/^[0-9., +\-]+$/.test(str)) throw Error('BAS viewBox 无效');
          if(k==='fontFamily'&&(!/^[\p{L}\p{N} .,_-]+$/u.test(str)||str.length>120)) throw Error('BAS 字体名无效');
        }else if(k==='duration'){
          if(millis(value)<=0) throw Error('BAS 定义时长必须大于零');
        }else if(!/^0x[0-9a-fA-F]{1,8}$/.test(value)&&!number.test(value)) throw Error('BAS 数值无效：'+k+' = '+value);
        else if(!Number.isFinite(Number(value.replace(/%$/,'')))||Math.abs(Number(value.replace(/%$/,'')))>4294967295) throw Error('BAS 数值越界：'+k);
        a[k]=value;
      }
      return a;
    }
    const defs=new Map(),sets=[];let previous=null;
    for(let op=take();op!==null;op=take()){
      if(op==='def'){
        const kind=take(),name=objname();
        if(!['text','path','button'].includes(kind)||defs.has(name)) throw Error('BAS 定义无效或重复：'+name);
        const a=attrs(true);
        if((kind==='text'&&!a.content)||(kind==='path'&&(!a.d||!a.viewBox))||(kind==='button'&&!a.text)) throw Error('BAS 定义缺少绘制内容：'+name);
        defs.set(name,{name,kind,attrs:a});previous=null;
      }else if(op==='set'||op==='then'){
        if(op==='then') expect('set');
        const name=objname(),a=attrs(false);let dur=take();
        if(dur&&number.test(dur)) dur+=take();
        if(!dur||!defs.has(name)||op==='then'&&previous!==name) throw Error('BAS 动画缺时间、对象或对应 set：'+name);
        sets.push({name,then:op==='then',attrs:a,dur,ms:millis(dur)});previous=name;
      }else throw Error('不支持的 BAS 语句：'+op.slice(0,35));
      if(defs.size>4096||sets.length>40000) throw Error('BAS 对象或动画过多');
    }
    if(!defs.size) throw Error('没有 BAS 对象');
    const objectMs=new Map(),parents=new Map();let ms=0;
    for(const row of sets){if(!row.then)ms=0;ms+=row.ms; objectMs.set(row.name,Math.max(ms,objectMs.get(row.name)||0));}
    for(const [name,d] of defs){
      const parent=d.attrs.parent?.slice(1,-1);
      if(parent){if(!defs.has(parent))throw Error('父对象必须留在同一段：'+name+' → '+parent);parents.set(name,parent);}
      if(!objectMs.get(name)) objectMs.set(name,d.attrs.duration?millis(d.attrs.duration):4000);
    }
    const roots=new Map();
    for(const name of defs.keys()){
      const seen=new Set();let r=name;
      while(parents.has(r)&&!roots.has(r)){if(seen.has(r)) throw Error('BAS 父子绑定成环：'+r);seen.add(r);r=parents.get(r);}
      r=roots.get(r)||r;roots.set(name,r);for(const s of seen)roots.set(s,r);
    }
    return {defs,sets,roots,objectMs,count:defs.size,bytes:bytes(source),durationMs:Math.ceil(Math.max(...objectMs.values())-1e-6)};
  }
  const attrText=a=>Object.entries(a).map(([k,v])=>`${k} = ${v}`).join(' ');
  function serialize(parts) {
    const ds=[],ss=[],unique=parts.length>1;let i=0;
    for(const {parsed,names=parsed.defs.keys()} of parts){
      const ids=new Map([...names].map(k=>[k,unique?'a'+(++i):k]));
      for(const [k,id] of ids){
        const d=parsed.defs.get(k),a={...d.attrs};
        if(a.parent) a.parent='"'+ids.get(a.parent.slice(1,-1))+'"';
        ds.push(`def ${d.kind} ${id} { ${attrText(a)} }`);
      }
      for(const s of parsed.sets)if(ids.has(s.name)) ss.push(`${s.then?'then ':''}set ${ids.get(s.name)} { ${attrText(s.attrs)} } ${s.dur}`);
    }
    return [...ds,...ss].join('\n')+'\n';
  }
  function limits(stats,tier) {
    const b=Object.hasOwn(tiers,tier)&&tiers[tier];if(!b)throw Error('未知 BAS 预算档');
    return [['对象数',stats.count],['UTF-8 字节',stats.bytes],['持续毫秒',stats.durationMs]].flatMap(([k,v],i)=>v>b[i]?[`${k} ${v} > ${b[i]}`]:[]);
  }
  function cue(text,{x=50,y=60,size=4,color='#ffffff',durationMs=4000,bold=false,fontFamily}={}){
    if(!/^#[0-9a-f]{6}$/i.test(color)) throw Error('颜色无效');
    if(fontFamily&&!/^[\p{L}\p{N} .,_-]{1,120}$/u.test(fontFamily))throw Error('字体名无效');
    const body=esc(text).trim();if(!body)throw Error('文字为空');
    const font=fontFamily?` fontFamily = "${fontFamily}"`:'';
    return `def text a1 { content = "${body}" x = ${n(x)}% y = ${n(y)}% fontSize = ${n(size)}% color = 0x${color.slice(1)} alpha = 1 anchorX = 0.5 anchorY = 0.5 bold = ${bold?1:0}${font} }\nset a1 {} ${durationMs}ms\n`;
  }
  return Object.freeze({tiers,bytes,esc,parse,serialize,limits,cue});
})();
