import json, re, subprocess, sys, os
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
bin = os.path.join(root, "target/release/renderwright")
out = os.path.join(root, "flutter/renderwright_flutter/test/fixtures")
cases = [
    ("design-systems/korsar", "gallery", "tablet", "light"),
    ("design-systems/korsar", "gallery", "mobile", "dark"),
    ("design-systems/korsar", "detail", "tablet", "light"),
    ("examples/harbor", "home", "desktop", "dark"),
]
line = re.compile(r"^(\s*)(\S+).*? box=(-?\d+),(-?\d+),(\d+),(\d+)(?: \"(.*)\")?$")
for spec, screen, bp, theme in cases:
    text = subprocess.run([bin, "check", os.path.join(root, spec), screen, "--breakpoint", bp, "--theme", theme, "--outline", "L2"], capture_output=True, text=True, check=True).stdout
    stack, counts, rows = [], {}, []
    for raw in text.splitlines()[1:]:
        m = line.match(raw)
        if not m:
            continue
        depth = (len(m.group(1))) // 2
        del stack[depth:]
        parent = "." + ".".join(map(str, stack)) if stack else ""
        k = counts.get(parent, 0)
        counts[parent] = k + 1
        stack.append(k)
        key = "." + ".".join(map(str, stack))
        counts.pop(key, None)
        rows.append({"key": key, "box": [int(m.group(i)) for i in (3, 4, 5, 6)], "text": m.group(7)})
    name = f"parity-{os.path.basename(spec)}-{screen}-{bp}-{theme}.json"
    json.dump({"spec": os.path.basename(spec), "screen": screen, "breakpoint": bp, "theme": theme, "rows": rows}, open(os.path.join(out, name), "w"))
    print(name, len(rows))
