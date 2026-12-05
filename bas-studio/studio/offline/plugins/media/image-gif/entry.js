async function decode(file,process){
  const data=await file.arrayBuffer(),sig=new Uint8Array(data,0,Math.min(12,data.byteLength));
  const m=String.fromCharCode(...sig),gif=/^GIF8[79]a/.test(m);
  const still=m.startsWith('\u0089PNG\r\n\x1a\n')||sig[0]===255&&sig[1]===216&&sig[2]===255||m.startsWith('RIFF')&&m.slice(8)==='WEBP';
  if(!gif&&!still)throw Error('请选择 PNG、JPEG、WebP 或 GIF 本地图片');
  if(!gif){const frame=await createImageBitmap(file);try{return [{sample:process(frame),ms:0}];}finally{frame.close();}}
  if(typeof ImageDecoder!=='function')throw Error('当前浏览器缺少 GIF 解码能力');
  const decoder=new ImageDecoder({data,type:'image/gif'}),frames=[];
  try{await decoder.tracks.ready;const n=decoder.tracks.selectedTrack?.frameCount;if(!n||n>120)throw Error('GIF 须有 1–120 帧');
    for(let i=0;i<n;i++){const {image}=await decoder.decode({frameIndex:i});try{frames.push({sample:process(image),ms:Math.max(20,Math.round((image.duration||100000)/1000))});}finally{image.close();}}
  }finally{decoder.close();}return frames;
}
function pixels(img,p,w,h,parent,life){
  const result=[],width=p.width/w,half=p.mode==='blocks',lines=half?h*2:h;
  for(let y=0;y<lines;y++){
    let run;
    for(let x=0;x<=w;x++){
      const i=(y*w+x)*4,rgb=x<w?[img[i],img[i+1],img[i+2]]:[0,0,0],a=x<w?img[i+3]/255:0;
      const color='#'+rgb.map(c=>Math.min(255,Math.round(c/34)*34).toString(16).padStart(2,'0')).join('');
      const glyph=half?(y%2?'▄':'▀'):p.mode==='halftone'?'　░▒▓█'[Math.round((rgb[0]*.299+rgb[1]*.587+rgb[2]*.114)*4/255)]:'█';
      if(run&&(a<.09||color!==run.col)){
        result.push({glyph:run.text,x:(parent?0:p.x)-p.width/2+(run.x+run.text.length/2)*width,y:(parent?0:p.y)+(y-(lines-1)/2)*width*16/9/(half?2:1),size:width,col:run.col,alpha:run.alpha,life,...(parent?{parent:'p1'}:{})});run=null;
      }
      if(a>=.09){if(!run)run={x,text:'',col:color,alpha:a};run.text+=glyph;}
    }
  }
  return result;
}
async function generate({params:p,files}){
  const w=Math.round(p.columns),h=Math.round(p.rows),height=p.mode==='blocks'?2*h:h,canvas=new OffscreenCanvas(w,height),ctx=canvas.getContext('2d',{willReadFrequently:true});
  if(p.cropX+p.cropW>100||p.cropY+p.cropH>100)throw Error('裁剪区域超出图片');
  const frames=await decode(files.image,img=>{
    ctx.clearRect(0,0,w,height);
    const iw=img.displayWidth||img.width,ih=img.displayHeight||img.height;
    if(!iw||!ih||iw*ih>40000000)throw Error('图片尺寸无效或过大');
    let x=iw*p.cropX/100,y=ih*p.cropY/100,sw=iw*p.cropW/100,sh=ih*p.cropH/100;const ar=sw/sh,tar=w/height;
    if(p.fit==='cover'){
      if(ar>tar){const z=sh*tar;x+=(sw-z)/2;sw=z;}else{const z=sw/tar;y+=(sh-z)/2;sh=z;}
      ctx.drawImage(img,x,y,sw,sh,0,0,w,height);
    }else{
      const s=Math.min(w/sw,height/sh),dw=sw*s,dh=sh*s;
      ctx.drawImage(img,x,y,sw,sh,(w-dw)/2,(height-dh)/2,dw,dh);
    }
    const out=ctx.getImageData(0,0,w,height).data;if(!p.sharpen)return out;
    const src=new Uint8ClampedArray(out);
    for(let y=1;y<height-1;y++)for(let x=1;x<w-1;x++){const i=(y*w+x)*4;for(let k=0;k<3;k++)out[i+k]=1.55*src[i+k]-.1375*(src[i+k-4]+src[i+k+4]+src[i+k-w*4]+src[i+k+w*4]);}return out;
  });
  const out=[],end=Fx.ms(p.duration),motion=p.dx!==0||p.dy!==0;
  let at=0,i=0,totalObjects=0;
  while(at<end){
    const frame=frames[i%frames.length],span=frames.length===1?end:Math.min(end-at,frame.ms),rows=pixels(frame.sample,p,w,h,motion,span/1000);
    if(rows.length){
      if((totalObjects+=rows.length)>7500||i>400)throw Error('图片/GIF 对象过多，请降低网格或缩短时长');
      if(motion){
        const t=at/end,t2=(at+span)/end;
        const parent={name:'p1',glyph:'　',x:p.x+p.dx*t,y:p.y+p.dy*t,anchorX:0,anchorY:0,size:.1,width:100,height:100,dx:p.dx*(t2-t),dy:p.dy*(t2-t),life:span/1000};
        out.push(Fx.unit([parent,...rows],`图像第 ${i+1} 帧与移动父对象`,at));
      }else out.push(...Fx.groups(rows,`图像第 ${i+1} 帧`,at));
    }
    at+=span;i++;
  }
  if(!out.length)throw Error('素材裁剪后没有可见内容');return out;
}
