// Scene solvers and fitting from BAS Studio.
const SC_NAMES={meteor:'流星雨',fluid:'流体涡流',pendulum:'双摆混沌',tesseract:'4D 超立方体',snn:'脉冲神经网络',blackhole:'黑洞吸积盘',
  taylor:'泰勒展开',riemann:'黎曼和',vector:'向量场',matrix:'矩阵变换',hopf:'霍普夫纤维化',catenoid:'悬链面变形',poincare:'庞加莱圆盘',attention:'注意力光束',loss:'损失地形'};
function scRng(seed){let s=(seed>>>0)||1;return()=>{s^=s<<13;s>>>=0;s^=s>>>17;s^=s<<5;s>>>=0;return s/4294967296;};}
function scMeteor(o){
  const rng=scRng(o.seed),out=[],dur=o.dur;
  for(let i=0;i<o.count;i++){
    const t0=+(rng()*dur*0.62).toFixed(2),ang=Math.PI*(0.1+0.8*rng());
    const spd=34+rng()*46,life=Math.min(dur+0.4,1.3+rng()*1.3);
    const dx=Math.cos(ang)*spd,dy=Math.sin(ang)*spd*(16/9);
    for(let j=0;j<=3;j++){
      const glyph=j?'━'.repeat(3):'★',size=j?2.0:2.7,alpha=j?Math.max(0.15,0.55-0.12*j):1,keys=[];
      for(let k=0;k<=6;k++){
        const u=k/6,d=Math.max(0,u*life-j*0.05*life);
        keys.push({t:+Math.min(dur,t0+u*life).toFixed(2),x:+(o.cx+dx*d).toFixed(2),y:+(o.cy+dy*d).toFixed(2),rz:+(ang*180/Math.PI).toFixed(1),alpha});
      }
      out.push({glyph,size,color:o.color,keys});
    }
    const ex=o.cx+dx*life,ey=o.cy+dy*life;
    for(let b=0;b<2;b++){
      const ba=ang+(b?0.42:-0.42),bs=7+rng()*9,bt=t0+life,keys=[];
      for(let k=0;k<=4;k++){const u=k/4;keys.push({t:+Math.min(dur+0.5,bt+u*0.45).toFixed(2),x:+(ex+Math.cos(ba)*bs*u).toFixed(2),y:+(ey+Math.sin(ba)*bs*u*(16/9)).toFixed(2),alpha:+(1-u).toFixed(2)});}
      out.push({glyph:'・',size:1.8,color:o.color,keys});
    }
  }
  return out;
}
function scFluid(o){
  const rng=scRng(o.seed),out=[],dur=o.dur;
  const terms=[[1.7,2.1,0.9,1.3],[3.3,1.1,1.7,2.4],[1.1,3.7,2.3,0.7]];
  const vel=(x,y,t)=>{let vx=0,vy=0;for(const[a,b,c,d]of terms){const ph=a*x+b*y+c*t+d;vx+=Math.cos(ph)*b;vy-=Math.cos(ph)*a;}return[vx*0.6,vy*0.6*(16/9)];};
  for(let i=0;i<o.count;i++){
    let x=6+rng()*88,y=12+rng()*70,t=0;
    const pts=[[x,y]],steps=Math.max(8,Math.round(dur/0.055));
    for(let s=0;s<steps;s++){
      const[vx,vy]=vel(x,y,t);x+=vx*0.055;y+=vy*0.055;t+=0.055;
      if(x<3)x=97;else if(x>97)x=3;if(y<6)y=94;else if(y>94)y=6;
      pts.push([x,y]);
    }
    const K=8,keys=[];
    for(let k=0;k<=K;k++){const p=pts[Math.round(k/K*(pts.length-1))];keys.push({t:+(k/K*dur).toFixed(2),x:+p[0].toFixed(2),y:+p[1].toFixed(2),alpha:+(0.28+0.62*(k/K)).toFixed(2)});}
    out.push({glyph:'・',size:1.35,color:o.color,keys});
  }
  return out;
}
function scPendulum(o){
  const out=[],dur=o.dur,L1=17,L2=12.8,m1=1,m2=1,g=9.8;
  const acc=(t1,t2,w1,w2)=>{
    const d=t1-t2,den=L1*(2*m1+m2-m2*Math.cos(2*d));
    const a1=(-g*(2*m1+m2)*Math.sin(t1)-m2*g*Math.sin(t1-2*t2)-2*Math.sin(d)*m2*(w2*w2*L2+w1*w1*L1*Math.cos(d)))/den;
    const a2=(2*Math.sin(d)*(w1*w1*L1*(m1+m2)+g*(m1+m2)*Math.cos(t1)+w2*w2*L2*m2*Math.cos(d)))/(L2*(2*m1+m2-m2*Math.cos(2*d)));
    return[a1,a2];
  };
  for(let p=0;p<3;p++){
    const px=o.cx+(p-1)*26;
    let t1=Math.PI/2+(p-1)*0.55,t2=Math.PI/2-(p-1)*0.4,w1=0,w2=0;
    const dt=1/480,K=10,total=Math.round(dur/dt),every=Math.max(1,Math.round(total/K));
    const r1=[],r2=[],b1=[],b2=[];
    for(let s=0;s<=total;s++){
      if(s%every===0){
        const u=s/total,t=+(u*dur).toFixed(2);
        const x1=px+L1*Math.sin(t1),y1=o.cy+L1*Math.cos(t1)*(16/9);
        const x2=x1+L2*Math.sin(t2),y2=y1+L2*Math.cos(t2)*(16/9);
        r1.push({t,x:+((px+x1)/2).toFixed(2),y:+((o.cy+y1)/2).toFixed(2),rz:+(Math.atan2(y1-o.cy,x1-px)*180/Math.PI).toFixed(1)});
        r2.push({t,x:+((x1+x2)/2).toFixed(2),y:+((y1+y2)/2).toFixed(2),rz:+(Math.atan2(y2-y1,x2-x1)*180/Math.PI).toFixed(1)});
        b1.push({t,x:+x1.toFixed(2),y:+y1.toFixed(2)});b2.push({t,x:+x2.toFixed(2),y:+y2.toFixed(2)});
      }
      const[a1,a2]=acc(t1,t2,w1,w2);w1+=a1*dt;w2+=a2*dt;t1+=w1*dt;t2+=w2*dt;
    }
    out.push({glyph:'─'.repeat(11),size:1.6,color:o.color,alpha:0.85,keys:r1});
    out.push({glyph:'─'.repeat(8),size:1.6,color:o.color,alpha:0.85,keys:r2});
    out.push({glyph:'●',size:2.2,color:o.color,keys:b1});
    out.push({glyph:'◆',size:2.4,color:o.color,keys:b2});
  }
  return out;
}
function scTesseract(o){
  const out=[],dur=o.dur,K=8,verts=[],edges=[];
  for(let i=0;i<16;i++)verts.push([(i&1)?1:-1,(i&2)?1:-1,(i&4)?1:-1,(i&8)?1:-1]);
  for(let i=0;i<16;i++)for(let b=0;b<4;b++){const j=i^(1<<b);if(j>i)edges.push([i,j]);}
  const proj=(v,a,b)=>{
    let[x,y,z,w]=v;
    let c=Math.cos(a),s=Math.sin(a);
    const x2=c*x-s*w,w2=s*x+c*w;
    c=Math.cos(b);s=Math.sin(b);
    const y2=c*y-s*z,z2=s*y+c*z;
    const s4=3.4/(3.4-w2),px=x2*s4,py=y2*s4,pz=z2*s4;
    const d2=5/(5-pz);
    return[50+px*o.size*d2/2,50+py*o.size*d2*(16/9)/2,pz];
  };
  for(let i=0;i<16;i++){
    const keys=[];
    for(let k=0;k<=K;k++){const u=k/K,[x,y,z]=proj(verts[i],u*Math.PI*2,u*Math.PI*2*0.618);keys.push({t:+(u*dur).toFixed(2),x:+x.toFixed(2),y:+y.toFixed(2),alpha:+(0.3+0.65*Math.min(1,Math.max(0,(z+1.6)/3.2))).toFixed(2)});}
    out.push({glyph:'◆',size:1.9,color:o.color,keys});
  }
  for(const[i,j]of edges){
    const keys=[];const A=verts[i],B=verts[j];
    for(let k=0;k<=K;k++){
      const u=k/K,a=u*Math.PI*2,b=a*0.618;
      const p1=proj(A,a,b),p2=proj(B,a,b);
      const dx=p2[0]-p1[0],dy=(p2[1]-p1[1])/(16/9);
      const len=Math.hypot(dx,dy),chars=Math.max(1,Math.min(14,Math.round(len/(o.size*0.055))));
      keys.push({t:+(u*dur).toFixed(2),x:+((p1[0]+p2[0])/2).toFixed(2),y:+((p1[1]+p2[1])/2).toFixed(2),rz:+(Math.atan2(dy,dx)*180/Math.PI).toFixed(1),content:'─'.repeat(chars),alpha:+(0.18+0.5*Math.min(1,Math.max(0,((p1[2]+p2[2])/2+1.6)/3.2))).toFixed(2)});
    }
    out.push({glyph:'─',size:1.3,color:o.color,alpha:0.4,keys});
  }
  return out;
}
function scSnn(o){
  const rng=scRng(o.seed),out=[],dur=o.dur,N=16,neurons=[];
  for(let i=0;i<N;i++)neurons.push({x:12+rng()*76,y:14+rng()*72});
  const spikes=[];
  for(let i=0;i<N;i++){const n=1+Math.floor(rng()*3);for(let s=0;s<n;s++)spikes.push({t:0.2+rng()*(dur-0.6),i});}
  spikes.sort((a,b)=>a.t-b.t);
  for(let i=0;i<N;i++){
    const mine=spikes.filter(s=>s.i===i),keys=[{t:0,x:neurons[i].x,y:neurons[i].y,alpha:0.4}];
    for(const s of mine){
      keys.push({t:+s.t.toFixed(2),x:neurons[i].x,y:neurons[i].y,alpha:1});
      keys.push({t:+(s.t+0.12).toFixed(2),x:neurons[i].x,y:neurons[i].y,alpha:0.45});
    }
    out.push({glyph:'◉',size:2.0,color:o.color,keys});
  }
  spikes.slice(0,24).forEach((s,idx)=>{
    const to=neurons[(s.i+1+Math.floor(rng()*(N-1)))%N],from=neurons[s.i],keys=[];
    for(let k=0;k<=5;k++){const u=k/5;keys.push({t:+(s.t+u*0.4).toFixed(2),x:+(from.x+(to.x-from.x)*u).toFixed(2),y:+(from.y+(to.y-from.y)*u).toFixed(2),alpha:+(1-u*0.8).toFixed(2)});}
    out.push({glyph:'・',size:2.4,color:o.color,keys});
  });
  return out;
}
function scBlackhole(o){
  const out=[],dur=o.dur,rng=scRng(o.seed);
  for(let i=0;i<o.count;i++){
    const r0=o.size*(0.45+rng()*0.95),th0=rng()*Math.PI*2,spin=0.55+rng()*0.9,keys=[];
    for(let k=0;k<=10;k++){
      const u=k/10,r=r0*(1-0.58*u),th=th0+spin*u*Math.PI*2*(1+1.3*u);
      keys.push({t:+(u*dur).toFixed(2),x:+(o.cx+Math.cos(th)*r).toFixed(2),y:+(o.cy+Math.sin(th)*r*(16/9)).toFixed(2),alpha:+(0.9-0.4*u).toFixed(2)});
    }
    out.push({glyph:i%4===0?'◆':'・',size:i%4===0?1.9:1.45,color:o.color,keys});
  }
  out.push({glyph:'◯',size:o.size*1.18,color:o.color,alpha:0.55,keys:[{t:0,x:o.cx,y:o.cy,alpha:0.55},{t:dur,x:o.cx,y:o.cy,alpha:0.35}]});
  return out;
}
function scProj3(p,ax,ay,scale,cx,cy){
  let [x,y,z]=p;
  let c=Math.cos(ay),s=Math.sin(ay);
  const x1=c*x+s*z,z1=-s*x+c*z;
  c=Math.cos(ax);s=Math.sin(ax);
  const y1=c*y-s*z1,z2=s*y+c*z1;
  const f=4/(4-z2);
  return [cx+x1*scale*f,cy+y1*scale*(16/9)*f,z2];
}
function scTaylor(o){
  const out=[],dur=o.dur,f=x=>Math.sin(x),map=(x,y)=>[o.cx+x/(Math.PI*2)*o.size,o.cy-y/2.2*o.size*(16/9)];
  const target=[];
  for(let k=0;k<=26;k++){const x=-Math.PI*2+k/26*Math.PI*4,p=map(x,f(x));target.push({t:0,x:+p[0].toFixed(2),y:+p[1].toFixed(2),alpha:0.35});}
  out.push({glyph:'・',size:1.2,color:o.color,keys:target});
  const poly=[
    x=>x,
    x=>x-Math.pow(x,3)/6,
    x=>x-Math.pow(x,3)/6+Math.pow(x,5)/120,
    x=>x-Math.pow(x,3)/6+Math.pow(x,5)/120-Math.pow(x,7)/5040
  ];
  poly.forEach((fn,i)=>{
    const t0=0.15+i*(dur*0.2),M=16;
    for(let k=0;k<=M;k++){
      const x=-Math.PI+k/M*Math.PI*2,p=map(x,fn(x));
      if(!Number.isFinite(p[1])||Math.abs(p[1]-o.cy)>o.size*1.35)continue;
      const ta=t0+(k/M)*0.55;
      out.push({glyph:'◆',size:1.25,color:o.color,keys:[
        {t:+ta.toFixed(2),x:+p[0].toFixed(2),y:+p[1].toFixed(2),alpha:0},
        {t:+(ta+0.12).toFixed(2),x:+p[0].toFixed(2),y:+p[1].toFixed(2),alpha:0.9}
      ]});
    }
  });
  return out;
}
function scRiemann(o){
  const out=[],dur=o.dur,n=Math.max(6,Math.min(24,o.count)),a=-2,b=2,f=x=>0.55*x*x-1.4,base=-2;
  const mapX=x=>o.cx+x/2*o.size,mapY=y=>o.cy-y/2.4*o.size*(16/9);
  for(let i=0;i<n;i++){
    const x0=a+i*(b-a)/n,x1=x0+(b-a)/n,h=f((x0+x1)/2),hgt=Math.abs(h-base);
    const chars=Math.max(1,Math.round(hgt/2.4*o.size/1.5));
    const p=mapX((x0+x1)/2),q=mapY((base+h)/2);
    const t0=0.1+i/n*dur*0.7;
    out.push({glyph:'─'.repeat(chars),size:1.5,color:o.color,alpha:0.75,
      keys:[{t:+t0.toFixed(2),x:+p.toFixed(2),y:+q.toFixed(2),rz:90,alpha:0},{t:+(t0+0.12).toFixed(2),x:+p.toFixed(2),y:+q.toFixed(2),rz:90,alpha:0.75}]});
  }
  const curve=[];
  for(let k=0;k<=26;k++){const x=a+k/26*(b-a),p=mapX(x),q=mapY(f(x));curve.push({t:0,x:+p.toFixed(2),y:+q.toFixed(2),alpha:0.9});}
  out.push({glyph:'・',size:1.3,color:o.color,keys:curve});
  return out;
}
function scVector(o){
  const out=[],V=(x,y)=>[-y*0.9,x*0.7+0.25];
  for(let iy=0;iy<5;iy++)for(let ix=0;ix<7;ix++){
    const x=-1+ix*0.333,y=-1+iy*0.5;
    const [vx,vy]=V(x,y),len=Math.hypot(vx,vy)||1;
    const p=[o.cx+x*o.size*0.5,o.cy+y*o.size*0.5*(16/9)];
    const ang=Math.atan2(-vy,vx)*180/Math.PI;
    out.push({glyph:'─'.repeat(Math.max(1,Math.round(1.6+len))),size:1.2,color:o.color,alpha:0.35+0.5*Math.min(1,len/1.4),
      keys:[{t:0,x:+p[0].toFixed(2),y:+p[1].toFixed(2),rz:+ang.toFixed(1),alpha:0.35+0.5*Math.min(1,len/1.4)}]});
  }
  return out;
}
function scMatrix(o){
  const out=[],dur=o.dur,A=u=>{const th=u*Math.PI*0.9,s=1+0.5*Math.sin(u*Math.PI);return [[Math.cos(th)*s,-Math.sin(th)*0.7],[Math.sin(th)*0.7,Math.cos(th)*s]];};
  const map=(x,y)=>[o.cx+x*o.size*0.5,o.cy+y*o.size*0.5*(16/9)];
  const lines=[];
  for(let i=0;i<7;i++)lines.push({p:[-1+i/3,-1],q:[-1+i/3,1]});
  for(let i=0;i<5;i++)lines.push({p:[-1,-1+i/2],q:[1,-1+i/2]});
  lines.forEach((ln,idx)=>{
    const keys=[];
    for(let k=0;k<=8;k++){
      const u=k/8,M=A(u);
      const T=([x,y])=>[M[0][0]*x+M[0][1]*y,M[1][0]*x+M[1][1]*y];
      const p1=T(ln.p),p2=T(ln.q),mid=[(p1[0]+p2[0])/2,(p1[1]+p2[1])/2];
      const dx=p2[0]-p1[0],dy=(p2[1]-p1[1])*(16/9);
      const chars=Math.max(1,Math.min(16,Math.round(Math.hypot(dx,dy)*o.size*0.5/1.3)));
      const m=map(mid[0],mid[1]);
      keys.push({t:+(u*dur).toFixed(2),x:+m[0].toFixed(2),y:+m[1].toFixed(2),rz:+(Math.atan2(dy,dx)*180/Math.PI).toFixed(1),content:'─'.repeat(chars),alpha:0.5});
    }
    out.push({glyph:'─',size:1.25,color:o.color,alpha:0.5,keys});
  });
  return out;
}
function scHopf(o){
  const out=[],dur=o.dur,R=1,r=0.42,N=6,PER=12;
  for(let f=0;f<N;f++){
    const beta=f*Math.PI*2/N;
    for(let j=0;j<PER;j++){
      const phi=j/PER*Math.PI*2,keys=[];
      const X=(R+r*Math.cos(phi))*Math.cos(beta);
      const Y=(R+r*Math.cos(phi))*Math.sin(beta);
      const Z=r*Math.sin(phi);
      for(let k=0;k<=8;k++){
        const u=k/8,p=scProj3([X,Y,Z],0.5,u*dur*1.1,o.size*0.42,o.cx,o.cy);
        keys.push({t:+(u*dur).toFixed(2),x:+p[0].toFixed(2),y:+p[1].toFixed(2),alpha:+(0.3+0.55*Math.min(1,Math.max(0,(p[2]+1.5)/3))).toFixed(2)});
      }
      out.push({glyph:'・',size:1.35,color:o.color,keys});
    }
  }
  return out;
}
function scCatenoid(o){
  const out=[],dur=o.dur;
  const pt=(u,v,al)=>{
    const x=Math.cos(al)*Math.sinh(v)*Math.sin(u)+Math.sin(al)*Math.cosh(v)*Math.cos(u);
    const y=-Math.cos(al)*Math.sinh(v)*Math.cos(u)+Math.sin(al)*Math.cosh(v)*Math.sin(u);
    const z=u*Math.cos(al)+v*Math.sin(al);
    return [x,y,z];
  };
  for(let i=0;i<6;i++){
    const u=-1+i*0.4;
    for(let j=0;j<9;j++){
      const v=-1.2+j*0.3,keys=[];
      for(let k=0;k<=8;k++){
        const uu=k/8,al=uu*Math.PI/2;
        const p=pt(u,v,al);
        const q=scProj3([p[0]*0.9,p[2]*0.9,p[1]*0.55],0.35,uu*Math.PI*1.4,o.size*0.5,o.cx,o.cy);
        keys.push({t:+(uu*dur).toFixed(2),x:+q[0].toFixed(2),y:+q[1].toFixed(2),alpha:0.7});
      }
      out.push({glyph:'・',size:1.35,color:o.color,keys});
    }
  }
  return out;
}
function scPoincare(o){
  const out=[],dur=o.dur,r=o.size*0.5;
  const boundary=[];
  for(let k=0;k<=24;k++){const a=k/24*Math.PI*2;boundary.push({t:0,x:+(o.cx+Math.cos(a)*r).toFixed(2),y:+(o.cy+Math.sin(a)*r*(16/9)).toFixed(2),alpha:0.5});}
  out.push({glyph:'・',size:1.2,color:o.color,keys:boundary});
  for(let i=0;i<7;i++){
    const a1=i*0.7,a2=a1+2.1,m=(a1+a2)/2,d=(a2-a1)/2;
    const cc=[Math.cos(m)/Math.cos(d),Math.sin(m)/Math.cos(d)],rr=Math.tan(d);
    for(let j=0;j<=8;j++){
      const th=m-d+j/8*2*d,x=cc[0]+rr*Math.cos(th),y=cc[1]+rr*Math.sin(th),keys=[];
      for(let k=0;k<=8;k++){
        const u=k/8,rot=u*dur*0.6;
        const X=x*Math.cos(rot)-y*Math.sin(rot),Y=x*Math.sin(rot)+y*Math.cos(rot);
        keys.push({t:+(u*dur).toFixed(2),x:+(o.cx+X*r).toFixed(2),y:+(o.cy+Y*r*(16/9)).toFixed(2),alpha:0.75});
      }
      out.push({glyph:'・',size:1.4,color:o.color,keys});
    }
  }
  return out;
}
function scAttention(o){
  const out=[],dur=o.dur,rows=[-1,1],n=6;
  const tok=[];
  for(let r=0;r<2;r++)for(let i=0;i<n;i++){
    const x=o.cx+(i-(n-1)/2)*o.size*0.42,y=o.cy+rows[r]*o.size*0.3*(16/9);
    tok.push([x,y]);
    out.push({glyph:'▪',size:1.7,color:o.color,keys:[{t:0,x:+x.toFixed(2),y:+y.toFixed(2),alpha:0.65}]});
  }
  for(let k=0;k<10;k++){
    const a=tok[k%n],b=tok[n+(k*2)%n],keys=[];
    for(let s=0;s<=6;s++){
      const u=s/6,al=0.15+0.6*Math.abs(Math.sin(u*Math.PI*2+k));
      const x=a[0]+(b[0]-a[0])*u,y=a[1]+(b[1]-a[1])*u;
      const dx=b[0]-a[0],dy=(b[1]-a[1]);
      keys.push({t:+(u*dur).toFixed(2),x:+x.toFixed(2),y:+y.toFixed(2),rz:+(Math.atan2(dy,dx)*180/Math.PI).toFixed(1),content:'─'.repeat(Math.max(1,Math.round(Math.hypot(dx,dy)/1.4))),alpha:+al.toFixed(2)});
    }
    out.push({glyph:'─',size:1.1,color:o.color,alpha:0.2,keys});
  }
  return out;
}
function scLoss(o){
  const out=[],dur=o.dur;
  const F=(x,y)=>Math.sin(x*2)*Math.cos(y*2)+0.35*(x*x+y*y);
  for(let iy=0;iy<5;iy++)for(let ix=0;ix<8;ix++){
    const x=-1+ix*2/7,y=-1+iy*2/4,z=F(x,y);
    const p=scProj3([x,z*0.55,y],0.55,0.4,o.size*0.5,o.cx,o.cy);
    out.push({glyph:'・',size:1.3,color:o.color,keys:[{t:0,x:+p[0].toFixed(2),y:+p[1].toFixed(2),alpha:+(0.25+0.4*Math.min(1,Math.max(0,(p[2]+1.4)/2.8))).toFixed(2)}]});
  }
  const opt=[[0.02,0.9,'◆'],[0.09,0.6,'●'],[0.22,0.3,'★']];
  opt.forEach(([lr,sz,gl],idx)=>{
    let x=-1.2+idx*0.15,y=1.1-idx*0.1,keys=[];
    for(let k=0;k<=10;k++){
      const u=k/10;
      for(let it=0;it<3;it++){
        const gx=2*Math.cos(x*2)*Math.cos(y*2)+0.7*x;
        const gy=-2*Math.sin(x*2)*Math.sin(y*2)+0.7*y;
        x-=lr*gx;y-=lr*gy;
      }
      const z=F(x,y),p=scProj3([x,z*0.55,y],0.55,0.4,o.size*0.5,o.cx,o.cy);
      keys.push({t:+(u*dur).toFixed(2),x:+p[0].toFixed(2),y:+p[1].toFixed(2),alpha:0.95});
    }
    out.push({glyph:gl,size:sz*3.2,color:o.color,keys});
  });
  return out;
}
const SC_FN={meteor:scMeteor,fluid:scFluid,pendulum:scPendulum,tesseract:scTesseract,snn:scSnn,blackhole:scBlackhole,
  taylor:scTaylor,riemann:scRiemann,vector:scVector,matrix:scMatrix,hopf:scHopf,catenoid:scCatenoid,poincare:scPoincare,attention:scAttention,loss:scLoss};
