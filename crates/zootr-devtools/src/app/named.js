(() => {
  const root = document.createElement("div");
  root.style.cssText =
    "position:fixed;inset:0;z-index:2147483647;background:#fff;overflow:auto";
  root.innerHTML = `
    <button>Bench twin</button> <button>Bench twin</button>
    <button disabled>Bench off</button>
    <button style="position:absolute;left:20px;top:60px">Bench under</button>
    <div style="position:absolute;left:0;top:50px;width:300px;height:60px"></div>
    <label style="position:absolute;top:120px">Bench field <input></label>
    <select aria-label="Bench list" style="position:absolute;top:150px">
      <option value="a">First</option><option value="b">Second</option></select>
    <input type="color" aria-label="Bench color" style="position:absolute;top:180px">
    <button style="position:absolute;top:3000px">Bench far</button>`;
  document.body.append(root);
  const said = [];
  root.addEventListener("click", (e) => said.push(e.target.textContent));
  root.addEventListener("change", (e) => said.push(e.target.value));
  root.addEventListener("keydown", (e) => {
    if (e.metaKey || e.key === "Enter") said.push(`${e.metaKey} ${e.key}`);
  });
  console.warn("the bench is up");
  window.bench = { said, field: root.querySelector("input"), root };
  return null;
})()
