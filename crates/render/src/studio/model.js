// Orthographic projection of stacked rounded extrusions. Rings run clockwise.
const camera = { yaw: -0.35, pitch: 0.62, light: -0.9, finish: "aluminum" };
function modelControls(parent) {
  const finish = entry(entry(parent, "label", "Material"), "select");
  options(finish, ["aluminum", "navy", "porcelain"], camera.finish);
  finish.onchange = () => {
    camera.finish = finish.value;
    render();
  };
  for (const [key, min, max] of [
    ["yaw", -3.14, 3.14],
    ["pitch", 0, 1.42],
    ["light", -3.14, 3.14],
  ]) {
    const input = entry(entry(parent, "label", nice(key)), "input", "", {
      id: key,
      type: "range",
      min,
      max,
      step: 0.01,
    });
    input.value = camera[key];
    input.oninput = () => {
      camera[key] = +input.value;
      render();
    };
  }
  action(parent, "Save view ↓", () =>
    $("#scene canvas").toBlob((b) =>
      download(selected.name + ".png", b, "image/png"),
    ),
  );
}
function drawModel(el, model, w, h, theme, scale) {
  const canvas = entry(el, "canvas", "", {
    "aria-label": "Product model, drag to rotate",
  });
  canvas.width = 2 * w;
  canvas.height = 2 * h;
  canvas.style.cssText = "width:100%;height:100%;touch-action:none;cursor:grab";
  const ctx = canvas.getContext("2d"),
    { cos, sin, PI } = Math;
  const label = new Image();
  let ready = false;
  label.onload = () => {
    ready = true;
    paint();
  };
  const svg = data.assets[model.logo];
  if (svg?.type === "image/svg+xml") {
    const raw = new TextDecoder().decode(
      Uint8Array.from(atob(svg.base64), (c) => c.charCodeAt(0)),
    );
    label.src =
      "data:image/svg+xml;charset=utf-8," +
      encodeURIComponent(
        raw.replace(
          /var\(--rw-([\\.\w-]+)\)/g,
          (m, key) => resolve(theme, key.replaceAll("\\", "")) ?? m,
        ),
      );
  }
  function paint() {
    const { yaw: a, pitch: b, light, finish } = camera;
    const color = (key) => resolve(theme, "color." + key);
    ctx.fillStyle = color("panel") || "#eee";
    ctx.fillRect(0, 0, w * 2, h * 2);
    const size =
      Math.min(w * 1.72, h * 1.79) / Math.hypot(model.width, model.height);
    const project = ([x, y, z]) => [
      w + size * (x * cos(a) - y * sin(a)),
      h + size * ((x * sin(a) + y * cos(a)) * cos(b) - z * sin(b)),
    ];
    const ring = (x, y, z, W, H, R) => {
      let points = [];
      for (let q = 0; q < 4; q++) {
        const X = x + (q === 0 || q === 3 ? 1 : -1) * (W / 2 - R),
          Y = y + (q < 2 ? 1 : -1) * (H / 2 - R);
        for (let i = 0; i <= 12; i++) {
          const t = (PI / 2) * (q + i / 12);
          points.push([X + cos(t) * R, Y + sin(t) * R, z]);
        }
      }
      return points;
    };
    const face = (points, fill) => {
      ctx.beginPath();
      for (const p of points) ctx.lineTo(...project(p));
      ctx.closePath();
      ctx.fillStyle = ctx.strokeStyle = fill;
      ctx.lineWidth = 1;
      ctx.fill();
      ctx.stroke();
    };
    const { width: W, height: H, depth: D, radius: R } = model;
    ctx.save();
    ctx.shadowColor = "rgba(12,26,48,.4)";
    ctx.shadowOffsetY = 16;
    ctx.shadowBlur = 42;
    face(ring(0, 0, -D / 2, W - 2, H - 2, R), "rgba(12,26,48,.22)");
    ctx.restore();
    const base =
      finish === "navy"
        ? [18, 38, 64]
        : finish === "porcelain"
          ? [240, 243, 246]
          : [201, 211, 219];
    const shade = (factor, rgb = base) =>
      "rgb(" +
      rgb
        .map((x) => Math.max(0, Math.min(255, Math.round(x * factor))))
        .join(",") +
      ")";
    function shape(z0, z1, inset, bevel, material) {
      const A = ring(0, 0, z0, W - inset, H - inset, R - inset / 2),
        B = ring(
          0,
          0,
          z1,
          W - inset - bevel,
          H - inset - bevel,
          R - inset / 2 - bevel / 2,
        );
      for (let i = 0; i < A.length; i++) {
        const j = (i + 1) % A.length,
          dx = A[j][0] - A[i][0],
          dy = A[j][1] - A[i][1];
        if (!dx && !dy) continue;
        const normal = Math.atan2(-dx, dy) + a;
        if (!bevel && sin(normal) < 0) continue;
        const luminance = cos(normal - light);
        face(
          [A[i], A[j], B[j], B[i]],
          shade(
            (bevel ? 0.97 : 0.68) +
              0.23 * luminance +
              0.2 * Math.pow(Math.max(luminance, 0), 16),
            material,
          ),
        );
      }
      const grad = ctx.createLinearGradient(w * 0.35, 0, w * 1.65, h * 2);
      for (const [i, t] of [1.01, 1.13, 1.03, 0.96, 1.08].entries())
        grad.addColorStop(i / 4, shade(t + 0.08 * cos(light + b), material));
      face(B, grad);
    }
    shape(-D / 2, D * 0.18, 0, 0, base);
    shape(D * 0.18, D * 0.24, 1, 0, [53, 66, 77]);
    shape(D * 0.24, D / 2 - 2, 0, 0, base);
    shape(D / 2 - 2, D / 2, 0, 4, base);
    const [x, y] = project([0, 0, D / 2]);
    ctx.save();
    ctx.setTransform(
      size * cos(a),
      size * sin(a) * cos(b),
      -size * sin(a),
      size * cos(a) * cos(b),
      x,
      y,
    );
    for (const X of [-1, 1])
      for (const Y of [-1, 1]) {
        ctx.save();
        ctx.translate(X * (W / 2 - 10), Y * (H / 2 - 10));
        for (const [r, fill] of [
          [3.5, "#556675"],
          [2.95, "#c4cbd0"],
          [1.65, "#455566"],
        ]) {
          ctx.fillStyle = fill;
          ctx.beginPath();
          for (let j = 0; j <= (r < 2 ? 6 : 24); j++) {
            const t = (2 * PI * j) / (r < 2 ? 6 : 24);
            ctx.lineTo(r * cos(t), r * sin(t));
          }
          ctx.fill();
        }
        ctx.restore();
      }
    if (ready) {
      ctx.globalAlpha = 0.78;
      ctx.filter = finish === "navy" ? "brightness(0) invert(1)" : "none";
      ctx.drawImage(label, -W * 0.27, -W * 0.061, W * 0.54, W * 0.122);
    }
    ctx.restore();
  }
  canvas.onpointerdown = (e) => {
    e.stopPropagation();
    canvas.setPointerCapture(e.pointerId);
  };
  canvas.onpointermove = (e) => {
    if (!canvas.hasPointerCapture(e.pointerId)) return;
    camera.yaw += (e.movementX * 0.01) / scale;
    camera.pitch = Math.max(
      0,
      Math.min(1.42, camera.pitch + (e.movementY * 0.01) / scale),
    );
    $("#pitch").value = camera.pitch;
    $("#yaw").value = camera.yaw;
    paint();
  };
  paint();
}