/* 包围盒适配：等比缩放并居中到舞台，保证任何数学场景都不出画 */
function scFit(objs){
  let minX=1e9,maxX=-1e9,minY=1e9,maxY=-1e9;
  for(const ob of objs)for(const k of ob.keys){
    if(!Number.isFinite(k.x)||!Number.isFinite(k.y))continue;
    minX=Math.min(minX,k.x);maxX=Math.max(maxX,k.x);
    minY=Math.min(minY,k.y);maxY=Math.max(maxY,k.y);
  }
  if(minX>maxX||minY>maxY)return objs;
  const w=maxX-minX,h=maxY-minY;
  const s=Math.min(1.7,(80/Math.max(1,w)),(84/Math.max(1,h)));
  const mx=(minX+maxX)/2,my=(minY+maxY)/2;
  for(const ob of objs)for(const k of ob.keys){
    if(!Number.isFinite(k.x)||!Number.isFinite(k.y))continue;
    k.x=+(50+(k.x-mx)*s).toFixed(2);
    k.y=+(50+(k.y-my)*s).toFixed(2);
  }
  return objs;
}

function generate({params:p,seed}){
  const o={scene:p.mode,count:Math.round(p.count),dur:p.duration,size:p.size,color:p.color,cx:p.cx,cy:p.cy,seed};
  const objs=scFit(SC_FN[o.scene](o)),rows=[];
  for(const ob of objs){
    const a=ob.keys[0];if(!a)continue;
    const wait=Fx.clamp(a.t,0,o.dur-.03),life=o.dur-wait;
    const steps=ob.keys.slice(1).map(k=>[k.t-wait,{x:k.x,y:k.y,rotateZ:k.rz??a.rz??0,...(k.alpha==null?{}:{alpha:k.alpha}),...(k.content?{content:k.content}:{})}]);
    rows.push({glyph:a.content||ob.content||ob.glyph,x:a.x,y:a.y,angle:a.rz||0,alpha:a.alpha??ob.alpha??1,col:ob.color||o.color,size:ob.size,wait,life,steps});
  }
  const same = {meteor:6,pendulum:4,tesseract:48};
  return Fx.groups(rows,SC_NAMES[o.scene],0,same[o.scene]||1);
}
