# FlowForge Design Language

FlowForge inherits the SolidCraft `Tokens` system unchanged in shape; every colour comes from a
token, never a literal in UI code. FanForge contributes one sanctioned secondary colour.

## Core tokens (sRGB hex, dark default in parentheses)

| Token | Light | Dark |
|---|---|---|
| app_bar | #343840 | #1C1F26 |
| toolbar | #F6F7F9 | #252931 |
| panel | #FAFBFC | #272B34 |
| panel_header | #ECEEF2 | #2F343E |
| border | #D0D4DC | #3F4552 |
| text | #262A32 | #DEE2E8 |
| text_dim | #6E7480 | #949BA8 |
| accent | #2678DA | #3A88EE |
| warning | #DE961E | #ECAA46 |
| error | #D63636 | #F06460 |
| field | #FFFFFF | #1E2229 |
| viewport_top | #F0F3F7 | #2E3440 |
| viewport_bottom | #CBD2DD | #2E3440 |
| grid | #C4CAD4 | #3B414C |

Also carry `accent_soft` (#D6E6FA / #2A466E) for selection fills and chips, and `hover`
(#E2EAF6 / #363D4A). The dark viewport is flat #2E3440; the light one uses the subtle gradient
above. Text on `app_bar` uses `app_bar_text`, not `text`.

## FanForge orange secondary

`secondary` = #DE8030 on light, #E89050 on dark (lifted for contrast). It is never a primary
action or status colour; blue stays the interaction colour and red/amber stay status. Orange is
reserved for the physical flow/heat story:
- streamlines and velocity vectors, and the hot end of the temperature/heat-flux ramp;
- inlet markers and flow-direction arrows;
- the temperature legend's warm segment (cold end remains `accent`);
- secondary chart series when blue is already the primary series.

## Surfaces and chrome

- Corner radius 6 px on panels, dialogs, ribbon buttons and chips; nothing sharper than 3 px.
- Borders are 1 px hairlines in `border`; never shadows as separators.
- Ribbon groups are labelled clusters: icon buttons in a row, group name in `text_dim` beneath,
  thin 1 px separators between groups, `toolbar` background. Active tool uses `accent_soft`
  fill plus `accent` 1 px stroke.
- Panel headers use `panel_header`; dialog heading bands are darker than their body, section
  bands lighter (the SolidCraft ordering test applies).
- Selected/hover states reuse SolidCraft semantics: `accent_soft` fill, `accent` outline for
  selection; `hover` for hover; failed timeline items use `error`, warnings `warning`.
- A viewport feature is coloured by meaning, never decoratively; colour is always paired with a
  label or icon so status is not colour-only.
