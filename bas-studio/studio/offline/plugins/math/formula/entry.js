// Box layout ported from BAS Studio.
const MX_GREEK={alpha:'α',beta:'β',gamma:'γ',delta:'δ',epsilon:'ε',zeta:'ζ',eta:'η',theta:'θ',
  iota:'ι',kappa:'κ',lambda:'λ',mu:'μ',nu:'ν',xi:'ξ',pi:'π',rho:'ρ',sigma:'σ',tau:'τ',
  upsilon:'υ',phi:'φ',chi:'χ',psi:'ψ',omega:'ω',Gamma:'Γ',Delta:'Δ',Theta:'Θ',Lambda:'Λ',
  Xi:'Ξ',Pi:'Π',Sigma:'Σ',Phi:'Φ',Psi:'Ψ',Omega:'Ω'};
const MX_SYM={pm:'±',mp:'∓',times:'×',div:'÷',cdot:'·',le:'≤',leq:'≤',ge:'≥',geq:'≥',
  ne:'≠',neq:'≠',infty:'∞',to:'→',rightarrow:'→',leftarrow:'←',approx:'≈',equiv:'≡',
  cdots:'⋯',ldots:'…',sum:'∑',prod:'∏',int:'∫',partial:'∂',nabla:'∇',deg:'°',prime:'′'};
const MX_FUNC=['sin','cos','tan','cot','sec','csc','arcsin','arccos','arctan','log','ln','lg','exp','lim','max','min','det'];

