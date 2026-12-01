(()=>{
const d=document,r=d.documentElement,base=d.body.getAttribute("data-root")||".";
let idx=null,prom=null,prevFocus=null;
const load=()=>idx?Promise.resolve(idx):(prom=prom||fetch(base+"/assets/search-index.json").then(x=>x.ok?x.json():[]).then(a=>(idx=Array.isArray(a)?a:[])).catch(()=>[]));
const esc=s=>s.replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
function search(q,lim){
  if(!idx)return[];
  const n=q.trim().toLowerCase();
  if(!n)return idx.slice(0,lim);
  const parts=n.split(/\s+/).filter(Boolean),hits=[];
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
