// Curve traces and tangent simplifier from BAS Studio.
const clamp=Fx.clamp;
const stgAngle=(a,b)=>Math.atan2((b.y-a.y)*9/16,b.x-a.x);
const STG_NAMES={fan:'旋转扇 / 错相环射',spiral:'角加速菊花螺旋',rose:'玫瑰花瓣弹',sakuya:'咲夜时停重瞄狙击',boomerang:'回旋折返弹',laser:'魔炮激光扫射',cluster:'子母爆裂花火',lissajous:'利萨如谐振网',hypo:'万花尺内摆线',epi:'万花尺外摆线',phyllo:'黄金角螺线',cardioid:'心形扩散波',butterfly:'蝴蝶曲线',lorenz:'洛伦兹吸引子'};
function stgLorenz(){let x=.1,y=0,z=0,dt=.006,out=[];const f=(a,b,c)=>[10*(b-a),a*(28-c)-b,a*b-8*c/3];for(let i=0;i<700;i++){const a=f(x,y,z),b=f(x+a[0]*dt/2,y+a[1]*dt/2,z+a[2]*dt/2),c=f(x+b[0]*dt/2,y+b[1]*dt/2,z+b[2]*dt/2),d=f(x+c[0]*dt,y+c[1]*dt,z+c[2]*dt);x+=dt*(a[0]+2*b[0]+2*c[0]+d[0])/6;y+=dt*(a[1]+2*b[1]+2*c[1]+d[1])/6;z+=dt*(a[2]+2*b[2]+2*c[2]+d[2])/6;if(i%3===0)out.push([x,z]);}const xs=out.map(p=>p[0]),ys=out.map(p=>p[1]),mx=(Math.max(...xs)+Math.min(...xs))/2,my=(Math.max(...ys)+Math.min(...ys))/2,sx=70/(Math.max(...xs)-Math.min(...xs)),sy=60/(Math.max(...ys)-Math.min(...ys));return out.map(([a,b])=>[50+(a-mx)*sx,47-(b-my)*sy*16/9]);}
function stgTrace(key,N,p,g,phase){const pts=[],ang=stgAngle(p,g),lor=key==='lorenz'?stgLorenz():[];for(let i=0;i<N;i++){const u=i/(N-1||1),t=u*Math.PI*8;let x=0,y=0,a,r;switch(key){case'fan':a=ang+(u-.5)*1.3+Math.floor(i/12)*.07;r=20+u*55;x=p.x+Math.cos(a)*r;y=p.y+Math.sin(a)*r*16/9;break;case'spiral':a=i*.34+t*.08;r=4+u*67;x=p.x+Math.cos(a)*r;y=p.y+Math.sin(a)*r*16/9;break;case'rose':a=t;r=30*Math.cos(5*a);x=50+Math.cos(a)*r;y=50+Math.sin(a)*r*16/9;break;case'sakuya':a=ang;r=u<.48?0:68*u;x=p.x+Math.cos(a)*r;y=p.y+Math.sin(a)*r*16/9;break;case'boomerang':a=ang+(u<.5?0:Math.PI)+Math.sin(u*2*Math.PI)*.25;r=72*Math.min(1,u*2,2-u*2);x=p.x+Math.cos(a)*r;y=p.y+Math.sin(a)*r*16/9;break;case'laser':a=ang+Math.sin(phase*1.2)*.5;r=6+u*90;x=p.x+Math.cos(a)*r;y=p.y+Math.sin(a)*r*16/9;break;case'cluster':a=i*2.399+phase*.4;r=u<.12?0:18+u*62;x=(u<.12?p.x:50)+Math.cos(a)*r;y=(u<.12?p.y:46)+Math.sin(a)*r*16/9;break;case'lissajous':x=50+39*Math.sin(3*t+Math.PI/2);y=50+32*Math.sin(2*t)*16/9;break;case'hypo':case'epi':{const R=27,q=11,d=16,s=key==='hypo'?1:-1;x=50+(R+s*q)*Math.cos(t)-d*Math.cos((R/q+s)*t);y=50+((R+s*q)*Math.sin(t)-d*Math.sin((R/q+s)*t))*16/9;break;}case'phyllo':a=i*2.399963229728653;r=57*Math.sqrt(u);x=50+Math.cos(a)*r;y=50+Math.sin(a)*r*16/9;break;case'cardioid':a=t;r=22*(1-Math.cos(a));x=50+r*Math.cos(a);y=50+r*Math.sin(a)*16/9;break;case'butterfly':a=t;r=Math.exp(Math.cos(a))-2*Math.cos(4*a)+Math.pow(Math.sin(a/12),5);x=50+24*r*Math.sin(a);y=50-18*r*Math.cos(a)*16/9;break;case'lorenz':[x,y]=lor[Math.round(u*(lor.length-1))];break;}pts.push([clamp(x,2,98),clamp(y,2,98)]);}return pts;}
function stgSegments(pts){if(pts.length<3)return pts;let out=[pts[0]];for(let i=1;i<pts.length-1;i++){const a=pts[i-1],b=pts[i],c=pts[i+1],u=Math.atan2((b[1]-a[1])*9/16,b[0]-a[0]),v=Math.atan2((c[1]-b[1])*9/16,c[0]-b[0]),k=Math.abs(Math.atan2(Math.sin(v-u),Math.cos(v-u)));if(k>.04||i%5===0)out.push(b);}out.push(pts[pts.length-1]);return out.slice(0,240);}

function generate({params:p,seed}){
  const origin={x:p.originX,y:p.originY},goal={x:p.targetX,y:p.targetY};
  const phase=Fx.rng(seed)()*Math.PI*2;
  const trace=stgSegments(stgTrace(p.mode,Math.round(p.count),origin,goal,phase));
  const stepCount=clamp(Math.ceil(trace.length/16),4,14),points=trace.slice(0,Math.round(p.budget));
  const rows=points.map((point,i)=>{
    const keys=[];let previous=0;
    for(let j=0;j<=stepCount;j++){
      const u=j/stepCount,index=(i+Math.floor(u*points.length))%points.length,pt=points[index],a=points[Math.max(0,index-1)],b=points[Math.min(points.length-1,index+1)];
      let rz=Math.atan2((b[1]-a[1])*9/16,b[0]-a[0])*180/Math.PI;
      if(j)rz=previous+((rz-previous)%360+540)%360-180;previous=rz;
      keys.push([u*p.duration,{x:pt[0],y:pt[1],rotateZ:rz}]);
    }
    return {glyph:p.glyph,x:point[0],y:point[1],angle:keys[0][1].rotateZ,size:p.mode==='laser'?p.size*1.5:p.size,col:p.color,life:p.duration,steps:keys.slice(1)};
  });
  return Fx.groups(rows,STG_NAMES[p.mode]);
}
