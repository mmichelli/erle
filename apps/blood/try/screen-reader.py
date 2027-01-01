# Lists what a screen reader can see (AT-SPI): run it in the same D-Bus session as the program, with /usr/lib/at-spi-bus-launcher started.
import gi, sys
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi
def walk(node, depth, out, limit=60):
    if len(out) >= limit: return
    try:
        name = node.get_name() or ''; role = node.get_role_name()
    except Exception as e:
        out.append('  ' * depth + '?'); return
    out.append('  ' * depth + f"{role}: {name[:60]!r}")
    for i in range(node.get_child_count()):
        c = node.get_child_at_index(i)
        if c: walk(c, depth + 1, out, limit)
desk = Atspi.get_desktop(0)
n = desk.get_child_count()
print("programs a screen reader can see:", n)
for i in range(n):
    app = desk.get_child_at_index(i)
    out = []; walk(app, 1, out)
    print("\n".join(out[:int(sys.argv[1]) if len(sys.argv) > 1 else 12]))
