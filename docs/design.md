# Sobreiro's site (design)

The standing rules of the look of `site/`: the landing page (`site/index.html`) and the manual
(`site/manual/index.html`). Each rule can be checked against the files. A colour, size or motion
that is not written here is not used.

Files: `site/styles.css` (every token, face and shared component), `site/manual.css` (what the
manual adds), `site/main.js` (the page's motion), `site/manual.js` (the manual's contents bar),
`site/theme.js` (the theme switch, loaded in the head), `site/assets/fonts`, `site/assets/img`.

## Purpose

A reader who heard of Sobreiro asks three things before installing it: what it is, what it does
with their sign-in, how to get it. The first screen shows the pill on a taskbar and offers the
download. The requests drawing shows the two addresses asked. The look comes from the tool: it
asks two addresses for numbers and draws them as rings, like a cork oak trunk in section.

- The product leads. If the app can draw it, the page shows the app's own picture. The one
  reproduction is the drawn pill (below), because it moves.
- No neon accents, no cream grounds, no hard offset shadows, no floating screenshots without a
  taskbar or stage ground.

## Themes and tokens

- Two themes from one stylesheet. Every colour that changes with the theme is one token in
  `:root` written `light-dark(light, dark)`. No component picks a theme colour by other means.
- `color-scheme` is `light dark`; `html[data-theme="light"]` or `"dark"` sets one. Form controls
  and scrollbars follow it.
- With nothing stored the page follows the system, live. `theme.js` sets `data-theme` before the
  first paint and keeps `theme-color` in step.
- Light: paper and mist grounds, rings as fine heartwood lines. Dark: heartwood at night, rings as
  faint glowing lilac lines over a pool of heartwood light.
- A colour that carries a state always has a word (or `*`) beside it.

### Grounds (light / dark)

| Token | Value | Used for |
|---|---|---|
| `--g-hero`, `--g-b` | #fcfbff / #0e081d | Hero, details |
| `--g-a`, `--g-stage` | #f4f2fb / #140b2a | States, sends, details stage |
| `--g-card` | #ece8f8 / #1c1239 | Caveat, notes |
| `--g-close` | #5434da / #24135f | The ending: download and footer |

The ending is one heartwood block in both themes. Its button is paint (`--foot-btn-*`), its
hairline is `--foot-rule`, its text is `--paint` and `--paint-dim`.

### Ink and lines (light / dark)

| Token | Value | Role |
|---|---|---|
| `--fg-strong` | #1d1043 / #fbf7ef | Headings |
| `--fg` | #241a3d / #d9d1f2 | Body |
| `--fg-soft` | #5a5070 / #b9b0d9 | Secondary text |
| `--accent`, `--focus` | #5434da / #b9a3ff | Key words, endpoints, links, focus ring |
| `--amber-ink` | #9a5a00 / #f2b65c | Warning words |
| `--red-ink` | #b42318 / #ff8f80 | Error words |
| `--grey-ink` | #6b6258 / #bab2a8 | Stale or unknown words |
| `--line` | #dcd6ee / lilac at 18% | Hairline rules |
| `--stage-edge` | #e2ddf1 / lilac at 10% | The details stage's inner ring |
| `--chip-edge` | #d3cbec / lilac at 40% | Dashed and chip edges |
| `--hover-tint` | heartwood / lilac at 8-10% | Hover on nav links and the switch |

Selection, scrollbar and caret use `--select-bg`, `--select-fg`, `--scroll`, `--accent`.

### The trunk

`--ring`, `--ring-dark`, `--ring-bark`, `--ring-wood`, `--ring-glow`, `--pool-1`, `--pool-2`: by
day heartwood lines at 26-40% with no glow and no pool; at night lilac lines, a glow and a
heartwood pool under the hero chip. `--cap-bg` and `--cap-fg` ground the caption over the rings.

### Product colours

These reproduce the app and Windows. They are not brand colours.

- Hero taskbar, `--tb-*`: ground #eef0f4 / #1c1c1c, edge black / white at 9%, glyphs #1b1b1b /
  #ffffff, generic app shapes `--tb-a` and `--tb-b`, running dashes `--tb-dash`. The Start glyph
  keeps Windows' blue (`--tb-start-1`, `--tb-start-2`) inside the taskbar only.
