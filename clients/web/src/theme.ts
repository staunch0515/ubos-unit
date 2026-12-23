// The design tokens of the UBOS design system 1.0 (DSN-WSP-211…214, DEC-081) as CSS custom
// properties. The token file of the specification is the one source: no colour, size or
// radius is written in this client.

import tokens from "../../../docs/50-system/40-systems/06-wsp/design/tokens.json";

function colours(theme: Record<string, string>): string {
  return Object.entries(theme)
    .map(([name, value]) => `--c-${name}:${value};`)
    .join("");
}

function family(face: { family: string; fallback: string[] }): string {
  return [face.family, ...face.fallback].map((f) => (f.includes(" ") ? `"${f}"` : f)).join(",");
}

/** Colour and mark of a state the design system names; other states are neutral. */
export function stateStyle(state: string): { colour: string; mark?: string } {
  const known = (tokens.states as Record<string, { color: string; mark?: string }>)[state];
  return known ? { colour: known.color, mark: known.mark } : { colour: "muted" };
}

export function installTheme(): void {
  const t = tokens;
  const density = t.density.compact;
  const sizes = Object.entries(t.type.scale_px)
    .map(([name, px]) => `--s-${name}:${px}px;`)
    .join("");
  const root =
    colours(t.color.light) +
    sizes +
    `--font-ui:${family(t.type.ui)};--font-mono:${family(t.type.mono)};` +
    `--font-features:${t.type.ui.features.map((f) => `"${f}"`).join(",")};` +
    `--label-size:${t.type.label.size_px}px;--label-spacing:${t.type.label.letter_spacing_em}em;` +
    `--row:${density.row_px}px;--cell-x:${density.cell_x_px}px;` +
    `--radius:${t.shape.radius_px}px;--radius-frame:${t.shape.frame_radius_px}px;--radius-pill:${t.shape.pill_radius_px}px;` +
    `--nav-width:${t.layout.nav_width_px}px;`;
  const style = document.createElement("style");
  style.textContent = `:root{${root}}@media (prefers-color-scheme: dark){:root{${colours(t.color.dark)}}}`;
  document.head.append(style);
}

/** Below this width the navigation moves above the working area (DSN-WSP-212). */
export const SINGLE_COLUMN_BELOW = tokens.layout.single_column_below_px;
