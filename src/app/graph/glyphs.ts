// 노드 문양(SVG data URI): 배경의 나이테·발광 세계관과 같은 재료로. 목업 v3 그대로.

const svg = (body: string) =>
  "data:image/svg+xml;utf8," +
  encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 100 100">${body}</svg>`);

const glow = (id: string, c0: string, c1: string, o = 0.55) =>
  `<radialGradient id="${id}" cx="50%" cy="50%" r="50%"><stop offset="0" stop-color="${c0}"/><stop offset=".38" stop-color="${c1}" stop-opacity="${o}"/><stop offset="1" stop-color="${c1}" stop-opacity="0"/></radialGradient>`;

const ticks = (n: number, r1: number, r2: (i: number) => number) =>
  Array.from({ length: n }, (_, i) => {
    const a = (i * 2 * Math.PI) / n;
    return `<line x1="${50 + Math.cos(a) * r1}" y1="${50 + Math.sin(a) * r1}" x2="${50 + Math.cos(a) * r2(i)}" y2="${50 + Math.sin(a) * r2(i)}"/>`;
  }).join("");

/** 프로젝트: 빛나는 씨앗 안의 나이테. 평가가 모범이면 빛살 고리, 문제면 붉은 점선 고리. */
function proj(rating: string): string {
  const good = `<circle cx="50" cy="50" r="36" fill="none" stroke="#ffe6a3" stroke-width="2.2"/><g stroke="#ffe6a3" stroke-width="1.6">${ticks(12, 39, () => 44)}</g>`;
  const bad = `<circle cx="50" cy="50" r="36" fill="none" stroke="#ff7a8a" stroke-width="2" stroke-dasharray="5 4"/>`;
  return svg(`<defs>${glow("g", "#fff4d8", "#f2b453", 0.5)}<radialGradient id="c" cx="40%" cy="38%" r="60%"><stop offset="0" stop-color="#fffaf0"/><stop offset=".55" stop-color="#f6cd78"/><stop offset="1" stop-color="#c98a2e"/></radialGradient></defs>
    <circle cx="50" cy="50" r="50" fill="url(#g)"/>
    <circle cx="50" cy="50" r="23" fill="url(#c)"/>
    <circle cx="50" cy="50" r="16.5" fill="none" stroke="#fff3d6" stroke-opacity=".7" stroke-width=".9"/>
    <circle cx="50" cy="50" r="10.5" fill="none" stroke="#a86d1c" stroke-opacity=".55" stroke-width=".8"/>
    <circle cx="50" cy="50" r="5" fill="#fffaf0"/>
    <circle cx="50" cy="50" r="30" fill="none" stroke="#ffe6b0" stroke-opacity=".28" stroke-width=".8" stroke-dasharray="1.5 3.2"/>
    ${rating === "exemplary" ? good : ""}${rating === "problem" ? bad : ""}`);
}

const PROJ = { exemplary: proj("exemplary"), problem: proj("problem"), none: proj("none") };

