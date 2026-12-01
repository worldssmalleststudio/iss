"""Shared CSS, vanilla JS, and OG social card renderer for ISS static docs."""

import os
import shutil
import struct
import subprocess
import tempfile
import zlib

STYLE_CSS = """\
:root,[data-theme="dark"]{--bg:#0d0f14;--bg-alt:#12161f;--surface:#151a24;--surface-2:#1b2230;--border:#232c3d;--border-strong:#324058;--ink:#e6edf3;--ink-muted:#a3b1c6;--ink-soft:#8a99b0;--accent:#60a5fa;--accent-strong:#2563eb;--accent-soft:rgba(37,99,235,.16);--cyan:#bae6fd;--code-bg:#10141c;--code-hdr:#161c27;--ok:#34d399;--ok-soft:rgba(52,211,153,.14);--syn-kw:#93c5fd;--syn-str:#86efac;--syn-ty:#fde68a;--syn-mac:#c4b5fd;--syn-cm:#8b9bb4;--syn-num:#fca5a5;--shadow:0 10px 30px rgba(0,0,0,.35)}
[data-theme="light"]{--bg:#fafafa;--bg-alt:#f3f5f8;--surface:#ffffff;--surface-2:#f1f5f9;--border:#e2e8f0;--border-strong:#cbd5e1;--ink:#0f172a;--ink-muted:#475569;--ink-soft:#4b5563;--accent:#1d4ed8;--accent-strong:#1d4ed8;--accent-soft:rgba(37,99,235,.1);--cyan:#0369a1;--code-bg:#f8fafc;--code-hdr:#eef2f7;--ok:#065f46;--ok-soft:rgba(6,95,70,.12);--syn-kw:#1d4ed8;--syn-str:#047857;--syn-ty:#92400e;--syn-mac:#6d28d9;--syn-cm:#475569;--syn-num:#be123c;--shadow:0 8px 24px rgba(15,23,42,.08)}
*,*::before,*::after{box-sizing:border-box}
html{background:var(--bg);color:var(--ink);font-family:system-ui,-apple-system,"Segoe UI",Roboto,Ubuntu,Cantarell,sans-serif;line-height:1.6;-webkit-text-size-adjust:100%;scroll-behavior:smooth}
body{margin:0;min-height:100vh;background:var(--bg);color:var(--ink);overflow-x:clip}
a{color:var(--accent);text-decoration:none}
a:hover{text-decoration:underline}
a:focus-visible,button:focus-visible,input:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
code,pre,kbd{font-family:"JetBrains Mono","Fira Code",ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}
p code,li code,td code,th code{background:var(--surface-2);border:1px solid var(--border);border-radius:5px;padding:.1em .38em;font-size:.86em;overflow-wrap:anywhere}
kbd{background:var(--surface-2);border:1px solid var(--border-strong);border-radius:5px;padding:.08rem .36rem;font-size:.74rem;color:var(--ink-muted)}
.skip-link{position:fixed;left:.65rem;top:.65rem;width:1px;height:1px;padding:0;overflow:hidden;clip-path:inset(50%);background:var(--accent-strong);color:#fff;font-weight:600;z-index:200;border-radius:6px;box-shadow:var(--shadow)}
.skip-link:focus{width:auto;height:auto;padding:.55rem 1rem;overflow:visible;clip-path:none;outline:2px solid #fff;outline-offset:2px;text-decoration:none}
.topbar{position:sticky;top:0;z-index:60;height:56px;background:var(--bg);border-bottom:1px solid var(--border);display:flex;align-items:center;justify-content:space-between;gap:.75rem;padding:0 1rem}
.topbar-left,.topbar-right{display:flex;align-items:center;gap:.75rem;min-width:0}
.brand{display:inline-flex;align-items:center;gap:.55rem;color:var(--ink);font-weight:700;font-size:1rem;letter-spacing:-.01em;white-space:nowrap}
.brand:hover{text-decoration:none;color:var(--accent)}
.brand img{width:28px;height:28px;display:block;border-radius:6px}
.brand-badge{font-size:.7rem;font-weight:600;color:var(--accent);background:var(--accent-soft);border:1px solid var(--border);padding:.08rem .42rem;border-radius:999px}
.topnav{display:flex;align-items:center;gap:.25rem;margin-left:.5rem}
.topnav a{color:var(--ink-muted);font-size:.9rem;font-weight:500;padding:.35rem .65rem;border-radius:6px;white-space:nowrap}
.topnav a:hover,.topnav a.active{color:var(--ink);background:var(--surface-2);text-decoration:none}
.icon-btn,.search-trigger{appearance:none;background:var(--surface);color:var(--ink-muted);border:1px solid var(--border);border-radius:7px;height:34px;padding:0 .65rem;font:inherit;font-size:.85rem;display:inline-flex;align-items:center;gap:.5rem;cursor:pointer;white-space:nowrap}
.icon-btn:hover,.search-trigger:hover{color:var(--ink);border-color:var(--border-strong);background:var(--surface-2)}
.menu-btn{display:none}
.shell{display:grid;grid-template-columns:268px minmax(0,1fr);max-width:1400px;margin:0 auto;min-height:calc(100vh - 56px)}
.sidebar{position:sticky;top:56px;height:calc(100vh - 56px);overflow-y:auto;border-right:1px solid var(--border);padding:1rem .85rem 2rem;background:var(--bg)}
.sidebar-filter{width:100%;background:var(--surface);color:var(--ink);border:1px solid var(--border);border-radius:7px;padding:.45rem .65rem;font:inherit;font-size:.86rem;margin-bottom:.85rem}
.sidebar-filter:focus{outline:2px solid var(--accent);outline-offset:1px}
.sb-results{margin-bottom:.75rem}
.sb-results[hidden]{display:none}
.sb-group{margin-bottom:1.15rem}
.sb-heading{font-size:.72rem;font-weight:700;text-transform:uppercase;letter-spacing:.06em;color:var(--ink-soft);margin:0 0 .35rem .5rem}
.sb-list{list-style:none;margin:0;padding:0}
.sb-list li{margin:1px 0}
.sb-list a{display:flex;align-items:center;justify-content:space-between;gap:.4rem;color:var(--ink-muted);font-size:.86rem;padding:.28rem .55rem;border-radius:6px;line-height:1.35}
.sb-list a:hover{color:var(--ink);background:var(--surface-2);text-decoration:none}
.sb-list a.active{color:var(--accent);background:var(--accent-soft);font-weight:600}
.sb-sub{list-style:none;margin:.2rem 0 .4rem .65rem;padding:0 0 0 .55rem;border-left:1px solid var(--border)}
.sb-sub a{font-size:.82rem;padding:.22rem .45rem}
.sb-count{font-size:.72rem;color:var(--ink-soft)}
.content{min-width:0;padding:2rem 2.25rem 4rem;max-width:920px;width:100%}
.breadcrumb{display:flex;flex-wrap:wrap;align-items:center;gap:.4rem;font-size:.82rem;color:var(--ink-soft);margin-bottom:.85rem}
.breadcrumb a{color:var(--ink-muted)}
.breadcrumb a:hover{color:var(--accent)}
.page-eyebrow{display:inline-block;font-size:.76rem;font-weight:700;text-transform:uppercase;letter-spacing:.06em;color:var(--accent);margin-bottom:.35rem}
h1{font-size:clamp(1.7rem,3vw,2.3rem);line-height:1.18;letter-spacing:-.02em;margin:0 0 .75rem}
h2{font-size:1.32rem;line-height:1.3;letter-spacing:-.01em;margin:2rem 0 .75rem;padding-bottom:.35rem;border-bottom:1px solid var(--border)}
h3{font-size:1.05rem;margin:1.35rem 0 .45rem}
.lead{font-size:1.04rem;color:var(--ink-muted);margin:0 0 1.4rem;max-width:70ch}
.meta-row{display:flex;flex-wrap:wrap;gap:.5rem;margin-bottom:1.4rem}
.pill{display:inline-flex;align-items:center;gap:.35rem;font-size:.78rem;font-weight:600;padding:.2rem .6rem;border-radius:999px;background:var(--surface);border:1px solid var(--border);color:var(--ink-muted)}
.pill-ok{color:var(--ok);background:var(--ok-soft);border-color:transparent}
.code-block{margin:1rem 0 1.35rem;border:1px solid var(--border);border-radius:9px;background:var(--code-bg);overflow:hidden;max-width:100%}
.code-hdr{display:flex;align-items:center;justify-content:space-between;padding:.4rem .75rem;background:var(--code-hdr);border-bottom:1px solid var(--border);font-size:.76rem;color:var(--ink-muted)}
.code-lang{font-weight:600;letter-spacing:.03em;text-transform:uppercase}
.copy-btn{appearance:none;background:transparent;border:1px solid var(--border-strong);color:var(--ink-muted);border-radius:5px;padding:.14rem .5rem;font:inherit;font-size:.74rem;cursor:pointer}
.copy-btn:hover{color:var(--ink);background:var(--surface-2)}
.code-block pre{margin:0;padding:.9rem 1rem;overflow-x:auto;font-size:.84rem;line-height:1.55;tab-size:4}
.kw{color:var(--syn-kw)}.str{color:var(--syn-str)}.ty{color:var(--syn-ty)}.mac{color:var(--syn-mac)}.cm{color:var(--syn-cm)}.num{color:var(--syn-num)}
.table-wrap{width:100%;max-width:100%;overflow-x:auto;margin:1rem 0 1.5rem;border:1px solid var(--border);border-radius:9px;background:var(--surface)}
table{width:100%;border-collapse:collapse;font-size:.87rem;text-align:left}
th,td{padding:.58rem .78rem;border-bottom:1px solid var(--border);vertical-align:top}
tr:last-child td{border-bottom:none}
th{font-size:.76rem;text-transform:uppercase;letter-spacing:.04em;color:var(--ink-soft);background:var(--bg-alt);white-space:nowrap}
.num-col{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
.callout{border:1px solid var(--border);border-left:3px solid var(--accent);background:var(--surface);border-radius:8px;padding:.85rem 1rem;margin:1.15rem 0;font-size:.92rem}
.callout strong{color:var(--ink)}
.card-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(230px,1fr));gap:.85rem;margin:1rem 0 1.5rem}
.card{display:flex;flex-direction:column;gap:.35rem;background:var(--surface);border:1px solid var(--border);border-radius:9px;padding:.95rem 1rem;color:var(--ink);transition:border-color .12s ease}
a.card:hover{border-color:var(--accent);text-decoration:none}
.card-title{font-weight:700;font-size:.96rem;color:var(--ink)}
.card-desc{font-size:.84rem;color:var(--ink-muted);margin:0}
.card-meta{font-size:.75rem;color:var(--accent);font-weight:600;margin-top:auto}
.two-col{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:1rem;margin:1rem 0 1.4rem}
.note-list{padding-left:1.2rem;margin:.5rem 0 1.25rem}
.note-list li{margin:.4rem 0;color:var(--ink-muted)}
.note-list li strong{color:var(--ink)}
.chip-list{display:flex;flex-wrap:wrap;gap:.45rem;margin:.6rem 0 1.4rem}
.chip{display:inline-block;padding:.25rem .65rem;border-radius:6px;background:var(--surface);border:1px solid var(--border);color:var(--ink-muted);font-size:.83rem}
.chip:hover{border-color:var(--accent);color:var(--accent);text-decoration:none}
.pager{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:.85rem;margin-top:2.5rem;padding-top:1.5rem;border-top:1px solid var(--border)}
.pager a{display:flex;flex-direction:column;gap:.2rem;padding:.8rem 1rem;border:1px solid var(--border);border-radius:8px;background:var(--surface);color:var(--ink)}
.pager a:hover{border-color:var(--accent);text-decoration:none}
.pager-next{text-align:right}
.pager-label{font-size:.75rem;color:var(--ink-soft);text-transform:uppercase;letter-spacing:.05em}
.pager-title{font-weight:600;color:var(--accent)}
.landing-main{max-width:1100px;margin:0 auto;padding:3rem 1.25rem 4rem}
.hero{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:2rem;align-items:center;padding-bottom:2.5rem;border-bottom:1px solid var(--border)}
.hero h1{font-size:clamp(2rem,4vw,2.9rem);margin-bottom:.8rem}
.hero-logo{width:112px;height:112px;border-radius:22px;box-shadow:var(--shadow)}
.cta-row{display:flex;flex-wrap:wrap;gap:.7rem;margin-top:1.35rem}
.btn{display:inline-flex;align-items:center;gap:.45rem;padding:.58rem 1.05rem;border-radius:8px;font-weight:600;font-size:.92rem;border:1px solid var(--border-strong);background:var(--surface);color:var(--ink)}
.btn:hover{border-color:var(--accent);text-decoration:none}
.btn-primary{background:var(--accent-strong);border-color:var(--accent-strong);color:#fff}
.btn-primary:hover{background:#1e40af;border-color:#1e40af;color:#fff}
.footer{border-top:1px solid var(--border);margin-top:3rem;padding:1.5rem 1.25rem;color:var(--ink-soft);font-size:.84rem}
.footer-inner{max-width:1100px;margin:0 auto;display:flex;flex-wrap:wrap;justify-content:space-between;gap:.75rem}
.footer-links{display:flex;flex-wrap:wrap;gap:1rem}
.modal-backdrop{position:fixed;inset:0;background:rgba(5,8,15,.65);z-index:120;display:flex;align-items:flex-start;justify-content:center;padding:10vh 1rem 1rem}
.modal-backdrop[hidden]{display:none}
.modal-box{width:min(600px,100%);background:var(--surface);border:1px solid var(--border-strong);border-radius:12px;box-shadow:var(--shadow);overflow:hidden}
.modal-input{width:100%;border:none;border-bottom:1px solid var(--border);background:var(--surface);color:var(--ink);font:inherit;font-size:1rem;padding:.9rem 1rem;outline:none}
.modal-list{list-style:none;margin:0;padding:.4rem;max-height:360px;overflow-y:auto}
.modal-list a{display:flex;justify-content:space-between;align-items:center;gap:.75rem;padding:.55rem .75rem;border-radius:7px;color:var(--ink);font-size:.9rem}
.modal-list a:hover,.modal-list a.sel{background:var(--accent-soft);color:var(--accent);text-decoration:none}
.modal-sec{font-size:.76rem;color:var(--ink-soft);white-space:nowrap}
.modal-empty{padding:1rem;color:var(--ink-soft);font-size:.88rem;text-align:center}
@media(max-width:900px){
.shell{grid-template-columns:minmax(0,1fr)}
.menu-btn{display:inline-flex}
.topnav{display:none}
.sidebar{position:fixed;top:56px;left:0;width:min(300px,86vw);z-index:90;transform:translateX(-105%);transition:transform .16s ease;box-shadow:var(--shadow)}
body.nav-open .sidebar{transform:translateX(0)}
.content{padding:1.35rem 1rem 3rem}
.two-col,.hero,.pager{grid-template-columns:minmax(0,1fr)}
.hero-logo{width:76px;height:76px;order:-1}
.search-trigger span.search-label{display:none}
}
@media(max-width:480px){
.topbar{padding:0 .55rem;gap:.4rem}
.topbar-left,.topbar-right{gap:.4rem}
.brand-badge{display:none}
.icon-btn,.search-trigger{padding:0 .48rem;font-size:.8rem}
}
@media(prefers-reduced-motion:reduce){
html{scroll-behavior:auto}
*,*::before,*::after{transition-duration:.01ms!important;animation-duration:.01ms!important}
}
"""

