import{m as d}from"./iss-wasm-client.BxoFeYqG.js";function S(){const a=document.getElementById("issLandingBands");if(!a||a.dataset.bound==="1")return;a.dataset.bound="1";const r=a.dataset.base??"";let g="tw",m=0;const o=document.getElementById("issTrCode"),l=document.getElementById("issTrFile"),c=document.getElementById("issTrCount"),f=Array.from(a.querySelectorAll("#issTrMode button")),T=Array.from(a.querySelectorAll(".iss-sp"));function i(s){return(m&s)!==0}function u(){const s=i(1)?"is-lit":"",e=i(2)?"is-lit":"",t=i(4)?"is-lit":"",n=i(8)?"is-lit":"";g==="tw"?(l&&(l.textContent="src/controls.rs"),c&&(c.textContent="4 lines"),o&&(o.innerHTML=`<span class="c-fn">container</span>(row).<span class="c-fn">tw</span>(<span class="c-mac">tw!</span>(<span class="c-str">"group p-4 rounded-xl
  </span><span class="iss-vt ${n}" data-vt="group">group-hover:translate-x-1</span> <span class="iss-vt ${t}" data-vt="focus">focus-visible:ring-2</span><span class="c-str">"</span>))

<span class="c-fn">button</span>(label).<span class="c-fn">tw</span>(<span class="c-mac">tw!</span>(<span class="c-str">"px-4 py-2 rounded-lg bg-orange-600
  </span><span class="iss-vt ${s}" data-vt="hover">hover:bg-orange-500</span> <span class="iss-vt ${e}" data-vt="active">active:scale-95</span><span class="c-str">"</span>))`)):g==="typed"?(l&&(l.textContent="src/controls.rs"),c&&(c.textContent="5 lines"),o&&(o.innerHTML=`<span class="c-fn">button</span>(label).<span class="c-fn">tw</span>(<span class="c-mac">IssStyle::new</span>()
  .px(4).py(2).rounded_lg().bg(ORANGE_600)
  .<span class="iss-vt ${s}" data-vt="hover">hover(|s| s.bg(ORANGE_500))</span>
  .<span class="iss-vt ${e}" data-vt="active">active(|s| s.scale(0.95))</span>
  .<span class="iss-vt ${t}" data-vt="focus">focus_visible(|s| s.ring_2())</span>)`)):(l&&(l.textContent="src/plain_iced.rs"),c&&(c.textContent="22 lines"),o&&(o.innerHTML=`<span class="c-dim">let row = mouse_area(container(row_content).padding(16).style(move |_| {
  container::Style {
    background: Some(if hovered { color!(0x242428) } else { color!(0x1c1c1f) }.into()),
    border: border::rounded(12),
    ..Default::default()
  }
}))
.on_enter(Msg::RowHover(true))
.on_exit(Msg::RowHover(false));

let btn = button(label).padding([8, 16]).style(|_theme, status| {
  let bg = match status {
    button::Status::Hovered =&gt; color!(0xf97316),
    button::Status::Pressed =&gt; color!(0xc2410c),
    _ =&gt; color!(0xea580c),
  };
  button::Style {
    background: Some(bg.into()),
    border: border::rounded(9),
    text_color: Color::WHITE,
    ..Default::default()
  }
});</span>`));const _={hover:1,active:2,focus:4,group:8};T.forEach(A=>{const k=A.dataset.sp||"";A.classList.toggle("is-lit",i(_[k]||0))})}f.forEach(s=>{s.addEventListener("click",()=>{const e=s.dataset.m;g=e==="typed"?"typed":e==="plain"?"plain":"tw",f.forEach(t=>{const n=t===s;t.classList.toggle("is-on",n),t.setAttribute("aria-selected",n?"true":"false")}),u()})});const v=document.getElementById("issStatesHost"),h=document.getElementById("issStatesCanvas");v&&h&&d({host:v,canvas:h,demoId:"landing-states",logicalWidth:460,logicalHeight:236,minLogicalWidth:420,baseUrl:r,enableTabFocus:!0,onStateChange:s=>{m=s,u()}}),u();let p=15;const y=document.getElementById("issGlassHost"),b=document.getElementById("issGlassCanvas");let C=null;y&&b&&(C=d({host:y,canvas:b,demoId:"landing-glass",logicalWidth:1024,logicalHeight:320,minLogicalWidth:600,baseUrl:r})),Array.from(a.querySelectorAll("#issFxBar .iss-fx-pill")).forEach(s=>{s.addEventListener("click",()=>{const e=Number(s.dataset.bit||"0");p^=e;const t=(p&e)!==0;s.classList.toggle("is-on",t),s.setAttribute("aria-pressed",t?"true":"false"),C?.setParams(p,0)})});const E=document.getElementById("issThemeDarkHost"),x=document.getElementById("issThemeDarkCanvas"),B=document.getElementById("issThemeLightHost"),H=document.getElementById("issThemeLightCanvas");let I=null,L=null;E&&x&&(I=d({host:E,canvas:x,demoId:"landing-theme-dark",logicalWidth:504,logicalHeight:196,minLogicalWidth:440,baseUrl:r})),B&&H&&(L=d({host:B,canvas:H,demoId:"landing-theme-light",logicalWidth:504,logicalHeight:196,minLogicalWidth:440,baseUrl:r}));const w=Array.from(a.querySelectorAll("#issPalBar .iss-swatch"));w.forEach(s=>{s.addEventListener("click",()=>{const e=Number(s.dataset.pal||"0");w.forEach(t=>{const n=t===s;t.classList.toggle("is-on",n),t.setAttribute("aria-pressed",n?"true":"false")}),I?.setParams(e,0),L?.setParams(e,0)})})}S();document.addEventListener("astro:page-load",S);