- The drawn pill's palette, `--app-l-*` on the light taskbar and `--app-d-*` on the dark one, from
  the app's `taskbar_colours.rs` and `night_palette.rs`: ink #1a1a1a / #ffffff; track and soft
  ink are the ink at 15% and 64% / 60%; stale is the ink at 50%; purple #5a3dd1 / #a594ff, amber
  #a35f00 / #ffb020, red #c4262e / #ff6b6b. They follow the taskbar's theme, never a mix.
- Thresholds: purple below 70%, amber from 70%, red from 90%, grey with `*` when stale, always
  with a word.
- Performance bars: `--unit-old` (#9c8cdc / #6a58a8) for 1.1, `--unit-new` (heartwood / paint)
  for 2.0. Each bar's version is written beside it; figures are text.

## Type

- **Faces.** Bricolage Grotesque (display, 800; figures at 400-800) for headings, the button,
  brand, multipliers and every number. Atkinson Hyperlegible Next (400-700) for text. Consolas
  (system mono, no web mono) for endpoints and `rate_limits` on the landing page, and code in the
  manual. Segoe UI only in the drawn taskbar's clock. Inter 400 and Unbounded 700 only inside the
  drawn pill, as the app draws it.
- **Numbers** are never set in Atkinson (its slashed zero). Use the display face: the `.n` span
  (1.04em, line-height 0) in running text, and the figure styles in meters and bars. Product names
  (Windows 11, 5-hour) stay in the text face.
- **Loading.** Every face is self-hosted in `site/assets/fonts` with its OFL text
  (`OFL-<Face>.txt` beside it), `font-display: swap`. The files are cut: Bricolage (optical size,
  weight) and Atkinson (weight) to basic latin and the page's punctuation; Inter and Unbounded to
  what a pill draws (digits, %, *, the dash, "5h 7d AI", Jan-Dec). A character added to the copy
  outside those sets falls back, so cut the face again. Preload Bricolage and Atkinson only; the
  pill faces are not preloaded (their slots are fixed, nothing shifts).
- **Ramp**, tokens `--t-*` plus fluid headings:

| Step | Size | Used for |
|---|---|---|
| Display | clamp(2.5rem, 2.25rem + 1.5vw, 3.75rem), 800, -0.025em | Hero h1, manual h1 |
| Headline | clamp(2rem, 3.6vw, 3rem), 800, -0.03em | Every landing h2 |
| Manual section / topic | clamp(1.75rem, 2.8vw, 2.375rem) / 1.375rem, 800 | Manual h2 / h3 |
| Closing | clamp(1.625rem, 2.6vw, 2.25rem), 800 | The ending's heading |
| Figure | clamp(1.6rem, 2.4vw, 2rem), 800 | The four multipliers |
| Title `--t-title` | 1.25rem, 800 | Brand, key terms, state names |
| Lead `--t-lead` | 1.1875rem | Hero lede, button, section paragraphs |
| Body | 1.0625rem, line 1.6 | Text |
| Label `--t-label` | 0.9375rem | Nav, notes, footer |
| Caption `--t-caption` | 0.875rem, 700 | Captions, source notes |

- Body text lines hold to 65ch or less; manual prose to 52ch (`--measure`).

## Layout and spacing

- Container `.wrap`: 1200px, gutter `--gutter` clamp(16px, 5vw, 64px). Sections pad `--section`
  clamp(72px, 8vw, 120px). Bands alternate paper and mist; no tall empty bands.
- Section order: hero, what you see (`.states`), the details, what it sends (`.sends`), the ending
  (`.foot`). The measured figures live in the manual (How light it is); the hero says light and
  Rust in its lede, once: two lines, the second "Built with" the Rust logo and the word Rust. The
  logo is an inline `svg.rust` (`aria-hidden`, the word follows) filled with `currentColor`, so
  it takes the lede's colour in both themes and in forced colours; 1.25em, inside the line box.
  It is the Rust Foundation's logo under CC BY 4.0, credited with the change in the footer's
  `.fine` line on both pages.
- Hero: open on the page (no frame), copy beside the trunk (7/5 columns), ending on the drawn
  taskbar at the content width. The taskbar is in the first viewport at 1440x900, 2000x1000,
  1024x768, 768x1024 and 375x812. At 640px and under the trunk becomes a 160px band.
- `.states`: two by two above 640px, one column below; each `.bar-chip` holds its pill at a fixed
  zoom (2x, 1.5x or 1.35x by container width). Never four across.
- Performance (the manual's How light it is): one column in the reading column. `.charts` is a size container with
  breakpoints in rem, so they follow the reader's text size.
- Radii: 4px drawn pill ground, 6px taskbar, 8px links and brand mark, 12px chips and cards, 16px
  hero chip, 20px details stage, 999px round targets. The filled button alone has uneven corners.
- Elevation: flat grounds; one `--lift` shadow (a contact shadow under a long soft one) for the
  hero chip and the details picture; the button's shadow follows its colour.
- Layouts restack at 900px (heads), 820px (requests drawing), 760px (details), 640px (states,
  hero), 420px (brand word hidden, the mark keeps its label).

## Components

- **Filled button** `.paint-btn`: "Download Sobreiro.exe" links the release file; heartwood with
  white text by day, paint with night text at night, paint on the ending. Hover lifts 2px. The
  hero holds only the headline, one line (lightweight, Windows 11, Rust), the button and its small line
  ("Free and open source, about 12 MB"): the pill is the focus. The plans sit in the key (each row names its own)
  and in the ending's note beside the second button; the caveat covers the Windows warning.
- **Nav**: brand, Manual link, GitHub mark (`.gh`, named "Sobreiro on GitHub"), theme switch. No
  star count (nothing is fetched).
- **Theme switch** `.theme`: one 44px round button, no ring at rest, hairline on hover; moon in
  light, sun in dark, picked by CSS from the effective theme. Name and title: "Switch to dark
  theme" / "Switch to light theme". A click stores `sobreiro-theme` in localStorage, unless it
  lands on the system's theme, which clears the store. Hidden without JavaScript.
- **Bar chip** `.bar-chip`: taskbar ground in the page's theme holding a drawn pill, static.
- **Hero chip** `.heart .chip`: the same taskbar ground, 16px corners, `--lift`; holds the drawn
  pill at 2x (1.5x under 640px) in a slot as wide as the pill gets during its session, so the
  rings stay still while the figures change. It matches the app's own renders at that scale within
  a pixel.
- **Pause / play** `.play`: one 44px round button beside the hero caption, its hairline shown at rest; swaps "Pause the
  sample" / "Play the sample". A pause lasts the visit (sessionStorage). Hidden without
  JavaScript, under reduced motion and in print.
- **Hero taskbar** `.tb`: a drawn Windows 11 taskbar, 48px, 6px corners, on the content width.
  Centred Start, search and generic app shapes (no real app logos); at the right the live pill at
  real size, then system glyphs and a two-line clock in the visitor's local time, set by JS and
  hidden without it. Parts drop by container query on the taskbar's own width; Start, the pill and
  the clock always stay whole, and at least 12px stays between the pill and the nearest app.
- **Details stage** `.g-stage`: frames the app's details picture, never text. A `<picture>` with a
  dark `<source data-theme-source>` and the light `<img>`, 330 by 512, `loading="lazy"`.
  `theme.js` points the source at a stored theme so only the shown theme downloads. In the
  markup the words come first; CSS draws the picture first beside them, and under 760px after them.
- **Performance** `div.cmp`, in the manual's `#light` part: generated (see below). Bars are 10px with 5px rounded right ends
  on one scale; each pair shares a subgrid so bars stay comparable at any width. A multiplier
  under 2x gets `.slight` and the soft ink.
- **Requests drawing** `.flow-map`: Sobreiro's box (`.node`), one line labelled "Every 5 minutes",
  and a fork to the two addresses and a dashed "Nothing else" box. `aria-hidden`; a figcaption
  gives its text. Arrows are pseudo-elements. Restacks under 820px.
- **Sends** `.sends-head`: the heading, one paragraph (one request each, tokens never kept) and a
  `.manual-link` to the manual's `#data`; sign-ins, files and retries live there, not here.
- **Caveat** `.caveat`: the card ending the sends section, on `--g-card`, 12px corners; two paragraphs, "Before you install" (which ends on how to take it off, linking the manual's `#uninstall`) and "If Windows warns".
- **Product marks**: Claude and GitHub Copilot as one-colour shapes in an inline SVG sprite,
  filled with `currentColor`. Never brand colours. Windows is a generic monitor outline.
- **Mono** outside code stays on endpoints and `rate_limits`.

## The drawn pill

HTML and an inline SVG at the app's DIPs (`pill.slint`), selected by `[data-pill]`, classes
`.pill`, `.pill-hero`, `.pill-state`.

- Padding 4 by 8; Claude's text column right-aligned; 8 to the rings (26 across, stroke 3, gap 2,
  arcs from 12 o'clock with round caps); 12 to Copilot's column (AI line, reset date under it); 8
  to the 5 by 26 level bar. Inter 12px labels (11px date), Unbounded 700 11px figures, 15px lines
  (14.5px at 2x and above, as the app rounds them).
- The reset date is the 1st of next month as the app writes it (`%-d %b`, English short month:
  "1 Jan", never "Sept"). Without JS the pill shows the app's dash for an unknown reset and the
  labels name no date.
- A last reading's `*` is its own span after the figure, in Inter at the label size.
- Each pill has a static `aria-label` with its fresh figures.
- It is checked side by side against the app's render at 1x, 1.5x and 2x.
- Session: session and week count up from 15% and 45%, crossing 70% (amber) and 90% (red); AI
  goes from 17% to 31%; a hold, then a calm dip of opacity back to the fresh figures.
- Hero, taskbar and states pills play from one clock, twice (1.2s after load, then 20s after the
  first ends), only while the hero is on screen and the tab is visible, then rest on the fresh
  figures.

## Motion

- On load the hero chip settles while the rings appear from the heart outward.
- The pills' session (above), paused by the pause button. The requests drawing plays one beat of
  about 3 s each time it enters view: a dot goes to each address and returns hollow, once.. Nothing else moves except hover states and the details swap.
- No animation that starts on its own lasts over 5 s without a way to stop it.
- Reduced motion: each of these stops on its own element (`main.js` reads
  `prefers-reduced-motion`, plus targeted rules). Pills and rings are still on the fresh figures,
  bars on their final lengths, no dots, no pause button. No global kill.
- The bars' final length is the page's own state; the start state is set from JS just before they
  come in, never in print or without IntersectionObserver.
- Pills are their own layer (`will-change`) only while they play.

## The details picture

- The app draws it: `Sobreiro.exe --flyout-pictures <folder>` writes
  `flyout-both-<theme>-<colour>-<scale>x.png` (theme `light` or `dark`; colour `purple` or
  `accent`; scale `1` or `2`) into `site/assets/img`. Never hand-made, never captured from screen.
- The flyout has one style, Bars. The site shows no other style and has no style switch.
- The light render shows on the light page and the dark render on the dark page.
- State shown: Session 15%, Weekly 45%, AI credits 17%, 2,550 of 15,000 credits. Every alt text
  names the figures drawn.
- The taskbar pictures (`taskbar-tray-and-pill.png`, `taskbar-tray-only.png`) are the app's too.

## The manual

A second surface of the same system: the landing nav (Manual marked `aria-current="page"`),
grounds, faces, tokens, theme switch and footer, from `styles.css` and `theme.js`, plus
`manual.css` and `manual.js`. One centred reading column of 50rem (nav and footer keep the
container); no bands; parts are separated by a hairline.

- **First screen**: h1, one lede, and `.toc`, an ordered grid of the parts (48px rows, number in
  the display face in the accent; two columns, one under 520px). Each part ends with a
  "Back to contents" link (`.to-toc`, a 44px row). The list takes focus when it is the target.
- **Where you are** `.m-where`: a sticky bar once the contents scroll off, showing the current
  part's h2. Off without script, on screens under 25em tall, and in print. In-page jumps clear it
  with `scroll-padding-top`.
- **Steps** `.steps`: a 2.25rem disc in the button's colours with the number in the display face,
  a bold lead-size title, then its line. `.steps-sm`: a 1.75rem ringed disc in the accent.
- **Menu names** `.ui`: bold in the heading ink, never a colour; paths join names with a right
  angle quote (›, in the Atkinson cut).
- **Code**: paths, files, variables, commands and JSON in the system mono on `--code-bg`, 4px
  corners; blocks scroll sideways and take focus.
- **Note** `.callout`: the caveat's card with a bold label word. Never a coloured side bar, never
  a colour per kind.
- **Topic with a picture**: text left, picture right inside the column over 900px, below it under.
  Pictures sit on `.g-stage`, with the details' files (see above).
- **Definition rows** `dl`: name and meaning in two columns under hairlines; stacked under 560px.
- **Badges** follow the app's details. `.b-ok` "On track" and "Close to limit": soft-grey words (`--badge-soft`) after
  a 6px green dot (`--badge-ok`), no fill. Beside it a forecast line `.fc`, "~28% by then" (the
  Session row of the details picture), at regular weight, in the warning colour (`.fc-near`, and
  the dot turns amber, `.b-ok.near`) when the forecast is 90% or more. `.b-warn` ("Runs out
  <time>", "Likely used up"): outlined in `--badge-warn`, no fill. `.b-hot` ("Used up"): solid
  `--badge-hot` with `--badge-fg` text. The other states: solid on the app's track colour
  (`--badge-track`) in its ink (`--badge-ink`). The badge colours are the app's own (`night_palette.rs`), not the page's warning and error inks. Example times use one clock format. Always the word. A
  time in a badge keeps the display face.
- **Error codes** `.codes`: a line of letters (`.code-index`, 44px tall) linking one row group per
  letter, each headed by the letter and what it stands for; one table, code in the display face with its level as a word under it
  (amber Warning, red Error), what happened, what to do; rows have the code as id and highlight
  when targeted. Under 700px on screen each row is a block. In print always the table.
- **Anchors**: every h3 has an id from its words, so any topic can be linked. Sections and linked
  h3s take `tabindex="-1"` so an in-page link moves focus.
- **Parts**: Install, Connect, What it shows, Menu and options (the menu, Bar colour, Pace, Show; Bar colour shows the Session row cropped from both renders, purple beside the accent),
  Live usage, What it reads and sends, How light it is (generated), Uninstall, Known limits, Error codes. A topic with a picture
  holds only what describes the picture; a list that runs long beside it is a topic of its own.

## Generated parts

Never hand-edit these; change the source and regenerate.

- The comparison section, between `<!-- comparison: … -->` and `<!-- /comparison -->` in
  `site/manual/index.html`, and the bar lengths between `/* comparison: … */` and `/* /comparison */` in
  `site/styles.css`: written by `node scripts/comparison.mjs` from `docs/baseline.md`.
- The manual's error-code table: written by `cargo test -p sobreiro-core manual_codes` from the
  catalogue (`core/tests/all/manual_codes.rs`).

## The share picture

- Source: `scripts/og.html`, captured at 1200 by 630 CSS pixels and 100% zoom to
  `site/assets/img/og-3.png`.
- When the picture changes, raise the number in its name and in the `og:image` tags of both
  pages, so apps that keep a copy fetch the new one.
- The `og:image:alt` and `twitter:image:alt` text matches the headline and figures the picture
  shows, and is the same on both pages.

## Print

The light page in either theme, no grounds, links to other hosts followed by their address.
Landing page: 4 sheets of A4 or Letter, portrait or landscape; the hero copy beside its chip, the
requests drawing, the caveat and the ending on the last sheet. Manual: steps as ringed discs,
notes and code as outlines, renders at 200px, the table's head repeated. The pause button, the
where-you-are bar and the back links are hidden.

## Accessibility and delivery

- **No script**: everything reads without JavaScript. Without it the theme switch and the pause button
  are hidden, the pills and the taskbar clock show the sample date and time in the markup, and
  the trunk shows plain rings from the markup.
- **Targets and focus**: every control is at least 44px tall and wide (nav links, brand, switch,
  GitHub mark, pause, back links, links inside running text padded to 44px). The focus ring is
  3px `--focus` with 3px offset (`--paint` on the ending), on every interactive element.
- **Contrast**: every text and state pair passes WCAG AA in both themes; the lowest is amber on
  mist, 4.9:1. Check a new pair in both themes before it ships.
- **Text size**: the page works at 200% text and wide text spacing with no clipped or overlapping
  text; breakpoints that hold text use rem or container queries. Under 360px the button label
  keeps one line or wraps without overflow.
- **Strict CSP**: each page carries the same `Content-Security-Policy` meta tag (`default-src 'none'`, scripts, styles, images and fonts from `'self'` only, apart from the visit counter's script and its reports, from one host; `scripts/check-site.mjs` holds the exact policy). No inline `style` attribute, no inline script, no inline event handler, nothing
  loaded from another host (fonts, images, scripts and styles are all same-origin). Lengths that
  look dynamic are set from `data-*` attributes in the stylesheet or from classes.
- **Structure**: a skip link (`.skip`), one h1 per page, sections labelled by their headings,
  `theme-color` per scheme, decorative drawings `aria-hidden` with a text equivalent.
