import{m as d}from"./iss-wasm-client.DaGdvl-D.js";function k(){const a=document.getElementById("issLandingBands");if(!a||a.dataset.bound==="1")return;a.dataset.bound="1";const r=a.dataset.base??"";let g="tw",m=0;const o=document.getElementById("issTrCode"),l=document.getElementById("issTrFile"),c=document.getElementById("issTrCount"),f=Array.from(a.querySelectorAll("#issTrMode button")),A=Array.from(a.querySelectorAll(".iss-sp"));function i(t){return(m&t)!==0}function u(){const t=i(1)?"is-lit":"",e=i(2)?"is-lit":"",s=i(4)?"is-lit":"",n=i(8)?"is-lit":"";g==="tw"?(l&&(l.textContent="src/controls.rs"),c&&(c.textContent="4 lines"),o&&(o.innerHTML=`<span class="c-fn">container</span>(row).<span class="c-fn">tw</span>(<span class="c-mac">tw!</span>(<span class="c-str">"group p-4 rounded-xl
  </span><span class="iss-vt ${n}" data-vt="group">group-hover:translate-x-1</span> <span class="iss-vt ${s}" data-vt="focus">focus-visible:ring-2</span><span class="c-str">"</span>))

<span class="c-fn">button</span>(label).<span class="c-fn">tw</span>(<span class="c-mac">tw!</span>(<span class="c-str">"px-4 py-2 rounded-lg bg-violet-600
  </span><span class="iss-vt ${t}" data-vt="hover">hover:bg-violet-500</span> <span class="iss-vt ${e}" data-vt="active">active:scale-95</span><span class="c-str">"</span>))`)):g==="typed"?(l&&(l.textContent="src/controls.rs"),c&&(c.textContent="5 lines"),o&&(o.innerHTML=`<span class="c-fn">button</span>(label).<span class="c-fn">tw</span>(<span class="c-mac">IssStyle::new</span>()
  .px(4).py(2).rounded_lg().bg(VIOLET_600)
  .<span class="iss-vt ${t}" data-vt="hover">hover(|s| s.bg(VIOLET_500))</span>
  .<span class="iss-vt ${e}" data-vt="active">active(|s| s.scale(0.95))</span>
  .<span class="iss-vt ${s}" data-vt="focus">focus_visible(|s| s.ring_2())</span>)`)):(l&&(l.textContent="src/plain_iced.rs"),c&&(c.textContent="22 lines"),o&&(o.innerHTML=`<span class="c-dim">let row = mouse_area(container(row_content).padding(16).style(move |_| {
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
});</span>`));const M={hover:1,active:2,focus:4,group:8};A.forEach(_=>{const P=_.dataset.sp||"";_.classList.toggle("is-lit",i(M[P]||0))})}f.forEach(t=>{t.addEventListener("click",()=>{const e=t.dataset.m;g=e==="typed"?"typed":e==="plain"?"plain":"tw",f.forEach(s=>{const n=s===t;s.classList.toggle("is-on",n),s.setAttribute("aria-selected",n?"true":"false")}),u()})});const v=document.getElementById("issStatesHost"),h=document.getElementById("issStatesCanvas"),y=document.getElementById("issStatesBadge");v&&h&&d({host:v,canvas:h,demoId:"landing-states",logicalWidth:460,logicalHeight:236,baseUrl:r,enableTabFocus:!0,onHydrated:()=>{y&&(y.textContent="Live ISS")},onStateChange:t=>{m=t,u()}}),u();let p=15;const b=document.getElementById("issGlassHost"),C=document.getElementById("issGlassCanvas"),E=document.getElementById("issGlassBadge");let B=null;b&&C&&(B=d({host:b,canvas:C,demoId:"landing-glass",logicalWidth:480,logicalHeight:216,baseUrl:r,onHydrated:()=>{E&&(E.textContent="Live ISS")}})),Array.from(a.querySelectorAll("#issFxBar .iss-fx-pill")).forEach(t=>{t.addEventListener("click",()=>{const e=Number(t.dataset.bit||"0");p^=e;const s=(p&e)!==0;t.classList.toggle("is-on",s),t.setAttribute("aria-pressed",s?"true":"false"),B?.setParams(p,0)})});const I=document.getElementById("issThemeDarkHost"),x=document.getElementById("issThemeDarkCanvas"),H=document.getElementById("issThemeLightHost"),L=document.getElementById("issThemeLightCanvas");let S=null,T=null;I&&x&&(S=d({host:I,canvas:x,demoId:"landing-theme-dark",logicalWidth:460,logicalHeight:148,baseUrl:r})),H&&L&&(T=d({host:H,canvas:L,demoId:"landing-theme-light",logicalWidth:460,logicalHeight:148,baseUrl:r}));const w=Array.from(a.querySelectorAll("#issPalBar .iss-pal-btn"));w.forEach(t=>{t.addEventListener("click",()=>{const e=Number(t.dataset.pal||"0");w.forEach(s=>{const n=s===t;s.classList.toggle("is-on",n),s.setAttribute("aria-pressed",n?"true":"false")}),S?.setParams(e,0),T?.setParams(e,0)})})}k();document.addEventListener("astro:page-load",k);
