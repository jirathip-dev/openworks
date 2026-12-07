import { css, gated, type Pair, type Scale } from "@jirathip-dev/blocks";

const pair: Pair = {
  light: {
    label: "openworks light",
    "color-scheme": "light",
    tokens: {
      "--bg": "#f3f2ee",
      "--card": "#ffffff",
      "--edge": "#c9c6bd",
      "--line": "#e2dfd7",
      "--scrim": "#1a1c1f59",
      "--fg": "#1b1e22",
      "--mute": "#585d64",
      "--l": "#1d4d8f",
      "--link": "#1d4d8f",
      "--g": "#2e7a3c",
      "--a": "#9a5c00",
      "--r": "#b4271f",
      "--p": "#6a4c9c",
      "--c": "#0f6e77",
      "--fk-l": "#1d4d8f",
      "--fk-p": "#5d4289",
      "--fk-c": "#0c5f67",
      "--fk-g": "#276a33",
      "--fk-a": "#7f4c00",
    },
  },
  dark: {
    label: "openworks dark",
    "color-scheme": "dark",
    tokens: {
      "--bg": "#14171a",
      "--card": "#1c2024",
      "--edge": "#3b4249",
      "--line": "#2a3036",
      "--scrim": "#000000a6",
      "--fg": "#e9e7e2",
      "--mute": "#a5abb2",
      "--l": "#8db6f2",
      "--link": "#8db6f2",
      "--g": "#6cbf78",
      "--a": "#e3a43c",
      "--r": "#f08a80",
      "--p": "#b89ef0",
      "--c": "#5fc3cb",
      "--fk-l": "#8db6f2",
      "--fk-p": "#c4aff2",
      "--fk-c": "#7fd0d6",
      "--fk-g": "#8fd09a",
      "--fk-a": "#ecb862",
    },
  },
};

const style: Scale = {
  type: "default",
  surface: "solid",
  fills: "tint",
  buttons: "filled",
  marks: "symbols",
  sections: "title",
  radius: 0.5,
  space: 1.1,
  motion: 1,
  easing: "calm",
};

const layout = `@media (min-width:600px){
:is(.scr,.scr-main)>.sd{position:fixed;top:0;bottom:0;left:0;height:auto;width:var(--rail);contain:none}
.scr:is(:has(>.sd),:has(>.scr-cols>.scr-main>.sd)){padding-left:calc(4 * var(--s4))}
}
@media (min-width:1100px){
:is(.scr,.scr-main)>.sd,:is(.scr,.scr-main)>.sd .sdp{width:var(--side)}
:is(.scr,.scr-main)>.sd[data-side=rail] :is(.sdl,.sdgt,.sdc){position:static;width:auto;height:auto;overflow:hidden;clip-path:none}
:is(.scr,.scr-main)>.sd[data-side=rail] .sdk .tag{position:static;padding:0 var(--s1)}
.scr:is(:has(>.sd),:has(>.scr-cols>.scr-main>.sd)){padding-left:calc(14 * var(--s4))}
}
@media (max-width:599px){
:is(.scr,.scr-main)>.sd{position:relative;height:auto;min-height:0;contain:none;margin:calc(-1 * var(--s2)) 0 var(--s1);padding:0;background:none;border:0}
:is(.scr,.scr-main)>.sd .sdn{display:none}
:is(.scr,.scr-main)>.sd .sdm{gap:var(--s1);min-height:var(--hit);padding:0 var(--s1);background:none;border:0;color:var(--link);font-size:var(--fs-meta);font-weight:600}
:is(.scr,.scr-main)>.sd .sdm>span::after{content:" Menu"}
}
.tm{--wkd:color-mix(in srgb,var(--line) 45%,transparent)}
.tmw{--day:max(24px,(100cqw - var(--lab) - 2px) / var(--n))}
.tmd>span:is(:nth-child(7n+6),:nth-child(7n)):not(.off){background:var(--wkd)}
.tm.z1 .tmn{background:linear-gradient(to right,var(--line) 1px,transparent 1px) 0 0/var(--day) 100%,linear-gradient(to right,transparent calc(5 * var(--day)),var(--wkd) 0) 0 0/calc(7 * var(--day)) 100%}
.tmo,.tmd>.off{background:repeating-linear-gradient(135deg,var(--edge) 0 1px,transparent 1px 5px),color-mix(in srgb,var(--line) 70%,var(--bg))}
.tmd>.off{color:var(--fg);font-weight:600}
.tmb{font-size:var(--fs-meta)}
.tmb.out{padding:0 var(--s1) 0 calc(var(--s1) + 3px)}
.tmb.out>.tmbx{position:static;max-width:none;color:inherit}
.tmgs:after,.tmge:after{opacity:0}
.tmb:hover :is(.tmgs,.tmge):after,:is(.tmgs,.tmge):focus-visible:after{opacity:1}
@container (width < 600px){
.spl:has(>:nth-child(5)){flex-direction:column;gap:var(--s1)}
.spl:has(>:nth-child(5)) .spi,.spl:has(>:nth-child(5)) .spi:last-child{flex:none;max-width:none}
.spl:has(>:nth-child(5)) .spc{flex-direction:row;align-items:center;gap:var(--s2);min-height:28px}
.spl:has(>:nth-child(5)) .spr{margin:0}
.spl:has(>:nth-child(5)) .spk{display:none}
.spl:has(>:nth-child(5)) :is(.spn,.sps){display:block;padding:0}
.spl:has(>:nth-child(5))+.spx{display:none}
}
@container (max-width:560px){
.lqr{grid-template-columns:minmax(0,1fr) 6em var(--hit);row-gap:0;padding:var(--s1) 0}
.lqn,.lqk{display:none}
.lqc,.lqc.num{grid-column:auto}
.lqx{grid-column:auto;grid-row:auto}
}
.heat .hmw>table{width:calc(100% + 2 * var(--seam))}
.heat thead th,.heat tbody td{width:auto;max-width:none}
.card[data-id^="pick-"] .b-card__actions>button{height:var(--hit)}
`;

export const theme = (): string => `${css(gated(pair), style)}\n${layout}`;
