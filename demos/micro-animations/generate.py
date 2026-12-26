#!/usr/bin/env python3
"""Generate static + animated SVG micro-interaction examples for CVKG.

10 color schemes x 16 standard micro-interaction types = 160 pairs (320 SVGs).
Each pair shares identical geometry and palette; only motion differs.
Run: python3 demos/micro-animations/generate.py
"""

from pathlib import Path
import html

OUT = Path(__file__).resolve().parent

# Each palette: (slug, title, background top, background bottom, surface,
# surface_hover, border, accent, accent_soft, text, muted)
PALETTES = [
    ("cyan-iron", "Cyan / Iron", "#0d1117", "#151b24", "#1d2733", "#24313f",
     "#2c3a49", "#33ffff", "#0d4a4f", "#e8f0f7", "#8b98a8"),
    ("gold-brown", "Gold / Brown", "#17120d", "#221a12", "#2b2116", "#382b1c",
     "#4a3926", "#f5c451", "#6b4b16", "#f7ecd8", "#b39a79"),
    ("magenta-blue", "Magenta / Blue", "#0d0e1c", "#161830", "#1b1d3a", "#24274b",
     "#333761", "#ff4fd8", "#4a2560", "#f2eaff", "#9a9ec7"),
    ("gold-dark-green", "Gold / Dark Green", "#0b1511", "#122019", "#182920", "#20362a",
     "#2b4738", "#f2c14e", "#5d4a1c", "#f3f0e2", "#92a89a"),
    ("white-slate-black", "White / Slate Black", "#0b0e12", "#14191f", "#1e242c", "#29313b",
     "#3a4552", "#ffffff", "#5a6675", "#ffffff", "#a3afbd"),
    ("light-green-dark-green", "Light Green / Dark Green", "#0a1610", "#112319", "#183024", "#20402f",
     "#2d5440", "#8ef5a8", "#2f6b45", "#ecfff1", "#9cc4a9"),
    ("light-blue-dark-blue", "Light Blue / Dark Blue", "#091321", "#10203a", "#162b4a", "#1d395f",
     "#294c78", "#7cc4ff", "#1e507e", "#eaf6ff", "#9ab8d6"),
    ("red-maroon", "Red / Maroon", "#1a0c0e", "#261115", "#33161b", "#451e24",
     "#5c2931", "#ff5c6c", "#7a242e", "#fff0f1", "#c49aa0"),
    ("silver-grey", "Silver / Grey", "#121417", "#1b1e22", "#262a2f", "#32373e",
     "#454b54", "#e2e8f0", "#6b7480", "#f8fafc", "#a8b0ba"),
    ("white-grey", "White / Grey", "#141414", "#1e1e1e", "#272727", "#333333",
     "#484848", "#ffffff", "#707070", "#ffffff", "#b5b5b5"),
]


def svg_wrap(title, preset, body, desc, extra_defs=""):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="420" height="180" viewBox="0 0 420 180" role="img" aria-label="{html.escape(title)}">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{{BG0}}"/>
      <stop offset="100%" stop-color="{{BG1}}"/>
    </linearGradient>
    <filter id="glow" x="-50%" y="-70%" width="200%" height="240%">
      <feGaussianBlur stdDeviation="4" result="b"/>
      <feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
    <clipPath id="card"><rect x="0" y="0" width="420" height="180" rx="12"/></clipPath>
    {extra_defs}
  </defs>
  <g clip-path="url(#card)">
    <rect width="420" height="180" fill="url(#bg)"/>
    <text x="24" y="30" fill="{{MUTED}}" font-family="ui-monospace, monospace" font-size="10" letter-spacing="1.1">{html.escape(title)}</text>
    <text x="24" y="50" fill="{{ACCENT}}" font-family="system-ui, sans-serif" font-size="12.5" font-weight="600">{html.escape(desc)}</text>
    <text x="24" y="158" fill="{{MUTED}}" font-family="ui-monospace, monospace" font-size="9.5" letter-spacing="0.4">{html.escape(preset)}</text>
    {body}
  </g>