function mxW(ch){
  const cp=ch.codePointAt(0);
  if(cp>=0x2000) return 1.0;
  if(/[0-9a-zA-Z]/.test(ch)) return 0.52;
  if('+-=<>±×÷·'.indexOf(ch)>=0) return 0.62;
  if('()[]{}'.indexOf(ch)>=0) return 0.34;
  if('.,;:'.indexOf(ch)>=0) return 0.28;
  return 0.5;
}
function mxParse(src){
  let i=0;
  const skip=()=>{ while(i<src.length && /\s/.test(src[i])) i++; };
  function arg(){ skip();
    if(src[i]==='{') return group();
    if(src[i]==='\\') return cmd();
    const ch=src[i++]||''; return {type:'row',items:[{type:'text',text:ch}]};
  }
  function group(){ i++; const n=seq('}'); if(src[i]==='}') i++; return n; }
  function cmd(){
    i++; let name='';
    if(/[a-zA-Z]/.test(src[i]||'')){ while(i<src.length && /[a-zA-Z]/.test(src[i])) name+=src[i++]; }
    else name=src[i++]||'';
    if(name==='frac'){ const a=arg(), b=arg(); return {type:'frac',num:a,den:b}; }
    if(name==='sqrt'){ let idx=null; skip();
      if(src[i]==='['){ i++; idx=seq(']'); if(src[i]===']') i++; }
      return {type:'sqrt',rad:arg(),idx:idx}; }
    if(name==='text'||name==='mathrm'){ skip();
      if(src[i]==='{'){ let d=1,out=''; i++;
        while(i<src.length && d){ if(src[i]==='{') d++; else if(src[i]==='}'){ d--; if(!d) break; } out+=src[i++]; }
        i++; return {type:'text',text:out}; }
      return {type:'text',text:''}; }
    if(name==='left'||name==='right'){ skip(); const ch=src[i++]||''; return {type:'text',text:ch}; }
    if(Object.hasOwn(MX_GREEK,name)) return {type:'text',text:MX_GREEK[name]};
    if(Object.hasOwn(MX_SYM,name)) return {type:'text',text:MX_SYM[name]};
    if(MX_FUNC.indexOf(name)>=0) return {type:'text',text:name};
    return {type:'text',text:name};
  }
  function seq(stop){
    const items=[];
    for(;;){
      skip();
      if(i>=src.length) break;
      const c=src[i];
      if(stop && c===stop) break;
      if(c==='}') break;
      if(c==='\\'){ items.push(cmd()); continue; }
      if(c==='{'){ items.push(group()); continue; }
      if(c==='^'||c==='_'){ i++; const a=arg(); const base=items.pop()||{type:'row',items:[]};
        items.push({type:c==='^'?'sup':'sub',base:base,arg:a}); continue; }
      if(c==='&'){ i++; continue; }
      i++; items.push({type:'text',text:c});
    }
    return {type:'row',items:items};
  }
  return seq(null);
}
function mxBox(node){
  if(!node) return {w:0,h:0.72,d:0.2,items:[]};
  if(node.type==='text'){
    const t=node.text||''; let w=0; for(const ch of t) w+=mxW(ch);
    return {w:w,h:0.72,d:0.20,items:t?[{t:t,x:0,y:0,s:1}]:[]};
  }
  if(node.type==='row'){
    let x=0,h=0.72,d=0.2; const items=[];
    for(const n of (node.items||[])){
      const b=mxBox(n);
      for(const it of b.items) items.push({t:it.t,x:it.x+x,y:it.y,s:it.s,bar:it.bar});
      x+=b.w; h=Math.max(h,b.h); d=Math.max(d,b.d);
    }
    return {w:x,h:h,d:d,items:items};
  }
  if(node.type==='frac'){
    const n=mxBox(node.num), dd=mxBox(node.den), axis=0.30, gap=0.14;
    const w=Math.max(n.w,dd.w)+0.24, items=[];
    for(const it of n.items) items.push({t:it.t,x:it.x+(w-n.w)/2,y:it.y+axis+gap+n.d,s:it.s,bar:it.bar});
    const bsc=0.9, barW=Math.max(0.6,w-0.12);
    items.push({t:'─'.repeat(Math.max(1,Math.round(barW/(1.0*bsc)))),x:(w-barW)/2,y:axis,s:bsc,bar:true});
    for(const it of dd.items) items.push({t:it.t,x:it.x+(w-dd.w)/2,y:it.y+axis-gap-dd.h,s:it.s,bar:it.bar});
    return {w:w,h:axis+gap+n.h+n.d,d:dd.h+dd.d+gap-axis,items:items};
  }
  if(node.type==='sqrt'){
    const r=mxBox(node.rad), barY=r.h+0.10, items=[];
    const s=Math.max(0.8,(r.h+r.d+0.25)/0.72);
    const off=node.idx?0.34:0;                       // 有根指数时整体右移
    if(node.idx){                                    // \sqrt[n]{x}：指数画在根号左上
      const ib=mxBox(node.idx), isc=0.55;
      for(const it of ib.items) items.push({t:it.t,x:it.x*isc,y:barY-0.05+it.y*isc,s:it.s*isc,bar:it.bar});
    }
    items.push({t:'√',x:off,y:-0.08,s:s});
    for(const it of r.items) items.push({t:it.t,x:it.x+off+0.55,y:it.y,s:it.s,bar:it.bar});
    const bsc=0.9;
    items.push({t:'─'.repeat(Math.max(1,Math.round(r.w/(1.0*bsc)))),x:off+0.55,y:barY,s:bsc,bar:true});
    return {w:r.w+off+0.55,h:barY+0.12,d:r.d,items:items};
  }
  if(node.type==='sup'||node.type==='sub'){
    const b=mxBox(node.base), a=mxBox(node.arg), sc=0.68;
    const items=b.items.map(it=>({t:it.t,x:it.x,y:it.y,s:it.s,bar:it.bar}));
    const dy = node.type==='sup' ? (b.h*0.55) : (-b.d-a.h*0.35);
    for(const it of a.items) items.push({t:it.t,x:b.w+it.x*sc+0.03,y:dy+it.y*sc,s:it.s*sc,bar:it.bar});
    return {w:b.w+a.w*sc+0.03,
            h:Math.max(b.h, node.type==='sup'?dy+a.h*sc:b.h),
            d:Math.max(b.d, node.type==='sub'?-dy+a.d*sc:b.d),
            items:items};
  }
  return {w:0,h:0.72,d:0.2,items:[]};
}
function mxPlace(node,o){
  const b=mxBox(node);
  let base=o.size;
  if(b.w*base>o.availW) base=o.availW/Math.max(0.001,b.w);
  const originX=o.cx-(b.w*base)/2;
  const scale=base/0.5625;                          // em(%宽) → %高
  const baseline=o.cy+((b.h-b.d)/2)*scale;
  const items=b.items.map(it=>{
    let w=0;
    if(it.bar){ w=it.t.length*1.0*it.s; }
    else { for(const ch of it.t) w+=mxW(ch)*it.s; }
    return {t:it.t, size:it.s*base, x:originX+(it.x+w/2)*base,
            y:baseline-((it.y+0.26*it.s)*scale), w:w*base};
  });
  return {box:b,base:base,items:items};
}

function generate({params:p}){
  if(!p.expression.trim())throw Error('公式不能为空');
  let depth=0;for(const c of p.expression){if(c==='{')depth++;if(c==='}')depth--;if(depth<0||depth>20)throw Error('公式括号不匹配或嵌套过深');}
  if(depth)throw Error('公式括号不匹配');
  const x=mxPlace(mxParse(p.expression),{cx:50,cy:50,size:p.size,availW:80});
  const step=p.layout==='type'?p.stepMs/1000:0, end=p.duration;
  if(step*Math.max(0,x.items.length-1)>=end-.05)throw Error('逐字时间超过作品时长，请减小每字间隔');
  return [Fx.unit(x.items.map((s,i)=>({glyph:s.t,x:s.x,y:s.y,size:Math.max(.05,s.size),col:p.color,wait:i*step,life:end-i*step})), '公式（同条布局）')];
}
