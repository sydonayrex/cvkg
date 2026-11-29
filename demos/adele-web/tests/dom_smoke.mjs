// Automated DOM smoke test for the shipped adele-web page.
// Run by loading tests/dom_smoke.html over a static server (wasm-pack build
// must have been run first). The page prints the JSON result into #result.

export async function runDomSmoke() {
  const failures = [];
  const errors = [];
  let totalChecks = 0;
  window.addEventListener('error', e => errors.push(String(e.message)));
  window.addEventListener('unhandledrejection', e => errors.push(String(e.reason)));
  console.error = (...args) => { errors.push(args.map(String).join(' ')); };

  const check = (name, condition, detail) => {
    totalChecks++;
    if (!condition) failures.push({ name, detail });
  };

  const wasm = await import('../pkg/adele_web_demo.js');
  await wasm.default();
  const canvas = document.querySelector('#cvkg-canvas');
  const live = () => document.querySelector('[aria-live]')?.textContent ?? '';
  const state = () => JSON.parse(wasm.input_state_json_js());
  const activeNode = () => document.activeElement?.getAttribute('data-cvkg-node-id') ?? null;

  check('canvas present', !!canvas, null);
  check('canvas focusable and named', canvas?.tabIndex === 0 && !!canvas?.getAttribute('aria-label'), null);

  const nodes = [...document.querySelectorAll('[data-cvkg-node-id]')];
  // Tree nodes live in the 100..=121 id range; VDom mirrors use 1000+.
  const treeNodes = nodes.filter(e => {
    const id = Number(e.getAttribute('data-cvkg-node-id'));
    return Number.isFinite(id) && id >= 100 && id < 1000;
  });
  const treeRoles = treeNodes.map(e => e.getAttribute('role'));
  const treeLabels = treeNodes.map(e => e.getAttribute('aria-label'));
  const treeRect = /^\d+(\.\d+)?,\d+(\.\d+)?,\d+(\.\d+)?,\d+(\.\d+)?$/;

  check('shared tree is larger than the old 3-region table', treeNodes.length >= 9, treeNodes.length);
  check('tree mirrors heading+textbox', treeRoles.includes('heading') && treeRoles.includes('textbox'), treeRoles);
  check('tree covers all expected roles', ['group', 'heading', 'textbox', 'button'].every(r => treeRoles.includes(r)), treeRoles);
  for (const label of [
    'Explorer', 'ADELE design systems explorer', 'Sidebar', 'Technology filter',
    'Components filter', 'Search panel', 'Search field', 'Detail panel', 'Open details',
  ]) {
    check(`tree mirrors ${label}`, treeLabels.includes(label), treeLabels);
  }
  check('tree nodes carry geometry', treeNodes.length > 0 && treeNodes.every(e => treeRect.test(e.getAttribute('data-cvkg-rect'))), treeNodes.map(e => e.getAttribute('data-cvkg-rect')));
  check('tree focusability is exposed as tabindex', treeNodes.some(e => e.getAttribute('tabindex') === '0') && treeNodes.some(e => e.getAttribute('tabindex') === '-1'), treeNodes.map(e => [e.getAttribute('aria-label'), e.getAttribute('tabindex')]));
  check('deepest nodes are nested under their region', nodes.some(e => e.parentElement?.getAttribute('aria-label') === 'Search panel'), treeLabels);

  // The separate VDom mirror is still additive.
  const vdomIds = nodes.map(e => Number(e.getAttribute('data-cvkg-node-id'))).filter(Number.isFinite);
  check('full VDOM nodes are mirrored', vdomIds.some(id => id >= 1000), vdomIds);

  const rect = canvas.getBoundingClientRect();
  const click = (x, y) => {
    canvas.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: rect.left + x, clientY: rect.top + y }));
    const s = state();
    return { live: live(), region: s.focused_region, node: s.focused_node, label: s.focused_label, active: activeNode() };
  };
  const clickCases = [
    ['sidebar', 100, 100, 'Focused Sidebar', 0, 102],
    ['search', 400, 100, 'Focused Search field', 1, 111],
    ['detail', 400, 250, 'Focused Detail panel', 2, 120],
    ['nested filter', 100, 160, 'Focused Technology filter', 0, 103],
    ['nested action', 400, 236, 'Focused Open details', 2, 121],
    ['parent panel', 400, 165, 'Focused Search panel', 1, 110],
  ];
  for (const [name, x, y, expectedLive, expectedRegion, expectedNode] of clickCases) {
    const got = click(x, y);
    check(`click ${name}`, got.live === expectedLive && got.region === expectedRegion && got.node === expectedNode && got.active === String(expectedNode), got);
  }

  const key = (k, opts = {}) => {
    canvas.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: k, ...opts }));
    return state();
  };
  const searchField = treeNodes.find(e => e.getAttribute('aria-label') === 'Search field');
  check('Ctrl+K focuses search', key('k', { ctrlKey: true }).focused_node === 111, state());
  check('Ctrl+K focus is mirrored into the DOM', activeNode() === '111', activeNode());
  check('typing inserts text', key('a').text === 'a', state());
  check('tree textbox value follows the canvas buffer', searchField?.getAttribute('data-cvkg-value') === 'a', searchField?.getAttribute('data-cvkg-value'));
  const liveLabels = [...document.querySelectorAll('[data-cvkg-node-id]')].map(e => e.getAttribute('aria-label'));
  check('VDOM tree tracks live text', liveLabels.some(label => label && label.includes('Text: a')), liveLabels);
  check('Backspace deletes', key('Backspace').text === '', state());
  check('tree textbox value clears', searchField?.getAttribute('data-cvkg-value') === '', searchField?.getAttribute('data-cvkg-value'));

  // Focus traversal: the original Tab check used the legacy region index.
  check('Tab advances region', key('Tab').focused_region === 2, state());
  // From the detail panel (120) the next focusable node in tree order is the
  // nested action (121), then traversal wraps to the sidebar (102).
  let focused = key('Tab');
  check('Tab moves to next focusable node', focused.focused_node === 121 && focused.focused_label === 'Open details', focused);
  check('DOM focus follows Tab', activeNode() === '121', activeNode());
  focused = key('Tab');
  check('Tab wraps to first focusable node', focused.focused_node === 102, focused);
  focused = key('Tab', { shiftKey: true });
  check('Shift+Tab wraps to last focusable node', focused.focused_node === 121, focused);
  focused = key('Tab', { shiftKey: true });
  check('Shift+Tab moves to previous focusable node', focused.focused_node === 120, focused);
  check('DOM focus follows Shift+Tab', activeNode() === '120', activeNode());
  check('Escape clears text', key('Escape').last_action === 'clear_text', state());

  const proxy = document.querySelector('textarea[aria-label="Canvas text input proxy"]');
  check('DOM text proxy present', !!proxy, null);
  proxy.value = 'hello';
  proxy.dispatchEvent(new Event('input', { bubbles: true }));
  check('DOM text proxy updates live region with caret', live() === 'Text changed: hello (caret 5)', live());
  check('DOM text proxy updates canvas state', state().text === 'hello' && state().caret === 5, state());
  check('DOM text proxy updates tree value', searchField?.getAttribute('data-cvkg-value') === 'hello', searchField?.getAttribute('data-cvkg-value'));

  check('no JS errors', errors.length === 0, errors);

  return {
    pass: failures.length === 0,
    checks: totalChecks,
    failures,
  };
}
