function simulated(line){
  const [,name,arg='']=line.trim().match(/^(\S+)(?:\s+(.*))?$/)||[];
  switch(name){
    case 'echo':return [arg];
    case 'uname':return ['BAS Studio 1.0 (simulated)'];
    case 'ls':return ['README.txt  artwork  subtitles'];
    case 'neofetch':return ['bas@studio','OS: BAS Studio','Shell: simulated tty','Display: 1920x1080'];
    case 'cowsay':return ['< '+(arg||'Hello!')+' >','  ^__^','  (oo)'];
    default:return [name?name+': command not found':''];
  }
}
function generate({params:p,seed}){
  const commands=p.transcript.trim().split(/\r?\n/).filter(l=>l.trim()).map(l=>{
    const m=l.trim().match(/^(?:\$\s*|tty>\s*)(.+)$/i);if(!m)throw Error('终端每行需以 $ 或 tty> 开头');
    return [{content:l.trim(),typed:true},...simulated(m[1]).filter(Boolean).map(content=>({content}))];
  }).flat();
  if(!commands.length||commands.length>10||commands.some(r=>[...r.content].length>55))throw Error('终端输出限 10 行、每行 55 字');
  const rand=Fx.rng(seed),rows=[];let t=.05;
  for(const [i,r] of commands.entries()){
    const wait=t,steps=[];let initial=r.content;
    if(r.typed){const chars=[...r.content];initial=chars.shift();let current=initial,rel=0;for(const c of chars){current+=c;rel+=p.speed*(.8+.4*rand());steps.push([rel,{content:current}]);}t+=rel+.18;}
    else t+=.21;
    rows.push({glyph:initial,x:p.x-27,y:p.y+i*3.4,size:1.65,anchorX:0,col:p.color,wait,steps,fontFamily:'monospace'});
  }
  const end=t+p.hold;if(end>13)throw Error('终端超出 13 秒，请缩短文字或加快打字');
  const backdrop=Array.from({length:rows.length+2},(_,i)=>({glyph:'█'.repeat(38),x:p.x-29,y:p.y-3.4+i*3.4,size:2.6,anchorX:0,col:'#152221',life:end,fontFamily:'monospace'}));
  return [Fx.unit([...backdrop,...rows.map(r=>({...r,life:end-r.wait}))],'终端画布与打字')];
}
