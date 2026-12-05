// Shared data contract and arc-length geometry; effect generation stays in the plugin worker.
globalThis.StudioCopyModel = (()=>{
  'use strict';
  const types=Object.freeze({glide:'匀速滑行',gravity:'重力抛物线',spring:'阻尼回弹',wave:'正弦摆动',orbit:'旋涡'});
  const limits=Object.freeze({count:[1,24],spread:[1,36],adhesion:[0,1],stagger:[0,.35],duration:[.5,12]});
  const maxPoints=24,maxPhases=7;
  const clamp=(x,a,b)=>Math.max(a,Math.min(x,b));
  const round=(v,scale=100)=>Math.round(v*scale)/scale;
  function list(value){
    if(typeof value==='string'){
      if(value.length>1024)throw Error('轨迹数据过长');
      try{return JSON.parse(value);}catch{throw Error('轨迹或时间点的 JSON 格式无效');}
    }
    return value;
  }
  function path(value){
    const rows=list(value);
    if(!Array.isArray(rows)||rows.length<2||rows.length>maxPoints)throw Error('轨迹需要 2–24 个坐标点');
    const points=[];
    for(const row of rows){
      if(!Array.isArray(row)||row.length!==2)throw Error('轨迹坐标无效');
      const [x,y]=row;
      if(![x,y].every(v=>Number.isFinite(v)&&Math.abs(v)<=200))throw Error('轨迹坐标无效');
      const p=[round(x),round(y)];
      if(!points.length||p.some((v,k)=>v!==points.at(-1)[k]))points.push(p);
    }
    if(points.length<2)throw Error('轨迹需要至少两个不同的点');
    return points;
  }
  function phases(value,duration){
    const rows=list(value);
    if(!Array.isArray(rows)||!rows.length||rows.length>maxPhases)throw Error('最多可设置 7 个效果时间点');
    const span=Math.round(duration*1000);
    let last=-1;
    return Array.from(rows,(r,i)=>{
      if(!Array.isArray(r)||r.length!==3)throw Error('效果时间点无效');
      const [at,type,power]=r;
      if(!Number.isFinite(at)||(i===0&&at!==0)||at<0||at>=1||typeof type!=='string'||!Object.hasOwn(types,type)||!Number.isFinite(power)||power<0||power>1)throw Error('效果时间点无效');
      const t=round(at,1e5),ms=Math.round(t*span);
      if(ms<=last||ms>=span)throw Error('效果时间点无效或重叠');
      last=ms;return [t,type,round(power)];
    });
  }
  function clean(input){
    const out={};
    for(const [key,[min,max]] of Object.entries(limits)){
      const n=input?.[key];
      if(!Number.isFinite(n)||n<min||n>max||(key==='count'&&!Number.isInteger(n)))throw Error('复制数量、时长或物理参数无效');
      out[key]=round(n,key==='spread'?10:key==='duration'?1000:100);
    }
    if(typeof input.follow!=='boolean')throw Error('跟随选项无效');
    return {...out,follow:input.follow,path:path(input.path),phases:phases(input.phases,out.duration)};
  }
  function defaults(duration=3){
    return {count:5,spread:11,adhesion:.55,stagger:.06,duration:round(clamp(duration,.5,12),1000),follow:true,
      path:[[0,0],[12,-10],[27,0]],phases:[[0,'spring',.65],[.55,'wave',.6]]};
  }
  function route(points){
    let length=0;
    const pieces=points.slice(1).map(([x,y],i)=>{
      const [a,b]=points[i],dx=x-a,dy=y-b,len=Math.hypot(dx,dy),from=length;
      length+=len;return {x:a,y:b,dx,dy,len,from,to:length};
    }).filter(s=>s.len>0);
    return {pieces,length};
  }
  function point(line,t){
    const d=clamp(t,0,1)*line.length;
    const s=line.pieces.find(v=>v.to>=d)||line.pieces.at(-1),u=clamp((d-s.from)/s.len,0,1);
    return {x:s.x+s.dx*u,y:s.y+s.dy*u,tx:s.dx/s.len,ty:s.dy/s.len};
  }
  function nearest(line,x,y,aspect=1){
    let best=Infinity,at=0;
    for(const s of line.pieces){
      const dx=s.dx*aspect,h=(x-s.x)*aspect,v=y-s.y;
      const u=clamp((h*dx+v*s.dy)/(dx*dx+s.dy*s.dy),0,1),d=(h-u*dx)**2+(v-u*s.dy)**2;
      if(d<best){best=d;at=(s.from+u*s.len)/line.length;}
    }
    return at;
  }
  function simplify(points){
    if(points.length<=maxPoints)return path(points);
    const keep=[0,points.length-1];
    // Keep the corners with the largest error from the current approximation.
    while(keep.length<maxPoints){
      let index=-1,score=0;
      for(let i=1;i<keep.length;i++){
        const a=keep[i-1],b=keep[i],p=points[a],q=points[b],dx=q[0]-p[0],dy=q[1]-p[1],den=dx*dx+dy*dy;
        for(let j=a+1;j<b;j++){
          const x=points[j][0]-p[0],y=points[j][1]-p[1],u=den?clamp((x*dx+y*dy)/den,0,1):0;
          const error=(x-dx*u)**2+(y-dy*u)**2;
          if(error>score){score=error;index=j;}
        }
      }
      if(index<0||score<.04)break;
      keep.push(index);keep.sort((a,b)=>a-b);
    }
    return path(keep.map(i=>points[i]));
  }
  return Object.freeze({types,limits,maxPhases,clamp,round,clean,defaults,route,point,nearest,simplify});
})();