DOCS_JS = """\
(()=>{
const d=document,r=d.documentElement,base=d.body.getAttribute("data-root")||".";
let idx=null,prom=null,prevFocus=null;
const load=()=>idx?Promise.resolve(idx):(prom=prom||fetch(base+"/assets/search-index.json").then(x=>x.ok?x.json():[]).then(a=>(idx=Array.isArray(a)?a:[])).catch(()=>[]));
const esc=s=>s.replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
function search(q,lim){
  if(!idx)return[];
  const n=q.trim().toLowerCase();
  if(!n)return idx.slice(0,lim);
  const parts=n.split(/\\s+/).filter(Boolean),hits=[];
  for(let i=0;i<idx.length;i++){
    const it=idx[i],t=it.t.toLowerCase(),s=it.s.toLowerCase(),k=(it.k||"").toLowerCase(),u=it.u.toLowerCase();
    let sc=t===n?100:t.startsWith(n)?80:k.includes(n)?60:(t.includes(n)||u.includes(n))?50:s.includes(n)?30:0;
    if(!sc&&parts.length>1){const hay=t+" "+s+" "+k+" "+u;if(parts.every(p=>hay.includes(p)))sc=40;}
    if(sc)hits.push([sc,it]);
  }
  hits.sort((a,b)=>b[0]-a[0]);
  return hits.slice(0,lim).map(h=>h[1]);
}
const tBtn=d.getElementById("theme-toggle");
const syncT=()=>{if(!tBtn)return;const dk=r.getAttribute("data-theme")!=="light";tBtn.textContent=dk?"Light":"Dark";tBtn.setAttribute("aria-label",dk?"Switch to light theme":"Switch to dark theme");};
syncT();
tBtn&&tBtn.addEventListener("click",()=>{const nx=r.getAttribute("data-theme")==="light"?"dark":"light";r.setAttribute("data-theme",nx);try{localStorage.setItem("iss-theme",nx);}catch(_){}syncT();});
const mBtn=d.getElementById("menu-toggle");
mBtn&&mBtn.addEventListener("click",()=>{mBtn.setAttribute("aria-expanded",String(d.body.classList.toggle("nav-open")));});
d.addEventListener("click",e=>{
  const btn=e.target.closest(".copy-btn");if(!btn)return;
  const pre=btn.closest(".code-block")?.querySelector("pre");if(!pre)return;
  const txt=pre.innerText||pre.textContent||"",done=()=>{const o=btn.textContent;btn.textContent="Copied";setTimeout(()=>{btn.textContent=o;},1400);};
  if(navigator.clipboard?.writeText)navigator.clipboard.writeText(txt).then(done).catch(()=>{});
  else{const ta=d.createElement("textarea");ta.value=txt;ta.style.cssText="position:fixed;opacity:0";d.body.appendChild(ta);ta.select();try{d.execCommand("copy");done();}catch(_){}d.body.removeChild(ta);}
});
const sbIn=d.getElementById("sidebar-filter"),sbRes=d.getElementById("sb-results");
if(sbIn&&sbRes){
  const run=()=>{
    const q=sbIn.value.trim();
    if(!q){sbRes.hidden=true;sbRes.innerHTML="";return;}
    load().then(()=>{
      const h=search(q,18);sbRes.hidden=false;
      sbRes.innerHTML=h.length?'<ul class="sb-list">'+h.map(x=>'<li><a href="'+base+"/"+x.u+'"><span>'+esc(x.t)+'</span><span class="sb-count">'+esc(x.s)+"</span></a></li>").join("")+"</ul>":'<div class="modal-empty">No matching pages</div>';
    });
  };
  sbIn.addEventListener("focus",()=>load());
  sbIn.addEventListener("input",run);
}
const modal=d.getElementById("search-modal"),mIn=d.getElementById("modal-input"),mList=d.getElementById("modal-list"),oBtn=d.getElementById("search-open");
let sel=0;
function markSel(ls,i){
  ls.forEach((a,j)=>{a.classList.toggle("sel",j===i);a.setAttribute("aria-selected",String(j===i));});
  ls[i]?.scrollIntoView({block:"nearest"});
}
function renderM(){
  if(!mList)return;
  const h=search(mIn?mIn.value:"",14);sel=0;
  mList.innerHTML=h.length?h.map((x,i)=>'<li role="none"><a role="option" aria-selected="'+(i===0)+'" href="'+base+"/"+x.u+'"'+(i===0?' class="sel"':"")+'><span>'+esc(x.t)+'</span><span class="modal-sec">'+esc(x.s)+"</span></a></li>").join(""):'<li class="modal-empty">No matches found</li>';
}
const openM=()=>{
  if(!modal)return;
  prevFocus=d.activeElement;
  modal.hidden=false;
  load().then(()=>{renderM();mIn&&(mIn.focus(),mIn.select());});
};
const closeM=()=>{
  if(!modal||modal.hidden)return;
  modal.hidden=true;
  if(prevFocus&&typeof prevFocus.focus==="function"){prevFocus.focus();}
  prevFocus=null;
};
oBtn&&oBtn.addEventListener("click",openM);
modal&&modal.addEventListener("click",e=>{if(e.target===modal)closeM();});
if(mIn){
  mIn.addEventListener("input",renderM);
  mIn.addEventListener("keydown",e=>{
    const ls=mList?Array.from(mList.querySelectorAll("a")):[];
    if((e.key==="ArrowDown"||e.key==="ArrowUp")&&ls.length){
      e.preventDefault();
      sel=(sel+(e.key==="ArrowDown"?1:-1)+ls.length)%ls.length;
      markSel(ls,sel);
    }else if(e.key==="Enter"&&ls[sel]){e.preventDefault();location.href=ls[sel].href;}
    else if(e.key==="Escape"){e.preventDefault();closeM();}
  });
}
d.addEventListener("keydown",e=>{
  if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="k"){e.preventDefault();modal&&!modal.hidden?closeM():openM();}
  else if(e.key==="/"&&!e.ctrlKey&&!e.metaKey&&!e.altKey){const tg=(d.activeElement?.tagName||"").toLowerCase();if(tg!=="input"&&tg!=="textarea"){e.preventDefault();openM();}}
  else if(e.key==="Escape"){closeM();d.body.classList.remove("nav-open");}
});
})();
"""

