import './shell.css';

const paths: Record<string,string> = {
  lab:'M4 3h16M9 3v6L3 19a1 1 0 0 0 1 2h16a1 1 0 0 0 1-2L15 9V3M7 15h10',
  film:'M3 4h18v16H3zM7 4v16M17 4v16M3 8h4M3 16h4M17 8h4M17 16h4',
  merge:'M3 3h7v7H3zM14 3h7v7h-7zM8 21h8v-6H8zM6 10v3h12v-3M12 13v2',
  settings:'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2',
  legacy:'M3 5h18v14H3zM9 9l-3 3 3 3M15 9l3 3-3 3',
};
export function icon(name:string): string { return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[name]||paths.film}"/></svg>`; }
const links=[['/','lab','Phòng thí nghiệm','Phase 1'],['/phase2','film','Câu chuyện bài toán','Phase 2'],['/merge','merge','Ghép video','Biên tập'],['/video','legacy','SVG / GSAP','Công cụ'],['/settings','settings','Cấu hình model','Local & API']];
const side=document.createElement('aside'); side.className='studio-sidebar'; side.setAttribute('aria-label','Menu chính');
side.innerHTML=`<a class="studio-logo" href="/"><b>φ</b><span>PHYSICS<span class="logo-sub">STUDIO / WORKSPACE</span></span></a><div class="nav-caption">KHÔNG GIAN SÁNG TẠO</div><nav>${links.map(([href,name,label,sub])=>`<a href="${href}" title="${label}" ${location.pathname===href?'aria-current="page"':''}>${icon(name)}<span>${label}<small>${sub}</small></span></a>`).join('')}</nav><div class="sidebar-foot"><i></i><span>Local-first studio<small>Học bằng quan sát & câu chuyện</small></span></div>`;
document.body.classList.add('studio-shell'); document.body.prepend(side);
