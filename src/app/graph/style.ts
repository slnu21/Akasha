// Cytoscape 스타일시트(목업 v3). 색은 CSS 변수에서 읽어 넘긴다.
import type { StylesheetJson } from "cytoscape";

export interface Palette {
  rule: string;
  proj: string;
  dec: string;
  ex: string;
  mem: string;
  warn: string;
  bad: string;
  mist: string;
  ether: string;
}

export function readPalette(): Palette {
  const css = (n: string) => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
  return {
    rule: css("--rule"), proj: css("--proj"), dec: css("--dec"), ex: css("--ex"), mem: css("--mem"),
    warn: css("--warn"), bad: css("--bad"), mist: css("--mist"), ether: "#0e1330",
  };
}

export function stylesheet(C: Palette): StylesheetJson {
  return [
    { selector: "node", style: { label: "", "font-family": "Gowun Batang, serif", color: C.mist, "text-outline-color": C.ether, "text-outline-width": 3, "text-outline-opacity": 0.85, "border-width": 0, "transition-property": "opacity", "transition-duration": 0.25 } },
    { selector: "node[type]", style: { "text-events": "yes", "background-opacity": 0, "background-image": "data(img)", "background-width": "100%", "background-height": "100%", "background-clip": "none", "bounds-expansion": 4, "underlay-shape": "ellipse", "underlay-opacity": 0 } },
    { selector: 'node[type="proj"]', style: { width: "data(size)", height: "data(size)", label: "data(label)", "font-size": 15, "font-weight": 700, "text-valign": "bottom", "text-margin-y": -2, "min-zoomed-font-size": 6, color: "#efe6cf", "underlay-color": C.proj } },
    { selector: 'node[type="rule"]', style: { width: 26, height: 26, label: "data(label)", "font-size": 10, "text-wrap": "ellipsis", "text-max-width": 130 as never, "text-valign": "bottom", "text-margin-y": 0, "min-zoomed-font-size": 13, "underlay-color": C.rule } },
    { selector: 'node[type="rule"][st="local"]', style: { width: 19, height: 19 } },
    { selector: 'node[type="dec"]', style: { width: 30, height: 30, label: "data(label)", "font-size": 11, "text-valign": "bottom", "text-margin-y": 0, "min-zoomed-font-size": 10, "underlay-color": C.dec } },
    { selector: 'node[type="ex"]', style: { width: 34, height: 34, label: "data(label)", "font-size": 10, "text-valign": "bottom", "text-margin-y": -2, "min-zoomed-font-size": 12, "underlay-color": C.ex } },
    { selector: 'node[type="conf"]', style: { width: 34, height: 34, label: "data(label)", "font-size": 10, "text-valign": "bottom", "text-margin-y": -2, "min-zoomed-font-size": 12, "underlay-color": C.bad, color: "#ffd0d6" } },
    { selector: "node[fresh]", style: { "background-image-opacity": "mapData(fresh, 0, 1, 0.38, 1)" as never } },
    // 작은 메모리: 문양은 42%, 클릭 영역은 26px 그대로
    { selector: 'node[type="mem"]', style: { width: 26, height: 26, "background-width": "42%", "background-height": "42%" } },
    { selector: "node.born", style: { "underlay-opacity": 0.7, "underlay-padding": 22, "underlay-color": "#fff6e0" } },
    { selector: "node.settle", style: { "transition-property": "underlay-opacity, underlay-padding", "transition-duration": 0.9 } },
    { selector: 'node[type="mem"][dup]', style: { "background-width": "58%", "background-height": "58%" } },
    { selector: "node.fanl", style: { "text-halign": "left", "text-valign": "center", "text-margin-x": -4, "text-margin-y": 0, "font-family": "Pretendard, sans-serif", "font-size": 11 } },
    { selector: "node.fanr", style: { "text-halign": "right", "text-valign": "center", "text-margin-x": 4, "text-margin-y": 0, "font-family": "Pretendard, sans-serif", "font-size": 11 } },
    { selector: "node[pend=1]", style: { "underlay-color": C.warn, "transition-property": "underlay-opacity, underlay-padding", "transition-duration": 1.4, "transition-timing-function": "ease-in-out-sine" } },
    { selector: "node.pulse", style: { "underlay-opacity": 0.6, "underlay-padding": 16 } },
    // 규칙은 중심에 촘촘히 모여 있어 숨쉬기 빛을 작게(후보가 많아도 심재가 뭉개지지 않게)
    { selector: 'node[type="rule"].pulse', style: { "underlay-opacity": 0.38, "underlay-padding": 6 } },
    { selector: "edge", style: { "curve-style": "unbundled-bezier", "control-point-distances": "data(cpd)", "control-point-weights": 0.5, width: 1, "line-color": C.mem, opacity: 0.16, "line-cap": "round", "line-fill": "linear-gradient", "line-gradient-stop-colors": [C.mem, C.proj], "line-gradient-stop-positions": [0, 100] } as never },
    { selector: 'edge[kind="root"]', style: { opacity: 0.42, width: 1.2, "line-gradient-stop-colors": ["#9aa3e0", C.rule] } as never },
    { selector: 'edge[kind="ex"]', style: { opacity: 0.4, "line-gradient-stop-colors": [C.ex, C.rule] } as never },
    { selector: 'edge[kind="apply"]', style: { "line-color": C.proj, opacity: 0.05, width: 1, "line-gradient-stop-colors": [C.rule, C.proj] } as never },
    { selector: 'edge[kind="dec"]', style: { "line-color": C.dec, opacity: 0.04, "line-gradient-stop-colors": [C.dec, C.proj] } as never },
    { selector: 'edge[kind="weak"]', style: { "line-fill": "solid", "line-color": C.bad, "line-style": "dashed", opacity: 0.3 } as never },
    { selector: 'edge[kind="conflict"]', style: { "line-fill": "solid", "line-color": C.bad, opacity: 0.6, width: 1.4, "line-style": "dashed", "line-dash-pattern": [3, 3] } as never },
    { selector: ".future", style: { display: "none" } },
    { selector: ".layer-off", style: { display: "none" } },
    { selector: ".dim", style: { opacity: 0.07, "underlay-opacity": 0, label: "" } },
    // 흐린 노드는 이벤트를 받지 않는다(겹친 라벨 클릭을 가로채지 않게)
    { selector: "node.dim", style: { "background-image-opacity": 0.1, events: "no", "text-events": "no" } },
    { selector: "edge.lit", style: { opacity: 0.9, width: 1.8, "line-style": "dashed", "line-dash-pattern": [6, 5] } },
    { selector: "node.lit", style: { label: "data(label)", "min-zoomed-font-size": 0, "font-size": 11 } },
    { selector: "node.focus", style: { "underlay-opacity": 0.18, "underlay-padding": 10, label: "data(label)", "font-size": 14, "min-zoomed-font-size": 0, "z-index": 10 } },
    { selector: "node.hit", style: { "underlay-color": "#ffffff", "underlay-opacity": 0.45, "underlay-padding": 12, label: "data(label)", "min-zoomed-font-size": 0 } },
  ];
}