OG_CARD_HTML = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<style>
* { box-sizing: border-box; margin: 0; padding: 0; }
html, body {
  width: 1200px;
  height: 630px;
  overflow: hidden;
  background: #0e1017;
  color: #f8fafc;
  font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
}
.canvas {
  width: 1200px;
  height: 630px;
  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  padding: 58px 68px;
  background: #0e1017;
  border-top: 6px solid #2563eb;
}
.geo {
  position: absolute;
  top: 0;
  right: 0;
  width: 420px;
  height: 630px;
  pointer-events: none;
}
.top, .mid, .bottom { position: relative; z-index: 2; }
.top {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.brand {
  display: flex;
  align-items: center;
  gap: 22px;
}
.logo {
  width: 78px;
  height: 78px;
  border-radius: 18px;
}
.brand-name {
  font-size: 38px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: #ffffff;
}
.brand-sub {
  font-size: 19px;
  font-weight: 500;
  color: #93c5fd;
  margin-top: 2px;
}
.badge {
  font-size: 18px;
  font-weight: 600;
  color: #bae6fd;
  background: #142240;
  border: 1px solid #2563eb;
  border-radius: 999px;
  padding: 10px 22px;
}
.mid { margin-top: 8px; }
h1 {
  font-size: 56px;
  line-height: 1.12;
  letter-spacing: -0.03em;
  font-weight: 800;
  max-width: 960px;
  color: #f8fafc;
}
.lead {
  margin-top: 18px;
  font-size: 24px;
  line-height: 1.45;
  color: #a7b4c7;
  max-width: 860px;
}
.code-strip {
  margin-top: 28px;
  display: inline-block;
  background: #131823;
  border: 1px solid #263248;
  border-left: 4px solid #2563eb;
  border-radius: 10px;
  padding: 15px 22px;
  font-family: "JetBrains Mono", "Fira Code", ui-monospace, monospace;
  font-size: 20px;
  color: #e2e8f0;
}
.code-strip .mac { color: #93c5fd; }
.code-strip .str { color: #86efac; }
.bottom {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-top: 20px;
  border-top: 1px solid #232c3d;
  font-size: 18px;
  color: #9aa6b8;
}
.stats {
  display: flex;
  gap: 22px;
  color: #e2e8f0;
  font-weight: 600;
}
.stats span b { color: #60a5fa; }
</style>
</head>
<body>
<div class="canvas">
  <svg class="geo" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 420 630">
    <polygon points="180,0 420,0 420,240 120,240" fill="#131c31"/>
    <polygon points="240,290 420,290 420,470 180,470" fill="#172546"/>
    <polygon points="300,240 370,240 350,290 280,290" fill="#1d3566"/>
  </svg>
  <div class="top">
    <div class="brand">
      <svg class="logo" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
        <path d="M168,24 H344 C452,24 488,60 488,168 V344 C488,452 452,488 344,488 H168 C60,488 24,452 24,344 V168 C24,60 60,24 168,24 Z" fill="#2563EB"/>
        <polygon points="154,116 400,116 346,236 100,236" fill="#FFFFFF"/>
        <polygon points="166,276 412,276 358,396 112,396" fill="#BAE6FD"/>
        <polygon points="222,236 290,236 274,276 206,276" fill="#FFFFFF"/>
      </svg>
      <div>
        <div class="brand-name">ISS</div>
        <div class="brand-sub">Iced Style Sheet</div>
      </div>
    </div>
    <div class="badge">Rust + Iced 0.13 &middot; MIT License</div>
  </div>
  <div class="mid">
    <h1>Tailwind CSS v4 for Rust Iced</h1>
    <p class="lead">Compile-time validated tw!() macros and typed Rust builders over one shared zero-unsafe style IR.</p>
    <div class="code-strip">container(card).<span class="mac">tw</span>(<span class="mac">tw!</span>(<span class="str">"p-5 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-lg"</span>))</div>
  </div>
  <div class="bottom">
    <div class="stats">
      <span><b>184 / 184</b> Tailwind v4 utilities</span>
      <span><b>63 / 63</b> Chromium parity runs</span>
      <span><b>8 B</b> Copy TwStyle</span>
    </div>
    <div>github.com/worldssmalleststudio/iss</div>
  </div>
</div>
</body>
</html>
"""


def _write_fallback_og_png(dest_path: str) -> None:
    """Zero-dependency pure-Python 1200x630 Cobalt + Matte Carbon fallback PNG."""
    w, h = 1200, 630
    rows = []
    for y in range(h):
        row = bytearray([0])
        for x in range(w):
            # Matte Carbon #0e1017 background with Cobalt #2563EB offset planes emblem
            r, g, b = 14, 16, 23
            if 80 <= x < 240 and 80 <= y < 240:
                r, g, b = 37, 99, 235
                lx, ly = x - 80, y - 80
                if 36 <= ly <= 74 and 32 <= lx <= 128:
                    r, g, b = 255, 255, 255
                elif 86 <= ly <= 124 and 36 <= lx <= 132:
                    r, g, b = 186, 230, 253
            elif y >= 550 and y < 554:
                r, g, b = 37, 99, 235
            row.extend((r, g, b))
        rows.append(bytes(row))
    raw = b"".join(rows)

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )
    with open(dest_path, "wb") as f:
        f.write(png)


def render_og_card(dest_path: str, force: bool = False) -> str:
    """Render crisp 1200x630 docs/assets/og-card.png via headless Chromium or pure-Python fallback."""
    if os.path.exists(dest_path) and not force:
        return "cached"
    browser = shutil.which("helium-browser") or shutil.which("chromium") or shutil.which("google-chrome")
    if browser:
        tmp_dir = tempfile.mkdtemp(prefix="iss_og_")
        try:
            html_path = os.path.join(tmp_dir, "og.html")
            profile_dir = os.path.join(tmp_dir, "profile")
            with open(html_path, "w", encoding="utf-8") as f:
                f.write(OG_CARD_HTML)
            cmd = [
                browser,
                "--headless=new",
                "--disable-gpu",
                "--no-sandbox",
                "--hide-scrollbars",
                "--force-device-scale-factor=1",
                f"--user-data-dir={profile_dir}",
                "--window-size=1200,630",
                f"--screenshot={dest_path}",
                f"file://{html_path}",
            ]
            res = subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30)
            if res.returncode == 0 and os.path.exists(dest_path) and os.path.getsize(dest_path) > 5000:
                return f"rendered:{os.path.basename(browser)}"
        except Exception:
            pass
        finally:
            shutil.rmtree(tmp_dir, ignore_errors=True)
    _write_fallback_og_png(dest_path)
    return "fallback:pure-python"
