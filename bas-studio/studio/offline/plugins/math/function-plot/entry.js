const functions=Object.freeze({sin:Math.sin,cos:Math.cos,tan:Math.tan,asin:Math.asin,acos:Math.acos,atan:Math.atan,sqrt:Math.sqrt,abs:Math.abs,exp:Math.exp,log:Math.log10,ln:Math.log,floor:Math.floor,ceil:Math.ceil,round:Math.round,sign:Math.sign,sinh:Math.sinh,cosh:Math.cosh});
function math(src){
  const rx=/\s*(?:(\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?|[a-z]+|[+\-*/^()])/gy,ts=[];
  src=src.trim().toLowerCase();let i=0;
  while(i<src.length){rx.lastIndex=i;const m=rx.exec(src);if(!m)throw Error('不支持的数学语法（字符 '+(i+1)+'）');ts.push(m[0].trim());i=rx.lastIndex;}
  const operators={'+':[1,(a,b)=>a+b],'-':[1,(a,b)=>a-b],'*':[2,(a,b)=>a*b],'/':[2,(a,b)=>a/b],'^':[4,Math.pow]};
  let pos=0;
  function term(min=0,depth=0){
    if(depth>36)throw Error('表达式嵌套过深');
    const tok=ts[pos++];let left;
    if(tok==='+'||tok==='-'){const r=term(3,depth+1);left=x=>tok==='-'?-r(x):r(x);}
    else if(tok==='('||Object.hasOwn(functions,tok)){
      if(tok!=='('&&ts[pos++]!=='(')throw Error('函数需使用括号');
      const inner=term(0,depth+1);if(ts[pos++]!==')')throw Error('缺少右括号');
      left=tok==='('?inner:x=>functions[tok](inner(x));
    }else if(tok==='x')left=x=>x;
    else if(tok==='pi')left=()=>Math.PI;
    else if(tok==='e')left=()=>Math.E;
    else if(tok!==undefined&&/^[.0-9]/.test(tok)&&Number.isFinite(Number(tok)))left=()=>Number(tok);
    else throw Error('不支持的数学项：'+(tok||'结尾'));
    while(Object.hasOwn(operators,ts[pos])&&operators[ts[pos]][0]>=min){
      const op=ts[pos++],[bp,fn]=operators[op],a=left,b=term(bp+(op==='^'?0:1),depth+1);left=x=>fn(a(x),b(x));
    }
    return left;
  }
  const f=term();if(pos!==ts.length)throw Error('数学表达式含多余字符');return f;
}
function generate({params:p}){
  const f=math(p.expression),x0=p.xMin,x1=p.xMax,y0=p.yMin,y1=p.yMax;
  if(x1<=x0||y1<=y0)throw Error('坐标范围须从小到大');
  const a=p.partial?p.drawMin:x0,b=p.partial?p.drawMax:x1;
  if(a>=b||a<x0||b>x1)throw Error('绘制区间必须位于定义域内');
  const life=p.duration+p.hold;if(life>13)throw Error('绘制加停留不能超过 13 秒');
  const xy=(x,y)=>[12+76*(x-x0)/(x1-x0),84-68*(y-y0)/(y1-y0)],axes=[],rows=[];
  function line(to,start,wait,col,where){
    const dx=to[0]-start[0],dy=(to[1]-start[1])*.5625,len=Math.hypot(dx,dy);
    if(!Number.isFinite(len)||len<.035||(!where&&len>26))return;
    (where||rows).push({glyph:'─'.repeat(Math.min(100,Math.max(1,Math.round(len/p.size)))),x:(start[0]+to[0])/2,y:(start[1]+to[1])/2,col,size:p.size,life:life-wait,wait,angle:Math.atan2(dy,dx)*180/Math.PI});
  }
  if(p.axes){
    const c='#9298a3';
    if(y0<=0&&y1>=0){line(xy(x1,0),xy(x0,0),0,c,axes);axes.push({glyph:'x',x:91,y:xy(x1,0)[1]-4,size:p.size,col:c,life});}
    if(x0<=0&&x1>=0){line(xy(0,y1),xy(0,y0),0,c,axes);axes.push({glyph:'y',x:xy(0,y1)[0]+3,y:13,size:p.size,col:c,life});}
  }
  const n=Math.round(p.samples);
  for(let i=0;i<n;i++){
    const lo=a+(b-a)*i/n,hi=a+(b-a)*(i+1)/n,fs=[f(lo),f(hi),f((lo+hi)/2)];
    if(!fs.every(y=>Number.isFinite(y)&&y>=y0&&y<=y1)||Math.abs(fs[2]-(fs[0]+fs[1])/2)>(y1-y0)*.18)continue;
    line(xy(hi,fs[1]),xy(lo,fs[0]),p.duration*i/n,p.color);
  }
  if(!rows.length)throw Error('当前范围没有可绘制的曲线段');
  return [...(axes.length?[Fx.unit(axes,'函数坐标轴')]:[]),...Fx.groups(rows,'函数绘图')];
}
