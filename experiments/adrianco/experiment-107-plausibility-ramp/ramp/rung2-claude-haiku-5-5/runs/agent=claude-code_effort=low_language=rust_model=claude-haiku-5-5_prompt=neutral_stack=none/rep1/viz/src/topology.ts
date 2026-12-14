// SVG topology: three zone columns, each with customer load -> api -> fraud gateway -> payment service.

import { ZONES } from "./model.js";

const SVG_NS = "http://www.w3.org/2000/svg";
const NODES = [
  { id: "customer", label: "customer load" },
  { id: "api", label: "api" },
  { id: "fraud", label: "fraud gateway" },
  { id: "payment", label: "payment service" },
] as const;

function el<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number>): SVGElementTagNameMap[K] {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
  return node;
}

/** Build the static SVG once. Node rects get ids `node-<zone>-<node>`. */
export function buildTopology(svg: SVGSVGElement): void {
  svg.setAttribute("viewBox", "0 0 600 270");
  ZONES.forEach((zone, zi) => {
    const x0 = 10 + zi * 200;
    svg.appendChild(el("rect", { x: x0, y: 10, width: 180, height: 255, rx: 8, class: "zone" }));
    const label = el("text", { x: x0 + 90, y: 30, "text-anchor": "middle", class: "zone-label" });
    label.textContent = `zone ${zone}`;
    svg.appendChild(label);
    NODES.forEach((n, ni) => {
      const y = 45 + ni * 55;
      if (ni > 0) {
        svg.appendChild(el("line", { x1: x0 + 90, y1: y - 15, x2: x0 + 90, y2: y, class: "edge" }));
      }
      svg.appendChild(el("rect", { id: `node-${zone}-${n.id}`, x: x0 + 15, y, width: 150, height: 36, rx: 6, class: "node" }));
      const t = el("text", { x: x0 + 90, y: y + 22, "text-anchor": "middle", class: "node-label" });
      t.textContent = n.label;
      svg.appendChild(t);
    });
  });
}

/**
 * Highlight nodes that have seen hazardous records. `counts` is keyed `<zone>/<node>`.
 * The fraud gateway count is the number of hazardous records in its zone (an aggregate).
 */
export function updateTopology(svg: SVGSVGElement, counts: ReadonlyMap<string, number>): void {
  for (const zone of ZONES) {
    for (const n of NODES) {
      const key = `${zone}/${n.id}`;
      const rect = svg.querySelector<SVGRectElement>(`#node-${zone}-${n.id}`);
      if (!rect) continue;
      const c = counts.get(key) ?? 0;
      rect.setAttribute("class", c > 0 ? "node flagged" : "node");
      rect.setAttribute("data-count", String(c));
      rect.querySelector("title")?.remove();
      const title = el("title", {});
      title.textContent = `${n.label} (${zone}): ${c} hazardous records`;
      rect.appendChild(title);
    }
  }
}
