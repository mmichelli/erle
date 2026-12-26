// For the Mac's CI: press the button in Erle's window that is called NAME, as a person would.
//   osascript -l JavaScript ci-press.js "received"
ObjC.import('CoreGraphics')
function once(argv) {
  const se = Application('System Events')
  const all = se.processes['Erle'].windows[0].entireContents()
  const said = []
  for (const el of all) {
    let role = null, names = []
    try { role = el.role() } catch (e) { continue }
    if (role !== 'AXButton') continue
    for (const ask of ['name', 'title', 'description']) {
      try { names.push(el[ask]()) } catch (e) {}
    }
    said.push(names.join('/'))
    if (!names.includes(argv[0])) continue
    const [x, y] = el.position(), [w, h] = el.size()
    const at = { x: x + w / 2, y: y + h / 2 }
    for (const kind of [$.kCGEventMouseMoved, $.kCGEventLeftMouseDown, $.kCGEventLeftMouseUp]) {
      $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent($(), kind, at, $.kCGMouseButtonLeft))
      delay(0.1)
    }
    return `pressed ${names[0]} at ${Math.round(at.x)},${Math.round(at.y)}`
  }
  return 'no such button among ' + said.join(', ')
}

// The window is drawn again while it is being read, and what was read is then gone: try again.
function run(argv) {
  let why = ''
  for (let n = 0; n < 5; n++) {
    try { return once(argv) } catch (e) { why = String(e); delay(1) }
  }
  throw new Error(why)
}
