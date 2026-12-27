'use strict';

(() => {
  const $ = (q, root=document) => root.querySelector(q);
  const $$ = (q, root=document) => [...root.querySelectorAll(q)];
  const root = $('#root'), panel = $('#panel'), pop = $('#menu'), toast = $('#toast');
  const icon = window.xIcon;
  const url = file => window.XUAN_FILES?.[file] || file;
  const pad = n => String(n).padStart(2,'0');
  const constrain = (n,lo,hi) => Math.max(lo,Math.min(n,hi));
  const designs = {
    a: {name:'暗房', start:'view', note:'大图配底片栏，按住方向键连翻，松手即停。'},
    b: {name:'光桌', start:'grid', note:'按原比例铺开照片，框选后批量标记或删除。'},
    c: {name:'对照', start:'compare', note:'左侧固定参照，右侧换片，同步放大看细节。'}
  };
  const scenes = {default:'各版首页',view:'单张看图',fast:'高速翻片',grid:'网格选片',delete:'删除确认'};
  const folders = ['山野与海岸','多洛米蒂','大西洋岸'];
  const markTypes = ['全部','星标','待删'];
  const data = window.XUAN_SAMPLES.map(([alt, author, source, width, height],id) => {
    const index=pad(id+1);
    return {
      id, alt, author, source, index, ratio:width/height,
      name:'DSC0'+(8421+id), folder:id<24?1:2,
      original: [15,25,28,31].includes(id)?2:[11,19,30].includes(id)?1:3,
      raw:28.3+(id*13%71)/10, jpg:6.1+(id*17%45)/10,
      src:url('photos/'+index+'.webp'), small:url('photos/'+index+'-sm.webp'),
      lens:[24,35,50,43,28,50,70,56,70,50,24,35][id%12],
      f:['5.6','8','4','5.6','8','4','5.6','4'][id%8],
      iso:[100,200,320,100,160][id%5], shutter:[250,320,500,160,400,640][id%6]
    };
  });
  const fresh = () => ({
    design:'a', view:'view', folder:0, filter:0, id:7, ref:8, anchor:7, choice:new Set(),
    bits:data.map(p=>p.original), marks:data.map(p=>[1,6,11,16,19,24,29,34].includes(p.id)?1:[4,13,27].includes(p.id)?2:0),
    scale:1, x:0, y:0, rx:0, ry:0, linked:true, split:50, sizes:{a:218,b:230,c:165},
    strip:true, showLibrary:true, advancing:false, focus:false, info:false, playing:false, speed:6
  });
  let s=fresh(), stack=[], home=true, scene='default', list=[], folderList=[];
  let playingTimer=0, hudTimer=0, toastTimer=0, held=null, drag=null, pending=null;
  let lastFlip=-Infinity, rightZoom=null;
  const cache=new Map();
  const displayed = ids => ids.filter(id=>s.bits[id]);
  const selected = () => s.view==='grid'?[...s.choice]:list.includes(s.id)?[s.id]:[];
  const itemsFor = type => folderList.filter(id=>!type||s.marks[id]===type);
  const totalSize = (id,mask=s.bits[id]) => (mask&1?data[id].raw:0)+(mask&2?data[id].jpg:0);
  const extension = id => s.bits[id]&1?'ARW':'JPG';
  const fileName = id => data[id].name+'.'+extension(id);
  const pairName = id => ['','RAW','JPG','RAW + JPG'][s.bits[id]];
  const countText = () => `<b>${pad(Math.max(0,list.indexOf(s.id)+1))}</b><span>/</span>${pad(list.length)}`;
  const snapshot = () => ({bits:[...s.bits],marks:[...s.marks],id:s.id,ref:s.ref,
    choice:[...s.choice],folder:s.folder,filter:s.filter,anchor:s.anchor,view:s.view});
  const save = () => {stack.push(snapshot());if(stack.length>80)stack.shift()};
  const oneOf = (a,v) => a.includes(v);
  function updateList() {
    const oldIndex=list.indexOf(s.id);
    folderList=displayed(data.map(p=>p.id)).filter(id=>!s.folder||data[id].folder===s.folder);
    list=itemsFor(s.filter);
    if(!list.includes(s.id))s.id=list[constrain(oldIndex,0,list.length-1)]??-1;
    s.choice=new Set([...s.choice].filter(i=>list.includes(i)));
    if(!list.includes(s.anchor))s.anchor=s.id;
    if(!folderList.includes(s.ref)||s.ref===s.id){
      const at=folderList.indexOf(s.id);
      s.ref=folderList[at+1]??folderList[at-1]??-1;
    }
    if(s.view==='compare' && s.ref===-1)s.view='view';
  }
  function say(t){$('#announce').textContent=t}
  function notify(t,undo=false) {
    clearTimeout(toastTimer);
    toast.innerHTML=`${icon('check',17)}<span>${t}</span>${undo?'<button type="button" data-do="undo">撤销</button>':''}`;
    toast.hidden=false;
    toastTimer=setTimeout(()=>toast.hidden=true,undo?4800:2200);
  }
  function resetZoom(){s.rscale=s.scale=1;s.x=s.y=s.rx=s.ry=0;rightZoom=null}
  function btn(action, glyph, title, text='',cls='',extra='') {
    return `<button type="button" class="btn ${cls}" data-do="${action}" title="${title}" aria-label="${title}" ${extra}>${glyph?icon(glyph):''}${text?'<span>'+text+'</span>':''}</button>`;
  }
  const kbd = k=>`<kbd>${k}</kbd>`;
  const brand = (label=true)=>`<div class="brand"><img src="${url('ui/a5.png')}" alt="" width="26" height="26">${label?'<b>Xuan</b>':''}</div>`;
  const folderPicker = ()=>`<button type="button" class="folder" data-do="folder" aria-haspopup="menu" title="切换演示文件夹">${icon('folder',17)}<span>${folders[s.folder]}</span>${icon('down',14)}</button>`;
  function filters(compact=false) {
    return `<div class="filters ${compact?'compact':''}" aria-label="按标记筛选">${markTypes.map((t,i)=>
      `<button type="button" data-do="filter:${i}" class="filter f${i}" aria-pressed="${s.filter===i}" title="${t} · Ctrl + ${i+1}">${i===1?icon('star',15):i===2?icon('cross',15):''}<span>${t}</span><b>${itemsFor(i).length}</b></button>`
    ).join('')}</div>`;
  }
  function modes() {
    const choices=[['view','photo','单张'],['grid','grid','网格']];
    if(s.design==='c')choices.splice(1,0,['compare','compare','对照']);
    return `<div class="modes" aria-label="查看方式">${choices.map(([kind,g,t])=>btn('mode:'+kind,g,t+' · '+({grid:'G',view:'Enter',compare:'C'}[kind]),t,'',`aria-pressed="${s.view===kind}"`)).join('')}</div>`;
  }
  function utility() {
    const grid=s.view==='grid';
    return `<div class="tools">
      ${grid?`<div class="size"><label class="sr" for="size">缩略图大小</label>${icon('grid',13)}<input id="size" type="range" min="135" max="350" step="5" value="${s.sizes[s.design]}" title="缩略图大小">${icon('grid',19)}</div>`:
        btn('scan','fast','高速翻片 · S','连翻','scan')+btn('zoom','zoom','查看细节 · Z','','zoomtoggle')}
      ${btn('info','info','照片信息 · I','','extra',`aria-pressed="${s.info}"`)}
      ${btn('focus',s.focus?'exit':'full','专注模式 · F','','extra')}
      ${btn('more','dots','更多操作与快捷键','','more','aria-haspopup="menu"')}
    </div>`;
  }
  function reviewActions(noKeys=false) {
    const cap = (t,k)=>t+(noKeys?'':kbd(k));
    return `<div class="review">
      ${btn('mark:1','star','星标 · P',cap('星标','P'),'pick')}
      ${btn('mark:2','cross','待删 · X',cap('待删','X'),'reject')}
      <i class="rule"></i>
      ${btn('delete','trash','删除 · Delete',noKeys?'删除':'','delete')}
    </div>`;
  }
  function nameBlock() {
    return `<div class="file"><strong data-file></strong><span class="type" data-pair></span></div>`;
  }
  function bar() {
    const name=s.design;
    return `<nav class="lab" aria-label="原型工具">
      <div class="labSide">${btn('home','layout','比较三套方案','方案总览','tohome')}<span class="safe">仅演示，不改动原片</span></div>
      <div class="switcher">${Object.entries(designs).map(([k,d],i)=>
        `<button type="button" data-do="design:${k}" aria-pressed="${name===k}" title="切换到${d.name} · ${i+1}"><b>${k.toUpperCase()}</b><span>${d.name}</span></button>`
      ).join('')}</div>
      <div class="labSide end">
        ${btn('scenes','play','直接体验一个场景','体验场景 '+icon('down',13),'sceneBtn','aria-haspopup="menu"')}
        ${btn('help','keyboard','快捷键 · ?','','keyHelp')}
        ${btn('reset','reset','重置全部演示数据','','resetDemo')}
      </div>
    </nav>`;
  }
  function board(){
    home=true;stopPlay();hidePop();clearModal();toast.hidden=true;
    document.body.className='overview';
    document.title='Xuan · 交互方案';
    root.innerHTML=`<div class="board">
      <header>${brand()}<i class="rule"></i><span>界面提案</span><div class="spacer"></div>
        <span class="safe">${icon('lock',14)} 独立演示，不会改动原片</span>
        ${btn('help','keyboard','快捷键 · ?','快捷键','keyHelp')}</header>
      <div class="boardMain">
        <div class="switchline"><h1>选片工作区</h1>
          <div class="scenes" aria-label="比较同一场景">${Object.entries(scenes).map(([k,v])=>btn('scene:'+k,'',v,v,'',`aria-pressed="${scene===k}"`)).join('')}</div>
        </div>
        <div class="variants">${Object.entries(designs).map(([d,o],j)=>`
          <button class="variant" data-do="open:${d}" type="button" aria-label="打开${o.name}">
            <span class="shot"><img alt="${o.name} · ${scenes[scene]}" src="${url('shots/'+d+'-'+(scene==='default'?(d==='b'?'default':o.start):scene)+'.jpg')}"></span>
            <span class="description"><span class="v-name"><i>${d.toUpperCase()}</i>${o.name}<span class="spacer"></span><span class="arrow">${icon('arrow',20)}</span></span>
            <span class="v-note">${o.note}</span></span>
          </button>`).join('')}</div>
        <footer><span>${kbd('1')} ${kbd('2')} ${kbd('3')} 切换方案</span><span>${kbd('←')} ${kbd('→')} 翻片</span><span>${kbd('P')} 星标</span><span>${kbd('X')} 待删</span><span>${kbd('G')} 网格</span><span>${kbd('Del')} 删除确认</span>
        <div class="spacer"></div>${btn('credits','photo','公开样片与演示数据','样片说明','credits')}</footer>
      </div></div>`;
  }

  function imageBox(p) {
    return `<span class="tileImage"><img src="${p.small}" draggable="false" alt="${p.alt}"><span class="badgemark"></span>
      <span class="refpin" title="参照">${icon('pin',13)}</span></span>`;
  }
  function tiles(grid) {
    return list.map(id=>{
      const p=data[id];
      return `<div class="tile" data-id="${id}" role="option" aria-label="${fileName(id)}，${p.alt}" aria-selected="false">
        ${imageBox(p)}
        ${grid?`<button type="button" class="box" data-do="toggle:${id}" aria-label="勾选 ${fileName(id)}">${icon('check',14)}</button>
        <div class="tileCaption"><span>${p.name}</span><span>${pairName(id)}</span></div>`
        :s.design==='c'?`<div class="seq">${p.index}</div>`:''}
      </div>`;
    }).join('');
  }
  function strip(side=false){
    if(!s.strip)return '';
    return `<aside class="rail ${side?'sideRail':'bottomRail'}">
      ${side?`<div class="railTitle"><span>照片索引</span><div class="count" data-count></div></div>`:''}
      <div class="film" role="listbox" aria-label="胶片索引，可拖动快览" tabindex="0">${tiles(false)}</div>
    </aside>`;
  }
  function lens(ref=false) {
    return `<div class="lens" data-pane="${ref?'ref':'live'}" aria-label="${ref?'参照图片':'当前图片'}" tabindex="0">
      <div class="pix"></div>
      <div class="zoomStatus"></div>
    </div>`;
  }
  function arrows() {
    return `<div class="edgeNav">${btn('prev','left','上一张 · 按住快速后退','','prev')+btn('next','right','下一张 · 按住快速前进','','next')}</div>`;
  }
  const hud = () => `<div class="quick" hidden><span class="ticker"></span><div data-count class="count"></div><button type="button" data-do="speed" data-quick title="切换连翻速度 · R"></button>${btn('scan','pause','暂停连翻 · S','','pause')}</div>`;
  const viewMetadata = ()=>`<div class="metadata" data-meta></div>`;
  const imageStage = ()=>`<div class="stage">${lens()}${arrows()}${hud()}<div class="statusMark"></div></div>`;
  const counter = ()=>`<div class="count" data-count></div>`;
  const pager = ()=>`<div class="pager">${btn('prev','left','上一张 · 按住快速后退')}${counter()}${btn('next','right','下一张 · 按住快速前进')}</div>`;
  function darkroom(){
    return `<section class="viewer darkProjector">
      ${imageStage()}
      <div class="details"><div class="detailsStart">${nameBlock()}${counter()}</div>
        ${reviewActions()}
        <div class="detailsEnd">${viewMetadata()}${btn('strip','strip','显示或隐藏胶片条 · T','','stripButton',`aria-pressed="${s.strip}"`)}</div>
      </div>${strip()}
    </section>`;
  }
  function lighttable(){
    return `<section class="viewer print">
      ${strip(true)}
      <div class="paper">
        <div class="paperBar">${btn('strip','side','显示或隐藏索引 · T','','stripButton',`aria-pressed="${s.strip}"`)}
           ${nameBlock()}<div class="spacer"></div>${viewMetadata()}</div>
        ${imageStage()}
        <div class="printFoot">${pager()}<div class="spacer"></div>${reviewActions(true)}</div>
      </div>
    </section>`;
  }
  function comparison() {
    const dual=s.view==='compare';
    return `<section class="viewer compare">
      <div class="dual ${dual?'both':'alone'}" style="--split:${s.split}%">
        ${dual?`<article class="reference">
          <header><span class="flag">${icon('pin',14)}参照</span><strong data-ref></strong><div class="spacer"></div>${btn('swap','swap','交换两张 · W','交换','swap')}</header>
          ${lens(true)}
        </article>
        <div class="splitter" role="separator" aria-label="调整两张图片的宽度" aria-orientation="vertical" tabindex="0"><span></span></div>`:''}
        <article class="candidate">
          <header>${dual?'<span class="flag">'+icon('photo',14)+'当前</span>':''}${nameBlock()}<div class="spacer"></div>${pager()}</header>
          ${imageStage()}
        </article>
      </div>
      <div class="compareFoot"><div class="leftActions">
        ${dual?btn('pin','pin','设为参照，再看下一张 · V','设为参照','pinMain')+
          btn('link',s.linked?'link':'unlink','同步两张图的缩放与移动','同步缩放','link',`aria-pressed="${s.linked}"`)
          :btn('mode:compare','compare','进入对照 · C','并排对照','pinMain')}
      </div>
      ${reviewActions()}
      <div class="rightActions">${viewMetadata()}${btn('strip','strip','显示或隐藏索引 · T','','stripButton',`aria-pressed="${s.strip}"`)}</div></div>${strip()}
    </section>`;
  }
  function gridView() {
    const c=s.design==='c', b=s.design==='b';
    return `<section class="contact ${c?'withPreview':''}">${b&&s.showLibrary?library():''}<div class="sheet">
      <div class="grid" role="listbox" aria-label="选片网格" aria-multiselectable="true" tabindex="0" style="--tile:${s.sizes[s.design]}px">${tiles(true)}</div>
      <div class="boxDrag" hidden></div>
      <div class="selection" hidden>
        <span class="selCount"></span>
        ${b?'<div class="mini"></div>':''}
        ${btn('all','checkbox','全选 · Ctrl + A','全选','selAll')}
        <i class="rule"></i>${reviewActions(true)}<i class="rule"></i>
        ${btn('clear','x','取消选择 · Esc','','selClear')}
      </div>
    </div>
    ${c?`<aside class="proof">
      <header>当前照片 ${counter()}</header>
      <button type="button" data-do="mode:view" class="proofImg" title="打开大图"><img alt=""></button>
      ${nameBlock()}${viewMetadata()}
      <div class="proofButtons">${btn('mode:compare','compare','与参照并排查看 · C','并排对照','pinMain')+btn('setRef','pin','固定当前位置为参照','固定参照')}</div>
      <div class="referenceMini"><img alt=""><div><div>${icon('pin',14)} 参照</div><strong data-ref></strong></div></div>
    </aside>`:''}</section>`;
  }

  function library(){
    const dirs=folders.map((name,i)=>{
      const group=data.filter(p=>s.bits[p.id]&&(!i||p.folder===i));
      const glyph=i&&group.length?`<img src="${group[0].small}" alt="">`:icon('folder',18);
      return `<button type="button" data-do="folder:${i}" aria-pressed="${i===s.folder}">${glyph}<span>${i?name:'所有文件夹'}</span><small>${group.length}</small></button>`;
    }).join('');
    return `<aside class="library"><h3>文件夹</h3><div class="albums">${dirs}</div>
      <hr><h3>选片</h3>${filters()}
      <div class="spacer"></div>${btn('batch','trash','清理当前范围内的待删照片 · Ctrl + Delete','清理待删','batch',itemsFor(2).length?'':'disabled')}
    </aside>`;
  }
  // Form justified rows with the full uncropped frame, including portrait shots.
  function fitPrints() {
    const grid=$('.vb .grid');
    if(!grid||!grid.clientWidth)return;
    const rules=getComputedStyle(grid),gap=parseFloat(rules.columnGap);
    const available=grid.clientWidth-parseFloat(rules.paddingLeft)-parseFloat(rules.paddingRight)-1;
    const cards=$$('.tile',grid);
    const target=constrain(s.sizes.b/1.46,Math.min(89,available/3),Math.max(95,available/2.5));
    let pos=0;
    while(pos<cards.length){
      let total=0,n=0,height=0;
      do{
        const ratio=data[list[pos+n]].ratio;
        const next=(available-gap*n-16*(n+1))/(total+ratio);
        if(n&&next<target&&Math.abs(next-target)>Math.abs(height-target))break;
        total+=ratio;n++;height=next;
      }while(pos+n<cards.length&&height>target);
      if(pos+n===cards.length)height=Math.min(height,target*1.2);
      for(let j=pos;j<pos+n;j++){
        const ratio=data[list[j]].ratio;
        cards[j].style.width=(16+height*ratio).toFixed(3)+'px';
        cards[j].style.setProperty('--ratio',ratio);
      }
      pos+=n;
    }
  }
  function verticalTarget(direction){
    const cards=$$('.grid .tile');
    const from=cards[list.indexOf(s.id)];
    if(!from)return;
    const listInDirection=cards.filter(el=>(el.offsetTop-from.offsetTop)*direction>2);
    const row=(direction===1?listInDirection[0]:listInDirection.at(-1))?.offsetTop;
    if(row==null)return;
    const center=el=>el.offsetLeft+el.offsetWidth/2;
    const dist=el=>Math.abs(center(el)-center(from));
    const near=listInDirection.filter(el=>Math.abs(el.offsetTop-row)<3).sort((a,b)=>dist(a)-dist(b))[0];
    return near?+near.dataset.id:undefined;
  }

  function header(){
    const b=s.design==='b', c=s.design==='c', grid=s.view==='grid';
    if(b&&grid)return `<header class="top bookTop">
      <div class="origin">${brand()}${btn('catalog','side','显示或隐藏文件夹','','catalogToggle',`aria-pressed="${s.showLibrary}"`)}</div>
      <div class="bookTitle">${folderPicker()}<small>${list.length} 张照片</small></div>
      <div class="spacer"></div>${btn('all','checkbox','全选 · Ctrl + A','全选','gridAll')}${modes()}<i class="rule"></i>${utility()}</header>
      <div class="smallSub">${filters()}<div class="spacer"></div>${btn('all','checkbox','全选 · Ctrl + A','全选')}</div>`;
    const folio=`<div class="origin">${brand()}<i class="rule"></i>${folderPicker()}</div>`;

    return `<header class="top">
      ${folio}${modes()}${utility()}
    </header>${grid||b?`<div class="sub">
      ${b?`<div class="folio"><b>${grid?'照片总览':'单张预览'}</b><small>${pad(list.length)} 张</small></div>`:''}
      ${filters()}
      <div class="spacer"></div>
      ${grid?btn('all','checkbox','选择当前列表全部照片 · Ctrl + A','全选','gridAll')+btn('batch','trash','处理全部待删照片 · Ctrl + Delete','清理待删','batch',''+(itemsFor(2).length?'':'disabled')):
        btn('auto','check','标记后自动跳转到下一张 · A','标记后前进','auto',`aria-pressed="${s.advancing}"`)}
    </div>`:''}`;
  }
  function emptyState(){
    return `<div class="empty">
      ${icon(s.filter===1?'star':s.filter===2?'cross':'photo',42)}
      <h2>${s.filter?'还没有'+markTypes[s.filter]+'照片':'这里没有照片'}</h2>
      ${s.filter?btn('filter:0','back','回到全部照片','全部照片','primary'):btn('reset','reset','还原演示相册','还原演示相册','primary')}
      ${stack.length?btn('undo','undo','撤销上一步','撤销上一步'):''}
    </div>`;
  }
  function render(align=true){
    if(home)return board();
    const old=$('.grid')?.scrollTop??0;
    hidePop();updateList();
    document.body.className='v'+s.design+(s.focus?' focus':'')+(s.view==='grid'?' isGrid':'');
    document.title='Xuan · '+designs[s.design].name+' · '+(s.view==='compare'?'并排对照':s.view==='grid'?'网格选片':'单张看图');
    const body=!list.length?emptyState():s.view==='grid'?gridView():s.design==='a'?darkroom():s.design==='b'?lighttable():comparison();
    root.innerHTML=`<section class="product">${header()}<div class="workarea">${body}${s.info&&list.length?infoPane():''}</div>
      ${s.focus?btn('focus','exit','退出专注模式 · Esc','','leaveFocus'):''}
      ${s.filter&&s.view!=='grid'&&s.design!=='b'?btn('filter:0','x','清除筛选','只看'+markTypes[s.filter]+' · '+list.length,'filterNotice'):''}
    </section>${bar()}`;
    fitPrints();
    if($('.grid')&&!align)$('.grid').scrollTop=old;
    sync(align);
  }

  function infoPane(){
    return `<aside class="infoPane"><header>照片信息${btn('info','x','关闭照片信息')}</header><div class="infoData"></div></aside>`;
  }
  function syncInfo(p) {
    const pane=$('.infoData');if(!pane)return;
    const meta=[['演示相机','Sony α6700'],['焦距',p.lens+' mm'],['光圈','ƒ / '+p.f],['曝光时间','1 / '+p.shutter+' s'],['感光度','ISO '+p.iso],['文件夹',folders[p.folder]]];
    if(s.bits[p.id]&1)meta.push(['RAW',p.raw.toFixed(1)+' MB']);
    if(s.bits[p.id]&2)meta.push(['JPEG',p.jpg.toFixed(1)+' MB']);
    pane.innerHTML=`<img src="${p.small}" alt="${p.alt}"><strong>${fileName(p.id)}</strong><dl>${meta.map(([k,v])=>'<dt>'+k+'</dt><dd>'+v+'</dd>').join('')}</dl>
      <div class="credit">摄影 · ${p.author.replaceAll('&','&amp;')}<br>图像来自 Unsplash，拍摄参数和文件信息为模拟数据。</div>${btn('credits','photo','查看样片来源','样片来源')}`;
  }

  // The full-size image never blanks the preview. An older decode cannot paint
  // into a pane after the visitor has moved on to a different shot.
  function warm(id) {
    if(id==null||id<0)return;
    if(cache.has(id))return cache.get(id);
    const img=new Image();
    img.decoding='async';img.draggable=false;img.alt=data[id].alt;
    const record={img,ready:false};
    cache.set(id,record);
    img.src=data[id].src;
    record.decode=img.decode().then(()=>{
      record.ready=true;
      $$('.pix[data-shot="'+id+'"]').forEach(el=>paint(el,id));
    }).catch(()=>{cache.delete(id)});
    return record;
  }
  function paint(el,id){
    if(id<0||!el)return;
    const record=warm(id);
    if(el.dataset.shot===String(id)&&el.dataset.quality===(record.ready?'large':'quick'))return;
    el.dataset.shot=id;
    if(record.ready){
      const img=record.img;
      el.replaceChildren(img);
      el.dataset.quality='large';
    } else {
      const img=new Image();
      img.src=data[id].small;img.alt=data[id].alt;img.draggable=false;
      el.replaceChildren(img);
      el.dataset.quality='quick';
    }
  }
  function preload(){
    const at=list.indexOf(s.id);
    let ids=new Set([s.id,s.ref]);
    for(let gap=1;gap<=4;gap++)for(const dir of [1,-1])ids.add(list[at+dir*gap]);
    for(const i of ids)if(i!=null&&i>=0)warm(i);
    for(const id of cache.keys())if(!ids.has(id)&&cache.size>12)cache.delete(id);
  }
  function syncTiles(reveal=true){
    const grid=$('.grid'), film=$('.film'), wrap=grid||film;
    if(!wrap)return;
    const focus=wrap.querySelector('[data-id="'+s.id+'"]');
    $$('.tile',wrap).forEach(tile=>{
      const id=+tile.dataset.id,flag=s.marks[id],active=s.id===id, chosen=grid?s.choice.has(id):active;
      tile.classList.toggle('active',active);
      tile.classList.toggle('chosen',chosen);
      tile.classList.toggle('pinned',s.design==='c'&&s.ref===id&&(grid||s.view==='compare'));
      tile.classList.toggle('starred',flag===1);
      tile.classList.toggle('rejected',flag===2);
      tile.setAttribute('aria-selected',String(chosen));
      const status=$('.badgemark',tile);
      if(status.dataset.mark!==String(flag)){
        status.innerHTML=flag===1?icon('star',13,true):flag===2?icon('x',13):'';
        status.dataset.mark=flag;
      }
      $('.box',tile)?.setAttribute('aria-pressed',String(chosen));
    });
    if(focus&&reveal&&drag?.type!=='scrub'){
      const r=focus.getBoundingClientRect(),v=wrap.getBoundingClientRect();
      const vertical=grid||$('.sideRail');
      if(vertical){
        const pad=grid&&s.choice.size?82:6;
        if(r.top<v.top+3)wrap.scrollTop+=r.top-v.top-6;
        else if(r.bottom>v.bottom-pad)wrap.scrollTop+=r.bottom-v.bottom+pad;
      }else{
        if(r.left<v.left+4||r.right>v.right-4)wrap.scrollLeft+=(r.x+r.width/2)-(v.x+v.width/2);
      }
    }
  }
  function sync(reveal=true){
    if(home)return;
    const p=data[s.id], ids=selected(),sel=$('.selection'),grid=s.view==='grid';
    $$('[data-count]').forEach(el=>el.innerHTML=countText());
    $$('.filter b').forEach(el=>el.textContent=itemsFor(+el.closest('.filter').dataset.do.split(':')[1]).length);
    $$('.batch').forEach(el=>el.disabled=!itemsFor(2).length);
    $$('.tools .btn:not(.more,.extra)').forEach(el=>el.disabled=!p);
    if(!p)return;
    if(sel){
      sel.hidden=!ids.length;
      $('.selCount',sel).innerHTML='已选 <b>'+ids.length+'</b> 张';
      const mini=$('.mini',sel);
      if(mini)mini.innerHTML=ids.slice(0,4).map(id=>'<img src="'+data[id].small+'" alt="">').join('');
    }
    $$('.review .btn').forEach(el=>{
      const n=+el.dataset.do.split(':')[1];
      if(n)el.setAttribute('aria-pressed',String(ids.length>0&&ids.every(i=>s.marks[i]===n)));
      el.disabled=!ids.length;
    });
    $$('[data-file]').forEach(el=>el.textContent=fileName(s.id));
    $$('[data-pair]').forEach(el=>el.textContent=pairName(s.id));
    $$('[data-meta]').forEach(el=>el.innerHTML=`<span>${p.lens} mm</span><span>ƒ/${p.f}</span><span>1/${p.shutter} s</span><span>ISO ${p.iso}</span>`);
    const ref=data[s.ref];
    $$('[data-ref]').forEach(el=>el.textContent=ref?fileName(ref.id):'');
    const proof=$('.proofImg img');
    if(proof){
      proof.src=p.src;proof.alt=p.alt;
      $('.referenceMini').hidden=!ref;
      if(ref)$('.referenceMini img').src=ref.small;
      $('.proof .pinMain').disabled=!ref;
    }
    const stateMark=$('.statusMark'), flag=s.marks[s.id];
    if(stateMark){
      stateMark.hidden=!flag;
      stateMark.className='statusMark '+(flag===1?'picked':'discarded');
      stateMark.innerHTML=flag?icon(flag===1?'star':'x',15,flag===1)+markTypes[flag]:'';
    }
    if(!grid) {
      const r=$('[data-pane=ref] .pix'),live=$('[data-pane=live] .pix');
      if(ref&&r)paint(r,s.ref);
      paint(live,s.id);preload();transform();
      $$('[data-do="prev"]').forEach(b=>b.disabled=nextId(-1)==null);
      $$('[data-do="next"]').forEach(b=>b.disabled=nextId(1)==null);
      $$('.scan').forEach(b=>b.disabled=list.length<2);
      if($('.pinMain'))$('.pinMain').disabled=!ref;
    }
    syncTiles(reveal);
    syncInfo(p);
    syncPlay();
  }
  function transform(){
    $$('.lens').forEach(lens=>{
      const ref=lens.dataset.pane==='ref';
      const layer=$('.pix',lens);
      const useRef=ref&&!s.linked;
      const x=useRef?s.rx:s.x, y=useRef?s.ry:s.y;
      const scale=useRef?(s.rscale||1):s.scale;
      layer.style.transform='translate('+x*100+'%,'+y*100+'%) scale('+scale+')';
      lens.classList.toggle('magnified',scale>1);
      const z=$('.zoomStatus',lens);
      z.hidden=scale===1;z.textContent=scale.toFixed(1)+'×';
    });
    $('.zoomtoggle')?.setAttribute('aria-pressed',String(s.scale>1));
  }
  function zoomTo(scale,point=null,ref=false){
    if(s.view==='grid'||!list.length)return;
    const separate=ref&&!s.linked;
    const prev=separate?(s.rscale||1):s.scale;
    scale=constrain(scale,1,5);
    if(scale<1.02)scale=1;
    const bound=(scale-1)*.5;
    const lens=$(ref?'[data-pane=ref]':'[data-pane=live]');
    if(!lens)return;
    const r=lens.getBoundingClientRect();
    const cx=point?(point.clientX-r.left)/r.width-.5:0;
    const cy=point?(point.clientY-r.top)/r.height-.5:0;
    let x=constrain(((separate?s.rx:s.x)-cx)*scale/prev+cx,-bound,bound);
    let y=constrain(((separate?s.ry:s.y)-cy)*scale/prev+cy,-bound,bound);
    if(separate){s.rx=x;s.ry=y;s.rscale=scale}
    else{s.x=x;s.y=y;s.scale=scale}
    transform();
  }
  function nextId(delta,wrap=false) {
    let pos=list.indexOf(s.id)+delta;
    if(wrap)pos=(pos+list.length)%list.length;
    if(s.view==='compare'&&list[pos]===s.ref){
      pos+=Math.sign(delta);
      if(wrap)pos=(pos+list.length)%list.length;
    }
    return list[pos]===s.id?undefined:list[pos];
  }
  function moveTo(id,fast=false){
    if(id==null||id<0||!list.includes(id)||id===s.id)return false;
    const now=performance.now();
    if(id===s.ref&&s.view==='compare')return false;
    s.id=id;s.anchor=id;
    if(s.view!=='compare')resetZoom();
    if(s.view==='grid')s.choice.clear();
    sync();
    if(!s.playing&&(fast||now-lastFlip<190))quickPulse();
    lastFlip=now;
    return true;
  }
  function step(delta,fast=false,wrap=false) {
    const id=nextId(delta,wrap);
    return moveTo(id,fast);
  }
  function quickPulse(){
    const q=$('.quick'); if(!q)return;
    clearTimeout(hudTimer);
    q.hidden=false;
    const speed=$('[data-quick]',q);
    speed.disabled=!s.playing;
    const label=s.playing?s.speed+' 张/秒':'连翻';
    if(speed.textContent!==label)speed.textContent=label;
    $('.pause',q).hidden=!s.playing;
    if(!s.playing)hudTimer=setTimeout(()=>q.hidden=true,550);
  }
  function syncPlay(){
    const b=$('.scan');
    if(b){
      const label=s.playing?'暂停':'连翻';
      b.innerHTML=icon(s.playing?'pause':'fast',17)+'<span>'+label+'</span>';
      b.setAttribute('aria-pressed',String(s.playing));
      b.title=s.playing?'暂停连翻 · S':'高速翻片 · S';b.setAttribute('aria-label',b.title);
    }
    if(s.playing)quickPulse();
  }
  function stopPlay(){
    clearInterval(playingTimer);s.playing=false;clearTimeout(hudTimer);
    const q=$('.quick');if(q)q.hidden=true;
    syncPlay();
  }
  function runTimer(){
    clearInterval(playingTimer);
    playingTimer=setInterval(()=>{if(!step(1,true,true))stopPlay()},1000/s.speed);
  }
  function play(){
    if(s.playing)return stopPlay();
    if(s.view==='grid')setMode(s.design==='c'?'compare':'view');
    if(nextId(1,true)==null)return notify('当前范围内没有其他照片');
    s.playing=true;syncPlay();
    runTimer();
  }

  function setMode(mode) {
    stopPlay();hidePop();resetZoom();
    if(mode==='compare'&&s.design!=='c')return;
    if(mode==='compare'&&folderList.length<2)return notify('至少需要两张照片才能对照');
    if(mode==='compare'&&s.view==='grid'&&s.choice.size===2){
      const [a,b]=s.choice;s.ref=a;s.id=b;
    }
    if(s.view!==mode)s.choice.clear();
    s.view=mode;s.anchor=s.id;render();
  }
  function undo(){
    stopPlay(); const prev=stack.pop();
    if(!prev)return notify('没有可撤销的操作');
    Object.assign(s,prev,{choice:new Set(prev.choice)});
    if(s.design!=='c'&&s.view==='compare')s.view='view';
    resetZoom();render();notify('已撤销上一步');
  }
  function range(id){
    const a=Math.max(0,list.indexOf(s.anchor)),b=list.indexOf(id);
    return list.slice(Math.min(a,b),Math.max(a,b)+1);
  }
  function choose(id,mod={},reveal=false){
    if(!list.includes(id))return;
    stopPlay();
    const multi=mod.ctrlKey||mod.metaKey;
    if(mod.shiftKey){
      s.choice=new Set([...(multi?s.choice:[]),...range(id)]);
    }else{
      if(multi){
        if(s.choice.has(id))s.choice.delete(id);else s.choice.add(id);
      }else s.choice=new Set([id]);
      s.anchor=id;
    }
    s.id=id;sync(reveal);say('已选 '+s.choice.size+' 张');
  }
  function doMark(flag) {
    stopPlay();
    const ids=selected();if(!ids.length)return notify(s.view==='grid'?'请先选择照片':'当前没有照片');
    const reset=ids.every(id=>s.marks[id]===flag);
    if(!flag&&reset)return;
    save();
    ids.forEach(id=>s.marks[id]=reset?0:flag);
    const txt=(reset||!flag)?'已清除标记':flag===1?'已加星标':'已标为待删';
    if(s.filter)render(false);
    else if(!reset&&flag&&s.advancing&&s.view!=='grid'){
      if(!step(1))sync(false);
    }else sync(false);
    if(ids.length>1||s.view==='grid'||s.advancing||s.filter)notify(txt+' · '+ids.length+' 张',true);
    else say(txt);
  }
  function filterBy(f){
    stopPlay();s.choice.clear();s.filter=f;resetZoom();render();
  }
  function pinPhoto(){
    const old=s.id;
    if(folderList.length<2||old<0)return notify('至少需要两张照片');
    const pos=list.indexOf(old);
    s.ref=old;s.id=list[pos+1]??list[pos-1]??folderList.find(i=>i!==old);
    if(!list.includes(s.id))s.filter=0;
    s.anchor=s.id;s.choice.clear();syncOrRender();
    notify(data[old].name+' 已设为参照');
  }
  function syncOrRender(){resetZoom();render()}
  function hidePop(){pop.hidden=true;pop.innerHTML=''}
  function menu(kind,el){
    stopPlay();
    if(!pop.hidden&&pop.dataset.kind===kind)return hidePop();
    pop.dataset.kind=kind;
    const row=(a,g,t,state='',on=false,disabled=false)=>btn(a,g,t,`<span>${t}</span><small>${on?icon('check',16):state}</small>`,'menuRow',disabled?'disabled':'');
    let content='';
    if(kind==='folder'){
      content='<small class="legend">演示文件夹</small>'+folders.map((f,i)=>row('folder:'+i,i?'folder':'photo',f,i?'':'2 个文件夹',s.folder===i)).join('');
      content+='<hr><small class="legend">按标记筛选</small>';
      content+=markTypes.map((t,i)=>row('filter:'+i,['photo','star','cross'][i],t+' · '+itemsFor(i).length,'',s.filter===i)).join('');
    }else if(kind==='scenes'){
      content='<small class="legend">体验场景</small>'+Object.entries(scenes).slice(1).map(([v,n],i)=>row('demo:'+v,['photo','fast','grid','trash'][i],n)).join('')+'<hr><small class="legend">仅使用演示照片</small>';
    }else{
      content=row('auto','check','标记后自动前进','A',s.advancing)+
        row('speed','fast','连翻速度',s.speed+' 张/秒')+
        row('info','info','照片信息','I',s.info)+row('focus','full','专注模式','F',s.focus)+
        '<hr>'+row('undo','undo','撤销上一步','Ctrl Z',false,!stack.length)+
        row('unmark','x','清除照片标记','U',false,!selected().length)+
        row('batch','trash','清理待删照片','Ctrl Del',false,!itemsFor(2).length)+
        '<hr>'+row('help','keyboard','快捷键','?')+row('credits','photo','样片说明');
    }
    pop.innerHTML=content;pop.hidden=false;
    const r=el.getBoundingClientRect(),w=pop.offsetWidth,h=pop.offsetHeight;
    pop.style.left=constrain(kind==='folder'?r.left:r.right-w,8,innerWidth-w-8)+'px';
    pop.style.top=constrain(r.top>innerHeight/2?r.top-h-6:r.bottom+6,6,innerHeight-h-6)+'px';
    if(document.activeElement===el)$('button:not(:disabled)',pop)?.focus({preventScroll:true});
  }
  function clearModal(){
    if(panel.open)panel.close();
    pending=null;panel.innerHTML='';
  }
  function modal(html,what){
    stopPlay();stopHeld();hidePop();toast.hidden=true;
    panel.className=what;panel.innerHTML=html;
    if(!panel.open)panel.showModal();
    ($('footer [data-do="cancel"]',panel)||$('[data-do="cancel"]',panel)||$('button',panel))?.focus({preventScroll:true});
  }
  function help(){
    const keys=[
      ['上一张 / 下一张','← →'],['快速连翻或暂停','S'],['单张 / 网格','G'],['打开所选照片','Enter'],
      ['星标','P / 空格'],['标为待删','X'],['清除标记','U'],['标记后自动前进','A'],
      ['删除当前或所选','Del'],['清理当前范围内的待删照片','Ctrl Del'],['撤销标记或删除','Ctrl Z'],['取消选择或返回','Esc'],
      ['网格全选','Ctrl A'],['连续选择','Shift 单击'],['逐张增减选择','Ctrl 单击'],['放大 / 适应','Z'],
      ['照片信息','I'],['专注模式','F'],['隐藏或显示索引','T'],['切换方案','1  2  3'],
      ['对照版切换双图','C'],['对照版设为参照','V'],['对照版交换两图','W'],['切换连翻速度','R']
    ];
    modal(`<header><h2 id="modal-title">快捷键</h2>${btn('cancel','x','关闭')}</header>
      <div class="keys">${keys.map(([n,k])=>`<div><span>${n}</span>${kbd(k)}</div>`).join('')}</div>
      <p>按住方向键或拖动底片栏快速翻片。连翻时点速度可切换每秒 3、6、12 张。按住右键临时放大，滚轮缩放，拖动平移。网格支持框选。</p>`,'shortcuts');
  }
  function credits(){
    modal(`<header><h2 id="modal-title">样片说明</h2>${btn('cancel','x','关闭')}</header>
      <p>样片来自 Unsplash。文件名、RAW 配对、文件大小与相机参数为模拟数据。标记和删除只保留在当前页面，刷新即可复原。</p>
      <div class="authors">${data.map(p=>`<a href="https://unsplash.com/photos/${p.source}" target="_blank" rel="noopener noreferrer"><img alt="" src="${p.small}"><span>${p.author.replaceAll('&','&amp;')}<small>${p.name}</small></span>${icon('arrow',14)}</a>`).join('')}</div>`,'creditsModal');
  }
  function confirmDelete(rejects=false){
    const ids=rejects?itemsFor(2):selected();
    if(!ids.length)return notify(rejects?'当前范围没有待删照片':'请先在网格选择照片');
    pending={ids:[...ids],mask:3,rejects};
    const name=s.design==='b'?'核对删除清单':s.design==='c'?'确认移除':'移到回收站？';
    modal(`<header><div class="dangerIcon">${icon('trash',20)}</div>
      <h2 id="modal-title">${name}</h2>${btn('cancel','x','关闭确认框')}</header>
      <div class="deleteBody">
        <div class="deletePreview"></div>
        <div class="deleteSide">
          <h3 class="deleteCount" aria-live="polite"></h3>
          <div class="deleteStats"></div>
          <fieldset><legend>要删除的文件</legend>
            <div class="maskOptions">${[[3,'全部文件'],[1,'仅 RAW'],[2,'仅 JPG']].map(([m,t])=>`<button type="button" data-do="mask:${m}" aria-pressed="${m===3}" ${!ids.some(i=>s.bits[i]&m)?'disabled':''}>${t}</button>`).join('')}</div>
          </fieldset>
          <div class="alert" hidden></div>
          <p class="demoNote">${icon('lock',14)}演示操作，不会删除磁盘上的文件。</p>
        </div>
      </div>
      <footer>${btn('cancel','','取消','取消','cancel')}${btn('commit','trash','确认模拟删除','移到回收站','danger')}</footer>`,'deletion');
    refreshDelete();
  }
  function refreshDelete(){
    if(!pending)return;
    const {ids,mask,rejects}=pending;
    const take=ids.filter(id=>s.bits[id]&mask);
    const count=bit=>take.filter(id=>s.bits[id]&mask&bit).length;
    const arw=count(1),jpg=count(2),stars=take.filter(id=>s.marks[id]===1).length;
    const size=take.reduce((n,id)=>n+totalSize(id,s.bits[id]&mask),0);
    const groups=new Set(take.map(i=>data[i].folder));
    const n=s.design==='b'?take.length:Math.min(5,take.length);
    $('.deletePreview',panel).innerHTML=take.slice(0,n).map((id,j)=>`<div class="deleteThumb"><img alt="${fileName(id)}" src="${data[id].small}">
      ${s.design==='b'?`<span>${data[id].name}<small>${folders[data[id].folder]} · ${['','RAW','JPG','RAW + JPG'][s.bits[id]&mask]}</small></span>`:''}
      ${s.marks[id]===1?icon('star',14,true):''}${j===n-1&&n<take.length?'<b>+'+(take.length-n+1)+'</b>':''}</div>`).join('');
    $('.deleteCount',panel).textContent=(rejects?'待删 ':'')+take.length+' 张照片 · '+(arw+jpg)+' 个文件';
    const sizeText=size>=1024?(size/1024).toFixed(2)+' GB':size.toFixed(1)+' MB';
    $('.deleteStats',panel).innerHTML=[arw?arw+' 个 RAW':'',jpg?jpg+' 个 JPG':'',sizeText].filter(Boolean).join(' · ')+
      '<br>'+(groups.size===1?folders[[...groups][0]]:groups.size+' 个文件夹')+(take.length===1?' / '+data[take[0]].name:'')+
      (mask!==3&&take.some(i=>s.bits[i]&~mask)?' · 保留配对的 '+(mask===1?'JPG':'RAW'):'');
    const warn=$('.alert',panel);
    warn.hidden=!stars;warn.innerHTML=icon('star',15,true)+'包含 '+stars+' 张星标照片，请核对。';
    $$('.maskOptions button',panel).forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.do==='mask:'+mask)));
    $('.danger',panel).disabled=!take.length;
  }
  function commitDelete(){
    if(!pending)return;
    const op=pending;save();
    let files=0;
    op.ids.forEach(id=>{
      const m=s.bits[id]&op.mask;
      files+=(m&1?1:0)+(m&2?1:0);
      s.bits[id]&=~op.mask;
      if(!s.bits[id])s.marks[id]=0;
    });
    clearModal();s.choice.clear();resetZoom();render();
    notify('已模拟移除 '+files+' 个文件',true);
  }

  function enter(design,scenario='default',keep=false){
    stopPlay();stopHeld();hidePop();clearModal();toast.hidden=true;
    const fromGrid=s.view==='grid';

    home=false;s.design=design;
    s.focus=false;s.info=false;s.strip=true;resetZoom();
    if(keep){
      s.view=fromGrid?'grid':design==='c'?'compare':'view';
    }else{
      s.view=scenario==='default'?designs[design].start:scenario==='fast'?(design==='c'?'compare':'view'):scenario==='delete'?'grid':scenario;
      if(!oneOf(['grid','view','compare'],s.view))s.view=designs[design].start;
      if(scenario!=='default'){s.folder=0;s.filter=0}
    }
    updateList();
    if(!s.bits.some(Boolean)&&!keep){
      const v=s.view;s=fresh();s.design=design;s.view=v;stack=[];updateList();
    }
    if(!keep && (scenario==='grid'||scenario==='delete')){
      if(!s.choice.size){
        const index=Math.min(Math.max(0,list.indexOf(s.id)-1),Math.max(0,list.length-3));
        s.choice=new Set(list.slice(index,index+3));
      }
    } else if(s.view!=='grid')s.choice.clear();
    render();
    if(scenario==='delete'&&!keep)confirmDelete();
    if(scenario==='fast'&&!keep)play();
  }
  function action(name,el) {
    const [op,arg]=name.split(':'), n=+arg;
    if(!oneOf(['scenes','folder','more'],op)||arg!==undefined)hidePop();
    switch(op){
      case 'open':return enter(arg,scene);
      case 'design':return enter(arg,'default',true);
      case 'home': return board();
      case 'scene':scene=arg;return board();
      case 'demo':return enter(s.design,arg);
      case 'reset':{
        const d=s.design,v=s.view;
        s=fresh();s.design=d;s.view=v;stack=[];list=[];
        enter(d,v);if(v==='grid'){s.choice.clear();sync()}
        return notify('已还原演示相册');
      }
      case 'cancel':return clearModal();
      case 'mask':if(pending){pending.mask=n;refreshDelete()}return;
      case 'commit':return commitDelete();
      case 'credits':return credits();
      case 'help':return help();
      case 'more':case 'scenes':return menu(op,el);
      case 'folder':if(arg===undefined)return menu(op,el);
        s.folder=n;filterBy(0);return;
      case 'filter':return filterBy(n);
      case 'mode':return setMode(arg);
      case 'prev':case 'next':stopPlay();return step(op==='prev'?-1:1);
      case 'mark':return doMark(n);
      case 'unmark':return doMark(0);
      case 'undo':return undo();
      case 'delete':return confirmDelete();
      case 'batch':return confirmDelete(true);
      case 'catalog':s.showLibrary=!s.showLibrary;return render();
      case 'all':s.choice=new Set(list);return sync(false);
      case 'clear':s.choice.clear();return sync(false);
      case 'toggle':return choose(n,{ctrlKey:true});
      case 'auto':s.advancing=!s.advancing;render(false);return notify(s.advancing?'标记后自动前进':'标记后停留在当前照片');
      case 'speed':
        s.speed=({3:6,6:12,12:3})[s.speed];
        if(s.playing){runTimer();return quickPulse()}
        return notify('连翻速度 · 每秒 '+s.speed+' 张');
      case 'scan':return play();
      case 'strip':s.strip=!s.strip;return render();
      case 'focus':s.focus=!s.focus;return render();
      case 'info':s.info=!s.info;return render();
      case 'zoom':stopPlay();return zoomTo(s.scale>1?1:2);
      case 'pin':case 'setRef':stopPlay();return pinPhoto();
      case 'swap':
        if(s.ref<0)return;
        stopPlay();
        [s.ref,s.id]=[s.id,s.ref];
        if(!list.includes(s.id))s.filter=0;
        return syncOrRender();
      case 'link':s.linked=!s.linked;
        s.rx=s.x;s.ry=s.y;s.rscale=s.scale;render(false);return;
    }
  }
  function stopHeld(){
    if(!held)return;
    clearTimeout(held.delay);clearInterval(held.timer);held=null;
  }
  let suppressClick=false;
  document.addEventListener('click',e=>{
    if(suppressClick&&e.detail>0){suppressClick=false;e.preventDefault();return}
    if(e.target===panel){
      const r=panel.getBoundingClientRect();
      if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)clearModal();
      return;
    }
    const b=e.target.closest('[data-do]');
    if(b&&!b.disabled){
      if(panel.open&&!panel.contains(b))return;
      action(b.dataset.do,b);return;
    }
    hidePop();
    const tile=e.target.closest('.tile');
    if(tile && tile.closest('.grid')&&e.detail<2)choose(+tile.dataset.id,e);
    else if(e.target.matches('.grid')&&!e.ctrlKey&&!e.shiftKey){s.choice.clear();sync(false)}
    else if(e.target.closest('.lens')&&s.playing)stopPlay();
  });
  document.addEventListener('dblclick',e=>{
    if(e.target.closest('button')||panel.open||home)return;
    const tile=e.target.closest('.grid .tile'), lens=e.target.closest('.lens');
    if(tile){s.id=+tile.dataset.id;setMode('view')}
    if(lens){
      stopPlay();
      const ref=lens.dataset.pane==='ref',k=ref&&!s.linked?(s.rscale||1):s.scale;
      zoomTo(k>1?1:2,e,ref);
    }
    if(e.target.closest('.splitter')){s.split=50;$('.dual').style.setProperty('--split','50%')}
  });
  function adjust(key){
    if(s.view!=='grid')return;
    const sz=$('#size');if(!sz)return;
    if(key)sz.value=String(+sz.value+key);
    s.sizes[s.design]=+sz.value;
    $('.grid')?.style.setProperty('--tile',sz.value+'px');
    fitPrints();syncTiles();
  }
  document.addEventListener('input',e=>{if(e.target.id==='size')adjust(0)});
  function resizeCompare(n){
    s.split=constrain(n,30,70);
    $('.dual')?.style.setProperty('--split',s.split+'%');
  }
  let tabNavigation=false;
  function keyPress(e) {
    if(e.key==='Tab')tabNavigation=true;
    const mod=e.ctrlKey||e.metaKey, k=e.key.toLowerCase();
    if(e.altKey||e.isComposing)return;
    if(panel.open){
      if(k==='escape'){e.preventDefault();clearModal()}
      return;
    }
    if(!pop.hidden&&k==='escape'){
      e.preventDefault();
      const trigger=$('[data-do="'+pop.dataset.kind+'"]');
      hidePop();trigger?.focus({preventScroll:true});return;
    }
    if(!pop.hidden&&['arrowup','arrowdown','home','end'].includes(k)){
      e.preventDefault();
      const options=$$('button:not(:disabled)',pop);
      const pos=options.indexOf(document.activeElement);
      const n=k==='home'?0:k==='end'?options.length-1:pos+(k==='arrowdown'?1:-1);
      options[(n+options.length)%options.length]?.focus();
      return;
    }
    if(e.target.type==='range'&&k.startsWith('arrow'))return;
    if(e.target.matches?.('.splitter')&&(k==='arrowleft'||k==='arrowright')){
      e.preventDefault();return resizeCompare(s.split+(k==='arrowright'?4:-4));
    }
    if((k==='enter'||k===' ')&&e.target.matches?.('button')&&(!pop.hidden||tabNavigation||home))return;
    if(k==='?'||k==='f1'){e.preventDefault();return help()}
    if(!mod&&['1','2','3'].includes(k)){
      e.preventDefault();
      return enter(['a','b','c'][+k-1],home?scene:'default',!home);
    }
    if(home)return;
    if(k==='escape'){
      e.preventDefault();
      if(s.playing)return stopPlay();
      if(s.info)return action('info');
      if(s.scale>1||s.rscale>1){resetZoom();return transform()}
      if(s.choice.size)return action('clear');
      if(s.focus)return action('focus');
      if(s.view==='grid')return setMode(s.design==='c'?'compare':'view');
      return board();
    }
    if(mod) {
      if(k==='z'){e.preventDefault();return undo()}
      if(k==='delete'){e.preventDefault();return confirmDelete(true)}
      if(k==='a'||k==='d'){if(s.view==='grid'){e.preventDefault();action(k==='a'?'all':'clear')}return}
      if(['1','2','3'].includes(k)){e.preventDefault();return filterBy(+k-1)}
      return;
    }
    const grid=s.view==='grid';
    if(['arrowleft','arrowright','arrowup','arrowdown','home','end','pageup','pagedown'].includes(k)){
      e.preventDefault();hidePop();stopPlay();if(!list.length)return;
      if(grid&&(k==='arrowup'||k==='arrowdown')) {
        const adjacent=verticalTarget(k==='arrowdown'?1:-1);
        if(adjacent!=null)choose(adjacent,e,true);
        return;
      }
      const row=1;
      let delta={arrowleft:-1,arrowright:1,arrowup:-row,arrowdown:row,pageup:-10,pagedown:10,home:-list.length,end:list.length}[k];
      const to=constrain(list.indexOf(s.id)+delta,0,list.length-1);
      if(grid)return choose(list[to],e,true);
      if(oneOf(['home','end','pageup','pagedown'],k)){
        if(s.view==='compare'&&list[to]===s.ref){
          const dir=Math.sign(delta);
          return moveTo(list[to+dir]??list[to-dir],e.repeat);
        }
        return moveTo(list[to],e.repeat);
      }
      return step(delta,e.repeat);
    }
    if(e.repeat){if(k===' ')e.preventDefault();return}
    const acts={'g':grid?'mode:view':'mode:grid','p':'mark:1',' ':'mark:1','x':'mark:2','u':'unmark',
      'a':'auto','i':'info','s':'scan','r':'speed','f':'focus','t':'strip','z':'zoom','delete':'delete'};
    if(k==='enter'&&grid)acts[k]='mode:view';
    if(s.design==='c'){
      acts.c=s.view==='compare'?'mode:view':'mode:compare';
      if(s.view==='compare'){acts.v='pin';acts.w='swap'}
    }
    if(acts[k]){e.preventDefault();tabNavigation=false;action(acts[k])}
  }
  document.addEventListener('keydown',keyPress);
  document.addEventListener('contextmenu',e=>{
    if(e.target.closest('.lens,.film,.grid'))e.preventDefault();
  });
  let lastWheel=0;
  document.addEventListener('wheel',e=>{
    if(home||panel.open||!pop.hidden)return;
    const film=e.target.closest('.film'), lens=e.target.closest('.lens');
    if(e.ctrlKey&&e.target.closest('.grid')){e.preventDefault();return adjust(e.deltaY>0?-15:15)}
    if(film&&film.closest('.sideRail')&&!e.shiftKey)return;
    if(film&&Math.abs(e.deltaX)>Math.abs(e.deltaY))return;
    if((e.shiftKey&&(film||lens))||film){
      e.preventDefault();
      if(performance.now()-lastWheel>34){
        stopPlay();step(Math.sign(e.deltaY||e.deltaX),true);lastWheel=performance.now();
      }
    }else if(lens){
      e.preventDefault();stopPlay();
      const ref=lens.dataset.pane==='ref';
      const scale=ref&&!s.linked?(s.rscale||1):s.scale;
      zoomTo(scale*Math.exp(-constrain(e.deltaY,-120,120)*.0028),e,ref);
    }
  },{passive:false});

  function scrub(x,y){
    if(!drag?.wrap)return;
    const r=drag.wrap.getBoundingClientRect();
    const target=document.elementFromPoint(constrain(x,r.left+1,r.right-1),constrain(y,r.top+1,r.bottom-1))?.closest('.film .tile');
    if(target&&drag.wrap.contains(target))moveTo(+target.dataset.id,true);
  }
  // Keep the pointer over the same position while more thumbnails scroll into reach.
  function autoScroll(frame){
    const d=drag;
    if(!d||!d.wrap.isConnected||!d.scrolling)return;
    const elapsed=constrain(frame-d.lastFrame,0,42);
    d.lastFrame=frame;
    const key=d.vertical?'scrollTop':'scrollLeft';
    const old=d.wrap[key];
    d.wrap[key]+=elapsed*d.velocity;
    if(d.wrap[key]!==old){
      if(d.type==='scrub')scrub(d.px,d.py);
      else dragBox(d.px,d.py);
    }
    if(d.wrap[key]===old&&elapsed>=5){d.scrolling=false;return}
    d.frame=requestAnimationFrame(autoScroll);
  }
  function followEdge(x,y,r){
    const d=drag;
    d.vertical=d.type==='select'||!!d.wrap.closest('.sideRail');
    d.px=x;d.py=y;
    const pos=d.vertical?y:x;
    const a=d.vertical?r.top:r.left,b=d.vertical?r.bottom:r.right;
    const pad=Math.min(48,(b-a)*.16);
    d.velocity=constrain((pos-a-pad)/pad,-1,0)+constrain((pos-b+pad)/pad,0,1);
    if(!d.velocity){
      if(d.scrolling)cancelAnimationFrame(d.frame);
      d.scrolling=false;
    }else if(!d.scrolling){
      d.scrolling=true;d.lastFrame=performance.now();
      d.frame=requestAnimationFrame(autoScroll);
    }
  }
  function dragBox(x,y){
    if(!drag||drag.type!=='select')return;
    const g=drag.wrap,b=g.getBoundingClientRect();
    const left=constrain(Math.min(drag.x,x),b.left,b.right);
    const top=constrain(Math.min(drag.y+drag.scroll-g.scrollTop,y),b.top,b.bottom);
    const w=Math.min(b.right,Math.max(drag.x,x))-left;
    const h=Math.min(b.bottom,Math.max(drag.y+drag.scroll-g.scrollTop,y))-top;
    const rect=$('.boxDrag');
    rect.hidden=false;
    Object.assign(rect.style,{left:left+'px',top:top+'px',width:w+'px',height:h+'px'});
    const ids=new Set(drag.base);
    $$('.tile',g).forEach(el=>{
      const r=el.getBoundingClientRect();
      if(r.right>=left&&r.left<=left+w&&r.bottom>=top&&r.top<=top+h)ids.add(+el.dataset.id);
    });
    s.choice=ids;if(ids.size)s.id=[...ids].at(-1);
    sync(false);
  }
  document.addEventListener('pointerdown',e=>{
    tabNavigation=false;suppressClick=false;
    const target=e.target;
    const b=target.closest('button');
    if(!pop.contains(target)&&!['scenes','more','folder'].includes(b?.dataset.do))hidePop();
    if(home||panel.open||!e.isPrimary)return;
    const x=e.clientX,y=e.clientY;
    const film=target.closest('.film'),lens=target.closest('.lens'),g=target.closest('.grid');
    // Freeze the frame on press so a long click cannot mark the next image.
    if(s.playing&&e.button===0){
      if(b?.dataset.do==='scan'){stopPlay();suppressClick=true;return}
      if(lens||b?.matches('[data-do^="mark:"],[data-do="delete"],[data-do="pin"],[data-do="swap"],[data-do="info"]'))stopPlay();
    }
    if(b&&!b.disabled&&['prev','next'].includes(b.dataset.do)&&e.button===0){
      stopPlay();stopHeld();
      const d=b.dataset.do==='next'?1:-1;
      held={delay:setTimeout(()=>{
        if(!held)return;
        suppressClick=true;step(d,true);
        held.timer=setInterval(()=>{if(!step(d,true))stopHeld()},77);
      },220)};
      return;
    }
    if(b)return;
    if(film&&e.button===0){
      stopPlay();drag={type:'scrub',wrap:film,x,y};scrub(x,y);
    }else if(g&&e.button===0&&e.pointerType==='mouse'){
      drag={type:'select',wrap:g,x,y,scroll:g.scrollTop,base:(e.ctrlKey||e.shiftKey)?[...s.choice]:[],active:false};
    }else if(target.closest('.splitter')){
      drag={type:'split',wrap:$('.dual')};
    }else if(lens&&(e.button===0||e.button===2)){
      const ref=lens.dataset.pane==='ref',sep=ref&&!s.linked;
      if(e.button===2){
        e.preventDefault();stopPlay();
        rightZoom={scale:s.scale,rscale:s.rscale,x:s.x,y:s.y,rx:s.rx,ry:s.ry};
        zoomTo(2.5,e,ref);
      }
      drag={type:'pan',x,y,wrap:lens,sep,px:sep?s.rx:s.x,py:sep?s.ry:s.y};
    }
    if(drag){drag.pointer=e.pointerId;drag.start=performance.now()}
  });
  document.addEventListener('pointermove',e=>{
    if(!drag||drag.pointer!==e.pointerId)return;
    const x=e.clientX,y=e.clientY,r=drag.wrap.getBoundingClientRect();
    if(drag.type==='scrub'){
      scrub(x,y);
      if(drag.scrolling||Math.hypot(x-drag.x,y-drag.y)>5)followEdge(x,y,r);
    }
    if(drag.type==='split')resizeCompare((x-r.left)/r.width*100);
    if(drag.type==='select'){
      if(!drag.active&&Math.hypot(x-drag.x,y-drag.y)<6)return;
      if(!drag.active){drag.active=true;drag.wrap.setPointerCapture(e.pointerId)}
      followEdge(x,y,r);
      // Recompute the selection both on movement and during edge scrolling.
      dragBox(x,y);
    }
    if(drag.type==='pan'){
      const scale=drag.sep?s.rscale:s.scale, max=(scale-1)/2;
      if(scale<=1)return;
      const sign=rightZoom?-1:1;
      const nx=constrain(drag.px+sign*(x-drag.x)/r.width,-max,max);
      const ny=constrain(drag.py+sign*(y-drag.y)/r.height,-max,max);
      if(drag.sep){s.rx=nx;s.ry=ny}else{s.x=nx;s.y=ny}
      transform();
    }
  });
  function release(e){
    stopHeld();if(!drag)return;
    if(drag.scrolling)cancelAnimationFrame(drag.frame);
    if(rightZoom){Object.assign(s,rightZoom);rightZoom=null;transform()}
    if(drag.type==='select'&&drag.active){
      if($('.boxDrag'))$('.boxDrag').hidden=true;
      suppressClick=true;s.anchor=s.id;
    }
    if(drag.type==='pan'&&e?.pointerType==='touch'&&s.scale===1&&Math.abs(e.clientX-drag.x)>50){
      stopPlay();step(e.clientX<drag.x?1:-1);suppressClick=true;
    }
    drag=null;
  }
  document.addEventListener('pointerup',release);
  document.addEventListener('pointercancel',release);
  window.addEventListener('blur',()=>{release();stopPlay()});
  document.addEventListener('visibilitychange',()=>{if(document.hidden)stopPlay()});
  document.addEventListener('dragstart',e=>e.preventDefault());
  panel.addEventListener('cancel',e=>{e.preventDefault();clearModal()});
  window.addEventListener('resize',()=>{hidePop();if(!home){fitPrints();syncTiles()}});
  const [start,which]=location.hash.slice(1).split('/');
  const design=Object.hasOwn(designs,start)?start:document.body.dataset.start;
  if(Object.hasOwn(designs,design))enter(design,which||'default');else board();
})();
