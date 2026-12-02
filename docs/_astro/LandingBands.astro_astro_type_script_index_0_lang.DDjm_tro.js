import{m as d}from"./iss-wasm-client.DaGdvl-D.js";function S(){const a=document.getElementById("issLandingBands");if(!a||a.dataset.bound==="1")return;a.dataset.bound="1";const r=a.dataset.base??"";let g="tw",m=0;const o=document.getElementById("issTrCode"),l=document.getElementById("issTrFile"),c=document.getElementById("issTrCount"),f=Array.from(a.querySelectorAll("#issTrMode button")),_=Array.from(a.querySelectorAll(".iss-sp"));function i(s){return(m&s)!==0}function u(){const s=i(1)?"is-lit":"",e=i(2)?"is-lit":"",t=i(4)?"is-lit":"",n=i(8)?"is-lit":"";g==="tw"?(l&&(l.textContent="src/controls.rs"),c&&(c.textContent="4 lines"),o&&(o.innerHTML=`<span class="c-fn">container</span>(row).<span class="c-fn">tw</span>(<span class="c-mac">tw!</span>(<span class="c-str">"group p-4 rounded-xl
  </span><span class="iss-vt ${n}" data-vt="group">group-hover:translate-x-1</span> <span class="iss-vt ${t}" data-vt="focus">focus-visible:ring-2</span><span class="c-str">"</span>))

<span class="c-fn">button</span>(label).<span class="c-fn">tw</span>(<span class="c-mac">tw!</span>(<span class="c-str">"px-4 py-2 rounded-lg bg-violet-600
  </span><span class="iss-vt ${s}" data-vt="hover">hover:bg-violet-500</span> <span class="iss-vt ${e}" data-vt="active">active:scale-95</span><span class="c-str">"</span>))`)):g==="typed"?(l&&(l.textContent="src/controls.rs"),c&&(c.textContent="5 lines"),o&&(o.innerHTML=`<span class="c-fn">button</span>(label).<span class="c-fn">tw</span>(<span class="c-mac">IssStyle::new</span>()
  .px(4).py(2).rounded_lg().bg(VIOLET_600)
  .<span class="iss-vt ${s}" data-vt="hover">hover(|s| s.bg(VIOLET_500))</span>
  .<span class="iss-vt ${e}" data-vt="active">active(|s| s.scale(0.95))</span>
  .<span class="iss-vt ${t}" data-vt="focus">focus_visible(|s| s.ring_2())</span>)`)):(l&&(l.textContent="src/plain_iced.rs"),c&&(c.textContent="22 lines"),o&&(o.innerHTML=`<span class="c-dim">let row = mouse_area(container(row_content).padding(16).style(move |_| {
  container::Style {
    background: Some(if hovered { color!(0x232033) } else { color!(0x1c1a28) }.into()),
    border: border::rounded(12),
    ..Default::default()
  }
}))
.on_enter(Msg::RowHover(true))
.on_exit(Msg::RowHover(false));

let btn = button(label).padding([8, 16]).style(|_theme, status| {
  let bg = match status {
    button::Status::Hovered =&gt; color!(0x8b5cf6),
    button::Status::Pressed =&gt; color!(0x6d28d9),
    _ =&gt; color!(0x7c3aed),
  };
  button::Style {
    background: Some(bg.into()),
    border: border::rounded(9),
    text_color: Color::WHITE,
    ..Default::default()
  }
});</span>`));const k={hover:1,active:2,focus:4,group:8};_.forEach(w=>{const A=w.dataset.sp||"";w.classList.toggle("is-lit",i(k[A]||0))})}f.forEach(s=>{s.addEventListener("click",()=>{const e=s.dataset.m;g=e==="typed"?"typed":e==="plain"?"plain":"tw",f.forEach(t=>{const n=t===s;t.classList.toggle("is-on",n),t.setAttribute("aria-selected",n?"true":"false")}),u()})});const v=document.getElementById("issStatesHost"),h=document.getElementById("issStatesCanvas");v&&h&&d({host:v,canvas:h,demoId:"landing-states",logicalWidth:460,logicalHeight:236,baseUrl:r,enableTabFocus:!0,onStateChange:s=>{m=s,u()}}),u();let p=15;const b=document.getElementById("issGlassHost"),y=document.getElementById("issGlassCanvas");let C=null;b&&y&&(C=d({host:b,canvas:y,demoId:"landing-glass",logicalWidth:480,logicalHeight:216,baseUrl:r})),Array.from(a.querySelectorAll("#issFxBar .iss-fx-pill")).forEach(s=>{s.addEventListener("click",()=>{const e=Number(s.dataset.bit||"0");p^=e;const t=(p&e)!==0;s.classList.toggle("is-on",t),s.setAttribute("aria-pressed",t?"true":"false"),C?.setParams(p,0)})});const E=document.getElementById("issThemeDarkHost"),x=document.getElementById("issThemeDarkCanvas"),I=document.getElementById("issThemeLightHost"),B=document.getElementById("issThemeLightCanvas");let H=null,L=null;E&&x&&(H=d({host:E,canvas:x,demoId:"landing-theme-dark",logicalWidth:460,logicalHeight:148,baseUrl:r})),I&&B&&(L=d({host:I,canvas:B,demoId:"landing-theme-light",logicalWidth:460,logicalHeight:148,baseUrl:r}));const T=Array.from(a.querySelectorAll("#issPalBar .iss-pal-btn"));T.forEach(s=>{s.addEventListener("click",()=>{const e=Number(s.dataset.pal||"0");T.forEach(t=>{const n=t===s;t.classList.toggle("is-on",n),t.setAttribute("aria-pressed",n?"true":"false")}),H?.setParams(e,0),L?.setParams(e,0)})})}S();document.addEventListener("astro:page-load",S);
