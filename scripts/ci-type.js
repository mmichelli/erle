// For the Mac's CI: put the caret in the part of the page that reads TEXT, at its end, as a
// person would by clicking there.
//   osascript -l JavaScript ci-type.js "The words of the part"
//   osascript -l JavaScript ci-type.js "A button" press
ObjC.import('CoreGraphics')
function once(argv) {
  const se = Application('System Events')
  const all = se.processes['Erle'].windows[0].entireContents()
  for (const el of all) {
    // A field has its words as its value, a button as its title or its description.
    const says = ['value', 'title', 'description', 'name'].some(what => { try { return el[what]() === argv[0] } catch (e) { return false } })
    if (!says) continue
    const [x, y] = el.position(), [w, h] = el.size()
    const at = { x: x + (argv[1] === 'press' ? w / 2 : w - 4), y: y + h / 2 }
    for (const kind of [$.kCGEventMouseMoved, $.kCGEventLeftMouseDown, $.kCGEventLeftMouseUp]) {
      $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent($(), kind, at, $.kCGMouseButtonLeft))
      delay(0.1)
    }
    return `clicked ${el.role()} at ${Math.round(at.x)},${Math.round(at.y)}`
  }
  return 'not found among ' + all.length
}

// The window is drawn again while it is being read, and what was read is then gone: try again.
function run(argv) {
  let why = ''
  for (let n = 0; n < 5; n++) {
    try { return once(argv) } catch (e) { why = String(e); delay(1) }
  }
  throw new Error(why)
}