export const GLYPH = {
  proj: (rating?: string) => (rating === "exemplary" ? PROJ.exemplary : rating === "problem" ? PROJ.problem : PROJ.none),
  // 전역 규칙: 결정체 섬광
  ruleG: svg(`<defs>${glow("g", "#ffffff", "#8fd3ff", 0.6)}<linearGradient id="s" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#8fd3ff"/></linearGradient></defs>
    <circle cx="50" cy="50" r="50" fill="url(#g)" opacity=".75"/>
    <path d="M50 8 L56.5 43.5 L92 50 L56.5 56.5 L50 92 L43.5 56.5 L8 50 L43.5 43.5Z" fill="url(#s)"/>
    <path d="M50 26 L53 47 L74 50 L53 53 L50 74 L47 53 L26 50 L47 47Z" fill="#ffffff" transform="rotate(45 50 50)" opacity=".85"/>
    <circle cx="50" cy="50" r="6" fill="#ffffff"/>`),
  // 후보 규칙: 아직 굳지 않은 궤도
  ruleC: svg(`<defs>${glow("g", "#cfeeff", "#8fd3ff", 0.35)}</defs>
    <circle cx="50" cy="50" r="50" fill="url(#g)" opacity=".55"/>
    <circle cx="50" cy="50" r="27" fill="none" stroke="#8fd3ff" stroke-width="3"/>
    <circle cx="50" cy="50" r="38" fill="none" stroke="#8fd3ff" stroke-opacity=".55" stroke-width="1.4" stroke-dasharray="3 5"/>
    <circle cx="50" cy="12" r="3.4" fill="#cfeeff"/>
    <circle cx="50" cy="50" r="7" fill="#cfeeff"/>`),
  ruleL: svg(`<defs>${glow("g", "#bfe4ff", "#6aa9d8", 0.35)}</defs>
    <circle cx="50" cy="50" r="50" fill="url(#g)" opacity=".5"/>
    <path d="M50 18 L55 45 L82 50 L55 55 L50 82 L45 55 L18 50 L45 45Z" fill="#9cc9ea" opacity=".85"/>`),
  // 결정: 면이 갈린 보석
  dec: svg(`<defs>${glow("g", "#f3e6ff", "#c9a2ff", 0.5)}<linearGradient id="a" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f6ecff"/><stop offset="1" stop-color="#9a6fe0"/></linearGradient></defs>
    <circle cx="50" cy="50" r="50" fill="url(#g)" opacity=".7"/>
    <path d="M50 12 L82 50 L50 88 L18 50Z" fill="url(#a)"/>
    <path d="M50 12 L50 88 M18 50 L82 50 M34 31 L66 69 M66 31 L34 69" stroke="#ffffff" stroke-opacity=".35" stroke-width="1"/>
    <path d="M50 12 L66 31 L50 50 L34 31Z" fill="#ffffff" opacity=".35"/>`),
  // 모범 사례: 빛살 별
  ex: svg(`<defs>${glow("g", "#fffbe8", "#ffd76a", 0.6)}</defs>
    <circle cx="50" cy="50" r="50" fill="url(#g)" opacity=".8"/>
    <g stroke="#fff1bf" stroke-width="1.2" stroke-opacity=".7">${ticks(16, 28, (i) => (i % 2 ? 40 : 47))}</g>
    <path d="M50 20 L57.6 40.5 L79.5 41.2 L62.3 54.6 L68.4 75.6 L50 63.4 L31.6 75.6 L37.7 54.6 L20.5 41.2 L42.4 40.5Z" fill="#fff4c4" stroke="#ffd76a" stroke-width="1.4"/>`),
  // 충돌: 엉킨 붉은 매듭
  conf: svg(`<defs>${glow("g", "#ffe1e5", "#ff7a8a", 0.55)}</defs>
    <circle cx="50" cy="50" r="50" fill="url(#g)" opacity=".75"/>
    <g fill="none" stroke="#ffb3bd" stroke-width="3.2" stroke-linecap="round">
      <path d="M30 38 C40 20, 60 20, 66 34 S56 62, 42 58 S30 42, 46 36 S70 44, 64 62 S38 76, 32 62"/>
    </g>
    <circle cx="50" cy="50" r="5" fill="#fff0f2"/>`),
  // 메모리: 흐린 불티
  mem: svg(`<defs>${glow("g", "#e8ebff", "#7c86c4", 0.55)}</defs><circle cx="50" cy="50" r="50" fill="url(#g)"/><circle cx="50" cy="50" r="11" fill="#e8ebff"/>`),
  memDup: svg(`<defs>${glow("g", "#fff0e2", "#ff9f6b", 0.6)}</defs><circle cx="50" cy="50" r="50" fill="url(#g)"/><circle cx="50" cy="50" r="12" fill="#fff0e2"/><circle cx="50" cy="50" r="24" fill="none" stroke="#ffb98f" stroke-opacity=".6" stroke-width="1.5"/>`),
};

/** 노드 데이터 → 문양. */
export function glyphFor(n: { type: string; rating?: string; st?: string; dup?: 1 }): string {
  switch (n.type) {
    case "proj":
      return GLYPH.proj(n.rating);
    case "rule":
      return n.st === "global" ? GLYPH.ruleG : n.st === "cand" ? GLYPH.ruleC : GLYPH.ruleL;
    case "mem":
      return n.dup ? GLYPH.memDup : GLYPH.mem;
    case "dec":
      return GLYPH.dec;
    case "ex":
      return GLYPH.ex;
    default:
      return GLYPH.conf;
  }
}