</svg>
'''


def fill(p, key):
    return p[key]


def render(p, kind, animated):
    """Return SVG text for one palette + interaction + static/animated."""
    slug, title, bg0, bg1, surf, surfh, border, accent, soft, text, muted = p
    C = {
        "BG0": bg0, "BG1": bg1, "SURF": surf, "SURFH": surfh,
        "BORDER": border, "ACCENT": accent, "SOFT": soft,
        "TEXT": text, "MUTED": muted,
    }
    a = animated
    dur = "2.6s"
    # helper for keyTimes / calcMode
    ease = 'calcMode="spline" keySplines="0.2 0.8 0.2 1; 0 0 1 1; 0.4 0 0.2 1; 0 0 1 1"'

    if kind == "01-button-press":
        label = "Press / Release"
        preset = "snappy 800/30/0.4 · scale 1.00 → 0.97 → 1.00"
        if not a:
            body = f'''<rect x="130" y="76" width="160" height="48" rx="10" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <text x="210" y="105" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="14" font-weight="600">Deploy</text>'''
            desc = "Rest state"
        else:
            body = f'''<g>
        <animateTransform attributeName="transform" type="translate" values="210 100;210 100;210 100;210 100;210 100" keyTimes="0;0.15;0.24;0.38;1" dur="{dur}" repeatCount="indefinite"/>
        <g>
          <animateTransform attributeName="transform" type="scale" values="1;1;0.97;1;1" keyTimes="0;0.15;0.24;0.38;1" dur="{dur}" repeatCount="indefinite"/>
          <g transform="translate(-210,-100)">
            <rect x="130" y="76" width="160" height="48" rx="10" fill="{{SURF}}" stroke="{{ACCENT}}" stroke-width="1.5">
              <animate attributeName="stroke-opacity" values="0.4;0.4;1;0.4;0.4" keyTimes="0;0.15;0.24;0.38;1" dur="{dur}" repeatCount="indefinite"/>
            </rect>
            <text x="210" y="105" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="14" font-weight="600">Deploy</text>
          </g>
        </g>
      </g>
      <circle cx="260" cy="100" r="6" fill="none" stroke="{{ACCENT}}" stroke-width="1.5" opacity="0">
        <animate attributeName="r" values="6;6;44" keyTimes="0;0.20;0.42" dur="{dur}" repeatCount="indefinite"/>
        <animate attributeName="opacity" values="0;0;0.6;0" keyTimes="0;0.20;0.26;0.42" dur="{dur}" repeatCount="indefinite"/>
      </circle>'''
            desc = "Press → 0.97× spring → release"

    elif kind == "02-hover-lift":
        label = "Hover Lift"
        preset = "fluid 400/22/0.5 · translateY 0 → -4 · border + glow"
        if not a:
            body = f'''<rect x="130" y="76" width="160" height="48" rx="10" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <text x="210" y="105" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="14" font-weight="600">Inspect</text>'''
            desc = "Rest state"
        else:
            body = f'''<ellipse cx="210" cy="133" rx="62" ry="5" fill="{{ACCENT}}" opacity="0">
        <animate attributeName="opacity" values="0;0;0.18;0" keyTimes="0;0.22;0.40;0.72" dur="{dur}" repeatCount="indefinite"/>
      </ellipse>
      <g>
        <animateTransform attributeName="transform" type="translate" values="0 0;0 0;0 -4;0 -4;0 0;0 0" keyTimes="0;0.22;0.40;0.58;0.74;1" dur="{dur}" repeatCount="indefinite"/>
        <rect x="130" y="76" width="160" height="48" rx="10" fill="{{SURFH}}" stroke="{{BORDER}}" stroke-width="1.5">
          <animate attributeName="stroke" values="{{BORDER}};{{BORDER}};{{ACCENT}};{{ACCENT}};{{BORDER}};{{BORDER}}" keyTimes="0;0.22;0.40;0.58;0.74;1" dur="{dur}" repeatCount="indefinite"/>
        </rect>
        <text x="210" y="105" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="14" font-weight="600">Inspect</text>
      </g>
      <path d="M300 125 l0 16 l4 -4 l4 8 l3 -1.5 l-4 -8 l6 0 z" fill="{{ACCENT}}" filter="url(#glow)">
        <animateTransform attributeName="transform" type="translate" values="0 0;0 0;-22 -30;-22 -30;0 0;0 0" keyTimes="0;0.14;0.34;0.58;0.78;1" dur="{dur}" repeatCount="indefinite"/>
      </path>'''
            desc = "Hover enter → lift + glow → exit"

    elif kind == "03-toggle":
        label = "Toggle Switch"
        preset = "snappy 800/30/0.4 · thumb 182 ⇄ 238 · interruptible"
        if not a:
            body = f'''<rect x="160" y="74" width="100" height="44" rx="22" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <circle cx="182" cy="96" r="16" fill="{{MUTED}}"/>'''
            desc = "Off state"
        else:
            body = f'''<rect x="160" y="74" width="100" height="44" rx="22" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5">
        <animate attributeName="fill" values="{{SURF}};{{SURF}};{{SOFT}};{{SOFT}};{{SURF}};{{SURF}}" keyTimes="0;0.18;0.32;0.62;0.78;1" dur="{dur}" repeatCount="indefinite"/>
        <animate attributeName="stroke" values="{{BORDER}};{{BORDER}};{{ACCENT}};{{ACCENT}};{{BORDER}};{{BORDER}}" keyTimes="0;0.18;0.32;0.62;0.78;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>
      <circle cx="182" cy="96" r="16" fill="{{MUTED}}">
        <animate attributeName="cx" values="182;182;240;238;240;182;182" keyTimes="0;0.18;0.32;0.36;0.62;0.78;1" dur="{dur}" repeatCount="indefinite"/>
        <animate attributeName="fill" values="{{MUTED}};{{MUTED}};{{ACCENT}};{{ACCENT}};{{MUTED}};{{MUTED}}" keyTimes="0;0.18;0.32;0.62;0.78;1" dur="{dur}" repeatCount="indefinite"/>
      </circle>'''
            desc = "Off → On spring · mid-flight reversal"

    elif kind == "04-focus-ring":
        label = "Focus Ring"
        preset = "fluid 400/22/0.5 · ring bloom · instant under reduced motion"
        if not a:
            body = f'''<rect x="110" y="74" width="200" height="44" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <text x="126" y="101" fill="{{MUTED}}" font-family="system-ui, sans-serif" font-size="13">Search nodes…</text>
      <rect x="288" y="88" width="2" height="16" fill="{{BORDER}}"/>'''
            desc = "Unfocused input"
        else:
            body = f'''<rect x="110" y="74" width="200" height="44" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5">
        <animate attributeName="stroke" values="{{BORDER}};{{BORDER}};{{ACCENT}};{{ACCENT}};{{BORDER}};{{BORDER}}" keyTimes="0;0.18;0.34;0.62;0.78;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>
      <rect x="106" y="70" width="208" height="52" rx="11" fill="none" stroke="{{ACCENT}}" stroke-width="2" opacity="0" filter="url(#glow)">
        <animate attributeName="opacity" values="0;0;0.85;0.85;0;0" keyTimes="0;0.18;0.34;0.62;0.78;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>
      <text x="126" y="101" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="13">Search nodes…</text>
      <rect x="242" y="88" width="2" height="16" fill="{{ACCENT}}" opacity="0">
        <animate attributeName="opacity" values="0;0;1;1;0;0" keyTimes="0;0.18;0.34;0.62;0.78;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>'''
            desc = "Focus enter → ring bloom → exit"

    elif kind == "05-disabled-state":
        label = "Disabled Transition"
        preset = "snappy 800/30/0.4 · opacity 1.0 → 0.4 · instant clarity"
        if not a:
            body = f'''<rect x="130" y="76" width="160" height="48" rx="10" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <text x="210" y="105" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="14" font-weight="600">Commit</text>'''
            desc = "Enabled"
        else:
            body = f'''<g opacity="1">
        <animate attributeName="opacity" values="1;1;0.4;0.4;1;1" keyTimes="0;0.20;0.30;0.60;0.70;1" dur="{dur}" repeatCount="indefinite"/>
        <rect x="130" y="76" width="160" height="48" rx="10" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
        <text x="210" y="105" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="14" font-weight="600">Commit</text>
      </g>
      <path d="M305 85 l14 14 m0 -14 l-14 14" stroke="{{ACCENT}}" stroke-width="1.5" opacity="0" stroke-linecap="round">
        <animate attributeName="opacity" values="0;0;0.9;0.9;0;0" keyTimes="0;0.20;0.30;0.60;0.70;1" dur="{dur}" repeatCount="indefinite"/>
      </path>'''
            desc = "Enabled → disabled → restore"

    elif kind == "06-tab-indicator":
        label = "Tab Indicator Slide"
        preset = "fluid 400/22/0.5 · underline x 110 ⇄ 230"
        tabs = f'''<text x="145" y="100" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="13">Graph</text>
      <text x="275" y="100" text-anchor="middle" fill="{{MUTED}}" font-family="system-ui, sans-serif" font-size="13">Nodes</text>
      <line x1="110" y1="116" x2="310" y2="116" stroke="{{BORDER}}" stroke-width="1"/>'''
        if not a:
            body = tabs + f'\n      <rect x="110" y="113" width="70" height="4" rx="2" fill="{{ACCENT}}"/>'
            desc = "Tab 1 active"
        else:
            body = tabs + f'''
      <rect x="110" y="113" width="70" height="4" rx="2" fill="{{ACCENT}}">
        <animate attributeName="x" values="110;110;240;240;110;110" keyTimes="0;0.20;0.38;0.60;0.78;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>'''
            desc = "Indicator slides between tabs"

    elif kind == "07-tab-crossfade":
        label = "Tab Content Crossfade"
        preset = "fluid 400/22/0.5 · opacity swap"
        if not a:
            body = f'''<rect x="110" y="74" width="200" height="48" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>
      <text x="210" y="103" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="13">Graph view</text>'''
            desc = "Content A"
        else:
            body = f'''<rect x="110" y="74" width="200" height="48" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>
      <text x="210" y="103" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="13" opacity="1">Graph view
        <animate attributeName="opacity" values="1;1;0;0;1;1" keyTimes="0;0.22;0.38;0.60;0.76;1" dur="{dur}" repeatCount="indefinite"/>
      </text>
      <text x="210" y="103" text-anchor="middle" fill="{{ACCENT}}" font-family="system-ui, sans-serif" font-size="13" opacity="0">Node list
        <animate attributeName="opacity" values="0;0;1;1;0;0" keyTimes="0;0.22;0.38;0.60;0.76;1" dur="{dur}" repeatCount="indefinite"/>
      </text>'''
            desc = "A → B crossfade → A"

    elif kind == "08-modal-open":
        label = "Modal Open / Close"
        preset = "heavy 200/18/0.8 enter · snappy 800/30/0.4 exit"
        if not a:
            body = f'''<rect x="120" y="62" width="180" height="78" rx="10" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <text x="140" y="88" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="13" font-weight="600">Confirm action</text>
      <text x="140" y="108" fill="{{MUTED}}" font-family="system-ui, sans-serif" font-size="11">Apply changes to graph?</text>'''
            desc = "Open"
        else:
            body = f'''<rect x="0" y="0" width="420" height="180" fill="{{BG0}}" opacity="0">
        <animate attributeName="opacity" values="0;0;0.6;0.6;0;0" keyTimes="0;0.16;0.32;0.62;0.78;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>
      <g>
        <animateTransform attributeName="transform" type="translate" values="0 12;0 12;0 0;0 0;0 12;0 12" keyTimes="0;0.16;0.36;0.60;0.76;1" dur="{dur}" repeatCount="indefinite"/>
        <animate attributeName="opacity" values="0;0;1;1;0;0" keyTimes="0;0.16;0.32;0.62;0.78;1" dur="{dur}" repeatCount="indefinite"/>
        <rect x="120" y="62" width="180" height="78" rx="10" fill="{{SURFH}}" stroke="{{ACCENT}}" stroke-width="1.5"/>
        <text x="140" y="88" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="13" font-weight="600">Confirm action</text>
        <text x="140" y="108" fill="{{MUTED}}" font-family="system-ui, sans-serif" font-size="11">Apply changes to graph?</text>
      </g>'''
            desc = "Backdrop fade + slide in / out"

    elif kind == "09-backdrop-fade":
        label = "Backdrop Fade"
        preset = "fluid 400/22/0.5 in · snappy 800/30/0.4 out"
        if not a:
            body = f'''<rect width="420" height="180" fill="{{BG0}}" opacity="0.55"/>
      <rect x="150" y="72" width="120" height="44" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <text x="210" y="99" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="12">Sheet</text>'''
            desc = "Backdrop visible"
        else:
            body = f'''<rect width="420" height="180" fill="{{BG0}}" opacity="0">
        <animate attributeName="opacity" values="0;0;0.65;0.65;0;0" keyTimes="0;0.18;0.38;0.62;0.76;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>
      <rect x="150" y="72" width="120" height="44" rx="8" fill="{{SURF}}" stroke="{{ACCENT}}" stroke-width="1.5">
        <animate attributeName="stroke-opacity" values="0.4;0.4;1;1;0.4;0.4" keyTimes="0;0.18;0.38;0.62;0.76;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>
      <text x="210" y="99" text-anchor="middle" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="12">Sheet</text>'''
            desc = "Context shift"

    elif kind == "10-toast-enter":
        label = "Toast Enter / Dismiss"
        preset = "heavy 200/18/0.8 enter · snappy 800/30/0.4 dismiss"
        if not a:
            body = f'''<rect x="130" y="74" width="190" height="44" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <circle cx="150" cy="96" r="5" fill="{{ACCENT}}"/>
      <text x="164" y="100" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="12">Graph synced</text>'''
            desc = "Toast visible"
        else:
            body = f'''<g>
        <animateTransform attributeName="transform" type="translate" values="0 18;0 18;0 0;0 0;0 -12;0 -12" keyTimes="0;0.16;0.34;0.62;0.76;1" dur="{dur}" repeatCount="indefinite"/>
        <animate attributeName="opacity" values="0;0;1;1;0;0" keyTimes="0;0.16;0.32;0.62;0.76;1" dur="{dur}" repeatCount="indefinite"/>
        <rect x="130" y="74" width="190" height="44" rx="8" fill="{{SURFH}}" stroke="{{ACCENT}}" stroke-width="1.5"/>
        <circle cx="150" cy="96" r="5" fill="{{ACCENT}}"/>
        <text x="164" y="100" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="12">Graph synced</text>
      </g>'''
            desc = "Slide up → dismiss"

    elif kind == "11-list-stagger":
        label = "List Item Stagger"
        preset = "snappy 800/30/0.4 · 40ms stagger · 3 rows"
        rows = ""
        for i in range(3):
            y = 64 + i * 26
            if not a:
                rows += f'''<rect x="130" y="{y}" width="160" height="20" rx="5" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>
      <rect x="140" y="{y+7}" width="{70 + i*22}" height="6" rx="3" fill="{{MUTED}}" opacity="0.7"/>
      '''
            else:
                beg = 0.10 + i * 0.05
                kt = f"0;{beg:.2f};{beg+0.12:.2f};1"
                rows += f'''<g opacity="0">
        <animateTransform attributeName="transform" type="translate" values="0 8;0 8;0 0;0 0" keyTimes="{kt}" dur="{dur}" repeatCount="indefinite"/>
        <animate attributeName="opacity" values="0;0;1;1" keyTimes="{kt}" dur="{dur}" repeatCount="indefinite"/>
        <rect x="130" y="{y}" width="160" height="20" rx="5" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>
        <rect x="140" y="{y+7}" width="{70 + i*22}" height="6" rx="3" fill="{{ACCENT}}" opacity="0.7"/>
      </g>
      '''
        body = rows.rstrip()
        desc = "Rest list" if not a else "Sequential entrance (40ms stagger)"

    elif kind == "12-item-select":
        label = "Item Hover / Selection"
        preset = "fluid hover → snappy selection · highlight + check"
        rows = ""
        for i in range(3):
            y = 62 + i * 26
            rows += f'<text x="140" y="{y+14}" fill="{{MUTED}}" font-family="system-ui, sans-serif" font-size="11">Node {i+1}</text>\n'
        if not a:
            body = rows + f'<rect x="126" y="86" width="168" height="22" rx="5" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>'
            desc = "No selection"
        else:
            body = rows + f'''<rect x="126" y="86" width="168" height="22" rx="5" fill="{{SOFT}}" stroke="{{ACCENT}}" stroke-width="1.5" opacity="0">
        <animate attributeName="opacity" values="0;0;1;1;0;0" keyTimes="0;0.18;0.32;0.60;0.74;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>
      <path d="M274 97 l4 4 l7 -8" fill="none" stroke="{{ACCENT}}" stroke-width="2" stroke-linecap="round" opacity="0">
        <animate attributeName="opacity" values="0;0;1;1;0;0" keyTimes="0;0.22;0.34;0.60;0.74;1" dur="{dur}" repeatCount="indefinite"/>
      </path>'''
            desc = "Selection highlight + check"

    elif kind == "13-reorder-drop":
        label = "Reorder / Drop Settle"
        preset = "heavy drag → bouncy 300/12/0.6 settle"
        if not a:
            body = f'''<rect x="130" y="64" width="160" height="22" rx="5" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>
      <rect x="130" y="90" width="160" height="22" rx="5" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>
      <text x="142" y="79" fill="{{MUTED}}" font-family="system-ui, sans-serif" font-size="11">Alpha</text>
      <text x="142" y="105" fill="{{MUTED}}" font-family="system-ui, sans-serif" font-size="11">Beta</text>'''
            desc = "Sorted list"
        else:
            body = f'''<rect x="130" y="64" width="160" height="22" rx="5" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>
      <text x="142" y="79" fill="{{MUTED}}" font-family="system-ui, sans-serif" font-size="11">Alpha</text>
      <g>
        <animateTransform attributeName="transform" type="translate" values="0 -26;0 -26;0 26;0 22;0 26;0 26;0 -26" keyTimes="0;0.14;0.42;0.50;0.58;0.72;1" dur="{dur}" repeatCount="indefinite"/>
        <rect x="130" y="64" width="160" height="22" rx="5" fill="{{SOFT}}" stroke="{{ACCENT}}" stroke-width="1.5"/>
        <text x="142" y="79" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="11">Beta (dragging)</text>
      </g>'''
            desc = "Drag → bouncy settle"

    elif kind == "14-validation-error":
        label = "Validation Error Shake"
        preset = "bouncy 300/12/0.6 · horizontal shake + error tint"
        if not a:
            body = f'''<rect x="110" y="74" width="200" height="44" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <text x="126" y="101" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="13">user@domain</text>'''
            desc = "Neutral input"
        else:
            body = f'''<g>
        <animateTransform attributeName="transform" type="translate" values="0 0;0 0;-5 0;5 0;-3 0;0 0;0 0" keyTimes="0;0.22;0.26;0.32;0.38;0.44;1" dur="{dur}" repeatCount="indefinite"/>
        <rect x="110" y="74" width="200" height="44" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5">
          <animate attributeName="stroke" values="{{BORDER}};{{BORDER}};{{ACCENT}};{{ACCENT}};{{BORDER}};{{BORDER}}" keyTimes="0;0.22;0.28;0.60;0.76;1" dur="{dur}" repeatCount="indefinite"/>
        </rect>
        <text x="126" y="101" fill="{{TEXT}}" font-family="system-ui, sans-serif" font-size="13">user@domain</text>
      </g>
      <text x="110" y="136" fill="{{ACCENT}}" font-family="system-ui, sans-serif" font-size="10" opacity="0">Invalid address
        <animate attributeName="opacity" values="0;0;1;1;0;0" keyTimes="0;0.22;0.30;0.60;0.74;1" dur="{dur}" repeatCount="indefinite"/>
      </text>'''
            desc = "Shake + error message"

    elif kind == "15-counter-tick":
        label = "Numeric Counter Tick"
        preset = "snappy 800/30/0.4 · digit roll"
        if not a:
            body = f'''<rect x="145" y="70" width="130" height="50" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5"/>
      <text x="210" y="103" text-anchor="middle" fill="{{TEXT}}" font-family="ui-monospace, monospace" font-size="22" font-weight="700">1,248</text>'''
            desc = "Stable value"
        else:
            body = f'''<rect x="145" y="70" width="130" height="50" rx="8" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1.5">
        <animate attributeName="stroke" values="{{BORDER}};{{BORDER}};{{ACCENT}};{{ACCENT}};{{BORDER}};{{BORDER}}" keyTimes="0;0.20;0.30;0.50;0.62;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>
      <g>
        <animateTransform attributeName="transform" type="translate" values="0 0;0 0;0 -6;0 0;0 0" keyTimes="0;0.20;0.28;0.38;1" dur="{dur}" repeatCount="indefinite"/>
        <text x="210" y="103" text-anchor="middle" fill="{{ACCENT}}" font-family="ui-monospace, monospace" font-size="22" font-weight="700" opacity="0">1,248
          <animate attributeName="opacity" values="0;0;1;0;0" keyTimes="0;0.20;0.28;0.38;1" dur="{dur}" repeatCount="indefinite"/>
        </text>
      </g>
      <text x="210" y="103" text-anchor="middle" fill="{{TEXT}}" font-family="ui-monospace, monospace" font-size="22" font-weight="700">1,249</text>'''
            desc = "Digit roll on update"

    elif kind == "16-progress-fill":
        label = "Progress Fill"
        preset = "fluid 400/22/0.5 · bar width 20 → 160"
        if not a:
            body = f'''<rect x="120" y="90" width="180" height="12" rx="6" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>
      <rect x="120" y="90" width="20" height="12" rx="6" fill="{{ACCENT}}"/>
      <text x="120" y="80" fill="{{MUTED}}" font-family="ui-monospace, monospace" font-size="10">11%</text>'''
            desc = "Initial progress"
        else:
            body = f'''<rect x="120" y="90" width="180" height="12" rx="6" fill="{{SURF}}" stroke="{{BORDER}}" stroke-width="1"/>
      <rect x="120" y="90" width="20" height="12" rx="6" fill="{{ACCENT}}" filter="url(#glow)">
        <animate attributeName="width" values="20;20;160;160;20;20" keyTimes="0;0.18;0.44;0.62;0.80;1" dur="{dur}" repeatCount="indefinite"/>
      </rect>
      <text x="120" y="80" fill="{{ACCENT}}" font-family="ui-monospace, monospace" font-size="10">11% → 89%</text>'''
            desc = "Spring fill → reset"

    else:
        raise ValueError(kind)

    title = f"{title} · {label}"
    return svg_wrap(title, preset, body, desc).format(**C)


INTERACTIONS = [
    "01-button-press",
    "02-hover-lift",
    "03-toggle",
    "04-focus-ring",
    "05-disabled-state",
    "06-tab-indicator",
    "07-tab-crossfade",
    "08-modal-open",
    "09-backdrop-fade",
    "10-toast-enter",
    "11-list-stagger",
    "12-item-select",
    "13-reorder-drop",
    "14-validation-error",
    "15-counter-tick",
    "16-progress-fill",
]


def main():
    count = 0
    for p in PALETTES:
        slug = p[0]
        folder = OUT / slug
        folder.mkdir(parents=True, exist_ok=True)
        for kind in INTERACTIONS:
            for suffix, anim in (("static", False), ("animated", True)):
                path = folder / f"{kind}-{suffix}.svg"
                path.write_text(render(p, kind, anim), encoding="utf-8")
                count += 1
    print(f"Generated {count} SVGs across {len(PALETTES)} palettes x {len(INTERACTIONS)} interactions")


if __name__ == "__main__":
    main()
