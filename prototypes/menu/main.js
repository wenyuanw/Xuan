'use strict';
// Isolated menu study. Never opens or writes a user file.
(() => {
  const $ = (q, el=document) => el.querySelector(q);
  const all = (q, el=document) => [...el.querySelectorAll(q)];
  const ui = Object.fromEntries(all('[id]').map(node=>[node.id,node]));
  // Keep the filmstrip and large photos cheap to redraw in the one-file export.
  const localURLs=new Map();
  function file(path){
    const data=window.XUAN_FILES?.[path];
    if(!data)return path;
    if(!localURLs.has(path)){
      const [prefix,encoded]=data.split(',');
      const bytes=Uint8Array.from(atob(encoded),ch=>ch.charCodeAt(0));
      const type=prefix.slice(5,prefix.indexOf(';'));
      localURLs.set(path,URL.createObjectURL(new Blob([bytes],{type})));
    }
    return localURLs.get(path);
  }
  const mod = (v, n) => (v+n)%n;
  const clamp = (v,min,max) => Math.min(max, Math.max(min, v));
  const pad = n => String(n).padStart(2,'0');
  const system = matchMedia('(prefers-color-scheme: dark)');
  const glyph = {
    moon:'M20.7 14.4a9 9 0 0 1-11-11.1A9 9 0 1 0 20.7 14.4Z',
    imageFull:'M2.5 8V3.5H7m10 0h4.5V8m0 8v4.5H17m-10 0H2.5V16M5.5 16l4.3-5.1 2.9 3.3 2.6-2.9 3.2 4.7ZM16.8 8a1 1 0 1 1-2 0 1 1 0 1 1 2 0',
    flag:'M5 21V4q4-3 8-.7t7 .3v10q-3 2-7-.3t-8 .7',
    settings:'M10 2h4l.7 2.7 1.8.9 2.6-.9 2.1 3.6-2.1 1.9v3.6l2.1 1.9-2.1 3.6-2.6-.9-1.8.9L14 22h-4l-.7-2.7-1.8-.9-2.6.9-2.1-3.6 2.1-1.9v-3.6L2.8 8.3l2.1-3.6 2.6.9 1.8-.9ZM15.4 12a3.4 3.4 0 1 1-6.8 0 3.4 3.4 0 1 1 6.8 0',
    export:'M4 13v6q0 1 1 1h14q1 0 1-1v-6M12 15V3m-5 5 5-5 5 5',
    organize:'M3 8h18v12H3ZM2 4h20v4H2ZM9 12h6',
    spark:'M10 4c.9 5.6 2.4 7.1 8 8-5.6 1-7.1 2.5-8 8-1-5.5-2.5-7-8-8 5.5-.9 7-2.4 8-8Zm9-2v6m-3-3h6m-3 12v4m-2-2h4',
    sliders:'M3 7h3m5 0h10M3 17h10m5 0h3M11 7a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Zm7 10a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Z',
    storage:'M3 14 5 5h14l2 9v5a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1ZM3 14h18M6 17h.1m3 0h.1',
    up:'m6 15 6-6 6 6',
    sort:'M5.5 4v16m-3-3 3 3 3-3M11 5h10M11 11h7M11 17h4',
    lightning:'m14 2-10 12h7l-1 8 10-12h-7z',
    copy:'M9 9h12v12H9zM5 15H3V3h12v2',
    sync:'M4 8a8.5 8.5 0 0 1 14-2l2.5 2.5M21 4v5h-5M20 16a8.5 8.5 0 0 1-14 2l-2.5-2.5M3 20v-5h5',
    unmarked:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z',
    album:'M3 8h18v12H3zM5 5h14M7 2h10M3 17l5-4 5 4 3-2 5 4',
    preview:'m12 3 10 5-10 5L2 8Zm-10 9 10 5 10-5M2 16l10 5 10-5',
    grid2:'M3 3h18v18H3zM3 12h18M12 3v18',
    fit:'M3 8V4h4m10 0h4v4M3 16v4h4m10 0h4v-4M8 8h8v8H8z'
  };
  function icon(name, size=17, solid=false){
    if(!name) return '';
    if(name==='tone')return `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" stroke="currentColor" stroke-width="1.7" fill="none"/><path d="M12 3a9 9 0 0 0 0 18Z" fill="currentColor"/></svg>`;
    if(!glyph[name]) return window.xIcon(name,size,solid);
    return `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" fill="${solid?'currentColor':'none'}"><path d="${glyph[name]}"/></svg>`;
  }
  const picture=n=>file(`photos/${pad(n)}.webp`);
  const small=n=>file(`photos/${pad(n)}-sm.webp`);
  const sourceFolders=['全部文件夹','多洛米蒂','大西洋岸'];
  const stats=['全部','保留','待删','未标记'];
  const flags=['photo','flag','cross','unmarked'];
  const orders=['文件名','拍摄时间','修改时间','文件大小','星级','文件夹'];
  const tones=['light','dark','system'];
  const appearance=['浅色','深色','跟随系统'];
  const themeIcons=['sun','moon','tone'];
  const poses=['view','compare','grid'];
  const topics={
    appearance:['外观','右上角的主题按钮','只保留浅色、深色、跟随系统'],
    storage:['缓存','设置 · 存储','查看占用、切换缓存或清理'],
    filters:['筛选','左上角的筛选','标记、最低星级、排序和拍摄参数'],
    focus:['全屏','缩放旁的全屏看图','只展示照片，按 Esc 退出'],
    pace:['连翻','右下角的速度按钮','暂停和调速放在一起'],
    photo:['照片操作','文件名旁的操作按钮','只处理当前照片或网格所选'],
    cleanup:['清理待删','整理 · 清理待删','核对范围后再移入回收站']
  };
  const sample=window.XUAN_SAMPLES.map(([alt,author,slug,w,h],i)=>{
    const id=i+1;
    return {id,alt,author,slug,w,h,folder:id<=24?1:2,name:'DSC0'+(8420+id),
      raw:27.9+(id*13%81)/10,jpg:5.2+(id*17%50)/10,original:[16,26,29,32].includes(id)?2:[12,20,31].includes(id)?1:3,
      iso:[100,200,100,320,400,100][i%6],shutter:[250,125,500,320,250,640][i%6],
      angle:[24,35,50,70][i%4],aperture:['5.6','8','4','8'][i%4],
      time:Math.floor(i/4)*10+[1,3,2,4][i%4],modified:i*13%37,
      lens:['FE 24–70 mm','FE 70–200 mm'][i%4===3?1:0],camera:id<=24?'Sony α6700':'Sony α7 IV'};
  });
  const choices = {
    camera:['相机','camera'],lens:['镜头','lens'],angle:['焦距','angle'],aperture:['光圈','aperture'],
    shutter:['快门','shutter'],iso:['ISO','iso'],date:['拍摄日期','date'],format:['格式','format']
  };
  const freshFilters=()=>({status:0,min:0,params:{},result:''});
  function initial(){
    return {version:'new',mode:'view',tone:'dark',folder:0,folderIds:[1,2],id:8,pin:7,anchor:8,chosen:new Set(),
      rating:sample.map(p=>({1:5,2:4,4:3,7:4,8:5,11:3,15:2,22:4,25:3,28:5,30:4,32:3}[p.id]||0)),
      marks:sample.map(p=>[1,7,12,17,20,25,30,35].includes(p.id)?1:[5,14,28].includes(p.id)?2:0),
      formats:sample.map(p=>p.original),filter:freshFilters(),order:0,reverse:false,
      strip:true,info:false,advance:false,cache:true,mb:186,pace:6,play:false,focus:false,linked:true,
      detail:'auto',tile:212,lab:true,analyzed:false,eyes:true,sidecars:{},zoom:1,leftZoom:1,x:0,y:0,lx:0,ly:0};
  }
  let s=initial(),stack=[],pending=null,draft=null,view=[],pop=null,scene='',drag=null;
  let frame=0,nextAt=0,feedbackTimer,tipTimer,hovered,backwards=false;
  const isNew=()=>s.version==='new';
  const img=id=>sample[id-1];
  const mark=id=>s.marks[id-1];
  const stars=id=>s.rating[id-1];
  const files=id=>s.formats[id-1]||0;
  const eligible=()=>sample.filter(p=>files(p.id)&&s.folderIds.includes(p.folder)&&(!s.folder||s.folder===p.folder)).map(p=>p.id);
  const displaysJpg=id=>files(id)===2||(s.detail==='jpg'&&files(id)===3);
  const fileName=id=>img(id).name+(displaysJpg(id)?'.JPG':'.ARW');
  const formats=['','RAW','JPG','RAW + JPG'];
  const size=(id,bits=3)=>((files(id)&bits&1)?img(id).raw:0)+((files(id)&bits&2)?img(id).jpg:0);
  const prop=(id,key)=>key==='format'?formats[files(id)]:key==='date'?`2026.10.${pad(6+Math.floor((id-1)/12))}`:String(img(id)[key]);
  const formatProp=(key,v)=>({angle:`${v} mm`,aperture:`ƒ/${v}`,shutter:`1/${v} s`}[key]||v);
  const analyzeSets={连拍组:[7,8,9,10],相似照片:[2,3,4,5,17,18,29,30,31,32],组内推荐:[3,8,17,30],疑似模糊:[5,28],暗部偏多:[15,16,33,35],高光偏多:[4,20,24],相同预览:[],疑似闭眼:[]};
  const testStatus=(id,k)=>!k||(k===3?!mark(id)&&!stars(id):mark(id)===k);
  const included=(id,f)=>testStatus(id,f.status)&&stars(id)>=f.min&&(!f.result||analyzeSets[f.result]?.includes(id))&&Object.entries(f.params).every(([k,v])=>prop(id,k)===v);
  const filterCount=()=>Number(!!s.filter.status)+Number(!!s.filter.min)+Object.keys(s.filter.params).length+Number(!!s.filter.result);
  const contextIds=()=>s.mode==='grid'?[...s.chosen]:view.includes(s.id)?[s.id]:[];
  const retained=()=>view.filter(id=>mark(id)===1);
  const rejected=()=>view.filter(id=>mark(id)===2);
  function refreshList(){
    const orderKey=id=>[id,img(id).time,img(id).modified,size(id),stars(id),img(id).folder][s.order];
    view=eligible().filter(id=>included(id,s.filter)).sort((a,b)=>(orderKey(a)-orderKey(b))*(s.reverse?-1:1)||a-b);
    s.chosen=new Set([...s.chosen].filter(id=>view.includes(id)));
    if(!view.includes(s.id)&&view.length){s.id=view[0];resetZoom()}
    if(!view.includes(s.pin)||s.pin===s.id) s.pin=view.find(id=>id!==s.id&&id===s.id-1)||view.find(id=>id!==s.id)||0;
    if(s.mode==='compare'&&view.length<2)s.mode='view';
    if(!view.length){s.info=false;s.focus=false}
  }

  const key=k=>`<kbd>${k}</kbd>`;
  const line='<div class="divider"></div>',rule='<i class="rule"></i>';
  const button=(act,html,cls='',label='',disabled=false,extra='')=>
    `<button type="button" data-do="${act}" class="${cls}" ${label?`aria-label="${label}" data-tip="${label}"`:''} ${disabled?'disabled':''} ${extra}>${html}</button>`;
  const tool=(act,glyph,label,active=false,css='',disabled=false)=>button(act,icon(glyph,18),'icon '+(active?'active ':'')+css,label,disabled);
  const caption=(glyph,txt,sz=16)=>icon(glyph,sz)+`<span>${txt}</span>`;
  const item=(act,glyph,txt,after='',cls='',off=false)=>button(act,icon(glyph)+`<span>${txt}</span>`+(after!==''?`<span class="end">${after}</span>`:''),'item '+cls,'',off);
  const section=t=>`<div class="section-label">${t}</div>`;
  const title=(txt,after='')=>`<div class="popup-title"><span>${txt}</span>${after}</div>`;
  const note=t=>`<p class="note">${t}</p>`;
  const toggle=(act,glyph,txt,on)=>button(act,icon(glyph)+`<span>${txt}</span><span class="end"><i class="switch ${on?'on':''}"></i></span>`,'item','',false,`role="switch" aria-checked="${on}"`);
  const markIcon=id=>!mark(id)?'':`<span class="flag ${mark(id)===2?'no':''}">${icon(mark(id)===1?'flag':'cross',13,mark(id)===1)}</span>`;
  const dirs=()=>s.folder?sourceFolders[s.folder]:s.folderIds.length===1?sourceFolders[s.folderIds[0]]:`${s.folderIds.length} 个文件夹`;
  function starsBar(n,action='rate',off=false){
    return '<div class="rating">'+[1,2,3,4,5].map(i=>button(`${action}:${i}`,icon('star',action==='rate'?16:18,i<=n),i<=n?'lit':'',
      action==='rate'?(i===n?'清除评分':`评为 ${i} 星`):`至少 ${i} 星`,off,`aria-pressed="${i<=n}"`)).join('')+'</div>';
  }
  function decisions(ids){
    const common=num=>ids.length&&ids.every(id=>mark(id)===num);
    const rated=ids.length&&ids.every(id=>stars(id)===stars(ids[0]))?stars(ids[0]):0;
    return starsBar(rated,'rate',!ids.length)+rule+
      button('mark:1',icon('flag',16,!!common(1))+'<span>保留</span><kbd class="hot">P</kbd>','pick '+(common(1)?'on':''),'标记或取消保留 · P',!ids.length)+
      button('mark:2',caption('cross','待删')+'<kbd class="hot">X</kbd>','reject '+(common(2)?'on':''),'标记待删，不移动文件 · X',!ids.length);
  }
  function header(){
    const count=filterCount();
    const folder=button('menu:folders',caption('folder',dirs(),17)+icon('down',13),'album','管理文件夹');
    const modes=poses.map((m,i)=>button('mode:'+m,caption(['photo','compare','grid'][i],['单张','对照','网格'][i]),
      s.mode===m?'selected':'',['单张 · Enter','双图对照 · C','网格 · G'][i],m==='compare'&&view.length<2,`aria-pressed="${s.mode===m}" data-val="${m}"`)).join('');
    const filters=button('menu:filters',caption('sliders','筛选',16)+(count?`<b>${count}</b>`:''),'filter-tog '+(count?'active':''),'筛选与排序 · O');
    const info=tool('info','info','照片信息 · I',s.info,'',!view.length);
    const assist=button('menu:assist',isNew()?caption('spark','辅助选片',18):icon('spark',18),isNew()?'assist':'icon','辅助选片 · B',!eligible().length);
    const organize=button('menu:organize',caption('organize','整理',17)+`<i class="opt">${icon('down',12)}</i>`,'organize','整理当前列表',!view.length);
    const theme=tool('menu:theme',isNew()?'tone':document.body.dataset.tone==='light'?'sun':'moon','外观 · L',false,'theme-btn');
    const full=tool('focus','full','全屏 · F',false,'mobile-hide',!view.length||s.mode==='grid');
    const play=button('play',caption(s.play?'pause':'fast',s.play?'暂停':'连翻'),s.play?'oldPlay active':'oldPlay','自动连翻 · S',!view.length);
    const oldLeft=s.mode!=='grid'?play+tool('zoom','zoom','缩放 · Z',s.zoom!==1,'oldExtra')+`<span class="oldExtra">${info}</span>`:'';
    const newRight=assist+organize+rule+theme+tool('menu:preferences','settings','设置 · 选片与存储');
    const oldRight=oldLeft+assist+theme+tool('menu:oldMore','dots','更多',!!count)+full;
    ui.top.innerHTML=`<div class="group"><img class="brand" alt="Xuan" src="${file('ui/a5.png')}">${rule}${folder}${isNew()?filters:tool('add','plus','添加文件夹 · Ctrl + Shift + O',false,'mobile-hide')}</div>
      <div class="segments modes" aria-label="切换视图">${modes}</div><div class="group">${isNew()?newRight:oldRight}</div>`;
  }
  function controls(){
    const grid=s.mode==='grid', id=s.id;
    ui.tools.hidden=grid||!view.length;
    if(ui.tools.hidden){ui.tools.innerHTML='';return}
    const filename=button(isNew()?'menu:formats':'reveal',`<span>${fileName(id)}</span>`+(isNew()?icon('down',12):''),'filename',isNew()?'图像来源 · J / R':'定位到文件 · Ctrl + R');
    const more=button('menu:photo',caption('dots','操作',19),'more','照片操作');
    const playback=`<div class="play-pair ${s.play?'is-running':''}">${button('play',icon(s.play?'pause':'play',14,s.play)+`<span class="caption">${s.play?'暂停':'连翻'}</span>`,'','自动连翻 · S',view.length<2)}
      ${button('menu:pace',s.pace+' 张/秒'+icon('up',12),'','连翻速度 · Shift + S')}</div>`;
    const zoom=tool('zoom',s.zoom===1?'zoom':'fit',s.zoom===1?'放大 · Z':'适应窗口 · 0',s.zoom!==1,'small-hide');
    const info=tool('info','info','照片信息 · I',s.info,'info-btn');
    const chromeStrip=tool('strip','strip','胶片条 · T',false,'strip-tog');
    const fullscreen=s.mode==='compare'?'全屏对照':'全屏看图';
    const imageFocus=button('focus',caption('imageFull',fullscreen,18),'image-full',fullscreen+' · F');
    const bottomTools=isNew()?playback+rule+info+chromeStrip+zoom+imageFocus:
      `<small class="muted">${size(id).toFixed(1)} MB</small>`+chromeStrip;
    ui.tools.innerHTML=`<div>${filename}${isNew()?more:''}<span class="pos">${view.indexOf(id)+1} / ${view.length}</span></div>
      <div class="group">${decisions([id])}${isNew()?'':rule+tool('delete','trash','移入回收站 · Delete')}</div>
      <div class="gear">${bottomTools}</div>`;
  }
  const lens=(id,n='main')=>`<div class="frame ${n==='ref'?'ref':''}" data-frame="${n}"><div class="mat"><img class="full-image" alt="${img(id).alt}" src="${picture(id)}"></div></div>`;
  function compareCaption(left){
    const id=left?s.pin:s.id;
    let content=left?`<span class="compcap">${icon('pin',14)}参照</span>`:`<span>${icon('compare',15)}当前</span>`;
    return `<div class="compare-top growrow"><div class="group">${content}<span class="ellipsis small-hide">${fileName(id)}</span></div><div class="group">${left?
      tool('swap','swap','交换左右 · W')+tool('link',s.linked?'link':'unlink',s.linked?'同步缩放 · Y':'独立缩放 · Y',s.linked):
      button('pin',caption('pin','设为参照',14),'','设为左侧参照 · V')}</div></div>`;
  }
  function drawFrame(){
    const w=ui.workspace;
    w.className=s.mode==='compare'?'split':s.mode==='grid'?'grid':'single';
    if(s.mode==='grid'){drawGrid();return}
    if(!view.length){w.innerHTML=noPhotos();return}
    w.innerHTML=(s.mode==='compare'?lens(s.pin,'ref'):'')+lens(s.id)+
      button('step:-1',icon('left',20),'arrow prev','上一张 · ←',view.length<2)+
      button('step:1',icon('right',20),'arrow next','下一张 · →',view.length<2)+
      (s.focus?button('focus',caption('exit','退出全屏',16)+key('Esc'),'exit-focus','退出全屏 · Esc'):'');
    if(s.mode==='compare')all('.frame',w).forEach((el,i)=>el.insertAdjacentHTML('beforeend',compareCaption(!i)));
    transform();
    drawPlay();
  }
  function noPhotos(){
    return `<div class="empty">${icon('photo',34)}<strong>${eligible().length?'没有符合条件的照片':'这里暂时没有照片'}</strong>`+
      (eligible().length?button('resetFilter','清除筛选'):button('album:0','查看全部文件夹')+button('reset','恢复演示样片'))+'</div>';
  }
  function drawPlay(){
    const w=ui.workspace;
    $('.floating',w)?.remove();
    w.classList.toggle('playing',s.play);
    if(s.play) w.insertAdjacentHTML('beforeend',`<div class="floating"><strong>${backwards?'回看 · 4':s.pace} 张/秒</strong>${rule}<span class="progress-pos">${view.indexOf(s.id)+1} / ${view.length}</span>${rule}${button('play',caption('pause','暂停',13))}</div>`);
  }
  function drawStrip(){
    const holder=ui.strip;
    holder.hidden=!s.strip||s.mode==='grid'||!view.length;
    if(holder.hidden){holder.innerHTML='';return}
    holder.innerHTML=view.map(id=>button(`show:${id}`,`<img src="${small(id)}" alt="${img(id).alt}">${markIcon(id)}`,'thumb '+(id===s.id?'live':''),fileName(id))).join('');
    alignStrip();
  }
  function alignStrip(){
    const btn=$('.thumb.live'),el=ui.strip;
    if(!btn||el.hidden)return;
    const a=btn.getBoundingClientRect();
    if(a.width)el.scrollLeft+=a.left+(a.width-el.clientWidth)/2;
  }

  function drawGrid(){
    const w=ui.workspace, top=$('.sheet-body',w)?.scrollTop||0, ids=eligible();
    const counts=stats.map((_,k)=>ids.filter(id=>testStatus(id,k)).length);
    const folderButtons=[0,...s.folderIds].map(i=>item(`album:${i}`,'folder',sourceFolders[i],sample.filter(p=>files(p.id)&&s.folderIds.includes(p.folder)&&(!i||p.folder===i)).length,i===s.folder?'selected':'')).join('');
    const byFlag=stats.map((t,k)=>item('status:'+k,flags[k],k===3&&isNew()?'未处理':t,counts[k],s.filter.status===k?'selected':'')).join('');
    const pct=ids.length?100*(ids.length-counts[3])/ids.length:0;
    const result=s.filter.result;
    const oldExit=item('export','export','导出保留',retained().length,'',!retained().length)+item('cleanup','trash','清理待删',rejected().length,'danger',!rejected().length);
    const side=`<div class="folders">${section('文件夹')}${folderButtons}${line}<div class="section-label growrow">选片进度<span>${ids.length-counts[3]} / ${ids.length}</span></div>
      <div class="meter"><i style="width:${pct}%"></i></div>${byFlag}<div class="grow"></div>${isNew()?'':oldExit}</div>`;
    const clear=filterCount()?button('resetFilter',(result||'清除筛选')+icon('x',13),'active'):'';
    const head=`<div class="sheet-head"><div class="group"><b>${view.length} 张照片</b>${clear}</div><div class="group">
      ${button('all',s.chosen.size===view.length&&view.length?'取消全选':'全选','','全选 · Ctrl + A',!view.length)}
      ${button('menu:sorting',caption('sort',orders[s.order],15),'','排序 · O')}
      ${icon('grid',14)}<input type="range" min="143" max="340" step="1" aria-label="缩略图大小" value="${s.tile}">${icon('grid',19)}
    </div></div>`;
    const tiles=view.map(id=>button(`tile:${id}`,`<img alt="${img(id).alt}" src="${small(id)}"><i class="tick">${icon('check',13)}</i>${markIcon(id)}<span class="caption"><span class="ellipsis">${img(id).name}</span>
      ${stars(id)?`<em>${icon('star',11,true)} ${stars(id)}</em>`:''}<b>${formats[files(id)]}</b></span>`,
      'tile'+(s.chosen.has(id)?' chosen':'')+(s.id===id?' focus':''),'',false,`aria-pressed="${s.chosen.has(id)}" aria-label="${fileName(id)}"`)).join('');
    const selected=s.chosen.size?`<div class="selected-tools"><b>已选 ${s.chosen.size} 张</b>${rule}${decisions(contextIds())}${rule}
      ${s.chosen.size===2?tool('mode:compare','compare','对照所选 · C'):''}
      ${button('copy',caption('copy','复制'),'','复制所选 · Ctrl + E')}
      ${button('delete',caption('trash','删除'),'danger','移入回收站 · Delete')}
      ${isNew()?tool('menu:photo','dots','所选照片操作'):''}${tool('none','x','取消选择 · Esc')}</div>`:'';
    w.innerHTML=side+`<div class="sheet">${head}${!view.length?noPhotos():`<div class="sheet-body"><div class="grid-list" style="--tileSize:${s.tile}px">${tiles}</div></div>`}${selected}</div>`;
    const sheet=$('.sheet-body',w);
    if(sheet)sheet.scrollTop=top;
  }
  function drawInfo(){
    const el=ui.inspector,id=s.id,p=img(id);
    el.hidden=!s.info||!view.length||s.mode==='grid';
    if(el.hidden){el.innerHTML='';return}
    const facts=[['相机',p.camera],['镜头',p.lens],['日期',prop(id,'date')],['焦距',p.angle+' mm'],['光圈','ƒ/'+p.aperture],['快门','1/'+p.shutter+' s'],['ISO',p.iso],['文件大小',size(id).toFixed(1)+' MB'],['来源',displaysJpg(id)?'JPEG':s.detail==='sensor'?'传感器 RAW':'机内预览']];
    el.innerHTML=`<div class="growrow"><b>照片信息</b>${tool('info','x','关闭照片信息')}</div>
      <img class="ins-img" alt="${p.alt}" src="${small(id)}"><p class="ins-name">${fileName(id)}</p>`+
      facts.map(([k,v])=>`<div class="fact"><span>${k}</span><span>${v}</span></div>`).join('')+line+
      item('menu:formats','camera','图像来源',icon('right',14))+item('reveal','folder','定位到文件')+line+
      `<p class="note">公开样片 · <a href="https://unsplash.com/photos/${p.slug}" target="_blank" rel="noreferrer">${p.author}</a><br>文件名及相机参数均为演示数据。</p>`;
  }
  function drawLab(){
    ui.lab.className=s.lab?'':'folded';
    if(!s.lab){ui.lab.innerHTML=button('fold',caption('up','菜单预览',12));return}
    const nav=Object.entries(topics).map(([k,[label]])=>button(`scene:${k}`,label,k===scene?'selected':'','',false,`aria-pressed="${k===scene}"`)).join('');
    ui.lab.innerHTML=`<div class="group"><span class="identity">${icon('preview',17)}菜单预览</span><div class="segments">
       ${['old','new'].map((k,i)=>button('version:'+k,i?'新版':'现版',k===s.version?'selected':'','',false,`aria-pressed="${k===s.version}"`)).join('')}</div></div>
       <div id="scenes">${nav}</div>
       <div class="group">${tool('overview','help','查看菜单调整说明')}${tool('reset','reset','重置演示',false,'reset')}${tool('fold','down','收起预览栏')}</div>`;
    const current=$('#scenes .selected');
    if(current)$('#scenes').scrollLeft+=current.getBoundingClientRect().left-$('#scenes').getBoundingClientRect().left+current.clientWidth/2-$('#scenes').clientWidth/2;
  }
  function setTone(){
    document.body.dataset.tone=s.tone==='system'?(system.matches?'dark':'light'):s.tone;
  }
  let hideChrome;
  function showChrome(){
    if(!s.focus)return;
    document.body.classList.remove('away');
    clearTimeout(hideChrome);
    hideChrome=setTimeout(()=>{if(s.focus)document.body.classList.add('away')},2400);
  }
  window.addEventListener('pointermove',showChrome);
  window.addEventListener('pointerdown',showChrome);
  function render(){
    refreshList();setTone();
    document.body.classList.toggle('focused',s.focus);
    document.body.classList.remove('away');showChrome();
    header();drawInfo();drawFrame();controls();drawStrip();drawLab();warm();
    if(pop)showPop();
  }

  const countFor=k=>eligible().filter(id=>testStatus(id,k)).length;
  const labelSort=()=>orders[s.order]+(s.reverse?' ↓':' ↑');
  const check=on=>on?icon('check',16):'';
  const active=on=>on?'selected':'';
  const paramsCount=()=>Object.keys(s.filter.params).length;
  function themePanel(){
    const mini=cl=>`<b class="mini ${cl}"><img src="${small(8)}" alt=""></b>`;
    return title('外观',key('L'))+`<div class="theme-previews">${tones.map((t,i)=>{
      const on=s.tone===t;
      const sample=i===0?mini('white'):i===1?mini(''):mini('')+mini('white half');
      return button('tone:'+t,`<i>${sample}</i><span>${on?icon('check',13):''}${appearance[i]}</span>`,'theme-card '+active(on),'',false,`aria-pressed="${on}"`);
    }).join('')}</div>`;
  }
  function settingsPanel(){
    return title('设置',tool('dismiss','x','关闭设置'))+section('选片')+
      toggle('advance','lightning','标记后自动前进',s.advance)+line+section('存储')+
      toggle('cache','grid2','缓存网格缩略图',s.cache)+
      `<div class="cache-box"><div class="growrow"><span>本机缓存</span><span class="muted">${s.mb} MB / 512 MB</span></div>
       <div class="meter"><i style="width:${s.mb*100/512}%"></i></div>
       <div class="growrow"><small class="muted">${s.cache?'再次打开网格时复用':'已暂停写入'}</small>${button('clear','清理缓存…','','',!s.mb)}</div></div>`+
      line+item('keys','keyboard','快捷键','F1');
  }
  function themeOld(){
    return title('外观','<small>L</small>')+tones.map((t,i)=>item('tone:'+t,themeIcons[i],appearance[i],check(t===s.tone),active(t===s.tone))).join('')+
      line+item('cache','grid','本机网格缓存',s.cache?'开':'关')+item('clear','reset','清理缩略图缓存','','',!s.mb);
  }
  function moreOld(){
    return ['全部照片',...stats.slice(1)].map((t,k)=>item('status:'+k,flags[k],t,countFor(k),active(k===s.filter.status))).join('')+line+
      item('menu:sorting','down','排序与星级',orders[s.order])+
      item('speed','fast','连翻速度',s.pace+' 张/秒')+item('advance','lightning','标记后前进',s.advance?'已开启':'已关闭')+
      item('info','info','照片信息','I','',!view.length)+item('sensor','camera','原生 RAW','R','',!(files(s.id)&1)||!view.length)+
      item(s.chosen.size?'copy':'export','export','导出照片','Ctrl + E','',!(s.chosen.size||retained().length))+
      item('cleanup','trash','清理待删','Ctrl + Del','danger',!rejected().length)+
      item('reveal','folder','定位到文件','Ctrl + R','',!view.length)+
      item('menu:assist','spark','辅助选片','B')+item('xmp','copy','同步 XMP','M','',!view.length)+item('keys','keyboard','快捷键','F1');
  }
  const minimum=()=>`<div class="filter-stars">最低星级<div class="group">${starsBar(s.filter.min,'min')}${button('min:0','不限','soft-button '+active(!s.filter.min))}</div></div>`;
  const previous=(label,target)=>`<div class="popup-title"><div class="group">${tool('menu:'+target,'left','返回')}${label}</div></div>`;
  function filterPanel(){
    return title('筛选与排序',button('resetFilter','重置','soft-button','',!filterCount()&&!s.order&&!s.reverse))+
      (s.filter.result?item('clearResult','spark',s.filter.result,icon('x',13),'selected'):'')+
      `<div class="split-filter">${stats.map((t,k)=>button('status:'+k,`<em>${countFor(k)}</em>${k===3?'未处理':t}`,active(s.filter.status===k))).join('')}</div>`+
      minimum()+line+
      item('menu:details','camera','拍摄参数',(paramsCount()?paramsCount()+' 项':'不限')+icon('right',14))+
      item('menu:sorting','sort','排序',labelSort()+icon('right',14))+line+
      `<div class="growrow pane-pad"><span class="muted">符合条件 ${view.length} / ${eligible().length} 张</span>${button('dismiss','完成','primary')}</div>`;
  }
  function sorting(){
    const parent=isNew()?'filters':'oldMore';
    return previous(isNew()?'排序':'排序与星级',parent)+orders.map((t,i)=>item('order:'+i,'',t,check(s.order===i),active(s.order===i))).join('')+
      line+`<div class="segments tabs">${['升序','降序'].map((v,i)=>button('direction:'+i,v,active(i===Number(s.reverse)))).join('')}</div>`+
      (isNew()?'':line+minimum()+item('menu:details','sliders','按拍摄参数筛选','D'));
  }
  function paramsPanel(){
    const fields=Object.keys(choices).map(k=>{
      const values=[...new Set(eligible().map(id=>prop(id,k)))].sort((a,b)=>a.localeCompare(b,'zh-CN',{numeric:true}));
      return `<label>${choices[k][0]}<select data-param="${k}"><option value="">不限</option>${values.map(v=>`<option value="${v}" ${v===draft[k]?'selected':''}>${formatProp(k,v)}</option>`).join('')}</select></label>`;
    }).join('');
    const n=eligible().filter(id=>included(id,{...s.filter,params:draft})).length;
    return previous('拍摄参数',isNew()?'filters':'sorting')+`<div class="params">${fields}</div>`+line+
      `<div class="growrow pane-pad">${button('resetDetails','清空参数','quiet')}${button('applyDetails',`查看 ${n} 张照片`,'primary')}</div>`;
  }
  const speedPanel=()=>title('连翻速度',key('Shift + S'))+
    [3,6,12].map(n=>item('pace:'+n,'',n+' 张/秒',check(s.pace===n),active(s.pace===n))).join('')+line+
    item('play',s.play?'pause':'play',s.play?'暂停连翻':'开始连翻','S','',view.length<2)+note('连翻时按住 Backspace 可倒放。');
  function batchPanel(){
    const picks=retained().length,rejects=rejected().length;
    return title('整理选片结果',`<small>当前列表 · ${view.length} 张</small>`)+
      item('export','export','导出保留照片…',picks+' 张','',!picks)+item('batchXmp','sync','同步 XMP…',view.length+' 张','',!view.length)+line+
      item('cleanup','trash','清理待删照片…',rejects+' 张','danger',!rejects)+
      note(s.chosen.size?'按当前列表处理。如需仅操作所选照片，请使用底部选区栏。':'仅处理当前列表，执行前可核对范围。');
  }
  function photoPanel(context){
    const targets=contextIds(),n=targets.length,grid=s.mode==='grid',bulk=grid&&n>1;
    let rows=title(grid?`已选 ${n} 张照片`:fileName(s.id),grid?'':`<small>${s.mode==='compare'?'右侧当前照片':formats[files(s.id)]}</small>`);
    if(context){
      rows+=`<div class="filter-stars">评分${starsBar(stars(s.id))}</div>`+
        item('mark:1','flag','保留','P')+item('mark:2','cross','待删','X')+item('mark:0','undo','清除标记','U')+line;
    }
    if(!bulk){
      if(grid)rows+=item('mode:view','photo','打开照片','Enter')+item('info','info','照片信息','I');
      rows+=item('reveal','folder','定位到文件','Ctrl + R');
    }
    if(!grid||context)rows+=item('copy','copy',grid?'复制所选…':'复制这张照片…',grid?'Ctrl + E':'');
    if(isNew())rows+=item('targetXmp','sync','同步 XMP…',`${n} 张`);
    if(grid&&!context){
      rows+=line+item('mark:0','undo','清除标记','U','',!targets.some(mark))+
        item('rating:0','star','清除评分','Shift + 0','',!targets.some(stars));
    }else rows+=line+item('delete','trash','移入回收站…','Delete','danger');
    return rows;
  }
  function formatsPanel(){
    const bits=files(s.id);
    return title('图像来源',key('J'))+
      item('source:auto','photo','机内预览',check(!displaysJpg(s.id)&&s.detail!=='sensor'),'',!(bits&1))+
      item('source:jpg','photo','同名 JPG',check(displaysJpg(s.id)),'',!(bits&2))+
      item('source:sensor','camera','传感器 RAW',s.detail==='sensor'?check(true):'R','',!(bits&1))+line+
      note('演示样片仅切换来源标识。');
  }
  function folderPanel(){
    const rows=s.folderIds.map(i=>`<div class="folder-row">${
      item('album:'+i,'folder',sourceFolders[i],check(s.folder===i),active(s.folder===i))}
      ${tool('remove:'+i,'x','移出 '+sourceFolders[i],false,'',s.folderIds.length===1)}</div>`).join('');
    return title('文件夹',`<small>${s.folderIds.length} 个</small>`)+item('album:0','album','全部文件夹',check(!s.folder),active(!s.folder))+rows+line+
      item('open','folder','打开文件夹…','Ctrl + O')+item('add','plus','添加文件夹…','Ctrl + Shift + O')+
      note('仅使用内置样片。移出文件夹不会删除照片。');
  }
  function assistPanel(){
    if(!s.analyzed)return title('辅助选片',key('B'))+`<div class="assist-preview">${[7,8,9].map(n=>`<img src="${small(n)}" alt="">`).join('')}</div>`+
      note('按连拍和画面相似度分组，检查清晰度和曝光。演示使用预设结果，不会自动修改任何标记。')+line+
      toggle('eyes','zoom','检查闭眼',s.eyes)+`<div class="pane-pad">${button('analyze','查看分析示例','primary wide')}</div>`;
    return title('辅助选片',button('endAnalysis','清除结果','soft-button'))+
      Object.keys(analyzeSets).map((name,i)=>{
        const n=eligible().filter(id=>analyzeSets[name].includes(id)).length;
        if(i===7&&!s.eyes)return '';
        return (i===3?line:'')+item('result:'+i,i<3?'preview':'photo',name,n+' 张',active(s.filter.result===name),!n);
      }).join('')+line+item('resetFilter','grid','查看全部照片',eligible().length);
  }

  const menus={appearance:themePanel,preferences:settingsPanel,oldAppearance:themeOld,oldMore:moreOld,filters:filterPanel,
    sorting,details:paramsPanel,pace:speedPanel,organize:batchPanel,photo:()=>photoPanel(false),context:()=>photoPanel(true),
    formats:formatsPanel,folders:folderPanel,assist:assistPanel};
  const menuScene={theme:'appearance',appearance:'appearance',oldAppearance:'appearance',preferences:'storage',oldMore:'filters',
    filters:'filters',sorting:'filters',details:'filters',pace:'pace',photo:'photo',context:'photo',formats:'photo',organize:'cleanup'};
  const menuAnchor={appearance:'theme',oldAppearance:'theme',sorting:'filters',details:'filters'};
  function hideTip(){
    clearTimeout(tipTimer);hovered=null;ui.tip.hidden=true;
  }
  function clearMenu(){
    pop=null;
    all('#app .current').forEach(b=>{b.classList.remove('current');b.removeAttribute('aria-expanded')});
    if(ui.popup.matches(':popover-open'))ui.popup.hidePopover();
    ui.popup.replaceChildren();
    hideTip();
  }
  function getAnchor(name){
    let ref=name;
    if(!isNew()&&['filters','sorting','details','preferences','organize','pace'].includes(name))ref='oldMore';
    const candidates=all(`#app [data-do="menu:${ref}"]`);
    return candidates.find(el=>el.getBoundingClientRect().width>0);
  }
  function openMenu(name,target=null,xy=null,topic=null,keyboard=false){
    if(name==='theme')name=isNew()?'appearance':'oldAppearance';
    const sub=target&&ui.popup.contains(target);
    const prev=pop;
    if(!sub&&prev?.name===name&&!topic&&!xy){
      clearMenu();return;
    }
    if(name==='details')draft={...s.filter.params};
    const anchor=sub?(prev?.anchor||name):target?.dataset?.do?.split(':')[1]||menuAnchor[name]||name;
    if(s.play&&name!=='pace')stopPlayback();
    clearMenu();
    pop={name,anchor,xy:xy||(sub?prev?.xy:null),scene:topic||menuScene[name]||''};
    scene=pop.scene;drawLab();showPop();
    if(keyboard)firstAction(ui.popup);
  }
  function positionPop(){
    if(!pop)return;
    const el=ui.popup,margin=9,bounds=ui.app.getBoundingClientRect();
    const ref=getAnchor(pop.anchor),r=ref?.getBoundingClientRect();
    el.style.maxHeight=clamp(bounds.bottom-2*margin,120,innerHeight-2*margin)+'px';
    const box=el.getBoundingClientRect();
    let x,y;
    if(pop.xy){
      x=pop.xy.x+3;y=pop.xy.y+4;
    }else if(r){
      x=r.left<innerWidth/2?r.left-3:r.right-box.width+3;
      y=r.top>bounds.height/2?r.top-box.height-10:r.bottom+10;
      if(r.top<80)y=Math.max(y,ui.top.offsetHeight+2);
    }else{
      x=innerWidth-box.width-12;y=ui.top.offsetHeight+3;
    }
    el.style.left=clamp(x,margin,innerWidth-margin-box.width)+'px';
    el.style.top=clamp(y,margin,Math.max(margin,bounds.bottom-margin-box.height))+'px';
  }
  function showPop(){
    if(!pop)return;
    const el=ui.popup;
    const previousFocus=el.contains(document.activeElement)?document.activeElement.dataset.do:null;
    const scroll=el.scrollTop;
    all('#app .current').forEach(b=>{b.classList.remove('current');b.removeAttribute('aria-expanded')});
    const ref=getAnchor(pop.anchor);
    if(ref){ref.classList.add('current');ref.setAttribute('aria-expanded','true')}
    el.dataset.kind=pop.name;
    el.innerHTML=menus[pop.name]();
    if(!isNew()){
      const tasks={photo:'reveal',pace:'speed',cleanup:'cleanup',storage:'clear',filters:'menu:sorting'};
      const found=all('.item',el).find(b=>b.dataset.do===tasks[pop.scene]);
      if(found)found.classList.add('spot');
    }
    el.setAttribute('aria-label',el.querySelector('.popup-title span')?.textContent||'菜单');
    if(!el.matches(':popover-open'))el.showPopover();
    positionPop();el.scrollTop=scroll;
    if(previousFocus)all('button',el).find(b=>b.dataset.do===previousFocus)?.focus({preventScroll:true});
  }
  function presentScene(k){
    clearMenu();stopPlayback();s.focus=false;s.lab=true;
    if(['focus','pace'].includes(k)&&s.mode==='grid'){s.mode='view';s.chosen.clear()}
    if(['focus','pace','photo','cleanup'].includes(k)&&!view.length){
      s.filter=freshFilters();s.folder=0;refreshList();
    }
    if(k==='photo'&&s.mode==='grid'&&!s.chosen.size&&view.length)s.chosen.add(s.id);
    render();
    if(!view.length&&['focus','pace','photo','cleanup'].includes(k)){notify('样片已全部移除，请重置演示。');return}
    if(k==='focus'){
      const host=$('#app [data-do="focus"]');
      if(host&&!host.disabled){
        scene='focus';drawLab();host.classList.add('callout');
        const r=host.getBoundingClientRect(),tip=ui.tip;
        tip.textContent=isNew()?(s.mode==='compare'?'全屏对照 · F':'全屏看图 · F'):'全屏 · F';
        tip.hidden=false;
        const p=r.left+(r.width-tip.offsetWidth)/2;
        tip.style.left=clamp(p,6,innerWidth-tip.offsetWidth-6)+'px';
        tip.style.top=(isNew()?r.top-tip.offsetHeight-9:r.bottom+8)+'px';
      }
      return;
    }
    const anchor=({appearance:'theme',storage:isNew()?'preferences':'theme',filters:isNew()?'filters':'oldMore',
      pace:isNew()?'pace':'oldMore',photo:isNew()?'photo':'oldMore',cleanup:isNew()?'organize':'oldMore'})[k];
    openMenu(anchor,null,null,k);
  }
  function firstAction(el){$('button:not([disabled]),select',el)?.focus({preventScroll:true})}
  function closeAndFocus(){
    const ref=pop&&getAnchor(pop.anchor);
    clearMenu();ref?.focus({preventScroll:true});
  }
  function notify(text,canUndo=false){
    clearTimeout(feedbackTimer);
    ui.feedback.innerHTML=icon('check',15)+`<span>${text}</span>`+(canUndo?button('undo','撤销'):'');
    ui.feedback.hidden=false;
    feedbackTimer=setTimeout(()=>ui.feedback.hidden=true,2700);
  }

  function dialog(name,label,html,actions=''){
    stopPlayback();clearMenu();hideTip();
    const el=ui.modal;
    el.dataset.name=name;
    el.innerHTML=`<div class="head growrow"><h2 id="dialog-title">${label}</h2>${tool('cancel','x','关闭 · Esc')}</div>`+html+(actions?`<footer>${actions}</footer>`:'');
    if(!el.open)el.showModal();
    el.scrollTop=0;
    $('footer [data-do=cancel]',el)?.focus({preventScroll:true});
  }
  function cancel(){
    const back=pending?.kind==='clear';
    ui.modal.close();pending=null;
    if(back)openMenu(isNew()?'preferences':'theme',null,null,'storage');
  }
  const disclaimer='<p class="footnote">仅作交互演示，不会更改本机文件。</p>';
  function confirmButtons(txt,danger=false,off=false){
    return button('cancel','取消','quiet')+button('confirm',txt,danger?'critical':'primary','',off);
  }
  function fileCounts(){
    const {ids,mask}=pending;
    let count=0,bytes=0,qty=0;
    for(const id of ids){
      const n=files(id)&mask;
      if(!n)continue;
      count+=n===3?2:1;qty++;
      bytes+=size(id,mask);
    }
    return {count,qty,bytes};
  }
  function filesDialog(){
    const {ids,kind,mask}=pending;
    const {count,qty,bytes}=fileCounts();
    const unique=[...new Set(ids.filter(id=>files(id)&mask).map(id=>sourceFolders[img(id).folder]))];
    const names=unique.join('、')||'当前范围没有此类文件';
    const del=['cleanup','delete'].includes(kind);
    const selected=ids.filter(id=>files(id)&mask);
    const picked=selected.filter(id=>mark(id)===1).length;
    const desc=({cleanup:'当前列表中的待删照片',delete:s.mode==='grid'?'网格所选照片':s.mode==='compare'?'右侧当前照片':'当前照片',export:'当前列表中的保留照片',copy:s.mode==='grid'?'网格所选照片':'当前照片'})[kind];
    const picker=`<div class="segments">${[3,1,2].map((n,i)=>button('mask:'+n,['RAW + JPG','仅 RAW','仅 JPG'][i],active(n===mask))).join('')}</div>`;
    const thumbs=`<div class="sample-row">${selected.slice(0,selected.length>6?5:6).map(id=>`<img alt="${img(id).alt}" src="${small(id)}">`).join('')}${selected.length>6?`<span>+${selected.length-5}</span>`:''}</div>`;
    const summary=`<div class="summary"><div class="growrow"><strong>${qty} 张照片 · ${count} 个文件</strong><b class="digits">${bytes.toFixed(1)} MB</b></div>
      <p class="footnote">${names}</p></div>`;
    const warning=del&&picked?`<div class="danger-box">含 ${picked} 张已标为保留的照片，请核对。</div>`:'';
    const title=({delete:'移入回收站？',cleanup:'清理待删照片？',copy:'复制照片',export:'导出保留照片'})[kind];
    dialog('files',title,`<p>${desc} · ${ids.length} 张</p>${thumbs}${picker}${summary}${warning}
      ${del?'<p>可在 Windows 回收站还原。XMP 旁车将保留。</p>':'<p>按目录复制原文件，遇到同名文件时跳过。</p>'}${disclaimer}`,
      confirmButtons(del?'移入回收站':'模拟复制',del,!count));
  }
  function dispatchFiles(kind){
    const ids=kind==='cleanup'?rejected():kind==='export'?retained():contextIds();
    if(!ids.length){notify('当前范围没有可处理的照片');return}
    pending={kind,ids,mask:3};filesDialog();
  }
  function cacheDialog(){
    pending={kind:'clear'};
    dialog('clear','清理缩略图缓存？',`<p>将释放 <strong>${s.mb} MB</strong> 本机空间。再次打开网格时，缩略图会按需重新生成。</p>
      <p>原片、评分与选片记录均会保留。</p>${disclaimer}`,confirmButtons('清理缓存'));
  }
  function xmpDialog(scope){
    const ids=scope==='batch'?view.slice():scope==='target'?contextIds():s.chosen.size?[...s.chosen]:view.slice();
    if(!ids.length){notify('请先选择照片');return}
    pending={kind:'xmp',ids,write:true,scope};
    updateXmp();
  }
  function updateXmp(){
    const {ids,write,scope}=pending;
    const amount=ids.filter(id=>write?mark(id)||stars(id):s.sidecars[id]).length;
    dialog('xmp','同步 XMP',`<p>${scope==='batch'||scope==='auto'&&!s.chosen.size?'当前列表':'选定范围'} · ${ids.length} 张照片</p>
      <div class="segments">${button('sync:write','写入旁车',active(write))}${button('sync:read','导入记录',active(!write))}</div>
      <div class="summary">${write?`将写入 ${amount} 份带有标记或评分的旁车。`:`可导入 ${amount} 份演示旁车。`}</div>
      <p>${write?'RAW 和 JPG 配对共用一份旁车，已有旁车先备份。':'导入会更新对应的本机标记和星级。可用 Ctrl + Z 撤销。'}</p>${disclaimer}`,
      confirmButtons(write?'确认写入':'确认导入',false,!amount));
  }
  function folderDialog(add){
    const available=[1,2].filter(n=>!add||!s.folderIds.includes(n));
    const message=!available.length?'两个演示文件夹均已打开。可从文件夹菜单切换浏览范围。':'请选择一组内置样片。原型不会读取真实相册。';
    const options=add?available:[0,...available];
    dialog('folders',add?'添加文件夹':'打开文件夹',`<p>${message}</p>`+options.map(k=>
      item(`browse:${add?'add':'open'}:${k}`,'folder',sourceFolders[k],sample.filter(p=>!k||p.folder===k).length+' 张')).join(''),
      button('cancel','返回','quiet'));
  }
  function guide(){
    dialog('overview','菜单调整预览',`<p>选择一个任务，在底栏切换「现版」和「新版」，对比它们的入口。现版按 Xuan 2.0 的菜单分组还原。</p>
      ${Object.entries(topics).map(([k,[label,where]])=>button('visit:'+k,`<b>${label}</b><span class="muted">${where}</span>${icon('right',15)}`,'guide-row')).join('')}
      <p class="footnote">底部对比栏仅供评审。36 张样片来自 Unsplash，可在照片信息中查看作者。文件名、参数、标记和分析结果为演示数据。刷新即可恢复。</p>`,
      button('cancel','返回预览','primary'));
  }
  function keys(){
    const hints=[['上一张、下一张','← →'],['开始或暂停连翻','S'],['切换连翻速度','Shift + S'],['连翻时倒放','Backspace'],['网格','G'],['对照','C'],['保留、待删、清除','P / X / U'],['评分','1 – 5'],['清除评分','Shift + 0'],['撤销','Ctrl + Z'],['筛选与排序','O'],['拍摄参数','D'],['辅助选片','B'],['同步 XMP','M'],['照片信息','I'],['切换深浅色','L'],['缩放、适应','Z / 0'],['全屏看图','F'],['胶片条','T'],['图像来源','J / R'],['删除所选','Delete'],['清理待删','Ctrl + Del']];
    dialog('keys','快捷键',`<div class="keylist">${hints.map(([txt,k])=>`<div class="fact">${txt}${key(k)}</div>`).join('')}</div><p class="footnote">原型在浏览器内运行，部分系统组合键可能由浏览器处理。</p>`);
  }
  function confirm(){
    if(!pending)return;
    const {kind,ids,mask,write}=pending;const count=mask?fileCounts().count:0;
    if(mask&&!count)return;
    ui.modal.close();pending=null;
    if(kind==='clear'){
      s.mb=0;render();openMenu(isNew()?'preferences':'theme',null,null,'storage');
      notify('演示缓存已清理，照片和标记保留');return;
    }
    if(['copy','export'].includes(kind)){notify(`已模拟复制 ${count} 个文件`);return}
    if(kind==='xmp'){
      if(!write)remember();
      for(const id of ids){
        if(write&&(mark(id)||stars(id)))s.sidecars[id]=[mark(id),stars(id)];
        if(!write&&s.sidecars[id])[s.marks[id-1],s.rating[id-1]]=s.sidecars[id];
      }
      render();notify(write?'已模拟写入 XMP':'已模拟导入 XMP',!write);return;
    }
    const pos=view.indexOf(s.id);
    remember();
    for(const id of ids)s.formats[id-1]&=~mask;
    s.chosen.clear();s.detail='auto';refreshList();
    if(view.length)s.id=view[Math.min(Math.max(pos,0),view.length-1)];
    render();notify(`已模拟移入回收站 · ${count} 个文件`,true);
  }

  // Only the in-memory sample arrays can be mutated in this study.
  function remember(){
    stack.push({marks:s.marks.slice(),rating:s.rating.slice(),formats:s.formats.slice(),id:s.id,pin:s.pin,chosen:new Set(s.chosen)});
    if(stack.length>40)stack.shift();
  }
  function undo(){
    if(!stack.length){notify('没有可撤销的操作');return}
    Object.assign(s,stack.pop());
    if(s.mode!=='grid')s.chosen.clear();
    render();notify('已撤销演示操作');
  }
  function decide(type,n){
    const ids=contextIds();
    if(!ids.length){notify('请先选择照片');return}
    const former=view.indexOf(s.id);
    remember();
    if(type==='mark'){
      const value=ids.every(id=>mark(id)===n)?0:n;
      for(const id of ids)s.marks[id-1]=value;
    }else{
      const value=type==='rate'&&ids.every(id=>stars(id)===n)?0:n;
      for(const id of ids)s.rating[id-1]=value;
    }
    const here=s.id;
    refreshList();
    if(!view.includes(here))s.id=view[Math.min(former,view.length-1)]||s.id;
    else if(s.advance&&s.mode!=='grid'&&type==='mark'&&n&&mark(here)&&former<view.length-1)s.id=next(1);
    if(here!==s.id)resetZoom();
    render();
  }
  function choose(id,ev={}){
    const {ctrlKey,metaKey,shiftKey}=ev;
    if(shiftKey&&view.includes(s.anchor)){
      const ends=[view.indexOf(s.anchor),view.indexOf(id)].sort((a,b)=>a-b);
      if(!ctrlKey&&!metaKey)s.chosen.clear();
      for(const n of view.slice(ends[0],ends[1]+1))s.chosen.add(n);
    }else if(ctrlKey||metaKey||ev.target?.closest('.tick')){
      if(s.chosen.has(id))s.chosen.delete(id);else s.chosen.add(id);
      s.anchor=id;
    }else{
      s.chosen=new Set([id]);s.anchor=id;
    }
    s.id=id;drawGrid();
  }
  function mode(value){
    if(value==='compare'&&view.length<2){notify('至少需要两张照片才能对照');return}
    if(value==='compare'&&s.mode==='grid'&&s.chosen.size===2){
      [s.pin,s.id]=[...s.chosen];
    }else if(value==='compare'&&s.mode!=='compare'){
      s.pin=view[mod(view.indexOf(s.id)-1,view.length)];
    }
    s.mode=value;s.focus=false;s.chosen.clear();s.anchor=s.id;
    if(value==='grid')s.info=false;
    resetZoom();render();
    if(value==='grid')$(`[data-do="tile:${s.id}"]`)?.scrollIntoView({block:'nearest'});
  }
  function resetZoom(){s.zoom=s.leftZoom=1;s.x=s.y=s.lx=s.ly=0}
  function transform(){
    for(const fr of all('.frame')){
      const ref=fr.classList.contains('ref')&&!s.linked;
      const zoom=ref?s.leftZoom:s.zoom,dx=ref?s.lx:s.x,dy=ref?s.ly:s.y;
      fr.classList.toggle('zoomed',zoom>1);
      $('img',fr).style.transform=`translate(${dx}px,${dy}px) scale(${zoom})`;
    }
  }
  function magnify(k,ref=false){
    if(!view.length||s.mode==='grid')return;
    if(s.linked)ref=false;
    if(ref){s.leftZoom=k;s.lx=s.ly=0}else{s.zoom=k;s.x=s.y=0}
    transform();controls();
  }
  const cache=new Map();
  function warm(){
    if(s.mode==='grid'||!view.length)return;
    const i=view.indexOf(s.id);
    const ids=new Set([0,1,2,3,4,-1,-2].map(d=>view[mod(i+d,view.length)]));
    if(s.mode==='compare')ids.add(s.pin);
    for(const id of cache.keys())if(!ids.has(id))cache.delete(id);
    for(const id of ids)if(!cache.has(id)){
      const el=new Image();el.src=picture(id);cache.set(id,el);
      el.decode?.().catch(()=>{});
    }
  }
  function next(delta){
    if(!view.length)return s.id;
    let i=mod(view.indexOf(s.id)+delta,view.length);
    if(s.mode==='compare'&&view[i]===s.pin)i=mod(i+delta,view.length);
    return view[i];
  }
  function move(id){
    if(!view.includes(id)||s.id===id)return;
    if(s.mode==='compare'&&s.pin===id)s.pin=s.id;
    s.id=id;s.detail='auto';resetZoom();
    if(s.mode==='grid'){choose(id);$(`[data-do="tile:${id}"]`)?.scrollIntoView({block:'nearest'});return}
    // Do not replace the left reference or the playback controls on each tick.
    for(const viewer of all('.frame')){
      const p=viewer.classList.contains('ref')?s.pin:id;
      const el=$('.full-image',viewer),src=picture(p);
      if(el.getAttribute('src')!==src){
        el.src=src;el.alt=img(p).alt;
        const caption=$('.compare-top .ellipsis',viewer);
        if(caption)caption.textContent=fileName(p);
      }
    }
    transform();
    $('.thumb.live')?.classList.remove('live');
    $(`[data-do="show:${id}"]`)?.classList.add('live');
    const pos=$('.progress-pos');if(pos)pos.textContent=`${view.indexOf(id)+1} / ${view.length}`;
    drawInfo();
    if(s.play){
      $('.filename>span',ui.tools).textContent=fileName(id);
      $('.pos',ui.tools).textContent=`${view.indexOf(id)+1} / ${view.length}`;
      const decisionsBar=$('.group',ui.tools);
      decisionsBar.innerHTML=decisions([id])+(isNew()?'':rule+tool('delete','trash','移入回收站 · Delete'));
      if(!isNew())$('.gear small',ui.tools).textContent=size(id).toFixed(1)+' MB';
    }else controls();
    alignStrip();warm();
    if(pop?.name==='pace')positionPop();
  }
  function stopPlayback(){
    cancelAnimationFrame(frame);
    if(!s.play)return;
    s.play=false;backwards=false;drawPlay();controls();header();
  }
  function tick(now){
    if(!s.play)return;
    if(now>=nextAt){
      const id=next(backwards?-1:1);
      if(!cache.has(id)||cache.get(id).complete){
        move(id);
        const gap=1000/(backwards?4:s.pace);
        nextAt=now-nextAt>=gap?now+gap:nextAt+gap;
      }
    }
    frame=requestAnimationFrame(tick);
  }
  function play(){
    if(s.play){stopPlayback();return}
    if(s.mode==='grid')mode('view');
    if(view.length<2||s.mode==='compare'&&view.length<3){notify('没有更多可翻阅的照片');return}
    s.play=true;resetZoom();render();nextAt=performance.now()+1000/s.pace;
    frame=requestAnimationFrame(tick);
  }
  function updateFilter(){
    s.chosen.clear();refreshList();resetZoom();render();
    if(s.mode==='grid'&&$('.sheet-body'))$('.sheet-body').scrollTop=0;
  }
  function resetFilters(){
    s.filter=freshFilters();s.order=0;s.reverse=false;updateFilter();
  }

  function act(command,el,ev={}){
    const [a,v,arg]=command.split(':'),n=Number(v),inPop=el&&ui.popup.contains(el);
    hideTip();
    $('.callout')?.classList.remove('callout');
    if(a!=='undo')ui.feedback.hidden=true;
    if(a==='menu'){
      if(v==='formats'&&s.mode==='grid'&&!s.chosen.size)return;
      openMenu(v,el,null,null,ev.detail===0);return;
    }
    if(a==='visit'){ui.modal.close();presentScene(v);return}
    if(a==='scene'){presentScene(v);return}
    if(a==='version'){
      if(s.version===v)return;
      const k=pop?.scene||scene||'appearance';
      clearMenu();s.version=v;presentScene(k);return;
    }
    if(a==='fold'){s.lab=!s.lab;drawLab();if(pop)positionPop();return}
    if(a==='min'||a==='status'){
      if(a==='status')s.filter.status=n;
      else s.filter.min=n;
      if(!inPop||!isNew()&&a==='status')clearMenu();
      updateFilter();return;
    }
    if(a==='order'||a==='direction'){
      if(a==='order')s.order=n;
      else s.reverse=!!n;
      updateFilter();return;
    }
    if(a==='resetDetails'){draft={};showPop();return}
    if(a==='advance'||a==='cache'||a==='eyes'){
      s[a]=!s[a];
      if(inPop)showPop();else notify((a==='advance'?'标记后自动前进':'缓存')+(s[a]?'已开启':'已关闭'));
      return;
    }
    if(a==='speed'||a==='pace'){
      s.pace=a==='speed'?({3:6,6:12,12:3})[s.pace]:n;
      if(a==='pace')clearMenu();
      nextAt=performance.now()+1000/s.pace;controls();if(s.play)drawPlay();
      if(pop)showPop();else notify('连翻速度 · '+s.pace+' 张/秒');
      return;
    }
    if(a==='dismiss'){closeAndFocus();return}
    if(a==='confirm'){confirm();return}
    if(a==='cancel'){cancel();return}
    if(a==='mask'){pending.mask=n;filesDialog();return}
    if(a==='sync'){pending.write=v==='write';updateXmp();return}
    clearMenu();
    if(a!=='play')stopPlayback();
    switch(a){
      case 'reset':
        s=initial();stack=[];pending=null;scene='';render();presentScene('appearance');break;
      case 'tone':
        s.tone=v;setTone();header();break;
      case 'mode':mode(v);break;
      case 'tile':choose(n,ev);break;
      case 'show':move(n);break;
      case 'step':move(next(n));break;
      case 'play':play();break;
      case 'strip':s.strip=!s.strip;render();break;
      case 'zoom':magnify(s.zoom>1?1:2);break;
      case 'fit':resetZoom();transform();controls();break;
      case 'focus':if(s.mode!=='grid'&&view.length){s.focus=!s.focus;render()}break;
      case 'info':
        if(s.mode==='grid')mode('view');
        s.info=!s.info;render();break;
      case 'pin':
        if(s.mode==='compare'){
          const was=s.pin;s.pin=s.id;s.id=next(1);
          if(s.id===s.pin)s.id=was;resetZoom();render();
        }break;
      case 'swap':
        if(s.mode==='compare'){[s.pin,s.id]=[s.id,s.pin];resetZoom();render()}break;
      case 'link':
        if(s.mode==='compare'){s.linked=!s.linked;if(!s.linked){s.leftZoom=s.zoom;s.lx=s.x;s.ly=s.y}render()}break;
      case 'mark':case 'rate':case 'rating':decide(a,n);break;
      case 'all':
        if(s.mode==='grid'){
          if(s.chosen.size===view.length&&ev.type!=='keydown')s.chosen.clear();else s.chosen=new Set(view);
          drawGrid();
        }break;
      case 'none':s.chosen.clear();if(s.mode==='grid')drawGrid();break;
      case 'resetFilter':resetFilters();break;
      case 'clearResult':s.filter.result='';updateFilter();break;
      case 'applyDetails':s.filter.params={...draft};updateFilter();break;
      case 'remove':
        if(s.folderIds.length>1){
          s.folderIds=s.folderIds.filter(f=>f!==n);
          if(s.folder===n)s.folder=0;
          s.filter=freshFilters();updateFilter();openMenu('folders');notify('已从列表移出 · '+sourceFolders[n]);
        }break;
      case 'album':s.folder=n;s.filter=freshFilters();updateFilter();break;
      case 'open':case 'add':folderDialog(a==='add');break;
      case 'browse':
        ui.modal.close();
        if(v==='open'){s.folderIds=+arg?[+arg]:[1,2];s.folder=+arg}
        else{s.folderIds.push(+arg);s.folder=0}
        s.filter=freshFilters();s.id=s.folder===2?30:8;updateFilter();break;
      case 'copy':case 'delete':case 'export':case 'cleanup':dispatchFiles(a);break;
      case 'clear':cacheDialog();break;
      case 'undo':undo();break;
      case 'batchXmp':case 'targetXmp':case 'xmp':xmpDialog(a==='xmp'?'auto':a==='batchXmp'?'batch':'target');break;
      case 'analyze':case 'endAnalysis':
        s.analyzed=a==='analyze';
        if(!s.analyzed){s.filter.result='';updateFilter()}
        openMenu('assist');break;
      case 'result':
        s.filter={...freshFilters(),result:Object.keys(analyzeSets)[n]};
        s.mode='grid';updateFilter();break;
      case 'sensor':case 'source':
        if(!view.length)return;
        if(s.mode==='grid')mode('view');
        if(a==='sensor'&&!(files(s.id)&1)){notify('当前为 JPG 样片');break}
        s.detail=a==='sensor'?(s.detail==='sensor'?'auto':'sensor'):v;
        render();notify('图像来源 · '+(displaysJpg(s.id)?'同名 JPG':s.detail==='sensor'?'传感器 RAW':'机内预览')+'（模拟）');break;
      case 'reveal':
        if(!view.length)break;
        dialog('reveal','文件位置',`<p>演示相册 / ${sourceFolders[img(s.id).folder]}</p><div class="summary">${fileName(s.id)}</div>
          <p class="footnote">原生版会在资源管理器中定位照片。演示页面不访问本机目录。</p>`,button('cancel','返回','primary'));break;
      case 'overview':guide();break;
      case 'keys':keys();break;
    }
  }
  document.addEventListener('click',ev=>{
    const el=ev.target.closest('button[data-do]');
    if(el&&!el.disabled){act(el.dataset.do,el,ev);return}
    if(ui.modal.open){
      const r=ui.modal.getBoundingClientRect();
      if(ev.target===ui.modal&&(ev.clientX<r.left||ev.clientX>r.right||ev.clientY<r.top||ev.clientY>r.bottom))cancel();
      return;
    }
    if(pop&&!ui.popup.contains(ev.target))clearMenu();
    else if(ev.target.closest('.sheet-body')&&!ev.target.closest('.tile'))act('none');
  });
  document.addEventListener('contextmenu',ev=>{
    if(!ev.target.closest('#workspace,#strip')||ui.modal.open)return;
    ev.preventDefault();
    const tile=ev.target.closest('.tile,.thumb');
    if(tile){
      const id=Number(tile.dataset.do.split(':')[1]);
      if(s.mode==='grid'){
        if(!s.chosen.has(id))choose(id);
        else s.id=id;
      }else move(id);
    }else if(s.mode==='grid')return;
    if(!view.length)return;
    if(ev.target.closest('.frame.ref')){notify('左侧为固定参照，操作右侧当前照片');return}
    openMenu('context',null,{x:ev.clientX,y:ev.clientY});
  });
  document.addEventListener('dblclick',ev=>{
    const el=ev.target.closest('.frame,.tile');
    if(!el||ui.modal.open)return;
    if(el.classList.contains('tile'))act('mode:view');
    else{
      stopPlayback();
      const left=el.classList.contains('ref')&&!s.linked;
      magnify((left?s.leftZoom:s.zoom)>1?1:2,left);
    }
  });
  ui.modal.addEventListener('cancel',ev=>{ev.preventDefault();cancel()});
  ui.popup.addEventListener('change',ev=>{
    const k=ev.target.dataset.param;
    if(!k)return;
    if(ev.target.value)draft[k]=ev.target.value;else delete draft[k];
    showPop();$(`[data-param="${k}"]`,ui.popup)?.focus({preventScroll:true});
  });
  ui.workspace.addEventListener('input',ev=>{
    if(ev.target.type!=='range')return;
    s.tile=+ev.target.value;
    $('.grid-list')?.style.setProperty('--tileSize',s.tile+'px');
  });

  document.addEventListener('keydown',ev=>{
    if(ui.modal.open||ev.isComposing||ev.altKey)return;
    const k=ev.key.toLowerCase(),ctrl=ev.ctrlKey||ev.metaKey;
    const stop=()=>ev.preventDefault();
    if(k==='escape'){
      stop();
      if(pop)closeAndFocus();
      else if(s.play)stopPlayback();
      else if(s.focus)act('focus');
      else if(s.zoom!==1||s.leftZoom!==1)act('fit');
      else if(s.info)act('info');
      else if(s.chosen.size)act('none');
      else if(s.mode!=='view')act('mode:view');
      else if(filterCount())act('resetFilter');
      return;
    }
    if(ev.target.matches('select,input'))return;
    if(pop&&['arrowdown','arrowup','tab'].includes(k)){
      const btns=all('button:not([disabled]),select',ui.popup),p=btns.indexOf(document.activeElement);
      const d=k==='arrowup'||ev.shiftKey?-1:1;
      stop();btns[p===-1?(d===1?0:btns.length-1):mod(p+d,btns.length)]?.focus();return;
    }
    if((k==='enter'||k===' ')&&ev.target.matches('button:focus-visible'))return;
    if(k==='backspace'){
      stop();
      if(s.play&&!backwards){backwards=true;drawPlay();nextAt=performance.now()}
      else if(!s.play&&s.filter.result)act('clearResult');
      return;
    }
    const shortcut={
      'arrowleft':'step:-1','arrowright':'step:1','s':ev.shiftKey?'speed':'play','l':'tone:'+(document.body.dataset.tone==='light'?'dark':'light'),
      'p':'mark:1',' ':'mark:1','x':'mark:2','u':'mark:0','t':'strip','i':'info','b':'menu:assist','g':s.mode==='grid'?'mode:view':'mode:grid',
      '0':ev.shiftKey?'rating:0':'fit','c':s.mode==='compare'?'mode:view':'mode:compare','r':'sensor','a':'advance','z':'zoom','w':'swap','v':'pin','y':'link',
      'j':'source:'+(displaysJpg(s.id)?'auto':'jpg'),'o':isNew()?'menu:filters':'menu:sorting','d':'menu:details','f':'focus',
      'delete':'delete','m':'xmp','?':'keys','f1':'keys','enter':'mode:view'
    };
    const systemKeys={z:'undo',delete:'cleanup',a:'all',d:'none',r:'reveal',o:ev.shiftKey?'add':'open',e:s.chosen.size?'copy':'export'};
    const code=ctrl?(/^[1-4]$/.test(k)?'status:'+(Number(k)-1):systemKeys[k]):/^[1-5]$/.test(k)?'rating:'+k:shortcut[k];
    if(!code)return;
    if(ctrl&&s.mode!=='grid'&&['a','d'].includes(k))return;
    stop();
    if(ev.repeat&&!code.startsWith('step:'))return;
    if(k==='j'&&files(s.id)!==3){notify('没有同名配对样片');return}
    if(pop&&code.startsWith('menu:')&&pop.name===code.split(':')[1]){closeAndFocus();return}
    act(code,null,ev);
  });
  document.addEventListener('keyup',ev=>{
    if(ev.key==='Backspace'&&backwards){backwards=false;drawPlay();nextAt=performance.now()+1000/s.pace}
  });
  document.addEventListener('pointerover',ev=>{
    const el=ev.target.closest('button[data-tip]');
    if(!el||el===hovered||el.disabled||ui.modal.open||pop||ev.pointerType==='touch')return;
    hideTip();hovered=el;
    tipTimer=setTimeout(()=>{
      if(!el.isConnected||pop||!el.matches(':hover')||s.play)return;
      const r=el.getBoundingClientRect(),tip=ui.tip;
      tip.textContent=el.dataset.tip;tip.hidden=false;
      tip.style.left=clamp(r.x+(r.width-tip.offsetWidth)/2,6,innerWidth-tip.offsetWidth-6)+'px';
      tip.style.top=(r.y>innerHeight/2?r.top-tip.offsetHeight-9:r.bottom+9)+'px';
    },450);
  });
  document.addEventListener('pointerout',ev=>{if(hovered&&!hovered.contains(ev.relatedTarget))hideTip()});
  ui.strip.addEventListener('wheel',ev=>{
    if(!ev.deltaY)return;
    ev.preventDefault();ui.strip.scrollLeft+=ev.deltaY;
  },{passive:false});
  ui.workspace.addEventListener('wheel',ev=>{
    if(s.mode==='grid'||pop||!view.length)return;
    ev.preventDefault();stopPlayback();
    const left=!!ev.target.closest('.ref')&&!s.linked;
    magnify(clamp((left?s.leftZoom:s.zoom)*(ev.deltaY>0?0.8:1.25),1,4),left);
  },{passive:false});
  ui.workspace.addEventListener('pointerdown',ev=>{
    const viewer=ev.target.closest('.frame');
    if(ev.button!==0||!viewer||!ev.target.closest('.mat')||!viewer.classList.contains('zoomed'))return;
    const left=viewer.classList.contains('ref')&&!s.linked;
    drag={viewer,left,dx:(left?s.lx:s.x)-ev.clientX,dy:(left?s.ly:s.y)-ev.clientY};
    viewer.classList.add('grabbing');viewer.setPointerCapture(ev.pointerId);
  });
  ui.workspace.addEventListener('pointermove',ev=>{
    if(!drag)return;
    let {viewer,left,dx,dy}=drag;
    let ratio=((left?s.leftZoom:s.zoom)-1)/2;
    const x=clamp(dx+ev.clientX,-viewer.clientWidth*ratio,viewer.clientWidth*ratio);
    const y=clamp(dy+ev.clientY,-viewer.clientHeight*ratio,viewer.clientHeight*ratio);
    if(left){s.lx=x;s.ly=y}else{s.x=x;s.y=y}
    transform();
  });
  function endDrag(){drag?.viewer.classList.remove('grabbing');drag=null}
  window.addEventListener('pointerup',endDrag);
  window.addEventListener('pointercancel',endDrag);
  window.addEventListener('blur',()=>{stopPlayback();endDrag();hideTip()});
  document.addEventListener('visibilitychange',()=>{if(document.hidden)stopPlayback()});
  window.addEventListener('resize',()=>{hideTip();positionPop();alignStrip()});
  system.addEventListener('change',setTone);
  const opts=new URLSearchParams(location.search);
  if(opts.get('version')==='old')s.version='old';
  if(tones.includes(opts.get('theme')))s.tone=opts.get('theme');
  if(poses.includes(opts.get('view')))s.mode=opts.get('view');
  const start=opts.get('scene');
  if(start==='none')render();
  else presentScene(Object.hasOwn(topics,start)?start:'appearance');
})();
