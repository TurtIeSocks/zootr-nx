(() => {
  const root = document.createElement("div");
  root.style.cssText =
    "position:fixed;inset:0;z-index:2147483647;background:#fff;pointer-events:auto";
  root.innerHTML = `
    <style>.bench-at{position:absolute;left:20px;width:160px;height:40px}
    .bench-button:hover{background:rgb(1,2,3)}</style>
    <button class="bench-at bench-button" style="top:10px">bench</button>
    <input class="bench-at" style="top:70px">
    <div class="bench-at" style="top:130px;height:80px;overflow:auto">
      <div style="height:2000px;background:linear-gradient(red,blue)"></div></div>`;
  document.body.append(root);
  const [button, field] = root.querySelectorAll("button, input");
  const list = root.lastElementChild;
  const at = (e) => [e.clientX, e.clientY];
  const bench = {
    clicks: [],
    dragged: [],
    frames: 0,
    focused: () => document.hasFocus(),
    hovered: () => getComputedStyle(button).backgroundColor === "rgb(1, 2, 3)",
    typed: () => field.value,
    scrolled: () => list.scrollTop,
    gone: () => {
      root.remove();
      delete window.bench;
      return null;
    },
  };
  // A click is three events; the drag after it only counts its ends.
  for (const kind of ["pointerdown", "pointerup", "click"])
    button.addEventListener(kind, (e) => {
      if (e.isTrusted && bench.clicks.length < 3) bench.clicks.push(kind);
    });
  let from;
  root.addEventListener("pointerdown", (e) => {
    from = at(e);
  });
  root.addEventListener("pointerup", (e) => {
    bench.dragged = [from, at(e)];
  });
  const draw = () => {
    bench.frames += 1;
    if (root.isConnected) requestAnimationFrame(draw);
  };
  draw();
  window.bench = bench;
  return null;
})()
