globalThis.StudioZip = (() => {
  'use strict';
  const MAX=32*1024*1024, LIMIT=2100;
  const enc=new TextEncoder(), dec=new TextDecoder('utf-8',{fatal:true,ignoreBOM:true});
  const table=Uint32Array.from({length:256},(_,i)=>{for(let n=0;n<8;n++) i=(i>>>1)^((i&1)?0xedb88320:0);return i;});
  const crc32=data=>{let c=0xffffffff;for(const b of data)c=(c>>>8)^table[(c^b)&255];return (c^0xffffffff)>>>0;};
  const str=bytes=>dec.decode(bytes);
  const binary=s=>typeof s==='string'?enc.encode(s):s instanceof Uint8Array?s:new Uint8Array(s);
  async function sha(data){
    if(!globalThis.crypto?.subtle)throw Error('此浏览器未提供本地 SHA-256，请使用当前版本的 Edge 或 Chrome 双击打开');
    return [...new Uint8Array(await crypto.subtle.digest('SHA-256',binary(data)))].map(n=>n.toString(16).padStart(2,'0')).join('');
  }
  const validPath=p=>p.length<350&&!p.startsWith('/')&&p.split('/').every(k=>k&&k!=='.'&&k!=='..'&&!/[<>:"\\|?*\x00-\x1f\u007f]/.test(k)&&!/[. ]$/.test(k)&&!/^(?:con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])(?:\.|$)/i.test(k));
  function write(files){
    const items=[],names=new Set();let offset=0,central=0;
    for(const [path,body] of files){
      const key=path.normalize('NFC').toLowerCase();if(!validPath(path)||names.has(key))throw Error('ZIP 路径不安全或重复：'+path);names.add(key);
      const name=enc.encode(path),data=binary(body);items.push({name,data,offset,crc:crc32(data)});offset+=30+name.length+data.length;central+=46+name.length;
      if(items.length>LIMIT||offset+central+22>MAX)throw Error('ZIP 超出离线容量限制');
    }
    const out=new Uint8Array(offset+central+22),d=new DataView(out.buffer);
    const w=(at,n)=>d.setUint16(at,n,true),l=(at,n)=>d.setUint32(at,n,true);
    let c=offset;
    for(const f of items){
      const a=f.offset,n=f.name.length,z=f.data.length;
      l(a,0x04034b50);w(a+4,20);w(a+6,0x800);w(a+12,33);l(a+14,f.crc);l(a+18,z);l(a+22,z);w(a+26,n);out.set(f.name,a+30);out.set(f.data,a+30+n);
      l(c,0x02014b50);w(c+4,20);w(c+6,20);w(c+8,0x800);w(c+14,33);l(c+16,f.crc);l(c+20,z);l(c+24,z);w(c+28,n);l(c+42,a);out.set(f.name,c+46);c+=46+n;
    }
    l(c,0x06054b50);w(c+8,items.length);w(c+10,items.length);l(c+12,central);l(c+16,offset);
    return out;
  }
  async function inflate(raw,size){
    if(typeof DecompressionStream!=='function')throw Error('浏览器不支持 ZIP 解压');
    const reader=new Blob([raw]).stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader(),out=new Uint8Array(size);let p=0;
    try{while(true){const {done,value}=await reader.read();if(done)break;if(p+value.length>size)throw Error('ZIP 解压大小超限');out.set(value,p);p+=value.length;}}
    finally{await reader.cancel().catch(()=>{});}
    if(p!==size)throw Error('ZIP 解压尺寸错误');return out;
  }
  async function read(input,{maxBytes=MAX,maxFiles=LIMIT}={}){
    const a=binary(input);if(a.length>maxBytes||a.length<22)throw Error('ZIP 大小无效');
    const d=new DataView(a.buffer,a.byteOffset,a.length),w=i=>d.getUint16(i,true),l=i=>d.getUint32(i,true);
    let e=-1;for(let p=a.length-22;p>=Math.max(0,a.length-65557);p--){if(l(p)===0x06054b50&&p+22+w(p+20)===a.length){e=p;break;}}
    if(e<0||w(e+4)||w(e+6)||w(e+8)!==w(e+10))throw Error('ZIP 目录缺失或损坏');
    const count=w(e+10),start=l(e+16);let pos=start,total=0;
    if(!count||count>maxFiles||start+l(e+12)!==e)throw Error('ZIP 目录尺寸无效');
    const files=new Map(),names=new Set(),ranges=[];
    for(let i=0;i<count;i++){
      if(pos+46>e||l(pos)!==0x02014b50)throw Error('ZIP 目录记录无效');
      const flags=w(pos+8),method=w(pos+10),crc=l(pos+16),cl=l(pos+20),ul=l(pos+24),nl=w(pos+28),extra=w(pos+30),comment=w(pos+32),external=l(pos+38),off=l(pos+42);
      if(flags&~0x806||![0,8].includes(method)||w(pos+34)||(external>>>16&0xf000)===0xa000||pos+46+nl+extra+comment>e||off+30>start||l(off)!==0x04034b50)throw Error('ZIP 包含不支持或损坏的条目');
      const name=str(a.subarray(pos+46,pos+46+nl)),key=name.normalize('NFC').toLowerCase();
      const p=off+30+w(off+26)+w(off+28);
      if(!validPath(name)||names.has(key)||p+cl>start||p<off||flags!==w(off+6)||method!==w(off+8)||l(off+14)!==crc||l(off+18)!==cl||l(off+22)!==ul||str(a.subarray(off+30,off+30+w(off+26)))!==name)throw Error('ZIP 路径或文件头无效：'+name);
      if((total+=ul)>maxBytes)throw Error('ZIP 解压后超限');
      const raw=a.subarray(p,p+cl),data=method===0?raw:await inflate(raw,ul);
      if(data.length!==ul||crc32(data)!==crc)throw Error('ZIP CRC 不匹配：'+name);
      ranges.push([off,p+cl]);names.add(key);files.set(name,data);pos+=46+nl+extra+comment;
    }
    ranges.sort((a,b)=>a[0]-b[0]);
    if(pos!==e||ranges[0][0]!==0||ranges.at(-1)[1]!==start||ranges.some(([off],i)=>i&&off!==ranges[i-1][1]))throw Error('ZIP 有重叠条目或未登记数据');
    return files;
  }
  return Object.freeze({MAX,read,write,sha,str,binary,validPath});
})();
